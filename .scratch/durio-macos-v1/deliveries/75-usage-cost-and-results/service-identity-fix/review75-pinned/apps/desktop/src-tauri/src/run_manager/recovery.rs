//! 票 72：重开后启动时的核对，宿主一侧。持久部分（[`CoreStore::reconcile_last_run`]）先恢复记录；这里核对遗留
//! 进程，并为它们保持所依赖的写入归属，直到确认收束；之后记下批次结果、释放归属。
//!
//! 上次的执行随宿主结束，不能重连：这里不重放工具、不恢复旧批准、不重启终端或服务。遗留进程按记下的身份处理：
//! 组长仍是原进程（pid 与启动时刻都相同）才收束（与监督器不在时相同，票 59）；不是原进程（pid 已被复用）或身份
//! 不明时不发信号，只观察，资源保持占用。

use durio_protocol::app::RunChanged;
use durio_protocol::supervisor::ProcessCollection;
use durio_protocol::terminal::TerminalChanged;

use super::{HeldBatch, RunManager, SETTLE_PROBE, Settle, UiEvent, WriteSlot, unpoisoned};
use crate::store::{CoreStore, Holder, LeftBatch, LeftProcess, Leftovers};
use crate::supervisor::{ExecProcess, collect_orphan};
use crate::write_lease::WriteScope;

impl RunManager {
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
        self.runtime.spawn(async move {
            let lease = lease.await;
            let (store, blobs, secrets, notify) = settle;
            *filling.lock().await = Some(HeldBatch(Some(Settle {
                lease,
                store,
                blobs,
                batch_id: batch.batch_id,
                run_id: batch.run_id,
                root,
                secrets,
                notify,
            })));
        });
        slot
    }

    /// 核对一个遗留进程：身份不明时不能核对，所依赖的写入归属一直保持（票 59）；否则按记下的身份收束或等它的组
    /// 没有运行中的成员，记下收束结果后放手。
    fn settle_left(&self, left: LeftProcess, holds: Vec<WriteSlot>) {
        let Some((leader, started_micros)) = left.process else {
            return unpoisoned(&self.unsettled).extend(holds);
        };
        let (store, notify) = (self.store.clone(), self.notify.clone());
        self.runtime.spawn(async move {
            let process = ExecProcess {
                leader,
                started_micros,
            };
            let first = collect_orphan(Some(process)).await;
            let settled = match first {
                ProcessCollection::Pending { running, detail } => {
                    record(
                        &store,
                        &left.holder,
                        &ProcessCollection::Pending {
                            running: running.clone(),
                            detail,
                        },
                    );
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
            record(&store, &left.holder, &settled);
            drop(holds);
            notify_left(&*notify, &left);
        });
    }
}

/// 记下遗留进程的收束结果（只改写仍未确认的那一项）；写不进去只报告。
fn record(store: &std::sync::Mutex<CoreStore>, holder: &Holder, collection: &ProcessCollection) {
    let recorded = CoreStore::lock(store).and_then(|mut s| {
        match holder {
            Holder::ToolCall(id) => s.settle_tool_collection(id, collection),
            Holder::Instance { instance, .. } => s.settle_terminal_collection(instance, collection),
        }
        .map_err(|e| e.to_string())
    });
    if let Err(e) = recorded {
        eprintln!("[durio] 重启后核对的收束结果没能记下（{holder:?}）：{e}");
    }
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
