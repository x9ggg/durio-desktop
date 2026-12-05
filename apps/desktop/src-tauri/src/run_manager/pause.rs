//! 暂停与明确继续（票 58、票 10「暂停、停止与控制范围」「继续、重连、重建和重试」、票 172）。
//!
//! - 暂停受理在派发锁内冻结当前 `dispatch_epoch`、记录 `run_pause(dispatch_epoch)` 并向 Gateway 发送
//!   `HostFrame::PauseRun { run_id, pause_id, epoch }`，同时冻结 Relay 重试（不以 HTTP 错误打断竞态在途首发请求）。
//! - 到达可继续边界的条件：本地全部工具步均处于 `Parked` 且无在途进程，并且满足
//!   「存在停在宿主门禁的本地工具步，或已收到匹配 `(pause_id, epoch)` 的 `RunEvent::PausedAtBoundary`」。
//! - 到达边界后执行原子释放转换：核实无在途工具、无未收束进程、无未交接服务／同目录可写作业 → 封存并持久结算开放
//!   `ChangeBatch`（任何失败均保留 `WriteLease` 于 `WriteState::SettleFailed`，绝不释放给排队者）→ 释放裸 `WriteLease`
//!   并落 `run_pause.lease_released_at`（任一不满足则持锁并落 `lease_hold_reason`）。
//! - 继续经绑定 `(pause_id, epoch)` 的可撤销 `WriteCoordinator` 预约同步入队（无冲突即刻获权，冲突时异步等待，绝不阻塞
//!   Tauri 同步命令线程）；`stop_run`/`revoke_*` 无论在获权前还是获权同拍到达均令预约失效并干净退锁、零新派发。
//! - 恢复重新取得裸 `WriteLease` 后重验执行前提、权限／审批与暂停期间磁盘版本变化：有变化则使暂停前旧编辑／命令与
//!   受影响旧批准失效，并向 Gateway `ResumeRun` 注入 `replan_note`；下次实际写入才升级裸租约建立新 `ChangeBatch`。

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;

use durio_protocol::app::{RunControlAnswer, RunControlKind, RunControlOutcome};
use durio_protocol::control::HostFrame;

use super::{
    MAX_IDEMPOTENCY_KEY, RunManager, SettleFailedLease, ToolKey, ToolLife, WriteSlot, WriteState,
    sha256_hex,
};
use crate::shared::{now_millis, unpoisoned};
use crate::store::{CommandReceipt, PauseEnd, Receipted};
use crate::write_lease::{
    ReservationHandle, ReservationKey, ReserveOutcome, ReservedLease, WriteLease,
};

pub(super) mod snapshot;
pub(super) use snapshot::{PauseDiskDrift, PauseDiskSnapshot};

/// 暂停命令在回执里的作用范围。
const PAUSE_RUN: &str = "pauseRun";

/// 派发锁内维护的活跃暂停状态（票 172）。
#[derive(Debug, Clone)]
pub(super) struct PauseGate {
    pub(super) pause_id: String,
    pub(super) epoch: u64,
    /// Gateway 已回发匹配 `(pause_id, epoch)` 的 `RunEvent::PausedAtBoundary`。
    pub(super) boundary_confirmed: bool,
    /// `watch_pause` 正在执行批次结算与释锁转换（防止重复结算）。
    pub(super) settling: bool,
    /// 边界结算转换已完成（已提交 `Paused`）。
    pub(super) settled: bool,
    /// 本次暂停是否已释放裸 `WriteLease`。
    pub(super) lease_released: bool,
    /// 未释放时的保留原因（内存回落，供满盘写库失败时仍诚实呈现）。
    pub(super) lease_hold_reason: Option<String>,
}

/// ToolCall 停在可继续边界期间（等审批、等继续、结果等交还）持有；丢弃即离开边界。
pub(super) struct Parked<'a> {
    manager: &'a RunManager,
    key: &'a ToolKey,
}

impl<'a> Parked<'a> {
    pub(super) fn new(manager: &'a RunManager, key: &'a ToolKey) -> Self {
        manager.set_parked(key, true);
        // 正在暂停的 Run 据此重新判定是否已到达边界。
        manager.wake_tools();
        Self { manager, key }
    }
}

impl Drop for Parked<'_> {
    fn drop(&mut self) {
        self.manager.set_parked(self.key, false);
    }
}

fn read_failed(e: rusqlite::Error) -> String {
    format!("读取暂停记录失败：{e}")
}

/// 此前以该回执受理的暂停：同内容为原暂停（重复），异内容（另一个 Run）不受理；没有时为 None。
fn earlier_pause(
    store: &crate::store::CoreStore,
    receipt: &CommandReceipt<'_>,
) -> Result<Option<(RunControlOutcome, Option<String>)>, String> {
    Ok(match store.receipted(receipt).map_err(read_failed)? {
        Some(Receipted::Same(pause_id)) => Some((RunControlOutcome::Repeated, Some(pause_id))),
        Some(Receipted::Conflict(_)) => {
            let detail = "这个幂等键已用于另一个 Run 的暂停，未受理".to_owned();
            Some((RunControlOutcome::Refused { detail }, None))
        }
        None => None,
    })
}

fn rebuild(why: &str) -> RunControlOutcome {
    RunControlOutcome::NeedsRebuild {
        detail: format!(
            "{why}：原执行不能继续，需要以新 Run 重建（宿主不会自动创建新 Run 或重放动作）"
        ),
    }
}

/// 使暂停前停在宿主派发前门禁、尚未执行的旧编辑／命令失效（已结束待交还结果的命令不覆盖）。
fn mark_pre_pause_tools_drifted(tools: &mut HashMap<ToolKey, ToolLife>, run_id: &str, note: &str) {
    for ((r, _), tool) in tools.iter_mut() {
        if r == run_id && tool.exec.is_none() && !tool.result_recorded {
            tool.invalidated_by_drift = Some(note.to_owned());
        }
    }
}

/// 到达边界准备结算时在派发锁内取出的元数据。
struct BoundaryContext {
    write: WriteSlot,
    scope: crate::write_lease::WriteScope,
    workspace_root: PathBuf,
}

/// 同步准备继续时从派发锁内取出的状态。
enum ResumePlan {
    Immediate {
        epoch: u64,
        scope: crate::write_lease::WriteScope,
        recycled_slot: bool,
        snapshot: Option<PauseDiskSnapshot>,
    },
    NeedLease {
        epoch: u64,
        scope: crate::write_lease::WriteScope,
        recycled_slot: bool,
        snapshot: Option<PauseDiskSnapshot>,
    },
    AlreadyResuming,
    AlreadyEnded,
    Stopped(String),
}

