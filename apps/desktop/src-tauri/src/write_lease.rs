//! Workspace 写入归属（票 09、票 10、票 53）：实际写入范围重叠的受管写入串行，按申请顺序（FIFO）取得。
//!
//! [`WriteLease`] 协调 Agent 与 Restore 的写入归属。编辑器和文件树的用户磁盘操作只与首次基线扫描互斥，
//! 可以在其余 Run 期间正常进行。各阶段丢弃即退出并唤醒等待者。外部程序的写入不受此协调约束。

use std::collections::{BTreeMap, HashMap};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Condvar, Mutex};

use durio_platform::DirectoryIdentity;

use crate::workspace_files::RegisteredRoot;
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

    pub(crate) fn registered_root(&self) -> RegisteredRoot {
        RegisteredRoot {
            path: self.root.to_string_lossy().into_owned(),
            identity: self.identity,
        }
    }

    /// 两个范围是否实际重叠：同一目录、一个包含另一个（按路径分量比较），或登记身份指向同一个目录
    /// （同一目录经不同路径登记）。不同的登记、别名或嵌套都不产生独立的写入归属。
    pub(crate) fn overlaps(&self, other: &Self) -> bool {
        self.root.starts_with(&other.root)
            || other.root.starts_with(&self.root)
            || self.identity.is_some() && self.identity == other.identity
    }

    /// `self` 是否完全被 `container` 覆盖：同一目录、相同目录身份，或 `self.root` 位于 `container.root` 下。
    pub(crate) fn is_covered_by(&self, container: &Self) -> bool {
        self.root.starts_with(&container.root)
            || (self.identity.is_some() && self.identity == container.identity)
    }

    /// 将一组可能存在嵌套／别名重叠的写范围归并为两两不重叠的最外层根目录集合，
    /// 供启动预锁排队回退与多路径原子加锁共用，彻底杜绝顺序等待嵌套范围自死锁。
    pub(crate) fn coalesce_scopes(mut scopes: Vec<Self>) -> Vec<Self> {
        scopes.sort_by_key(|s| (s.root.components().count(), s.identity.is_none()));
        let mut coalesced: Vec<Self> = Vec::with_capacity(scopes.len());
        for scope in scopes {
            if !coalesced.iter().any(|existing| existing.overlaps(&scope)) {
                coalesced.push(scope);
            }
        }
        coalesced
    }
}

/// 绑定 `(pause_id, epoch)` 的可撤销写入归属预约键（票 172）。
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct ReservationKey {
    pub pause_id: String,
    pub epoch: u64,
}

/// 预约已被停止或撤权取消。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ReservationCancelled;

/// 已排队的写入归属预约句柄：允许同步撤销，确保停止／撤权在获权前或获权同拍到达均令预约失效（票 172）。
#[derive(Clone)]
pub struct ReservationHandle {
    coordinator: Arc<WriteCoordinator>,
    id: u64,
    key: ReservationKey,
    cancelled: Arc<AtomicBool>,
}

impl ReservationHandle {
    #[allow(dead_code)]
    pub fn key(&self) -> &ReservationKey {
        &self.key
    }

    pub fn is_cancelled(&self) -> bool {
        self.cancelled.load(Ordering::SeqCst)
    }

    /// 同步取消预约：若仍在队列中则立即移出并唤醒后续等待者；若与获权同拍则置位取消标记供持有人立即退还租约。
    pub fn cancel(&self) -> bool {
        let was_active = !self.cancelled.swap(true, Ordering::SeqCst);
        let left = {
            let mut queue = unpoisoned(&self.coordinator.queue);
            queue.reservations.remove(&self.id);
            queue.waiting.remove(&self.id).is_some()
        };
        if left || was_active {
            self.coordinator.changed.send_replace(());
        }
        was_active
    }
}

/// `WriteCoordinator::reserve` 的同步结果：无冲突立即取得裸租约，否则同步入队并返回可撤销句柄与等待 Future。
pub enum ReserveOutcome {
    Granted(WriteLease),
    Queued {
        handle: ReservationHandle,
        wait: ReservedLease,
    },
}

/// 绑定 `(pause_id, epoch)` 的可撤销预约等待 Future；丢弃即退出等待队列。
pub struct ReservedLease {
    coordinator: Arc<WriteCoordinator>,
    id: u64,
    cancelled: Arc<AtomicBool>,
    changed: watch::Receiver<()>,
    settled: bool,
}

impl ReservedLease {
    /// 等待取得裸 `WriteLease`；若预约在获权前或获权同拍被取消，返回 `Err(ReservationCancelled)` 且绝不占用租约。
    pub async fn wait(mut self) -> Result<WriteLease, ReservationCancelled> {
        loop {
            match self.try_claim() {
                Some(result) => {
                    self.settled = true;
                    return result;
                }
                None => {
                    let _ = self.changed.changed().await;
                }
            }
        }
    }

