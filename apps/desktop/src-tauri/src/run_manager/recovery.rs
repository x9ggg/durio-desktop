//! 票 72、票 176：重开后启动时的核对、启动全量预锁与脱离后台作业重连。
//!
//! - 持久部分（[`CoreStore::reconcile_last_run`]）先恢复记录；
//! - 宿主在开放任何新 Run／文件恢复／队列出队入口**之前**，先把全部未结算批次、未决进程与已 `armed` 可重连
//!   后台作业（含 `source_run_id = NULL`、无旧批次与多作业共享批次，对同一 writer 与其旧批次去重登记单一冲突范围
//!   避免自互锁）同步登记至 [`WriteCoordinator`]；
//! - 对已 `armed` 脱离作业严格按「先验 Supervisor 身份（`boot_id` + `LOCAL_PEERPID` + `euid` + `started_micros`）
//!   -> 常量时间 token 认证与 `prepare / commit / finalize` 两段式轮换 -> 再查组长状态」重连：
//!   存活且授权有效则接管控制与回放输出；过期／撤权／隔离或旧协议走认证 `stop_only: true` 通道；组长自然退出则补录
//!   真实退出码与收束；身份不符／PID 复用／token 篡改零信号拒接并保持 `lost + Pending + recovery_unverified = 1` 持锁。

use std::collections::HashMap;
use std::sync::Arc;
use std::time::Duration;

use durio_platform::Platform;
use durio_protocol::app::RunChanged;
use durio_protocol::recovery::{ConfirmProcessRelease, ProcessRecovery, RecoveryTarget};
use durio_protocol::supervisor::ProcessCollection;
use durio_protocol::terminal::TerminalChanged;

use super::{
    HeldBatch, RunManager, SETTLE_PROBE, Settle, UiEvent, WriteSlot, WriteState, unpoisoned,
};
use crate::detached_jobs::{self, LiveDetachedJobEntry};
use crate::shared::now_millis;
use crate::store::{
    CoreStore, Holder, LeftBatch, LeftDetachedJob, LeftProcess, Leftovers, StartupClaimant,
    StartupWriteClaim, StoredBackgroundJob, TerminalEnd,
};
use crate::supervisor::{
    ExecProcess, ExitedReattachAck, ReattachOutcome, ReattachRequest, ReattachUnverified,
    collect_orphan,
};
use crate::terminal::job_grant;
use crate::write_lease::{WriteLease, WriteScope};

const TOKEN_COMMIT_TIMEOUT: Duration = Duration::from_secs(5);