impl RunManager {
    /// 用户请求暂停该 Run。同一幂等键此前受理过时返回原暂停（不再生效）；该 Run 已有未结束的暂停时也不再生效；
    /// Run 不在执行中（已结束、记录缺口）时不受理。受理在派发锁内提交并冻结当前 `dispatch_epoch`，随即通知 Gateway。
    pub fn pause_run(
        self: &Arc<Self>,
        run_id: &str,
        idempotency_key: &str,
    ) -> Result<RunControlAnswer, String> {
        if idempotency_key.is_empty() || idempotency_key.len() > MAX_IDEMPOTENCY_KEY {
            return Err("暂停请求缺少有效的幂等键".into());
        }
        let content = sha256_hex(run_id);
        let receipt = CommandReceipt {
            scope: PAUSE_RUN,
            key: idempotency_key,
            content_sha256: &content,
        };
        if self.pause_receipt_erased(&receipt)? {
            return Err("原操作已彻底清除，未再执行".into());
        }
        let (outcome, pause_id, epoch) = self.gate.locked(|| self.try_pause(run_id, &receipt))?;
        match (&outcome, &pause_id) {
            (RunControlOutcome::Applied, Some(pause_id)) => {
                self.send_pause_frame(run_id, pause_id, epoch);
                let watch = self
                    .clone()
                    .watch_pause(run_id.to_owned(), pause_id.clone(), epoch);
                let task = self.runtime.spawn(watch);
                self.keep_work("Run 暂停边界核对", task, true);
            }
            _ => self.log_control(run_id, RunControlKind::Pause, pause_id.as_deref(), &outcome),
        }
        self.answer(run_id, outcome)
    }

    fn pause_receipt_erased(&self, receipt: &CommandReceipt<'_>) -> Result<bool, String> {
        let store = self.store()?;
        Ok(match store.receipted(receipt).map_err(read_failed)? {
            Some(Receipted::Same(pause_id)) => store
                .pause_record(&pause_id)
                .map_err(read_failed)?
                .is_none(),
            _ => false,
        })
    }

    fn send_pause_frame(&self, run_id: &str, pause_id: &str, epoch: u64) {
        let frame = HostFrame::PauseRun {
            run_id: run_id.to_owned(),
            pause_id: pause_id.to_owned(),
            epoch,
        };
        if let Err(e) = self.gateway.send(frame) {
            eprintln!("[durio] 无法向 Gateway 发送 Run {run_id} 的暂停帧：{e}");
        }
    }

    fn send_resume_frame(
        &self,
        run_id: &str,
        pause_id: &str,
        next_epoch: u64,
        replan_note: Option<String>,
    ) {
        let frame = HostFrame::ResumeRun {
            run_id: run_id.to_owned(),
            pause_id: pause_id.to_owned(),
            next_epoch,
            replan_note,
        };
        if let Err(e) = self.gateway.send(frame) {
            eprintln!("[durio] 无法向 Gateway 发送 Run {run_id} 的继续帧：{e}");
        }
    }

    /// 在派发锁内：按回执、Run 是否仍在执行、是否已有未结束的暂停受理一次暂停；生效时同一事务写入暂停（含
    /// `dispatch_epoch`）、回执与控制记录，冻结 Relay 重试并登记到派发资格里。
    fn try_pause(
        &self,
        run_id: &str,
        receipt: &CommandReceipt<'_>,
    ) -> Result<(RunControlOutcome, Option<String>, u64), String> {
        let not_running = self.not_running(run_id);
        let epoch = unpoisoned(&self.live)
            .get(run_id)
            .map_or(1, |run| run.dispatch_epoch);
        let mut store = self.store()?;
        if let Some((outcome, id)) = earlier_pause(&store, receipt)? {
            return Ok((outcome, id, epoch));
        }
        if let Some(why) = not_running {
            let detail = format!("{why}，不能暂停");
            return Ok((RunControlOutcome::Refused { detail }, None, epoch));
        }
        if let Some(open) = store.open_pause(run_id).map_err(read_failed)? {
            return Ok((RunControlOutcome::Repeated, Some(open), epoch));
        }
        let pause_id = store
            .begin_pause_with_epoch(run_id, epoch, receipt)
            .map_err(|e| {
                store
                    .storage_full()
                    .observe_sqlite_error(None, &e, "暂停记录写入失败");
                format!("暂停没能记下，未生效：{e}")
            })?;
        unpoisoned(&self.gate.pauses).insert(
            run_id.to_owned(),
            PauseGate {
                pause_id: pause_id.clone(),
                epoch,
                boundary_confirmed: false,
                settling: false,
                settled: false,
                lease_released: false,
                lease_hold_reason: None,
            },
        );
        self.relay.freeze_pause_retries(run_id, epoch);
        Ok((RunControlOutcome::Applied, Some(pause_id), epoch))
    }

    /// Gateway 回报已在自然步边界停住：在派发锁内校验 `(pause_id, epoch)` 匹配当前活跃暂停后确认边界并冻结 Relay。
    pub(super) fn on_paused_at_boundary(&self, run_id: &str, pause_id: &str, epoch: u64) {
        let matched = self.gate.locked(|| {
            let mut pauses = unpoisoned(&self.gate.pauses);
            let Some(gate) = pauses.get_mut(run_id) else {
                return false;
            };
            if gate.pause_id != pause_id || gate.epoch != epoch {
                return false;
            }
            gate.boundary_confirmed = true;
            self.relay.freeze_at_boundary(run_id, epoch);
            true
        });
        if matched {
            self.wake_tools();
        }
    }

    /// 用户明确继续该 Run 的某次暂停。若暂停期间已释放写入归属且 Workspace 正被其他写入者占用，
    /// 同步创建绑定 `(pause_id, epoch)` 的可撤销预约并立即返回（不阻塞 Tauri 主命令线程）；获权后再完成重验与继续。
    pub fn resume_run(
        self: &Arc<Self>,
        run_id: &str,
        pause_id: &str,
    ) -> Result<RunControlAnswer, String> {
        let record = self
            .store()?
            .pause_record(pause_id)
            .map_err(read_failed)?
            .filter(|record| record.run_id == run_id)
            .ok_or("该 Run 没有这次暂停")?;
        let outcome = self.resume_outcome(run_id, pause_id, record.end)?;
        if outcome != RunControlOutcome::Applied {
            self.log_control(run_id, RunControlKind::Resume, Some(pause_id), &outcome);
        }
        self.wake_tools();
        self.answer(run_id, outcome)
    }