    /// 单次非阻塞核对（供确定性单元测试与 `wait` 共用）。
    pub fn try_claim(&mut self) -> Option<Result<WriteLease, ReservationCancelled>> {
        let mut queue = unpoisoned(&self.coordinator.queue);
        if self.cancelled.load(Ordering::SeqCst) || !queue.reservations.contains_key(&self.id) {
            queue.reservations.remove(&self.id);
            let left = queue.waiting.remove(&self.id).is_some();
            drop(queue);
            if left {
                self.coordinator.changed.send_replace(());
            }
            self.settled = true;
            return Some(Err(ReservationCancelled));
        }
        if !queue.grantable(self.id) {
            return None;
        }
        let scope = queue
            .waiting
            .remove(&self.id)
            .expect("未取得的预约在等待表中");
        queue.reservations.remove(&self.id);
        // 再次在锁内确认未与取消同拍：若已取消则直接唤醒后续等待者而不进入 held。
        if self.cancelled.load(Ordering::SeqCst) {
            drop(queue);
            self.coordinator.changed.send_replace(());
            self.settled = true;
            return Some(Err(ReservationCancelled));
        }
        queue.held.insert(self.id, scope);
        self.settled = true;
        Some(Ok(WriteLease {
            coordinator: self.coordinator.clone(),
            id: self.id,
        }))
    }
}

impl Drop for ReservedLease {
    fn drop(&mut self) {
        if self.settled {
            return;
        }
        let left = {
            let mut queue = unpoisoned(&self.coordinator.queue);
            queue.reservations.remove(&self.id);
            queue.waiting.remove(&self.id).is_some()
        };
        if left {
            self.coordinator.changed.send_replace(());
        }
    }
}

#[derive(Default)]
struct Queue {
    next: u64,
    /// 持有中的归属，按取得时的申请序号。
    held: BTreeMap<u64, WriteScope>,
    /// 等待中的申请，按申请序号（即申请顺序）。
    waiting: BTreeMap<u64, WriteScope>,
    /// 仍有效的可撤销预约（按申请序号）。
    reservations: HashMap<u64, ReservationKey>,
    publishing: BTreeMap<u64, WriteScope>,
    /// 等待已有用户写入的扫描也在这里，新的重叠发布等扫描退出。
    capturing: BTreeMap<u64, WriteScope>,
}

impl Queue {
    /// 等待中的申请 `id` 现在能否取得：与持有中的归属都不重叠，且没有更早、仍在等待的重叠申请（不插队）。
    fn grantable(&self, id: u64) -> bool {
        let scope = &self.waiting[&id];
        let clear = |other: &WriteScope| !scope.overlaps(other);
        self.held.values().all(clear) && self.waiting.range(..id).map(|(_, s)| s).all(clear)
    }

    fn next_id(&mut self) -> u64 {
        let id = self.next;
        self.next += 1;
        id
    }
}

#[derive(Clone, Copy)]
enum DiskPhase {
    Publication,
    Capture,
}

impl DiskPhase {
    fn scopes(self, queue: &mut Queue) -> &mut BTreeMap<u64, WriteScope> {
        match self {
            Self::Publication => &mut queue.publishing,
            Self::Capture => &mut queue.capturing,
        }
    }
}

/// 写入归属的唯一协调者。宿主内所有受管写入者共用一个实例。
pub struct WriteCoordinator {
    queue: Mutex<Queue>,
    /// 归属释放、申请退出或用户写入结束时，异步等待者重新核对。
    changed: watch::Sender<()>,
    /// 在阻塞线程执行的用户磁盘操作等待重叠的扫描退出。
    publication_ready: Condvar,
    #[cfg(test)]
    pub(crate) capture_waiting_for_publication: std::sync::OnceLock<Box<dyn Fn() + Send + Sync>>,
}

