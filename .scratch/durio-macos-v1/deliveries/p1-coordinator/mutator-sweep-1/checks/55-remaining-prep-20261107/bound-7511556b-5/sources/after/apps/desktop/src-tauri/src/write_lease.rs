//! Workspace 写入归属（票 09、票 10、票 53）：实际写入范围重叠的受管写入串行，按申请顺序（FIFO）取得。
//!
//! 归属以租约表示：持有 [`WriteLease`] 即持有该范围的写入归属，丢弃即释放并唤醒排队者；等待中的申请被丢弃
//! （例如 Run 已停止）时退出队列，不占位。只协调 durio 受管的写入者（Agent 的工具与命令，以及之后的恢复等
//! 宿主写入）；用户与外部程序的并发写入不受它约束，它也不是 OS 文件锁。

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use durio_platform::DirectoryIdentity;
use tokio::sync::watch;

use crate::shared::unpoisoned;

/// 一次受管写入可能触及的实际范围：Workspace 根目录（真实路径）及登记时的目录身份。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WriteScope {
    root: PathBuf,
    identity: Option<DirectoryIdentity>,
}

impl WriteScope {
    pub fn new(root: impl Into<PathBuf>, identity: Option<DirectoryIdentity>) -> Self {
        Self {
            root: root.into(),
            identity,
        }
    }

    pub fn root(&self) -> &std::path::Path {
        &self.root
    }

    /// 两个范围是否实际重叠：同一目录、一个包含另一个（按路径分量比较），或登记身份指向同一个目录
    /// （同一目录经不同路径登记）。不同的登记、别名或嵌套都不产生独立的写入归属。
    fn overlaps(&self, other: &Self) -> bool {
        self.root.starts_with(&other.root)
            || other.root.starts_with(&self.root)
            || self.identity.is_some() && self.identity == other.identity
    }
}

#[derive(Default)]
struct Queue {
    next: u64,
    /// 持有中的归属，按取得时的申请序号。
    held: BTreeMap<u64, WriteScope>,
    /// 等待中的申请，按申请序号（即申请顺序）。
    waiting: BTreeMap<u64, WriteScope>,
}

impl Queue {
    /// 等待中的申请 `id` 现在能否取得：与持有中的归属都不重叠，且没有更早、仍在等待的重叠申请（不插队）。
    fn grantable(&self, id: u64) -> bool {
        let scope = &self.waiting[&id];
        let clear = |other: &WriteScope| !scope.overlaps(other);
        self.held.values().all(clear) && self.waiting.range(..id).map(|(_, s)| s).all(clear)
    }
}

/// 写入归属的唯一协调者。宿主内所有受管写入者共用一个实例。
pub struct WriteCoordinator {
    queue: Mutex<Queue>,
    /// 有归属释放或申请退出时变化；等待者据此重新核对。
    changed: watch::Sender<()>,
}

impl WriteCoordinator {
    pub fn new() -> Arc<Self> {
        Arc::new(Self {
            queue: Mutex::default(),
            changed: watch::channel(()).0,
        })
    }

    /// 取得 `scope` 的写入归属；与之重叠的归属被持有、或有更早的重叠申请在等时排队。申请在调用时就排进队列
    /// （不等第一次轮询，票 72）；返回的 future 被丢弃即退出队列。
    pub fn acquire(
        self: &Arc<Self>,
        scope: WriteScope,
    ) -> impl Future<Output = WriteLease> + Send + use<> {
        let mut changed = self.changed.subscribe();
        let ticket = self.enqueue(scope);
        let coordinator = self.clone();
        async move {
            loop {
                if let Some(lease) = coordinator.try_grant(&ticket) {
                    return lease;
                }
                // 发送端属于协调者，不会关闭。
                let _ = changed.changed().await;
            }
        }
    }

    fn enqueue(self: &Arc<Self>, scope: WriteScope) -> Ticket {
        let mut queue = unpoisoned(&self.queue);
        let id = queue.next;
        queue.next += 1;
        queue.waiting.insert(id, scope);
        Ticket {
            coordinator: self.clone(),
            id,
        }
    }

    fn try_grant(self: &Arc<Self>, ticket: &Ticket) -> Option<WriteLease> {
        let mut queue = unpoisoned(&self.queue);
        if !queue.grantable(ticket.id) {
            return None;
        }
        let scope = queue
            .waiting
            .remove(&ticket.id)
            .expect("未取得的申请在等待表中");
        queue.held.insert(ticket.id, scope);
        Some(WriteLease {
            coordinator: self.clone(),
            id: ticket.id,
        })
    }

    /// 移出持有（`held`）或等待中的一项，并唤醒等待者。
    fn leave(&self, id: u64, held: bool) {
        let mut queue = unpoisoned(&self.queue);
        let table = if held {
            &mut queue.held
        } else {
            &mut queue.waiting
        };
        let left = table.remove(&id).is_some();
        drop(queue);
        if left {
            self.changed.send_replace(());
        }
    }
}

/// 排队中的申请；被丢弃时退出等待表（已取得的申请已移入持有表，由它的租约释放）。
struct Ticket {
    coordinator: Arc<WriteCoordinator>,
    id: u64,
}

impl Drop for Ticket {
    fn drop(&mut self) {
        self.coordinator.leave(self.id, false);
    }
}

/// 持有中的写入归属；丢弃即释放。
pub struct WriteLease {
    coordinator: Arc<WriteCoordinator>,
    id: u64,
}

impl std::fmt::Debug for WriteLease {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("WriteLease").field("id", &self.id).finish()
    }
}

impl Drop for WriteLease {
    fn drop(&mut self) {
        self.coordinator.leave(self.id, true);
    }
}

#[cfg(test)]
mod tests;

#[cfg(test)]
impl WriteCoordinator {
    pub(crate) fn measurement55_counts(&self) -> (usize, usize) {
        let queue = unpoisoned(&self.queue);
        (queue.held.len(), queue.waiting.len())
    }
}