    /// 按暂停的结束方式与此刻的核对决定这次继续的结果。
    fn resume_outcome(
        self: &Arc<Self>,
        run_id: &str,
        pause_id: &str,
        end: Option<PauseEnd>,
    ) -> Result<RunControlOutcome, String> {
        Ok(match end {
            Some(PauseEnd::Resumed) => RunControlOutcome::Repeated,
            Some(PauseEnd::RunEnded) => rebuild("Run 已结束"),
            Some(PauseEnd::HostRestarted) => rebuild("宿主已重新启动，原执行已不在"),
            Some(PauseEnd::Stopped) => rebuild("Run 已被用户停止"),
            None => match self.resume_check(run_id) {
                Err(refused) => refused,
                Ok(()) => self.execute_resume(run_id, pause_id)?,
            },
        })
    }

    /// 区分是否需要重新取得并发槽位与裸 `WriteLease`：
    /// - 槽位已回收且并发已满时，挂入 `queue.pending_resumes`（优先于同目录及更晚提交的新排队项）；
    /// - 否则立即占槽并执行 `Immediate` 或可撤销 `WriteCoordinator` 预约，同步登记 `resuming_scopes` 避免同目录插队。
    fn execute_resume(
        self: &Arc<Self>,
        run_id: &str,
        pause_id: &str,
    ) -> Result<RunControlOutcome, String> {
        match self.plan_resume(run_id, pause_id) {
            ResumePlan::Stopped(why) => Ok(rebuild(&why)),
            ResumePlan::AlreadyEnded | ResumePlan::AlreadyResuming => {
                Ok(RunControlOutcome::Repeated)
            }
            ResumePlan::Immediate {
                epoch,
                scope,
                recycled_slot,
                snapshot,
            } => {
                if !self.claim_or_enqueue_resume_slot(
                    run_id,
                    pause_id,
                    epoch,
                    scope,
                    false,
                    recycled_slot,
                )? {
                    return Ok(RunControlOutcome::Applied);
                }
                let res = self.finish_immediate_resume(run_id, pause_id, epoch, snapshot);
                self.release_resume_slot_flag(run_id);
                res
            }
            ResumePlan::NeedLease {
                epoch,
                scope,
                recycled_slot,
                snapshot,
            } => {
                if !self.claim_or_enqueue_resume_slot(
                    run_id,
                    pause_id,
                    epoch,
                    scope.clone(),
                    true,
                    recycled_slot,
                )? {
                    return Ok(RunControlOutcome::Applied);
                }
                let res = self.resume_with_reservation(run_id, pause_id, epoch, scope, snapshot);
                if !matches!(res, Ok(RunControlOutcome::Applied))
                    || !unpoisoned(&self.live)
                        .get(run_id)
                        .is_some_and(|r| r.resume_reservation.is_some())
                {
                    self.release_resume_slot_flag(run_id);
                }
                res
            }
        }
    }

    fn finish_immediate_resume(
        &self,
        run_id: &str,
        pause_id: &str,
        epoch: u64,
        snapshot: Option<PauseDiskSnapshot>,
    ) -> Result<RunControlOutcome, String> {
        if let Err(detail) = self.retry_failed_settle_if_any(run_id) {
            return Ok(RunControlOutcome::Refused { detail });
        }
        let drift = self.revalidate_drift_and_approvals(run_id, snapshot.as_ref());
        self.commit_resume(run_id, pause_id, epoch, None, None, drift)
    }

    /// 在 `self.queue` 协调锁内竞争并发槽位：若槽位已回收且当前并发已满，挂入优先恢复队列并返回 `false`。
    fn claim_or_enqueue_resume_slot(
        &self,
        run_id: &str,
        pause_id: &str,
        epoch: u64,
        scope: crate::write_lease::WriteScope,
        needs_lease: bool,
        recycled_slot: bool,
    ) -> Result<bool, String> {
        let mut qs = unpoisoned(&self.queue);
        if qs.pending_resumes.iter().any(|r| r.run_id == run_id) {
            return Ok(false);
        }
        let cap = self
            .store()?
            .execution_settings()
            .map_err(|e| format!("读取并发上限设置失败：{e}"))?
            .max_concurrent_runs as usize;
        let active = self.active_slot_count_locked(&qs);
        if recycled_slot && active >= cap {
            qs.pending_resumes.push(super::queue::PendingResume {
                run_id: run_id.to_owned(),
                pause_id: pause_id.to_owned(),
                epoch,
                scope,
                needs_lease,
            });
            return Ok(false);
        }
        if let Some(run) = unpoisoned(&self.live).get_mut(run_id) {
            run.resuming_slot_claimed = true;
        }
        if needs_lease {
            qs.resuming_scopes.insert(run_id.to_owned(), scope);
        }
        Ok(true)
    }

    fn release_resume_slot_flag(&self, run_id: &str) {
        let mut qs = unpoisoned(&self.queue);
        qs.resuming_scopes.remove(run_id);
        if let Some(run) = unpoisoned(&self.live).get_mut(run_id) {
            run.resuming_slot_claimed = false;
        }
    }

    /// 队列调度器腾出空闲槽位时优先唤醒待恢复的暂停 Run（票 173）。
    pub(super) fn complete_pending_resume(self: &Arc<Self>, pending: super::queue::PendingResume) {
        let run_id = pending.run_id;
        let pause_id = pending.pause_id;
        if let Err(refused) = self.resume_check(&run_id) {
            self.release_resume_slot_flag(&run_id);
            self.log_control(&run_id, RunControlKind::Resume, Some(&pause_id), &refused);
            self.changed(&run_id);
            self.wake_queue_scheduler();
            return;
        }
        let snapshot = unpoisoned(&self.live)
            .get(&run_id)
            .and_then(|r| r.pause_snapshot.clone());
        let outcome = if pending.needs_lease {
            self.resume_with_reservation(&run_id, &pause_id, pending.epoch, pending.scope, snapshot)
        } else {
            self.finish_immediate_resume(&run_id, &pause_id, pending.epoch, snapshot)
        };
        let has_reservation = unpoisoned(&self.live)
            .get(&run_id)
            .is_some_and(|r| r.resume_reservation.is_some());
        if !has_reservation {
            self.release_resume_slot_flag(&run_id);
        }
        match outcome {
            Ok(RunControlOutcome::Applied) => {}
            Ok(other) => {
                self.log_control(&run_id, RunControlKind::Resume, Some(&pause_id), &other);
            }
            Err(err) => {
                let refused = RunControlOutcome::Refused { detail: err };
                self.log_control(&run_id, RunControlKind::Resume, Some(&pause_id), &refused);
            }
        }
        self.wake_tools();
        self.changed(&run_id);
    }