impl WriteCoordinator {
    pub fn new() -> Arc<Self> {
        Arc::new(Self {
            queue: Mutex::default(),
            changed: watch::channel(()).0,
            publication_ready: Condvar::new(),
            #[cfg(test)]
            capture_waiting_for_publication: Default::default(),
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

    /// 同步创建绑定 `(pause_id, epoch)` 的可撤销写入归属预约（票 172）：
    /// - 无冲突时立即返回裸 `WriteLease`；
    /// - 存在重叠占用时同步按 FIFO 排进等待队列，返回 `ReservationHandle`（供 `stop`/`revoke` 同步取消）与等待对象，
    ///   不阻塞 Tauri 同步命令线程。
    pub fn reserve(self: &Arc<Self>, scope: WriteScope, key: ReservationKey) -> ReserveOutcome {
        let mut queue = unpoisoned(&self.queue);
        let id = queue.next_id();
        queue.waiting.insert(id, scope);
        if queue.grantable(id) {
            let scope = queue.waiting.remove(&id).expect("刚插入等待表");
            queue.held.insert(id, scope);
            return ReserveOutcome::Granted(WriteLease {
                coordinator: self.clone(),
                id,
            });
        }
        queue.reservations.insert(id, key.clone());
        let changed = self.changed.subscribe();
        drop(queue);
        let cancelled = Arc::new(AtomicBool::new(false));
        let handle = ReservationHandle {
            coordinator: self.clone(),
            id,
            key,
            cancelled: cancelled.clone(),
        };
        let wait = ReservedLease {
            coordinator: self.clone(),
            id,
            cancelled,
            changed,
            settled: false,
        };
        ReserveOutcome::Queued { handle, wait }
    }

    /// 订阅写入归属变化通知（释放、取消预约等），供统一队列调度器在无轮询情况下立即唤醒（票 173）。
    pub fn subscribe_changes(&self) -> watch::Receiver<()> {
        self.changed.subscribe()
    }

    /// 当前是否存在与 `scope` 重叠的持有中或等待中的受管写入归属（票 173 队列调度互斥核对）。
    pub fn has_overlapping_hold(&self, scope: &WriteScope) -> bool {
        let queue = unpoisoned(&self.queue);
        queue.held.values().any(|other| scope.overlaps(other))
            || queue.waiting.values().any(|other| scope.overlaps(other))
    }

    /// 原子非阻塞获取单个写入归属（票 174）：仅当 `held` 与 `waiting` 均无重叠范围时立即取得，绝不插队也不阻塞。
    #[cfg_attr(not(test), allow(dead_code))]
    pub fn try_acquire_immediate(self: &Arc<Self>, scope: WriteScope) -> Option<WriteLease> {
        self.try_acquire_all_immediate(vec![scope])
            .and_then(|mut leases| leases.pop())
    }

    /// 原子非阻塞获取一组写入归属（票 174：可写后台作业同时覆盖 Workspace 根、额外写路径与共享 Git 根）。
    /// 任一范围与当前 `held` 或 `waiting` 重叠时整体拒绝、不留下任何部分占用。
    pub fn try_acquire_all_immediate(
        self: &Arc<Self>,
        scopes: Vec<WriteScope>,
    ) -> Option<Vec<WriteLease>> {
        if scopes.is_empty() {
            return Some(Vec::new());
        }
        let mut queue = unpoisoned(&self.queue);
        let conflicted = scopes.iter().any(|scope| {
            queue.held.values().any(|other| scope.overlaps(other))
                || queue.waiting.values().any(|other| scope.overlaps(other))
        });
        if conflicted {
            return None;
        }
        let mut leases = Vec::with_capacity(scopes.len());
        for scope in scopes {
            let id = queue.next_id();
            queue.held.insert(id, scope);
            leases.push(WriteLease {
                coordinator: self.clone(),
                id,
            });
        }
        Some(leases)
    }

    /// 用户磁盘操作在阻塞线程取得。与其他用户操作并行，仅等待已申请的重叠基线扫描。
    pub(crate) fn publish(self: &Arc<Self>, scope: WriteScope) -> DiskPhaseLease {
        let mut queue = unpoisoned(&self.queue);
        while queue.capturing.values().any(|other| scope.overlaps(other)) {
            queue = self
                .publication_ready
                .wait(queue)
                .unwrap_or_else(std::sync::PoisonError::into_inner);
        }
        self.enter_disk_phase(&mut queue, scope, DiskPhase::Publication)
    }

    /// 异步路径一次性原子取得多个范围的用户磁盘发布阶段（票 157 跨多 Workspace 替换与撤销）：
    /// 在单次 `queue` 锁内确认全部范围均不与任何进行中的基线扫描重叠后一并登记，
    /// 避免逐个取得发布租约并在持有先导租约期间 `.await` 引发与 `protect_baseline` 的 AB-BA 死锁。
    pub(crate) async fn publish_all_async(
        self: &Arc<Self>,
        scopes: Vec<WriteScope>,
    ) -> DiskPhaseLeases {
        if scopes.is_empty() {
            return DiskPhaseLeases {
                coordinator: self.clone(),
                ids: Vec::new(),
                phase: DiskPhase::Publication,
            };
        }
        let mut changed = self.changed.subscribe();
        loop {
            {
                let mut queue = unpoisoned(&self.queue);
                let blocked = scopes
                    .iter()
                    .any(|scope| queue.capturing.values().any(|other| scope.overlaps(other)));
                if !blocked {
                    let ids = scopes
                        .into_iter()
                        .map(|scope| {
                            let id = queue.next_id();
                            queue.publishing.insert(id, scope);
                            id
                        })
                        .collect();
                    return DiskPhaseLeases {
                        coordinator: self.clone(),
                        ids,
                        phase: DiskPhase::Publication,
                    };
                }
            }
            let _ = changed.changed().await;
        }
    }

    /// 已有 Run 写入归属时取得扫描阶段。先阻止后来的发布，再等在途用户写入完成。
    pub(crate) async fn protect_baseline(self: &Arc<Self>, scope: &WriteScope) -> DiskPhaseLease {
        let mut changed = self.changed.subscribe();
        let lease = self.enter_disk_phase(
            &mut unpoisoned(&self.queue),
            scope.clone(),
            DiskPhase::Capture,
        );
        while self.has_publication(scope) {
            #[cfg(test)]
            if let Some(waiting) = self.capture_waiting_for_publication.get() {
                waiting();
            }
            let _ = changed.changed().await;
        }
        lease
    }

    fn has_publication(&self, scope: &WriteScope) -> bool {
        unpoisoned(&self.queue)
            .publishing
            .values()
            .any(|other| scope.overlaps(other))
    }

    fn enter_disk_phase(
        self: &Arc<Self>,
        queue: &mut Queue,
        scope: WriteScope,
        phase: DiskPhase,
    ) -> DiskPhaseLease {
        let id = queue.next_id();
        phase.scopes(queue).insert(id, scope);
        DiskPhaseLease {
            coordinator: self.clone(),
            id,
            phase,
        }
    }

    fn enqueue(self: &Arc<Self>, scope: WriteScope) -> Ticket {
        let mut queue = unpoisoned(&self.queue);
        let id = queue.next_id();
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

/// 只在用户操作或实际捕获进行时持有。取消等待也会移出扫描阶段。
pub(crate) struct DiskPhaseLease {
    coordinator: Arc<WriteCoordinator>,
    id: u64,
    phase: DiskPhase,
}

impl Drop for DiskPhaseLease {
    fn drop(&mut self) {
        let coordinator = &self.coordinator;
        self.phase
            .scopes(&mut unpoisoned(&coordinator.queue))
            .remove(&self.id);
        match self.phase {
            DiskPhase::Publication => coordinator.changed.send_replace(()),
            DiskPhase::Capture => {
                coordinator.publication_ready.notify_all();
                coordinator.changed.send_replace(());
            }
        }
    }
}

/// 原子取得的一组多范围磁盘阶段租约；丢弃时在单次锁内一并释放并唤醒等待者。
pub(crate) struct DiskPhaseLeases {
    coordinator: Arc<WriteCoordinator>,
    ids: Vec<u64>,
    phase: DiskPhase,
}

impl Drop for DiskPhaseLeases {
    fn drop(&mut self) {
        if self.ids.is_empty() {
            return;
        }
        let coordinator = &self.coordinator;
        {
            let mut queue = unpoisoned(&coordinator.queue);
            let table = self.phase.scopes(&mut queue);
            for id in &self.ids {
                table.remove(id);
            }
        }
        match self.phase {
            DiskPhase::Publication => coordinator.changed.send_replace(()),
            DiskPhase::Capture => {
                coordinator.publication_ready.notify_all();
                coordinator.changed.send_replace(());
            }
        }
    }
}

#[cfg(test)]
mod tests;

#[cfg(test)]
mod coalesce_tests {
    use super::*;
    use std::time::Duration;

    #[tokio::test]
    async fn coalesce_scopes_collapses_nested_roots_and_avoids_queued_self_deadlock() {
        let parent = WriteScope::new("/tmp/ws-root", None);
        let child = WriteScope::new("/tmp/ws-root/sub", None);
        let sibling = WriteScope::new("/tmp/other-root", None);
        let coalesced = WriteScope::coalesce_scopes(vec![
            child.clone(),
            sibling.clone(),
            parent.clone(),
            WriteScope::new("/tmp/ws-root/sub/deep", None),
        ]);
        assert_eq!(coalesced.len(), 2);
        assert!(coalesced.contains(&parent));
        assert!(coalesced.contains(&sibling));

        // Simulate queued fallback when an earlier lease blocks `/tmp/ws-root`:
        // sequential awaiting over coalesced scopes must never self-deadlock once released.
        let coord = WriteCoordinator::new();
        let blocker = coord.try_acquire_immediate(parent.clone()).unwrap();
        let futures: Vec<_> = coalesced.into_iter().map(|s| coord.acquire(s)).collect();
        let acquired = tokio::spawn(async move {
            let mut out = Vec::new();
            for f in futures {
                out.push(f.await);
            }
            out
        });
        tokio::task::yield_now().await;
        drop(blocker);
        let leases = tokio::time::timeout(Duration::from_secs(2), acquired)
            .await
            .expect("coalesced queued scopes must not self-deadlock")
            .unwrap();
        assert_eq!(leases.len(), 2);
    }
}
