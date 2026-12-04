//! 票 72：重开后启动时的核对，宿主一侧。持久部分（[`CoreStore::reconcile_last_run`]）先恢复记录；这里核对遗留
//! 进程，并为它们保持所依赖的写入归属，直到确认收束；之后记下批次结果、释放归属。
//!
//! 上次的执行随宿主结束，不能重连：这里不重放工具、不恢复旧批准、不重启终端或服务。遗留进程按记下的身份处理：
//! 组长仍是原进程（pid 与启动时刻都相同）才收束（与监督器不在时相同，票 59）；不是原进程（pid 已被复用）或身份
//! 不明时不发信号，只观察，资源保持占用。

use durio_protocol::app::RunChanged;
use durio_protocol::recovery::{ConfirmProcessRelease, ProcessRecovery, RecoveryTarget};
use durio_protocol::supervisor::ProcessCollection;
use durio_protocol::terminal::TerminalChanged;

use super::{
    HeldBatch, RunManager, SETTLE_PROBE, Settle, UiEvent, WriteSlot, WriteState, unpoisoned,
};
use crate::store::{CoreStore, Holder, LeftBatch, LeftProcess, Leftovers};
use crate::supervisor::{ExecProcess, collect_orphan};
use crate::write_lease::WriteScope;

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
                    .is_some_and(|slots| slots_ready(slots));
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
            .process_recoveries(&request.run_id)
            .map_err(|e| e.to_string())?
            .into_iter()
            .find(|i| i.id == request.recovery_id)
            .ok_or("没有此 Run 的遗留对象")?;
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
        self.changed(&confirmed.run_id);
        if let RecoveryTarget::Instance { session_id, .. } = &confirmed.target {
            (self.notify)(UiEvent::TerminalChanged(TerminalChanged {
                session_id: session_id.clone(),
            }));
        }
        Ok(confirmed)
    }

    /// 核对持久部分留下的事项：每个待记结果的批次先申请写入归属（排在之后的写入者前面），遗留进程各自核对，
    /// 依赖同一 Run 写入归属的进程都确认收束后，记下批次结果并释放。
    pub(super) fn recover(self: &std::sync::Arc<Self>, left: Leftovers) {
        let mut held: std::collections::HashMap<String, Vec<WriteSlot>> = Default::default();
        for batch in left.batches {
            let run_id = batch.run_id.clone();
            held.entry(run_id).or_default().push(self.hold_batch(batch));
        }
        for process in left.processes {
            let holds = process
                .run_id
                .as_ref()
                .and_then(|run_id| held.get(run_id))
                .cloned()
                .unwrap_or_default();
            self.settle_left(process, holds);
        }
        for run_id in left.runs {
            self.changed(&run_id);
        }
    }

    /// 为写入者收束后要记下结果的批次申请写入归属（申请即排队），取得后由返回的槽持有：最后一个持有者放手时记下
    /// 结果并释放（[`HeldBatch`]）。
    fn hold_batch(&self, batch: LeftBatch) -> WriteSlot {
        let identity = self
            .store()
            .ok()
            .and_then(|s| s.workspace_root(&batch.workspace_id).ok().flatten())
            .and_then(|(_, identity)| identity);
        let root = std::path::PathBuf::from(&batch.root);
        let lease = self.writes.acquire(WriteScope::new(&root, identity));
        let slot = WriteSlot::default();
        let filling = slot.clone();
        let settle = (
            self.store.clone(),
            self.blobs.clone(),
            self.redactor(),
            self.notify.clone(),
        );
        let completion = self.completion.clone();
        let unsettled_leases = self.unsettled_leases.clone();
        let filling_task = self.runtime.spawn(async move {
            let lease = lease.await;
            let (store, blobs, secrets, notify) = settle;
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

    /// 核对一个遗留进程：身份不明时不能核对，所依赖的写入归属一直保持（票 59）；否则按记下的身份收束或等它的组
    /// 没有运行中的成员，记下收束结果后放手；若收束结果未能落盘（例如满盘），保留写入占用并记录诊断，绝不静默释放（票 171）。
    pub(super) fn settle_left(&self, left: LeftProcess, holds: Vec<WriteSlot>) {
        let Some((leader, Some(started_micros))) = left.process else {
            if left.run_id.is_some() {
                unpoisoned(&self.recovered_holds).insert(left.holder, holds);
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
                if left.run_id.is_some() {
                    unpoisoned(&recovered_holds).insert(left.holder.clone(), holds);
                }
            } else {
                drop(holds);
            }
            notify_left(&*notify, &left);
        });
        self.keep_work("遗留进程收束核对", observe, true);
    }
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
    held: &std::collections::HashMap<Holder, Vec<WriteSlot>>,
    holder: &Holder,
    item: &ProcessRecovery,
) -> Result<(), String> {
    if item.release.as_ref().is_some_and(|r| r.applies) {
        return Ok(());
    }
    let slots = held
        .get(holder)
        .ok_or("此对象不属于本次启动恢复的身份不明 writer")?;
    if !slots_ready(slots) {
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
                s.storage_full()
                    .observe_sqlite_error(None, &e, "重启后核对的收束结果写入失败");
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