    fn plan_resume(&self, run_id: &str, pause_id: &str) -> ResumePlan {
        if unpoisoned(&self.queue)
            .pending_resumes
            .iter()
            .any(|r| r.run_id == run_id)
        {
            return ResumePlan::AlreadyResuming;
        }
        self.gate.locked(|| {
            if let Some(why) = self.not_running(run_id) {
                return ResumePlan::Stopped(why);
            }
            let pauses = unpoisoned(&self.gate.pauses);
            let Some(gate) = pauses.get(run_id).filter(|g| g.pause_id == pause_id) else {
                return ResumePlan::AlreadyEnded;
            };
            let live = unpoisoned(&self.live);
            let Some(run) = live.get(run_id) else {
                return ResumePlan::Stopped("Run 已结束".into());
            };
            if run
                .resume_reservation
                .as_ref()
                .is_some_and(|h| !h.is_cancelled())
            {
                return ResumePlan::AlreadyResuming;
            }
            let epoch = gate.epoch;
            let snapshot = run.pause_snapshot.clone();
            let recycled_slot = gate.settled && gate.lease_hold_reason.is_none();
            if gate.settled && gate.lease_released {
                ResumePlan::NeedLease {
                    epoch,
                    scope: run.write_scope.clone(),
                    recycled_slot,
                    snapshot,
                }
            } else {
                ResumePlan::Immediate {
                    epoch,
                    scope: run.write_scope.clone(),
                    recycled_slot,
                    snapshot,
                }
            }
        })
    }

    /// 尝试重结此前留在 `WriteState::SettleFailed` 的批次；仍失败时拒绝继续并保持持锁。
    fn retry_failed_settle_if_any(&self, run_id: &str) -> Result<(), String> {
        let Some(slot) = unpoisoned(&self.live).get(run_id).map(|r| r.write.clone()) else {
            return Ok(());
        };
        let Ok(mut guard) = slot.try_lock() else {
            return Ok(());
        };
        let (batch_id, redactor) = match &*guard {
            WriteState::SettleFailed { batch_id, .. } => {
                (batch_id.clone(), self.redactor_for(run_id))
            }
            _ => return Ok(()),
        };
        match crate::review::record_result_and_release_typed(
            &self.store,
            &self.blobs,
            &batch_id,
            &redactor,
        ) {
            Ok(()) => {
                if let WriteState::SettleFailed { mut lease, .. } =
                    std::mem::replace(&mut *guard, WriteState::None)
                    && let Some(bare) = lease.take()
                {
                    *guard = WriteState::Bare(bare);
                }
                Ok(())
            }
            Err(err) => Err(format!(
                "继续前的核对未通过：上一改动批次 {} 仍未能结算（{}）；写入归属继续保留，暂停保持",
                batch_id, err.detail
            )),
        }
    }

    /// 同步在 `WriteCoordinator` 创建 `(pause_id, epoch)` 可撤销预约：无冲突立即完成继续，冲突则挂入异步任务。
    fn resume_with_reservation(
        self: &Arc<Self>,
        run_id: &str,
        pause_id: &str,
        epoch: u64,
        scope: crate::write_lease::WriteScope,
        snapshot: Option<PauseDiskSnapshot>,
    ) -> Result<RunControlOutcome, String> {
        let key = ReservationKey {
            pause_id: pause_id.to_owned(),
            epoch,
        };
        match self.writes.reserve(scope, key) {
            ReserveOutcome::Granted(lease) => {
                let drift = self.revalidate_drift_and_approvals(run_id, snapshot.as_ref());
                self.commit_resume(run_id, pause_id, epoch, Some(lease), None, drift)
            }
            ReserveOutcome::Queued { handle, wait } => {
                let installed = self.gate.locked(|| {
                    if self.not_running(run_id).is_some() {
                        return false;
                    }
                    let valid = unpoisoned(&self.gate.pauses)
                        .get(run_id)
                        .is_some_and(|g| g.pause_id == pause_id && g.epoch == epoch);
                    if !valid {
                        return false;
                    }
                    if let Some(run) = unpoisoned(&self.live).get_mut(run_id) {
                        run.resume_reservation = Some(handle.clone());
                        true
                    } else {
                        false
                    }
                });
                if !installed {
                    handle.cancel();
                    return Ok(match self.not_running(run_id) {
                        Some(why) => rebuild(&why),
                        None => RunControlOutcome::Repeated,
                    });
                }
                let manager = self.clone();
                let (run_id_owned, pause_id_owned) = (run_id.to_owned(), pause_id.to_owned());
                let task = self.runtime.spawn(async move {
                    manager
                        .complete_queued_resume(run_id_owned, pause_id_owned, epoch, handle, wait)
                        .await;
                });
                self.keep_work("Run 恢复排队等待写入归属", task, true);
                Ok(RunControlOutcome::Applied)
            }
        }
    }

    /// 异步等待排队预约获权；获权后核验未与停止／撤权同拍竞争，再重验前提与磁盘变化并最终提交继续。
    async fn complete_queued_resume(
        self: Arc<Self>,
        run_id: String,
        pause_id: String,
        epoch: u64,
        handle: ReservationHandle,
        wait: ReservedLease,
    ) {
        let Ok(lease) = wait.wait().await else {
            self.clear_reservation_if_same(&run_id, &handle);
            self.changed(&run_id);
            return;
        };
        #[cfg(test)]
        {
            let seam = unpoisoned(&self.resume_lease_acquired).take();
            if let Some((entered, release)) = seam {
                let _ = entered.send(());
                let _ = release.await;
            }
        }
        if handle.is_cancelled() {
            drop(lease);
            self.clear_reservation_if_same(&run_id, &handle);
            self.changed(&run_id);
            return;
        }
        if let Err(refused) = self.resume_check(&run_id) {
            drop(lease);
            self.clear_reservation_if_same(&run_id, &handle);
            self.log_control(&run_id, RunControlKind::Resume, Some(&pause_id), &refused);
            self.changed(&run_id);
            return;
        }
        let snapshot = unpoisoned(&self.live)
            .get(&run_id)
            .and_then(|run| run.pause_snapshot.clone());
        let drift = self.revalidate_drift_and_approvals(&run_id, snapshot.as_ref());
        match self.commit_resume(&run_id, &pause_id, epoch, Some(lease), Some(&handle), drift) {
            Ok(RunControlOutcome::Applied) => {}
            Ok(other) => {
                self.log_control(&run_id, RunControlKind::Resume, Some(&pause_id), &other);
            }
            Err(err) => {
                let refused = RunControlOutcome::Refused { detail: err };
                self.log_control(&run_id, RunControlKind::Resume, Some(&pause_id), &refused);
            }
        }
        self.release_resume_slot_flag(&run_id);
        self.wake_tools();
        self.changed(&run_id);
        self.wake_queue_scheduler();
    }