/// 启动阶段一次性原子获取的一组无自互锁写入租约（供共享同工作区的无批次作业与未决进程共用）。
pub(super) struct StartupLeaseGroup(#[allow(dead_code)] Vec<WriteLease>);

/// 同步或排队取得的启动租约槽；`Some` 表示实际写入归属已就绪。
pub(super) type LeaseSlot = Arc<tokio::sync::Mutex<Option<StartupLeaseGroup>>>;

/// 启动恢复期间单个写入者持有的全部写入归属（所属 Run 的批次槽 ＋ 独立／额外写范围租约槽）。
#[derive(Clone, Default)]
pub(super) struct RecoveryHold {
    pub(super) batch_slots: Vec<WriteSlot>,
    pub(super) lease_slots: Vec<LeaseSlot>,
}

impl RecoveryHold {
    pub(super) fn is_empty(&self) -> bool {
        self.batch_slots.is_empty() && self.lease_slots.is_empty()
    }

    pub(super) fn is_ready(&self) -> bool {
        slots_ready(&self.batch_slots) && lease_slots_ready(&self.lease_slots)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
enum StandaloneKey {
    Holder(Holder),
    DetachedJob(String),
}

struct StartupPrelocks {
    batch_slots_by_run: HashMap<String, Vec<WriteSlot>>,
    standalone_leases: HashMap<StandaloneKey, Vec<LeaseSlot>>,
}

impl StartupPrelocks {
    fn take_for_process(&mut self, proc_left: &LeftProcess) -> RecoveryHold {
        let batch_slots = proc_left
            .run_id
            .as_ref()
            .and_then(|run_id| self.batch_slots_by_run.get(run_id))
            .cloned()
            .unwrap_or_default();
        let lease_slots = self
            .standalone_leases
            .remove(&StandaloneKey::Holder(proc_left.holder.clone()))
            .unwrap_or_default();
        RecoveryHold {
            batch_slots,
            lease_slots,
        }
    }

    fn take_for_job(&mut self, job: &LeftDetachedJob) -> RecoveryHold {
        let batch_slots = job
            .source_run_id
            .as_ref()
            .and_then(|run_id| self.batch_slots_by_run.get(run_id))
            .cloned()
            .unwrap_or_default();
        let lease_slots = self
            .standalone_leases
            .remove(&StandaloneKey::DetachedJob(job.job_id.clone()))
            .unwrap_or_default();
        RecoveryHold {
            batch_slots,
            lease_slots,
        }
    }
}

#[cfg(test)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ReattachFault {
    AfterPrepare,
    AfterCommit,
    AfterFinalizeBeforePromote,
    AfterCommitTokenRotation,
    FailExitedDbCommit,
}

#[cfg(test)]
static REATTACH_FAULT: std::sync::LazyLock<std::sync::Mutex<HashMap<String, ReattachFault>>> =
    std::sync::LazyLock::new(Default::default);

#[cfg(test)]
pub(crate) fn arm_reattach_fault_for_test(job_id: &str, fault: ReattachFault) {
    unpoisoned(&REATTACH_FAULT).insert(job_id.to_owned(), fault);
}

#[cfg(test)]
pub(crate) fn clear_reattach_fault_for_test(job_id: &str) {
    unpoisoned(&REATTACH_FAULT).remove(job_id);
}

#[cfg(test)]
fn take_reattach_fault_if(job_id: &str, expected: ReattachFault) -> bool {
    let mut map = unpoisoned(&REATTACH_FAULT);
    if map.get(job_id) == Some(&expected) {
        map.remove(job_id);
        return true;
    }
    false
}

/// 必要记录先恢复，再建立 Relay 和执行管理器；失败沿既有启动 Result 传播，不开放缺少实际写锁的 Host。
pub(super) fn last_records(store: &std::sync::Mutex<CoreStore>) -> std::io::Result<Leftovers> {
    CoreStore::lock(store)
        .and_then(|mut s| {
            let mut reconcile = || -> rusqlite::Result<Leftovers> {
                let left = s.reconcile_last_run(crate::terminal::RESTARTED)?;
                s.stale_pending_approvals(super::RESTARTED)?;
                s.abandon_attempts_left_by_last_run()?;
                s.end_pauses_left_by_last_run()?;
                Ok(left)
            };
            reconcile().map_err(|e| e.to_string())
        })
        .map_err(|e| {
            std::io::Error::other(format!("上次退出核对未完成，本次启动未开放执行或写入：{e}"))
        })
}

impl RunManager {
    /// 按实例查询逐实例人工释放记录（支持 `source_run_id = NULL` 独立后台作业与 PID 复用实例；票 176）。
    pub fn instance_process_recovery(
        &self,
        instance_id: &str,
    ) -> Result<Option<ProcessRecovery>, String> {
        // 严格锁序：recovered_holds -> store。
        let held = unpoisoned(&self.recovered_holds);
        let mut item = self
            .store()?
            .instance_process_recovery(instance_id)
            .map_err(|e| format!("读取实例遗留对象失败：{e}"))?;
        if let Some(rec) = item.as_mut() {
            rec.can_confirm = rec.can_confirm
                && held
                    .get(&release_holder(&rec.target))
                    .is_some_and(RecoveryHold::is_ready);
        }
        Ok(item)
    }

    /// 身份不明的宿主遗留对象，供用户核对后明确裁定。
    pub fn process_recoveries(&self, run_id: &str) -> Result<Vec<ProcessRecovery>, String> {
        // 与确认入口相同：held → store。数据库资格与本次实际占用都已就绪才可提交。
        let held = unpoisoned(&self.recovered_holds);
        let mut items = self
            .store()?
            .process_recoveries(run_id)
            .map_err(|e| format!("读取遗留对象失败：{e}"))?;
        for item in &mut items {
            item.can_confirm = item.can_confirm
                && held
                    .get(&release_holder(&item.target))
                    .is_some_and(RecoveryHold::is_ready);
        }
        Ok(items)
    }

    /// 先可靠提交用户裁定与必要批次结果，再放手本对象的恢复持有；其他对象的 Arc 仍保留同一 lease。
    /// 磁盘空间不足时先拒绝，保持写入占用不放手（票 171 P0-3）。
    pub fn confirm_process_release(
        &self,
        request: &ConfirmProcessRelease,
    ) -> Result<ProcessRecovery, String> {
        self.storage_full.preflight_app_data()?;
        let holder = release_holder(&request.target);
        let mut held = unpoisoned(&self.recovered_holds);
        let mut store = self.store()?;
        let item = store
            .process_recovery_by_id(&request.recovery_id)
            .map_err(|e| e.to_string())?
            .filter(|i| i.run_id == request.run_id)
            .ok_or("没有此宿主遗留对象")?;
        recovery_held(&held, &holder, &item)?;
        let secrets = self.redactor();
        let confirmed = store.confirm_process_release(request, |root| {
            crate::baseline::capture_workspace(root, &secrets, &self.blobs, &|_| {}).map_err(|e| {
                self.storage_full.observe_io_error(
                    &e,
                    self.area.root(),
                    durio_protocol::app::StorageVolumeRole::AppData,
                    "用户确认释放占用时批次结果捕获失败",
                );
                format!("批次结果捕获失败，用户确认没有提交，占用保持：{e}")
            })
        })?;
        drop(store);
        #[cfg(test)]
        if let Some(committed) = self.release_committed.get() {
            committed();
        }
        held.remove(&holder);
        drop(held);
        if let Some(run_id) = confirmed.run_id.as_deref() {
            self.changed(run_id);
        }
        if let RecoveryTarget::Instance { session_id, .. } = &confirmed.target {
            (self.notify)(UiEvent::TerminalChanged(TerminalChanged {
                session_id: session_id.clone(),
            }));
        }
        Ok(confirmed)
    }

    /// 启动恢复主流程（票 72、票 176）：
    /// 1. 同步全量预锁全部未结算批次、未决进程与已 `armed` 脱离作业的写入范围（先于开放任何写入入口）；
    /// 2. 清理 `staged` / `quit_disarmed` 遗留运行期文件；
    /// 3. 启动未决遗留进程的收束核对，并完成全部已 `armed` 脱离作业的身份验真、两段式 token 轮换重连或安全收束；
    /// 4. 释放多余临时批次槽引用，推动无剩余写入者的批次捕获结果并释放归属。
    pub(super) async fn recover(self: &Arc<Self>, left: Leftovers) -> std::io::Result<()> {
        let mut prelocks = self.prelock_startup(&left)?;
        for (job_id, rel) in &left.stale_detach_jobs {
            cleanup_stale_detach_entry(&self.area, job_id, rel.as_deref());
        }
        for process in left.processes {
            let hold = prelocks.take_for_process(&process);
            self.settle_left(process, hold);
        }
        for job in left.detached_jobs {
            let hold = prelocks.take_for_job(&job);
            self.recover_one_detached_job(job, hold).await;
        }
        drop(prelocks);
        for run_id in left.runs {
            self.changed(&run_id);
        }
        Ok(())
    }

    /// 在开放任何新 Run／文件恢复／队列出队入口之前，统一扫描并同步占住全部启动写入归属（票 176）。
    fn prelock_startup(&self, left: &Leftovers) -> std::io::Result<StartupPrelocks> {
        let claims = self
            .store()
            .and_then(|s| s.startup_write_claims(left).map_err(|e| e.to_string()))
            .map_err(|e| std::io::Error::other(format!("启动读取写入占用清单失败：{e}")))?;

        let mut batch_slots_by_run: HashMap<String, Vec<WriteSlot>> = HashMap::new();
        let mut batch_scopes_by_run: HashMap<String, Vec<WriteScope>> = HashMap::new();
        for batch in &left.batches {
            let scope = self.batch_scope(batch);
            let slot = self.hold_batch(batch.clone(), scope.clone());
            batch_slots_by_run
                .entry(batch.run_id.clone())
                .or_default()
                .push(slot);
            batch_scopes_by_run
                .entry(batch.run_id.clone())
                .or_default()
                .push(scope);
        }

        let standalone_items = collect_standalone_claims(&claims, &batch_scopes_by_run);
        let standalone_leases = self.acquire_standalone_components(&standalone_items);
        Ok(StartupPrelocks {
            batch_slots_by_run,
            standalone_leases,
        })
    }

    fn batch_scope(&self, batch: &LeftBatch) -> WriteScope {
        let identity = self
            .store()
            .ok()
            .and_then(|s| s.workspace_root(&batch.workspace_id).ok().flatten())
            .and_then(|(_, identity)| identity);
        WriteScope::new(std::path::PathBuf::from(&batch.root), identity)
    }

    /// 为待结算批次登记写入归属：无冲突时同步立即取得并置 `WriteState::Open`；与更早批次冲突时同步入队等待。
    fn hold_batch(&self, batch: LeftBatch, scope: WriteScope) -> WriteSlot {
        if let Some(lease) = self.writes.try_acquire_immediate(scope.clone()) {
            let settle = self.recovered_settle(batch, lease);
            return Arc::new(tokio::sync::Mutex::new(WriteState::Open(HeldBatch(Some(
                settle,
            )))));
        }
        let lease = self.writes.acquire(scope);
        let slot = WriteSlot::default();
        let filling = slot.clone();
        let settle_deps = (
            self.store.clone(),
            self.blobs.clone(),
            self.redactor(),
            self.notify.clone(),
            self.completion.clone(),
            self.unsettled_leases.clone(),
        );
        let filling_task = self.runtime.spawn(async move {
            let lease = lease.await;
            let (store, blobs, secrets, notify, completion, unsettled_leases) = settle_deps;
            let ready = notify.clone();
            let run_id = batch.run_id.clone();
            *filling.lock().await = WriteState::Open(HeldBatch(Some(Settle {
                completion,
                lease,
                unsettled_leases,
                store,
                blobs,
                batch_id: batch.batch_id,
                run_id: batch.run_id,
                secrets,
                notify,
            })));
            ready(UiEvent::RunChanged(RunChanged { run_id }));
        });
        self.keep_work("恢复写入归属准备", filling_task, false);
        slot
    }

    fn recovered_settle(&self, batch: LeftBatch, lease: WriteLease) -> Settle {
        Settle {
            completion: self.completion.clone(),
            lease,
            unsettled_leases: self.unsettled_leases.clone(),
            store: self.store.clone(),
            blobs: self.blobs.clone(),
            batch_id: batch.batch_id,
            run_id: batch.run_id,
            secrets: self.redactor(),
            notify: self.notify.clone(),
        }
    }

    /// 按重叠连通分量一次性同步预锁全部无批次／额外写范围，彻底杜绝多作业或共享工作区自互锁。
    fn acquire_standalone_components(
        &self,
        items: &[StandaloneItem],
    ) -> HashMap<StandaloneKey, Vec<LeaseSlot>> {
        let mut by_key: HashMap<StandaloneKey, Vec<LeaseSlot>> = HashMap::new();
        for component in connected_components(items) {
            let scopes = dedup_component_scopes(items, &component);
            let sessions: Vec<String> = component
                .iter()
                .filter_map(|&idx| items[idx].session_id.clone())
                .collect();
            let slot = self.acquire_component_slot(scopes, sessions);
            for idx in component {
                by_key
                    .entry(items[idx].key.clone())
                    .or_default()
                    .push(slot.clone());
            }
        }
        by_key
    }

    fn acquire_component_slot(&self, scopes: Vec<WriteScope>, sessions: Vec<String>) -> LeaseSlot {
        if let Some(leases) = self.writes.try_acquire_all_immediate(scopes.clone()) {
            return Arc::new(tokio::sync::Mutex::new(Some(StartupLeaseGroup(leases))));
        }
        // 仅当与另一 Run 的更早 LeftBatch 重叠时排队：同步入队（先于新写入入口），取得后置位并通知界面。
        let futures: Vec<_> = scopes
            .into_iter()
            .map(|scope| self.writes.acquire(scope))
            .collect();
        let slot: LeaseSlot = Arc::new(tokio::sync::Mutex::new(None));
        let filling = slot.clone();
        let notify = self.notify.clone();
        let task = self.runtime.spawn(async move {
            let mut leases = Vec::with_capacity(futures.len());
            for fut in futures {
                leases.push(fut.await);
            }
            *filling.lock().await = Some(StartupLeaseGroup(leases));
            for session_id in sessions {
                notify(UiEvent::TerminalChanged(TerminalChanged { session_id }));
            }
        });
        self.keep_work("恢复独立作业写入归属准备", task, false);
        slot
    }

    /// 处理单个已 `armed` 脱离作业的启动验真、两段式 token 轮换重连或安全收束。
    async fn recover_one_detached_job(&self, job: LeftDetachedJob, hold: RecoveryHold) {
        let prepared = match self.validate_detached_job_inputs(&job) {
            Ok(inputs) => inputs,
            Err(reason) => {
                self.mark_detached_unverified(&job, hold, &reason);
                return;
            }
        };
        let (stop_only, stop_reason, keep_approval_id) = if job.stop_requested_at.is_some() {
            let reason = job
                .stop_reason
                .clone()
                .unwrap_or_else(|| "重启前已受理停止请求，按只停止通道继续收束".into());
            (true, Some(reason), None)
        } else {
            match job_grant::check_reattach_grant_valid(
                &prepared.stored,
                &self.store,
                &self.quarantine,
                &self.supervisors,
            ) {
                Ok(scope) => (false, None, scope.keep_approval_id),
                Err(why) => (true, Some(why), None),
            }
        };

        let rotation = match self.prepare_reattach_rotation(&job, &prepared, stop_only) {
            Ok(rot) => rot,
            Err(reason) => {
                self.mark_detached_unverified(&job, hold, &reason);
                return;
            }
        };

        #[cfg(test)]
        if !stop_only && take_reattach_fault_if(&job.job_id, ReattachFault::AfterPrepare) {
            self.retain_hold_for_detached(&job, hold);
            return;
        }

        let req = ReattachRequest {
            job_id: job.job_id.clone(),
            socket_path: prepared.socket_path.clone(),
            expected_supervisor_pid: prepared.supervisor_pid,
            expected_supervisor_started_micros: prepared.supervisor_started_micros,
            expected_boot_id: prepared.boot_id.clone(),
            token: prepared.matched.token.clone(),
            next_token_sha256: rotation.next_token_sha256.clone(),
            next_generation: rotation.next_generation,
            tx_id: rotation.tx_id.clone(),
            stop_only,
        };

        match self.supervisors.reattach_detached(req).await {
            Ok(outcome) => {
                self.finish_reattach_outcome(
                    &job,
                    &prepared,
                    &rotation,
                    stop_reason,
                    keep_approval_id,
                    hold,
                    outcome,
                )
                .await;
            }
            Err(ReattachUnverified(reason)) => {
                self.mark_detached_unverified(&job, hold, &reason);
            }
        }
    }

    fn validate_detached_job_inputs(
        &self,
        job: &LeftDetachedJob,
    ) -> Result<PreparedDetachedInputs, String> {
        let rel = job
            .detached_socket
            .clone()
            .ok_or("脱离作业缺少 detached_socket 记录")?;
        let current_sha = job
            .reattach_token_sha256
            .clone()
            .ok_or("脱离作业缺少重连令牌摘要")?;
        let supervisor_pid = job.supervisor_pid.ok_or("脱离作业缺少监督器 PID")?;
        let supervisor_started_micros = job
            .supervisor_started_micros
            .ok_or("脱离作业缺少监督器启动时间")?;
        let boot_id = job.boot_id.clone().ok_or("脱离作业缺少开机标识 boot_id")?;
        let stored = self
            .store()?
            .background_job_record(&job.job_id)
            .map_err(|e| format!("读取脱离作业主记录失败：{e}"))?
            .ok_or("找不到脱离作业主记录")?;
        let socket_path = detached_jobs::resolve_detached_socket_path(&self.area, &rel)?;
        let matched = detached_jobs::match_reattach_token(
            &self.area,
            &rel,
            &current_sha,
            job.pending_token_sha256.as_deref(),
        )?;
        Ok(PreparedDetachedInputs {
            rel,
            socket_path,
            supervisor_pid,
            supervisor_started_micros,
            boot_id,
            matched,
            stored,
        })
    }

    fn prepare_reattach_rotation(
        &self,
        job: &LeftDetachedJob,
        inputs: &PreparedDetachedInputs,
        stop_only: bool,
    ) -> Result<PreparedRotation, String> {
        if stop_only {
            return Ok(PreparedRotation {
                next_token_sha256: String::new(),
                next_generation: job.token_generation,
                tx_id: uuid::Uuid::now_v7().to_string(),
            });
        }
        // 二次崩溃后若此前 prepare 的候选令牌仍在磁盘且摘要一致（且当前令牌并非命中自 `.next.token`），
        // 直接幂等复用同一 tx_id 与候选摘要。
        if !inputs.matched.matched_pending
            && !inputs.matched.from_next_file
            && let (Some(pending_sha), Some(pending_tx)) =
                (&job.pending_token_sha256, &job.pending_tx_id)
            && next_token_file_matches(&self.area, &inputs.rel, pending_sha)
        {
            return Ok(PreparedRotation {
                next_token_sha256: pending_sha.clone(),
                next_generation: job.token_generation.saturating_add(1),
                tx_id: pending_tx.clone(),
            });
        }
        // 只要命中的令牌来自 `.next.token`（无论是 matched_pending 还是 DB 已推进 current 但 rename 未完成），
        // 必须先原子镜像到 `.token`（0600 + 目录 fsync）再写入新 `.next.token`，防止抹掉磁盘上唯一有效令牌。
        if inputs.matched.from_next_file {
            let cur_path = detached_jobs::token_path_for_socket(&self.area, &inputs.rel)?;
            detached_jobs::write_private_atomic(&cur_path, inputs.matched.token.as_bytes())?;
        }
        let next_generation = if inputs.matched.matched_pending {
            job.token_generation.saturating_add(2)
        } else {
            job.token_generation.saturating_add(1)
        };
        let next_token = detached_jobs::mint_reattach_token();
        let next_sha = detached_jobs::sha256_hex(next_token.as_bytes());
        let tx_id = uuid::Uuid::now_v7().to_string();
        let next_path = detached_jobs::next_token_path_for_socket(&self.area, &inputs.rel)?;
        detached_jobs::write_private_atomic(&next_path, next_token.as_bytes())?;
        let prepared = self
            .store()?
            .prepare_job_token_rotation(&job.job_id, &job.instance_id, &next_sha, &tx_id)
            .map_err(|e| format!("持久化候选重连令牌摘要失败：{e}"))?;
        if !prepared {
            return Err("无法进入重连令牌轮换 prepare 阶段（作业状态已变化）".into());
        }
        Ok(PreparedRotation {
            next_token_sha256: next_sha,
            next_generation,
            tx_id,
        })
    }

    #[allow(clippy::too_many_arguments)]
    async fn finish_reattach_outcome(
        &self,
        job: &LeftDetachedJob,
        inputs: &PreparedDetachedInputs,
        rotation: &PreparedRotation,
        stop_reason: Option<String>,
        keep_approval_id: Option<String>,
        hold: RecoveryHold,
        outcome: ReattachOutcome,
    ) {
        match outcome {
            ReattachOutcome::Live {
                supervisor,
                events,
                exec_id,
                leader,
                started_micros,
                suspended,
                buffered_output,
                dropped_bytes,
                tx_id,
            } => {
                #[cfg(test)]
                if take_reattach_fault_if(&job.job_id, ReattachFault::AfterCommit) {
                    supervisor.simulate_host_crash_detach_for_test();
                    self.retain_hold_for_detached(job, hold);
                    return;
                }
                self.finalize_live_reattach(
                    job,
                    inputs,
                    rotation,
                    keep_approval_id,
                    hold,
                    LiveReattachParts {
                        supervisor,
                        events,
                        exec_id,
                        leader,
                        started_micros,
                        suspended,
                        buffered_output,
                        dropped_bytes,
                        tx_id,
                    },
                )
                .await;
            }
            ReattachOutcome::Exited {
                leader,
                started_micros,
                exit,
                collection,
                buffered_output,
                dropped_bytes,
                legacy_protocol,
                ack,
            } => {
                self.finalize_exited_reattach(
                    job,
                    &inputs.rel,
                    stop_reason,
                    hold,
                    ExitedReattachParts {
                        leader,
                        started_micros,
                        exit,
                        collection,
                        buffered_output,
                        dropped_bytes,
                        legacy_protocol,
                        ack,
                    },
                )
                .await;
            }
        }
    }

    async fn finalize_live_reattach(
        &self,
        job: &LeftDetachedJob,
        inputs: &PreparedDetachedInputs,
        rotation: &PreparedRotation,
        keep_approval_id: Option<String>,
        hold: RecoveryHold,
        parts: LiveReattachParts,
    ) {
        let persisted = self.store().and_then(|mut s| {
            s.finalize_job_reattach_live(
                &job.job_id,
                &job.instance_id,
                &rotation.next_token_sha256,
                rotation.next_generation,
                Some(parts.leader),
                parts.started_micros,
                parts.suspended,
            )
            .map_err(|e| {
                s.observe_sqlite_error(&e, "脱离后台作业重连 finalize 写库失败");
                e.to_string()
            })
        });
        if let Err(err) = persisted {
            let problem = format!("脱离后台作业 {} 重连提交失败：{err}", job.job_id);
            eprintln!("[durio] {problem}");
            self.completion.record_problem(problem);
            self.retain_hold_for_detached(job, hold);
            return;
        }
        #[cfg(test)]
        if take_reattach_fault_if(&job.job_id, ReattachFault::AfterFinalizeBeforePromote) {
            parts.supervisor.simulate_host_crash_detach_for_test();
            self.retain_hold_for_detached(job, hold);
            return;
        }
        match detached_jobs::promote_next_token(&self.area, &inputs.rel) {
            Ok(()) => {
                let commit_rx = parts
                    .supervisor
                    .commit_token_rotation(job.job_id.clone(), parts.tx_id);
                let _ = tokio::time::timeout(TOKEN_COMMIT_TIMEOUT, commit_rx).await;
                #[cfg(test)]
                if take_reattach_fault_if(&job.job_id, ReattachFault::AfterCommitTokenRotation) {
                    parts.supervisor.simulate_host_crash_detach_for_test();
                    self.retain_hold_for_detached(job, hold);
                    return;
                }
            }
            Err(err) => {
                // 绝不在 `.next.token -> .token` 晋升失败时发送 CommitTokenRotation（否则监督器作废旧令牌且磁盘未晋升）。
                let problem = format!(
                    "脱离后台作业 {} 晋升候选重连令牌失败（已跳过 CommitTokenRotation 以保留回退凭据）：{err}",
                    job.job_id
                );
                eprintln!("[durio] {problem}");
                self.completion.record_problem(problem);
            }
        }

        let platform = durio_platform::current();
        let live_registry_ok = match detached_jobs::upsert_live_registry_entry(
            &self.area,
            &platform,
            LiveDetachedJobEntry {
                job_id: job.job_id.clone(),
                instance_id: job.instance_id.clone(),
                session_id: job.session_id.clone(),
                workspace_id: job.workspace_id.clone(),
                workspace_root: job.workspace_root.clone(),
                command: inputs.stored.command.clone(),
                detached_socket: inputs.rel.clone(),
                supervisor_pid: inputs.supervisor_pid,
                supervisor_started_micros: inputs.supervisor_started_micros,
                boot_id: inputs.boot_id.clone(),
                armed_at: now_millis(),
            },
        ) {
            Ok(()) => true,
            Err(err) => {
                let problem = format!(
                    "脱离后台作业 {} 重连后写入 jobs/live-registry.json 失败，已撤防脱离保护以免全局拦截漏报：{err}",
                    job.job_id
                );
                eprintln!("[durio] {problem}");
                self.completion.record_problem(problem);
                parts.supervisor.disable_detach_on_crash(job.job_id.clone());
                detached_jobs::cleanup_job_files(&self.area, &inputs.rel);
                if let Ok(mut s) = self.store() {
                    let _ = s.clear_job_detach_runtime(&job.job_id, Some(&job.instance_id));
                }
                false
            }
        };

        let terminal_hold = (!hold.is_empty()).then(|| Box::new(hold) as crate::terminal::Hold);
        self.terminals.attach_reconnected_job(
            &inputs.stored,
            parts.supervisor,
            parts.events,
            parts.exec_id,
            parts.leader,
            live_registry_ok.then(|| inputs.rel.clone()),
            terminal_hold,
            parts.buffered_output,
            parts.dropped_bytes,
            keep_approval_id,
        );
        if let Some(run_id) = job.source_run_id.as_deref() {
            self.changed(run_id);
        }
    }

    async fn finalize_exited_reattach(
        &self,
        job: &LeftDetachedJob,
        rel: &str,
        stop_reason: Option<String>,
        hold: RecoveryHold,
        parts: ExitedReattachParts,
    ) {
        let ExitedReattachParts {
            leader,
            started_micros,
            exit,
            collection,
            buffered_output,
            dropped_bytes,
            legacy_protocol,
            ack,
        } = parts;
        let end = match exit {
            Some(exit) => TerminalEnd::Exited(Some(exit)),
            None if legacy_protocol => {
                TerminalEnd::Lost("旧协议脱离监督器未回报退出码，已通过兼容只停止通道收束".into())
            }
            None => TerminalEnd::Exited(None),
        };
        #[cfg(test)]
        let injected_fail = take_reattach_fault_if(&job.job_id, ReattachFault::FailExitedDbCommit);
        #[cfg(not(test))]
        let injected_fail = false;
        let recorded = if injected_fail {
            Err("测试注入：finalize_job_reattach_exited 写库失败".to_owned())
        } else {
            self.store().and_then(|mut s| {
                if let Some(why) = stop_reason.as_deref() {
                    let _ = s.request_terminal_stop(&job.instance_id, why);
                }
                s.finalize_job_reattach_exited(
                    &job.job_id,
                    &job.instance_id,
                    &end,
                    &collection,
                    Some(leader),
                    started_micros,
                )
                .map_err(|e| {
                    s.observe_sqlite_error(&e, "脱离作业自然退出结局写库失败");
                    e.to_string()
                })
            })
        };
        if let Err(err) = recorded {
            // 写库失败时绝不确认 CommitTokenRotation，直接断开让脱离监督器恢复缓冲并保留 .sock 待下次重试。
            drop(ack);
            let problem = format!("脱离作业 {} 的退出事实未能落盘：{err}", job.job_id);
            eprintln!("[durio] {problem}");
            self.completion.record_problem(problem);
            self.retain_hold_for_detached(job, hold);
            return;
        }
        // core.db 提交成功后再确认 CommitTokenRotation，允许监督器清理 .sock 并退出，随后再回填本地内存输出。
        ack.confirm().await;
        self.terminals
            .seed_output_buffer(&job.instance_id, buffered_output, dropped_bytes);
        match collection {
            ProcessCollection::Collected { .. } => {
                detached_jobs::cleanup_job_files(&self.area, rel);
                let _ = detached_jobs::remove_live_registry_entry(&self.area, &job.job_id);
                drop(hold);
            }
            ProcessCollection::Pending { .. } => {
                cleanup_dead_detached_files(&self.area, job, Some(rel));
                let left = LeftProcess {
                    holder: Holder::Instance {
                        instance: job.instance_id.clone(),
                        session: job.session_id.clone(),
                    },
                    run_id: job.source_run_id.clone(),
                    needs_recovery_hold: true,
                    process: started_micros.map(|s| (leader, Some(s))),
                };
                self.settle_left(left, hold);
            }
        }
        notify_detached(&*self.notify, job);
    }

    /// 脱离监督器身份验真或令牌校验失败：严禁发信号，记为 `lost + Pending + recovery_unverified = 1` 并保持写锁。
    fn mark_detached_unverified(&self, job: &LeftDetachedJob, hold: RecoveryHold, reason: &str) {
        let recorded = self.store().and_then(|mut s| {
            s.fail_detached_job_verification(&job.job_id, &job.instance_id, reason, reason)
                .map_err(|e| {
                    s.observe_sqlite_error(&e, "脱离作业验真失败记录写入失败");
                    e.to_string()
                })
        });
        if let Err(err) = recorded {
            let problem = format!("脱离作业 {} 验真失败状态未能落盘：{err}", job.job_id);
            eprintln!("[durio] {problem}");
            self.completion.record_problem(problem);
        }
        cleanup_dead_detached_files(&self.area, job, job.detached_socket.as_deref());
        self.retain_hold_for_detached(job, hold);
        notify_detached(&*self.notify, job);
    }

    fn retain_hold_for_detached(&self, job: &LeftDetachedJob, hold: RecoveryHold) {
        let holder = Holder::Instance {
            instance: job.instance_id.clone(),
            session: job.session_id.clone(),
        };
        unpoisoned(&self.recovered_holds).insert(holder, hold);
    }

    /// 核对一个遗留进程：身份不明时不能核对，所依赖的写入归属一直保持（票 59）；否则按记下的身份收束或等它的组
    /// 没有运行中的成员，记下收束结果后放手；若收束结果未能落盘（例如满盘），保留写入占用并记录诊断，绝不静默释放（票 171）。
    pub(super) fn settle_left(&self, left: LeftProcess, hold: RecoveryHold) {
        let Some((leader, Some(started_micros))) = left.process else {
            if left.needs_recovery_hold || left.run_id.is_some() || !hold.is_empty() {
                unpoisoned(&self.recovered_holds).insert(left.holder, hold);
            }
            return;
        };
        let (store, notify) = (self.store.clone(), self.notify.clone());
        let completion = self.completion.clone();
        let recovered_holds = self.recovered_holds.clone();
        let observe = self.runtime.spawn(async move {
            let process = ExecProcess {
                leader,
                started_micros: Some(started_micros),
            };
            let first = collect_orphan(Some(process)).await;
            let settled = match first {
                ProcessCollection::Pending { running, detail } => {
                    if let Err(problem) = record(
                        &store,
                        &left.holder,
                        &ProcessCollection::Pending {
                            running: running.clone(),
                            detail,
                        },
                    ) {
                        eprintln!("[durio] {problem}");
                        completion.record_problem(problem);
                    }
                    notify_left(&*notify, &left);
                    let platform = durio_platform::current();
                    while !durio_platform::running_members(&platform, leader)
                        .is_ok_and(|r| r.is_empty())
                    {
                        tokio::time::sleep(SETTLE_PROBE).await;
                    }
                    ProcessCollection::Collected {
                        forced: !running.is_empty(),
                    }
                }
                collected => collected,
            };
            if let Err(problem) = record(&store, &left.holder, &settled) {
                eprintln!("[durio] {problem}");
                completion.record_problem(problem);
                // 收束结果未落盘时保留写入归属占用，绝不静默释放（票 171）。
                if left.needs_recovery_hold || left.run_id.is_some() || !hold.is_empty() {
                    unpoisoned(&recovered_holds).insert(left.holder.clone(), hold);
                }
            } else {
                drop(hold);
            }
            notify_left(&*notify, &left);
        });
        self.keep_work("遗留进程收束核对", observe, true);
    }
}

struct StandaloneItem {
    key: StandaloneKey,
    scopes: Vec<WriteScope>,
    session_id: Option<String>,
}

struct PreparedDetachedInputs {
    rel: String,
    socket_path: std::path::PathBuf,
    supervisor_pid: u32,
    supervisor_started_micros: u64,
    boot_id: String,
    matched: detached_jobs::MatchedReattachToken,
    stored: StoredBackgroundJob,
}

struct PreparedRotation {
    next_token_sha256: String,
    next_generation: u64,
    tx_id: String,
}

struct LiveReattachParts {
    supervisor: Arc<crate::supervisor::Supervisor>,
    events: tokio::sync::mpsc::UnboundedReceiver<crate::supervisor::Interactive>,
    exec_id: u64,
    leader: u32,
    started_micros: Option<u64>,
    suspended: bool,
    buffered_output: Vec<durio_protocol::supervisor::BufferedChunk>,
    dropped_bytes: u64,
    tx_id: String,
}

struct ExitedReattachParts {
    leader: u32,
    started_micros: Option<u64>,
    exit: Option<durio_protocol::supervisor::ExecExit>,
    collection: ProcessCollection,
    buffered_output: Vec<durio_protocol::supervisor::BufferedChunk>,
    dropped_bytes: u64,
    legacy_protocol: bool,
    ack: ExitedReattachAck,
}

fn collect_standalone_claims(
    claims: &[StartupWriteClaim],
    batch_scopes_by_run: &HashMap<String, Vec<WriteScope>>,
) -> Vec<StandaloneItem> {
    let mut items = Vec::new();
    for claim in claims {
        let (key, session_id) = match &claim.claimant {
            StartupClaimant::Batch(_) => continue,
            StartupClaimant::Holder(h) => {
                let sid = match h {
                    Holder::Instance { session, .. } => Some(session.clone()),
                    Holder::ToolCall(_) => None,
                };
                (StandaloneKey::Holder(h.clone()), sid)
            }
            StartupClaimant::DetachedJob {
                job_id, session_id, ..
            } => (
                StandaloneKey::DetachedJob(job_id.clone()),
                Some(session_id.clone()),
            ),
        };
        let mut scopes = job_grant::parse_write_scopes_fallback(
            &claim.workspace_root,
            claim.root_identity,
            claim.write_scope_json.as_deref(),
        );
        // 与所属 Run 已有 LeftBatch 重叠的范围由 batch_slots 覆盖，去重登记避免自互锁。
        if let Some(batch_scopes) = claim
            .run_id
            .as_ref()
            .and_then(|run_id| batch_scopes_by_run.get(run_id))
        {
            scopes.retain(|s| !batch_scopes.iter().any(|b| s.overlaps(b)));
        }
        if !scopes.is_empty() {
            items.push(StandaloneItem {
                key,
                scopes,
                session_id,
            });
        }
    }
    items
}

fn connected_components(items: &[StandaloneItem]) -> Vec<Vec<usize>> {
    let n = items.len();
    let mut parent: Vec<usize> = (0..n).collect();
    for i in 0..n {
        for j in (i + 1)..n {
            let overlap = items[i]
                .scopes
                .iter()
                .any(|a| items[j].scopes.iter().any(|b| a.overlaps(b)));
            if overlap {
                let ri = uf_find(&mut parent, i);
                let rj = uf_find(&mut parent, j);
                if ri != rj {
                    parent[rj] = ri;
                }
            }
        }
    }
    let mut groups: HashMap<usize, Vec<usize>> = HashMap::new();
    for i in 0..n {
        groups.entry(uf_find(&mut parent, i)).or_default().push(i);
    }
    let mut out: Vec<Vec<usize>> = groups.into_values().collect();
    out.sort_by_key(|g| g[0]);
    out
}

fn uf_find(parent: &mut [usize], mut x: usize) -> usize {
    while parent[x] != x {
        parent[x] = parent[parent[x]];
        x = parent[x];
    }
    x
}

fn dedup_component_scopes(items: &[StandaloneItem], component: &[usize]) -> Vec<WriteScope> {
    let mut all = Vec::new();
    for &idx in component {
        all.extend(items[idx].scopes.iter().cloned());
    }
    WriteScope::coalesce_scopes(all)
}

fn next_token_file_matches(
    area: &crate::data_area::AppDataArea,
    rel: &str,
    expected_sha: &str,
) -> bool {
    let Ok(next_path) = detached_jobs::next_token_path_for_socket(area, rel) else {
        return false;
    };
    let Ok(Some(tok)) = detached_jobs::read_private_file(&next_path) else {
        return false;
    };
    crate::shared::constant_time_eq(
        detached_jobs::sha256_hex(tok.as_bytes()).as_bytes(),
        expected_sha.as_bytes(),
    )
}

fn recorded_supervisor_still_alive(job: &LeftDetachedJob) -> bool {
    let (Some(pid), Some(started), Some(boot)) = (
        job.supervisor_pid,
        job.supervisor_started_micros,
        job.boot_id.as_deref(),
    ) else {
        return false;
    };
    let platform = durio_platform::current();
    let Ok(current_boot) = platform.boot_id() else {
        return true; // 无法查开机标识时 fail-closed 不删活 socket
    };
    if current_boot != boot {
        return false;
    }
    match platform.running_process(pid) {
        Ok(Some(proc_info)) => proc_info.identity.started_micros == started,
        Ok(None) => false,
        Err(_) => true,
    }
}

fn cleanup_dead_detached_files(
    area: &crate::data_area::AppDataArea,
    job: &LeftDetachedJob,
    rel: Option<&str>,
) {
    if recorded_supervisor_still_alive(job) {
        // 真实脱离监督器仍存活（例如 .token 被篡改）：严禁盲目 unlink 活 socket 或清除活作业阻断登记。
        return;
    }
    if let Some(rel) = rel {
        cleanup_non_listening_job_files(area, rel);
    }
    let _ = detached_jobs::remove_live_registry_entry(area, &job.job_id);
}

fn cleanup_stale_detach_entry(
    area: &crate::data_area::AppDataArea,
    job_id: &str,
    rel: Option<&str>,
) {
    if let Some(rel) = rel {
        cleanup_non_listening_job_files(area, rel);
    }
    let _ = detached_jobs::remove_live_registry_entry(area, job_id);
}

fn cleanup_non_listening_job_files(area: &crate::data_area::AppDataArea, rel: &str) {
    let Ok(stem) = detached_jobs::validate_detached_socket_rel(rel) else {
        return;
    };
    let dir = area.jobs_dir();
    let sock = dir.join(format!("{stem}.sock"));
    if std::os::unix::net::UnixStream::connect(&sock).is_err() {
        detached_jobs::remove_private_file_no_follow(&sock);
    }
    detached_jobs::remove_private_file_no_follow(&dir.join(format!("{stem}.token")));
    detached_jobs::remove_private_file_no_follow(&dir.join(format!("{stem}.next.token")));
}

fn release_holder(target: &RecoveryTarget) -> Holder {
    match target {
        RecoveryTarget::ToolCall { tool_call_id } => Holder::ToolCall(tool_call_id.clone()),
        RecoveryTarget::Instance {
            session_id,
            instance_id,
        } => Holder::Instance {
            instance: instance_id.clone(),
            session: session_id.clone(),
        },
    }
}

fn recovery_held(
    held: &HashMap<Holder, RecoveryHold>,
    holder: &Holder,
    item: &ProcessRecovery,
) -> Result<(), String> {
    if item.release.as_ref().is_some_and(|r| r.applies) {
        return Ok(());
    }
    let hold = held
        .get(holder)
        .ok_or("此对象不属于本次启动恢复的身份不明 writer")?;
    if !hold.is_ready() {
        return Err("此对象的写入占用尚在恢复或正在处理，请稍后重试".into());
    }
    Ok(())
}

fn slots_ready(slots: &[WriteSlot]) -> bool {
    slots.iter().all(|slot| {
        slot.try_lock()
            .is_ok_and(|value| !matches!(&*value, WriteState::None))
    })
}

fn lease_slots_ready(slots: &[LeaseSlot]) -> bool {
    slots
        .iter()
        .all(|slot| slot.try_lock().is_ok_and(|value| value.is_some()))
}

/// 记下遗留进程的收束结果（只改写仍未确认的那一项）；保留底层错误分类并触发 `StorageFullGate`（票 171）。
fn record(
    store: &std::sync::Mutex<CoreStore>,
    holder: &Holder,
    collection: &ProcessCollection,
) -> Result<(), String> {
    CoreStore::lock(store)
        .and_then(|mut s| {
            match holder {
                Holder::ToolCall(id) => s.settle_tool_collection(id, collection),
                Holder::Instance { instance, .. } => {
                    s.settle_terminal_collection(instance, collection)
                }
            }
            .map_err(|e| {
                s.observe_sqlite_error(&e, "重启后核对的收束结果写入失败");
                e.to_string()
            })
        })
        .map_err(|e| format!("重启后核对的收束结果没能记下（{holder:?}）：{e}"))
}

fn notify_left(notify: &(dyn Fn(UiEvent) + Send + Sync), left: &LeftProcess) {
    if let Some(run_id) = &left.run_id {
        notify(UiEvent::RunChanged(RunChanged {
            run_id: run_id.clone(),
        }));
    }
    if let Holder::Instance { session, .. } = &left.holder {
        notify(UiEvent::TerminalChanged(TerminalChanged {
            session_id: session.clone(),
        }));
    }
}

fn notify_detached(notify: &(dyn Fn(UiEvent) + Send + Sync), job: &LeftDetachedJob) {
    if let Some(run_id) = &job.source_run_id {
        notify(UiEvent::RunChanged(RunChanged {
            run_id: run_id.clone(),
        }));
    }
    notify(UiEvent::TerminalChanged(TerminalChanged {
        session_id: job.session_id.clone(),
    }));
}