    fn clear_reservation_if_same(&self, run_id: &str, handle: &ReservationHandle) {
        self.release_resume_slot_flag(run_id);
        self.gate.locked(|| {
            if let Some(run) = unpoisoned(&self.live).get_mut(run_id)
                && run
                    .resume_reservation
                    .as_ref()
                    .is_some_and(|h| h.key() == handle.key())
            {
                run.resume_reservation = None;
            }
        });
        self.wake_queue_scheduler();
    }

    /// 持裸 `WriteLease`（或原租约）期间核对磁盘变化，并使受影响的旧批准在核心库与内存边界失效。
    fn revalidate_drift_and_approvals(
        &self,
        run_id: &str,
        snapshot: Option<&PauseDiskSnapshot>,
    ) -> PauseDiskDrift {
        let Some(snapshot) = snapshot else {
            return PauseDiskDrift::default();
        };
        let mut drift = snapshot::diff(snapshot);
        if drift.is_empty() {
            return drift;
        }
        let mut to_invalidate: Vec<String> = drift.changed_approval_ids.clone();
        if drift.has_workspace_changes()
            && let Ok(store) = self.store()
            && let Ok(active) = store.run_approvals_for_revalidation(run_id)
        {
            let parked_calls = self.parked_pre_dispatch_call_ids(run_id);
            for (approval_id, provider_call_id, _) in active {
                if parked_calls.contains(&provider_call_id) && !to_invalidate.contains(&approval_id)
                {
                    to_invalidate.push(approval_id);
                }
            }
        }
        let detail = "暂停期间磁盘文件已变化，旧批准已失效，需重新核对并审批";
        for approval_id in &to_invalidate {
            if let Ok(mut store) = self.store() {
                let _ = store.invalidate_approval_for_disk_change(approval_id, detail);
            }
            let key = super::source_key(&durio_protocol::app::AccessSource::Approval {
                approval_id: approval_id.clone(),
            });
            unpoisoned(&self.gate.revoked).insert(key);
        }
        drift.changed_approval_ids = to_invalidate;
        drift
    }

    /// 仍停在派发前门禁上的暂停前工具调用（未曾执行）。
    fn parked_pre_dispatch_call_ids(&self, run_id: &str) -> Vec<String> {
        unpoisoned(&self.gate.tools)
            .iter()
            .filter(|((r, _), tool)| r == run_id && tool.exec.is_none() && !tool.result_recorded)
            .map(|((_, call_id), _)| call_id.clone())
            .collect()
    }

    /// 在派发锁内原子提交继续：校验未停止／未取消预约／暂停仍匹配，安装裸 `WriteLease`，提交 `resume_pause`，
    /// 推进 `dispatch_epoch` 与 Relay 代次，标记受磁盘变化影响的旧工具，然后发送 `HostFrame::ResumeRun`。
    fn commit_resume(
        &self,
        run_id: &str,
        pause_id: &str,
        epoch: u64,
        lease: Option<WriteLease>,
        reservation: Option<&ReservationHandle>,
        drift: PauseDiskDrift,
    ) -> Result<RunControlOutcome, String> {
        let replan_note = drift.replan_note();
        let next_epoch = {
            let mut tools = unpoisoned(&self.gate.tools);
            if let Some(early) = self.validate_resume_commit(run_id, pause_id, epoch, reservation) {
                drop(lease);
                return Ok(early);
            }
            if !self.persist_resume_pause(pause_id)? {
                drop(lease);
                return Ok(RunControlOutcome::Repeated);
            }
            let next_epoch = epoch + 1;
            self.install_resumed_live_state(run_id, next_epoch, lease);
            if let Some(note) = &replan_note {
                mark_pre_pause_tools_drifted(&mut tools, run_id, note);
            }
            unpoisoned(&self.gate.pauses).remove(run_id);
            self.relay.advance_epoch(run_id, next_epoch);
            next_epoch
        };
        self.send_resume_frame(run_id, pause_id, next_epoch, replan_note);
        Ok(RunControlOutcome::Applied)
    }

    fn validate_resume_commit(
        &self,
        run_id: &str,
        pause_id: &str,
        epoch: u64,
        reservation: Option<&ReservationHandle>,
    ) -> Option<RunControlOutcome> {
        if reservation.is_some_and(ReservationHandle::is_cancelled) {
            return Some(RunControlOutcome::Refused {
                detail: "恢复预约已因停止或撤权取消，暂停保持".into(),
            });
        }
        if let Some(why) = self.not_running(run_id) {
            return Some(rebuild(&why));
        }
        let still_same = unpoisoned(&self.gate.pauses)
            .get(run_id)
            .is_some_and(|g| g.pause_id == pause_id && g.epoch == epoch);
        (!still_same).then_some(RunControlOutcome::Repeated)
    }

    fn persist_resume_pause(&self, pause_id: &str) -> Result<bool, String> {
        self.store()?.resume_pause(pause_id).map_err(|e| {
            if let Ok(s) = self.store() {
                s.storage_full()
                    .observe_sqlite_error(None, &e, "继续记录写入失败");
            }
            format!("继续没能记下，未生效：{e}")
        })
    }

    fn install_resumed_live_state(&self, run_id: &str, next_epoch: u64, lease: Option<WriteLease>) {
        let mut live = unpoisoned(&self.live);
        let Some(run) = live.get_mut(run_id) else {
            return;
        };
        run.dispatch_epoch = next_epoch;
        run.resume_reservation = None;
        run.pause_snapshot = None;
        if let Some(bare) = lease
            && let Ok(mut slot) = run.write.try_lock()
        {
            *slot = WriteState::Bare(bare);
        }
    }

    /// 继续前的核对：原执行仍在（否则需要重建），无全局满盘门禁、隔离与工具链此刻可用、Workspace 目录仍是登记的那一个（否则暂停保持）。
    fn resume_check(&self, run_id: &str) -> Result<(), RunControlOutcome> {
        if let Some(why) = self.not_running(run_id) {
            return Err(rebuild(&why));
        }
        let refuse = |why: String| RunControlOutcome::Refused {
            detail: format!("继续前的核对未通过：{why}；暂停保持"),
        };
        if let Some(full) = self.storage_full.blocking_message_if_active() {
            return Err(refuse(full));
        }
        self.execution_basis().map_err(refuse)?;
        let workspace_id = unpoisoned(&self.live)
            .get(run_id)
            .map(|run| run.workspace_id.clone())
            .unwrap_or_default();
        self.workspace_usable(&workspace_id).map_err(refuse)?;
        Ok(())
    }

    /// Run 不在执行中的原因（用户已停止〔票 59〕、记录缺口、已结束）；仍在执行为 None。调用者持有派发锁时，结论与
    /// 停止互不错过。用户的停止先于缺口报告：停止请求本身记不下来时（缺口），命令仍是因停止而未执行。暂停判定也经
    /// 这里，所以 Run 停止后暂停不再扣住任何东西。
    pub(super) fn not_running(&self, run_id: &str) -> Option<String> {
        if let Some(why) = unpoisoned(&self.gate.stops).get(run_id) {
            return Some(format!("Run 已停止（{why}）"));
        }
        if let Some(gap) = unpoisoned(&self.gate.gaps).get(run_id) {
            return Some(format!("Run 因记录缺口已停止（{gap}）"));
        }
        if !self.is_live(run_id) {
            return Some("Run 已结束".into());
        }
        None
    }

    /// 暂停判定的唯一位置：该 Run 有未结束的暂停且仍在执行时，宿主不开启新步骤（不交出命令、不交还结果）。
    /// 调用者持有派发锁（`tools`），暂停、继续与停止都在这把锁内生效。
    pub(super) fn pause_holds(&self, run_id: &str) -> bool {
        unpoisoned(&self.gate.pauses).contains_key(run_id) && self.not_running(run_id).is_none()
    }

    /// 暂停已到达安全边界并冻结派发代次（拒收迟到 ToolCall、克隆 WriteSlot 与服务接管）。
    pub(super) fn pause_epoch_frozen(&self, run_id: &str) -> bool {
        unpoisoned(&self.gate.pauses)
            .get(run_id)
            .is_some_and(|g| g.settled || g.settling || g.boundary_confirmed)
            && self.not_running(run_id).is_none()
    }

    /// 暂停期间等用户继续，期间停在可继续边界上；ToolCall 不能再继续（Provider 取消、Run 缺口或结束、
    /// 或恢复期磁盘变化导致该旧调用失效）时返回其原因。
    pub(super) async fn until_resumed(&self, key: &ToolKey) -> Result<(), String> {
        self.while_paused(key, |tools| match self.halted(tools, key) {
            Some(why) => Some(Err(why)),
            None => (!self.pause_holds(&key.0)).then(|| {
                if let Some(drift) = tools
                    .get(key)
                    .and_then(|tool| tool.invalidated_by_drift.clone())
                {
                    Err(drift)
                } else {
                    Ok(())
                }
            }),
        })
        .await
    }

    /// 结果已记下：暂停期间不交还 Provider，继续之后（或 Run 不再执行时）才交还；交还前在派发锁内撤掉该 ToolCall
    /// （文件工具还有后续步骤时留着等下一步，票 61），此后 Provider 推进下一步（[`Self::at_boundary`] 据此不再把它算作
    /// 停在边界上）。返回交还前该 ToolCall 是否已收到 Provider 取消。
    pub(super) async fn until_result_may_go(&self, key: &ToolKey) -> bool {
        let (cancelled, unfinished) = self
            .while_paused(key, |tools| {
                if let Some(tool) = tools.get_mut(key) {
                    tool.result_recorded = true;
                }
                (!self.pause_holds(&key.0)).then(|| {
                    let cancelled = tools.get(key).is_some_and(|tool| tool.cancelled);
                    (cancelled, self.hand_back(tools, key))
                })
            })
            .await;
        if let Some((call, why)) = unfinished {
            self.end_file_call(&key.0, call, &why);
        }
        cancelled
    }

    /// 在派发锁内反复核对 `done`，有结论即返回；没有时停在边界上等下一次变化。
    async fn while_paused<T>(
        &self,
        key: &ToolKey,
        mut done: impl FnMut(&mut HashMap<ToolKey, ToolLife>) -> Option<T>,
    ) -> T {
        let mut progress = self.progress.subscribe();
        let mut parked = None;
        loop {
            let settled = done(&mut unpoisoned(&self.gate.tools));
            if let Some(settled) = settled {
                return settled;
            }
            parked.get_or_insert_with(|| Parked::new(self, key));
            // 发送端属于 self，不会关闭。
            let _ = progress.changed().await;
        }
    }

    fn set_parked(&self, key: &ToolKey, parked: bool) {
        if let Some(tool) = unpoisoned(&self.gate.tools).get_mut(key) {
            tool.parked = parked;
        }
    }

    /// 等暂停到达可继续边界并执行原子结算与写入归属交接；暂停已结束（继续、Run 结束）即退出。
    async fn watch_pause(self: Arc<Self>, run_id: String, pause_id: String, epoch: u64) {
        let mut progress = self.progress.subscribe();
        while !self.try_settle_pause(&run_id, &pause_id, epoch).await {
            let _ = progress.changed().await;
        }
    }

    /// 测试接缝：驱动实际 watcher 的 Future，核对暂停到达边界或已结束时它会终止；不用计时推断任务退出。
    #[cfg(test)]
    pub(super) fn pause_watcher_for_test(
        self: Arc<Self>,
        run_id: &str,
        pause_id: &str,
    ) -> impl Future<Output = ()> + use<> {
        let epoch = unpoisoned(&self.gate.pauses)
            .get(run_id)
            .map_or(1, |g| g.epoch);
        self.watch_pause(run_id.to_owned(), pause_id.to_owned(), epoch)
    }

    /// 一次边界与原子释放判定：到达边界后执行「核实无活跃写入者 → 封存结算开放批次（失败持锁）→ 释放裸租约」；
    /// 在释放 `WriteSlot` 槽锁之后再提交 `Paused` 记录，确保紧随其后的 `resume_run` 不与槽锁竞争。返回是否不必再等。
    async fn try_settle_pause(&self, run_id: &str, pause_id: &str, epoch: u64) -> bool {
        let Some(ctx) = self.enter_pause_settlement(run_id, pause_id, epoch) else {
            return !self.is_pause_still_waiting(run_id, pause_id, epoch);
        };
        let Ok(mut guard) = ctx.write.try_lock() else {
            // 有写入准备步骤停在未保存缓冲或基线门禁并持有写入槽锁：绝不阻塞互锁，如实保留写入归属并落原因。
            let snap = self.capture_pause_snapshot(run_id, &ctx.workspace_root);
            self.finish_pause_record(
                run_id,
                pause_id,
                epoch,
                None,
                Some("仍有写入准备步骤停在未保存缓冲或基线门禁，写入归属暂不释放".into()),
                Some(snap),
            );
            return true;
        };
        if !self.is_pause_current(run_id, pause_id, epoch) {
            return true;
        }
        let outcome = self
            .settle_slot_for_pause(run_id, pause_id, epoch, &ctx, &mut guard)
            .await;
        drop(guard);
        if let Some((lease_released_at, lease_hold_reason, snap)) = outcome {
            self.finish_pause_record(
                run_id,
                pause_id,
                epoch,
                lease_released_at,
                lease_hold_reason,
                Some(snap),
            );
        }
        true
    }

    fn is_pause_current(&self, run_id: &str, pause_id: &str, epoch: u64) -> bool {
        self.gate.locked(|| {
            unpoisoned(&self.gate.pauses)
                .get(run_id)
                .is_some_and(|g| g.pause_id == pause_id && g.epoch == epoch)
                && self.not_running(run_id).is_none()
        })
    }

    fn is_pause_still_waiting(&self, run_id: &str, pause_id: &str, epoch: u64) -> bool {
        self.gate.locked(|| {
            unpoisoned(&self.gate.pauses)
                .get(run_id)
                .is_some_and(|g| g.pause_id == pause_id && g.epoch == epoch && !g.settled)
                && self.not_running(run_id).is_none()
        })
    }

    /// 在派发锁内核对边界并标记 `settling = true`；尚未到达边界或暂停已结束时返回 None。
    fn enter_pause_settlement(
        &self,
        run_id: &str,
        pause_id: &str,
        epoch: u64,
    ) -> Option<BoundaryContext> {
        let tools = unpoisoned(&self.gate.tools);
        if self.not_running(run_id).is_some() {
            return None;
        }
        let mut pauses = unpoisoned(&self.gate.pauses);
        let gate = pauses.get_mut(run_id)?;
        if gate.pause_id != pause_id || gate.epoch != epoch || gate.settled || gate.settling {
            return None;
        }
        if !self.at_boundary(&tools, run_id, gate) {
            return None;
        }
        self.relay.freeze_at_boundary(run_id, epoch);
        gate.settling = true;
        let live = unpoisoned(&self.live);
        let run = live.get(run_id)?;
        Some(BoundaryContext {
            write: run.write.clone(),
            scope: run.write_scope.clone(),
            workspace_root: PathBuf::from(&run.workspace_root),
        })
    }

    /// 核实无未交接服务／同重叠目录的活跃可写 Background Job，且无未收束命令进程（先给更具体的服务／作业原因）。
    fn external_pause_hold_reason(
        &self,
        run_id: &str,
        scope: &crate::write_lease::WriteScope,
    ) -> Option<String> {
        if let Some(reason) = self.terminals.pause_write_hold_reason(run_id, scope) {
            return Some(reason);
        }
        if self.has_unsettled_for_run(run_id) {
            return Some("仍有未收束的命令进程，写入归属暂不释放".into());
        }
        None
    }

    fn has_unsettled_for_run(&self, run_id: &str) -> bool {
        if unpoisoned(&self.unsettled)
            .iter()
            .any(|(id, _)| id == run_id)
        {
            return true;
        }
        if unpoisoned(&self.settling_processes)
            .get(run_id)
            .copied()
            .unwrap_or(0)
            > 0
        {
            return true;
        }
        self.store()
            .ok()
            .and_then(|s| s.run_has_unsettled_writers(run_id).ok())
            .unwrap_or(false)
    }

    /// 持有 `WriteSlot` 锁期间：封存结算开放批次（失败则留 `SettleFailed` 持锁），成功且无其他占用则释放裸租约；
    /// 本 Run 从未取得写入归属（`WriteState::None`）时不伪造 `lease_released_at` 或 `lease_hold_reason`。
    /// 返回需要在释放槽锁后提交给 `finish_pause_record` 的结果；暂停已在结算期间结束时返回 None。
    async fn settle_slot_for_pause(
        &self,
        run_id: &str,
        pause_id: &str,
        epoch: u64,
        ctx: &BoundaryContext,
        slot: &mut WriteState,
    ) -> Option<(Option<i64>, Option<String>, PauseDiskSnapshot)> {
        if matches!(&*slot, WriteState::Open(_) | WriteState::Bare(_))
            && let Some(reason) = self.external_pause_hold_reason(run_id, &ctx.scope)
        {
            let snap = self.capture_pause_snapshot(run_id, &ctx.workspace_root);
            return Some((None, Some(reason), snap));
        }
        let state = std::mem::replace(slot, WriteState::None);
        match state {
            WriteState::Open(held) => {
                self.settle_open_batch_for_pause(run_id, pause_id, epoch, ctx, held, slot)
                    .await
            }
            WriteState::Bare(lease) => {
                if !self.is_pause_current(run_id, pause_id, epoch) {
                    *slot = WriteState::Bare(lease);
                    return None;
                }
                let snap = self.capture_pause_snapshot(run_id, &ctx.workspace_root);
                drop(lease);
                Some((Some(now_millis()), None, snap))
            }
            WriteState::None => self.is_pause_current(run_id, pause_id, epoch).then(|| {
                (
                    None,
                    None,
                    self.capture_pause_snapshot(run_id, &ctx.workspace_root),
                )
            }),
            WriteState::SettleFailed {
                lease,
                batch_id,
                detail,
            } => {
                let reason = format!("批次 {batch_id} 结算失败（{detail}）");
                *slot = WriteState::SettleFailed {
                    lease,
                    batch_id,
                    detail,
                };
                self.is_pause_current(run_id, pause_id, epoch).then(|| {
                    (
                        None,
                        Some(reason),
                        self.capture_pause_snapshot(run_id, &ctx.workspace_root),
                    )
                })
            }
        }
    }

    async fn settle_open_batch_for_pause(
        &self,
        run_id: &str,
        pause_id: &str,
        epoch: u64,
        ctx: &BoundaryContext,
        mut held: super::HeldBatch,
        slot: &mut WriteState,
    ) -> Option<(Option<i64>, Option<String>, PauseDiskSnapshot)> {
        let Some(settle) = held.0.take() else {
            return Some((
                None,
                None,
                self.capture_pause_snapshot(run_id, &ctx.workspace_root),
            ));
        };
        let (store, blobs, batch_id, secrets) = (
            settle.store.clone(),
            settle.blobs.clone(),
            settle.batch_id.clone(),
            settle.secrets.clone(),
        );
        let result = self
            .blocking_work("暂停批次结算", move || {
                crate::review::record_result_and_release_typed(&store, &blobs, &batch_id, &secrets)
            })
            .await
            .unwrap_or_else(|_| {
                Err(crate::review::RecordResultError {
                    kind: crate::storage_gate::StorageErrorKind::IoOther,
                    detail: "暂停批次结算任务未完成".into(),
                })
            });
        match result {
            Ok(()) => {
                self.after_open_batch_settled(run_id, pause_id, epoch, ctx, settle.lease, slot)
            }
            Err(err) => {
                let problem = format!(
                    "Change Batch {} 暂停结算失败，已保留写入归属：{}",
                    settle.batch_id, err.detail
                );
                eprintln!("[durio] {problem}");
                self.completion.record_problem(problem);
                *slot = WriteState::SettleFailed {
                    lease: SettleFailedLease::new(settle.lease, self.unsettled_leases.clone()),
                    batch_id: settle.batch_id,
                    detail: err.detail.clone(),
                };
                self.is_pause_current(run_id, pause_id, epoch).then(|| {
                    (
                        None,
                        Some(format!("批次结算失败（{}）", err.detail)),
                        self.capture_pause_snapshot(run_id, &ctx.workspace_root),
                    )
                })
            }
        }
    }

    fn after_open_batch_settled(
        &self,
        run_id: &str,
        pause_id: &str,
        epoch: u64,
        ctx: &BoundaryContext,
        lease: WriteLease,
        slot: &mut WriteState,
    ) -> Option<(Option<i64>, Option<String>, PauseDiskSnapshot)> {
        if !self.is_pause_current(run_id, pause_id, epoch) {
            *slot = WriteState::Bare(lease);
            return None;
        }
        if let Some(reason) = self.external_pause_hold_reason(run_id, &ctx.scope) {
            *slot = WriteState::Bare(lease);
            let snap = self.capture_pause_snapshot(run_id, &ctx.workspace_root);
            return Some((None, Some(reason), snap));
        }
        let snap = self.capture_pause_snapshot(run_id, &ctx.workspace_root);
        drop(lease);
        Some((Some(now_millis()), None, snap))
    }

    fn capture_pause_snapshot(
        &self,
        run_id: &str,
        workspace_root: &std::path::Path,
    ) -> PauseDiskSnapshot {
        let approvals = self
            .store()
            .ok()
            .and_then(|s| s.run_approvals_for_revalidation(run_id).ok())
            .unwrap_or_default()
            .into_iter()
            .map(|(id, _, resources)| (id, resources))
            .collect();
        snapshot::capture(workspace_root, approvals)
    }

    fn finish_pause_record(
        &self,
        run_id: &str,
        pause_id: &str,
        epoch: u64,
        lease_released_at: Option<i64>,
        lease_hold_reason: Option<String>,
        snap: Option<PauseDiskSnapshot>,
    ) {
        let persisted = self.store().and_then(|mut store| {
            store
                .mark_paused_with_lease(pause_id, lease_released_at, lease_hold_reason.as_deref())
                .map_err(|e| {
                    store
                        .storage_full()
                        .observe_sqlite_error(None, &e, "暂停边界状态写入失败");
                    e.to_string()
                })
        });
        if let Err(e) = persisted {
            let problem = format!("Run {run_id} 的暂停边界未能写入核心库：{e}");
            eprintln!("[durio] {problem}");
            self.completion.record_problem(problem);
        }
        let slot_recycled = lease_hold_reason.is_none();
        self.gate.locked(|| {
            if let Some(gate) = unpoisoned(&self.gate.pauses).get_mut(run_id)
                && gate.pause_id == pause_id
                && gate.epoch == epoch
            {
                gate.settling = false;
                gate.settled = true;
                gate.lease_released = lease_released_at.is_some();
                gate.lease_hold_reason = lease_hold_reason;
            }
            if let Some(run) = unpoisoned(&self.live).get_mut(run_id) {
                run.pause_snapshot = snap;
            }
        });
        self.wake_tools();
        self.changed(run_id);
        if slot_recycled {
            self.wake_queue_scheduler();
        }
    }

    /// 已到达可继续边界（持派发锁，票 172）：
    /// - 本 Run 所有在途本地工具步均已退出并处于 `Parked`；且
    /// - 存在停在宿主等待门禁的工具步（Gateway 正阻塞于 `askHost`），或已收到匹配 `(pause_id, epoch)` 的
    ///   Gateway `RunEvent::PausedAtBoundary`。绝不把零工具调用且未确认边界的纯模型流误标为已暂停。
    fn at_boundary(
        &self,
        tools: &HashMap<ToolKey, ToolLife>,
        run_id: &str,
        gate: &PauseGate,
    ) -> bool {
        let mut has_tools = false;
        for (key, tool) in tools {
            if key.0 != run_id {
                continue;
            }
            has_tools = true;
            if !tool.parked || tool.exec.is_some() {
                return false;
            }
        }
        has_tools || gate.boundary_confirmed
    }

    /// 记下未在受理事务里写入的控制请求（重复、未生效、需要重建）；写不进核心库只报告，答复照常返回。
    fn log_control(
        &self,
        run_id: &str,
        kind: RunControlKind,
        pause_id: Option<&str>,
        outcome: &RunControlOutcome,
    ) {
        let logged = self.store().and_then(|mut store| {
            store
                .record_control(run_id, kind, pause_id, outcome)
                .map_err(|e| e.to_string())
        });
        if let Err(e) = logged {
            eprintln!("[durio] Run {run_id} 的控制请求没能记下：{e}");
        }
    }

    fn answer(&self, run_id: &str, outcome: RunControlOutcome) -> Result<RunControlAnswer, String> {
        self.changed(run_id);
        Ok(RunControlAnswer {
            outcome,
            run: self.summary(run_id)?,
        })
    }
}
