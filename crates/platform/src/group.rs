//! ② 进程监督：收束一个进程组（票 10「停止／取消」、票 59）。与平台无关，只经 [`Platform`] 观察与发信号。

use std::io;
use std::time::Duration;

use crate::{GroupSignal, Platform, ProcessIdentity};

/// 收束的节奏：先请求协作退出，宽限期满仍有运行中的成员再强制终止；强制终止最多再等 `kill_wait`。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StopPlan {
    pub grace: Duration,
    pub kill_wait: Duration,
}

/// 挂起态进程组的停止收束双策略（票 174 硬化 #4）：
/// POSIX 上被 `SIGSTOP` 冻结的进程不会响应 `SIGTERM`。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SuspendedStopPolicy {
    /// 未挂起或常规收束：先 `SIGTERM` 宽限期，再 `SIGKILL`。
    #[default]
    Normal,
    /// 可安全协作退出的非写保护挂起进程：同一核身代次下先发 `SIGTERM` 再仅为收束附发 `SIGCONT`，宽限到期升 `SIGKILL`。
    CooperativeResume,
    /// 必须阻止 writer 再写盘的挂起写入进程：同一核身代次下直接发 `SIGKILL` 强制收束（绝不发 `SIGCONT`），如实标 `forced: true`。
    ForceKill,
}

/// 组号（组长 pid）为什么还属于要收束的那个组。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Leader {
    /// 组长是调用方的子进程，收束结束前不回收：组号在此期间不会被复用。
    Owned,
    /// 组长是按记录识别的进程（调用方不是它的父进程）：每次发信号前核对它仍是记录的那个进程。
    Recorded(ProcessIdentity),
}

/// 收束的实际结果。只有组里已没有运行中的成员才算收束；发出信号、组长退出都不算。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GroupStop {
    /// 组里已没有运行中的成员；`forced` 表示宽限期满后发过强制终止。
    Collected { forced: bool },
    /// 强制终止后到期仍有运行中的成员（pid）。
    Lingering(Vec<u32>),
    /// 无法确认：成员无法查看，或组长已不是记录的那个进程（此后不再发信号）。
    Unconfirmed {
        kind: io::ErrorKind,
        detail: String,
        /// 在失去观察之前，是否已对核实的身份尝试过强制终止。
        forced: bool,
    },
}

impl GroupStop {
    fn after_kill(mut self, attempted: bool) -> Self {
        if let Self::Unconfirmed { forced, .. } = &mut self {
            *forced |= attempted;
        }
        self
    }
}

/// 宽限期内与强制终止之后探测的间隔。强制终止后间隔很短：macOS 上一次 killpg 会漏掉与它同时正在 fork
/// 出来的子进程，要尽快再发一次。
const GRACE_POLL: Duration = Duration::from_millis(5);
const KILL_POLL: Duration = Duration::from_millis(1);

/// 收束以 `group` 为组号的进程组：先请求整组协作退出（宽限期为零时不请求），宽限期内组里已没有运行中的成员即止；
/// 否则反复强制终止，直到没有运行中的成员（组已消失，或只剩尚未回收的已退出成员）或 `kill_wait` 到期。
///
/// 每次发信号前先确认组里仍有运行中的成员，并核对组号仍属于该组（[`Leader`]）：组长已不是记录的那个进程时，
/// 组号可能已被复用，不再发信号，结果为无法确认。成员无法查看时同样无法确认，不当作已收束。
pub async fn stop_group(
    platform: &impl Platform,
    group: u32,
    leader: Leader,
    plan: StopPlan,
) -> GroupStop {
    stop_group_with_policy(platform, group, leader, plan, SuspendedStopPolicy::Normal).await
}

/// 按给定挂起收束策略收束进程组（票 174）。
pub async fn stop_group_with_policy(
    platform: &impl Platform,
    group: u32,
    leader: Leader,
    plan: StopPlan,
    policy: SuspendedStopPolicy,
) -> GroupStop {
    match stop_within(platform, group, leader, plan, policy).await {
        Ok(stopped) | Err(stopped) => stopped,
    }
}

/// 仅对经 `(pid, started_micros)` 或未退出自有子进程核实的已声明进程组发信号（票 174 `SIGSTOP`/`SIGCONT`）。
/// 组长身份不符或已退出时返回 `Ok(false)` 且绝不发信号。
pub fn signal_verified_group(
    platform: &impl Platform,
    group: u32,
    leader: Leader,
    sig: GroupSignal,
) -> io::Result<bool> {
    match leader {
        Leader::Recorded(recorded) => {
            let Some(now) = platform.running_process(recorded.pid)? else {
                return Ok(false);
            };
            if now.identity != recorded || now.group != group {
                return Ok(false);
            }
        }
        Leader::Owned => {
            if platform.child_exited(group)? || platform.running_process(group)?.is_none() {
                return Ok(false);
            }
        }
    }
    platform.signal_process_group(group, sig)
}

/// 收束一个会话（票 64）：交互 shell 的作业控制把作业放进各自的进程组，组长的进程组收束之后它们仍可能在运行。
/// 会话里仍有运行中的进程时，先请它们协作退出（宽限期为零时不请求），期满再反复强制终止，直到会话里没有运行中的
/// 进程或 `kill_wait` 到期。只向此刻仍列在该会话里的进程发信号；成员无法查看时无法确认。再次 `setsid` 脱离会话的
/// 进程不在范围内。
pub async fn stop_session(platform: &impl Platform, session: u32, plan: StopPlan) -> GroupStop {
    stop_session_with_policy(platform, session, plan, SuspendedStopPolicy::Normal).await
}

/// 按给定挂起收束策略收束会话（票 174）。
pub async fn stop_session_with_policy(
    platform: &impl Platform,
    session: u32,
    plan: StopPlan,
    policy: SuspendedStopPolicy,
) -> GroupStop {
    match session_within(platform, session, plan, policy).await {
        Ok(stopped) | Err(stopped) => stopped,
    }
}

async fn session_within(
    platform: &impl Platform,
    session: u32,
    plan: StopPlan,
    policy: SuspendedStopPolicy,
) -> Result<GroupStop, GroupStop> {
    let running = || session_running(platform, session);
    let send = |signal| signal_session(platform, session, signal);
    stopped_within(&running, &send, plan, policy).await
}

fn session_running(platform: &impl Platform, session: u32) -> Result<Vec<u32>, GroupStop> {
    platform
        .session_members(session)
        .map_err(|e| unconfirmed(&e, "无法查看会话成员"))
}

/// 向会话里此刻运行中的每个进程发信号。
fn signal_session(
    platform: &impl Platform,
    session: u32,
    signal: GroupSignal,
) -> Result<(), GroupStop> {
    for pid in session_running(platform, session)? {
        let _ = platform.signal_process(pid, signal);
    }
    Ok(())
}

/// 收束的各步；`Err` 为提前得出的结论（无法确认）。
async fn stop_within(
    platform: &impl Platform,
    group: u32,
    leader: Leader,
    plan: StopPlan,
    policy: SuspendedStopPolicy,
) -> Result<GroupStop, GroupStop> {
    let running = || running_or_unconfirmed(platform, group);
    let send = |what| signal(platform, group, leader, what);
    stopped_within(&running, &send, plan, policy).await
}

/// 收束一个范围（进程组或会话）：`running` 列出此刻运行中的成员，`send` 向它们发信号。
async fn stopped_within(
    running: &impl Fn() -> Result<Vec<u32>, GroupStop>,
    send: &impl Fn(GroupSignal) -> Result<(), GroupStop>,
    plan: StopPlan,
    policy: SuspendedStopPolicy,
) -> Result<GroupStop, GroupStop> {
    if running()?.is_empty() {
        return Ok(GroupStop::Collected { forced: false });
    }
    match policy {
        SuspendedStopPolicy::ForceKill => forced(running, send, plan.kill_wait).await,
        SuspendedStopPolicy::Normal => {
            if cooperated(running, send, plan.grace, false).await? {
                return Ok(GroupStop::Collected { forced: false });
            }
            forced(running, send, plan.kill_wait).await
        }
        SuspendedStopPolicy::CooperativeResume => {
            if cooperated(running, send, plan.grace, true).await? {
                return Ok(GroupStop::Collected { forced: false });
            }
            forced(running, send, plan.kill_wait).await
        }
    }
}

/// 请成员协作退出，宽限期内已没有运行中的成员即为 true。没有宽限期时不请求（例如命令已自行结束、残留的成员
/// 不再等待），直接强制终止。`resume_for_collection` 为 true 时在同一次核身代次下先发 `SIGTERM` 再仅为收束附发 `SIGCONT`。
async fn cooperated(
    running: &impl Fn() -> Result<Vec<u32>, GroupStop>,
    send: &impl Fn(GroupSignal) -> Result<(), GroupStop>,
    grace: Duration,
    resume_for_collection: bool,
) -> Result<bool, GroupStop> {
    if grace.is_zero() {
        return Ok(false);
    }
    send(GroupSignal::Terminate)?;
    if resume_for_collection {
        send(GroupSignal::Resume)?;
    }
    let grace_ends = tokio::time::Instant::now() + grace;
    while tokio::time::Instant::now() < grace_ends {
        wait_to_poll(GRACE_POLL, grace_ends).await;
        // 发过 Terminate 后，退出中的成员可能暂时不能被核实。权限拒绝期间只在同一个宽限截止内观察，
        // 不追加信号，也不把拒绝当作已收束；若截止时仍被拒绝，则按无法确认失败闭合，不升级到 Kill。
        match running() {
            Ok(running) if running.is_empty() => return Ok(true),
            Ok(_) => {}
            Err(GroupStop::Unconfirmed {
                kind: io::ErrorKind::PermissionDenied,
                ..
            }) if tokio::time::Instant::now() < grace_ends => {}
            Err(stopped) => return Err(stopped),
        }
    }
    Ok(false)
}

/// 反复强制终止，直到没有运行中的成员或 `kill_wait` 到期。
async fn forced(
    running: &impl Fn() -> Result<Vec<u32>, GroupStop>,
    send: &impl Fn(GroupSignal) -> Result<(), GroupStop>,
    kill_wait: Duration,
) -> Result<GroupStop, GroupStop> {
    let kill_ends = tokio::time::Instant::now() + kill_wait;
    let mut attempted = false;
    loop {
        // 发过 Kill 后，退出中的成员可能暂时不能被核实。权限拒绝期间只在同一个截止内观察，
        // 不追加信号，也不把拒绝当作已收束。
        let running = match running() {
            Err(GroupStop::Unconfirmed {
                kind: io::ErrorKind::PermissionDenied,
                ..
            }) if attempted && tokio::time::Instant::now() < kill_ends => {
                wait_to_poll(KILL_POLL, kill_ends).await;
                continue;
            }
            observed => observed.map_err(|stopped| stopped.after_kill(attempted))?,
        };
        if running.is_empty() {
            return Ok(GroupStop::Collected { forced: attempted });
        }
        if tokio::time::Instant::now() >= kill_ends {
            return Ok(GroupStop::Lingering(running));
        }
        send(GroupSignal::Kill).map_err(|stopped| stopped.after_kill(attempted))?;
        attempted = true;
        wait_to_poll(KILL_POLL, kill_ends).await;
    }
}

async fn wait_to_poll(interval: Duration, deadline: tokio::time::Instant) {
    let remaining = deadline.saturating_duration_since(tokio::time::Instant::now());
    tokio::time::sleep(interval.min(remaining)).await;
}

/// 自有、尚未回收的组长经过独立退出等待后，只读核对此前的权限拒绝。组长确已退出且整个组的退出可核实才
/// 收束，保留之前实际尝试过的强制终止事实。其他错误（特别是 Recorded 身份不符）不能通过此入口被改写。
pub fn confirm_owned_group(platform: &impl Platform, group: u32, stopped: GroupStop) -> GroupStop {
    let forced = match &stopped {
        GroupStop::Unconfirmed {
            kind: io::ErrorKind::PermissionDenied,
            forced,
            ..
        } => *forced,
        _ => return stopped,
    };
    if !platform.child_exited(group).is_ok_and(|exited| exited) {
        return stopped;
    }
    if running_members(platform, group).is_ok_and(|running| running.is_empty()) {
        GroupStop::Collected { forced }
    } else {
        stopped
    }
}

/// 组里此刻运行中的成员（已退出、尚未回收的不算；已转到别的组的不算）。只观察，不发信号。
///
/// 列出成员之后才出现的子进程（父进程正在 fork 时躲过了信号，之后父进程才退出）不在列表里：列表里没有运行中的
/// 成员时再以 killpg(0) 确认。只有 ESRCH 证明组已消失；权限拒绝不表示已收束。仍存活却未能列出运行成员，或
/// 探测因权限被拒时，只有两次枚举及逐成员身份均确认为同组、同一批僵尸才可收束；其他情况保留未知。
pub fn running_members(platform: &impl Platform, group: u32) -> io::Result<Vec<u32>> {
    let running = listed_running(platform, group)?;
    if !running.is_empty() {
        return Ok(running);
    }
    match platform.process_group_alive(group) {
        Ok(false) => Ok(running),
        Ok(true) => observed_running(platform, group),
        Err(e) if e.kind() == io::ErrorKind::PermissionDenied && exited_group(platform, group)? => {
            Ok(running)
        }
        Err(e) => Err(e),
    }
}

fn observed_running(platform: &impl Platform, group: u32) -> io::Result<Vec<u32>> {
    let running = listed_running(platform, group)?;
    if !running.is_empty() || exited_group(platform, group)? {
        Ok(running)
    } else {
        Err(io::Error::other("进程组仍存在，但未能核实其成员已退出"))
    }
}

/// 两次非空快照相同，且每次均逐个核实为同组、同一身份的僵尸。消失、移组、新成员及身份变化均不是证明。
fn exited_group(platform: &impl Platform, group: u32) -> io::Result<bool> {
    let Some(before) = exited_snapshot(platform, group)? else {
        return Ok(false);
    };
    Ok(exited_snapshot(platform, group)? == Some(before))
}

fn exited_snapshot(
    platform: &impl Platform,
    group: u32,
) -> io::Result<Option<Vec<ProcessIdentity>>> {
    let members = platform.process_group_members(group)?;
    if members.is_empty() {
        return Ok(None);
    }
    let mut exited = Vec::new();
    for pid in members {
        let Some(identity) = platform.exited_member(pid, group)? else {
            return Ok(None);
        };
        exited.push(identity);
    }
    exited.sort_unstable_by_key(|member| member.pid);
    Ok(Some(exited))
}

fn listed_running(platform: &impl Platform, group: u32) -> io::Result<Vec<u32>> {
    let mut running = Vec::new();
    for pid in platform.process_group_members(group)? {
        if platform
            .running_process(pid)?
            .is_some_and(|m| m.group == group)
        {
            running.push(pid);
        }
    }
    Ok(running)
}

/// [`running_members`]，失败时为无法确认的结论。
fn running_or_unconfirmed(platform: &impl Platform, group: u32) -> Result<Vec<u32>, GroupStop> {
    running_members(platform, group).map_err(|e| unconfirmed(&e, "无法查看进程组成员"))
}

/// 核对组号仍属于该组后向它发信号；发送失败不影响之后的观察（结果由观察决定）。
fn signal(
    platform: &impl Platform,
    group: u32,
    leader: Leader,
    signal: GroupSignal,
) -> Result<(), GroupStop> {
    if let Leader::Recorded(recorded) = leader {
        let now = platform
            .running_process(recorded.pid)
            .map_err(|e| unconfirmed(&e, "无法核对组长身份"))?;
        if now.map(|p| p.identity) != Some(recorded) {
            return Err(GroupStop::Unconfirmed {
                kind: std::io::ErrorKind::NotFound,
                detail: format!("组长 {} 已不是记录的那个进程，未再发信号", recorded.pid),
                forced: false,
            });
        }
    }
    let _ = platform.signal_process_group(group, signal);
    Ok(())
}

fn unconfirmed(error: &io::Error, what: &str) -> GroupStop {
    GroupStop::Unconfirmed {
        kind: error.kind(),
        detail: format!("{what}：{error}"),
        forced: false,
    }
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;
    use std::collections::VecDeque;
    use std::path::{Path, PathBuf};

    use super::*;
    use crate::{AccessFailure, ExitCause, Identified, RunningProcess, SystemLocation};

    /// 组里一个成员永远在运行（例如无权终止它），或无法查看：只记录发出的信号。`hidden` 次列出成员时它还不在
    /// 列表里（父进程 fork 时躲过信号、列出之后才出现的子进程）。
    struct Stubborn {
        member: io::Result<Option<RunningProcess>>,
        signals: RefCell<Vec<GroupSignal>>,
        hidden: std::cell::Cell<u32>,
        probe_error: Option<i32>,
        exit_on: Option<GroupSignal>,
        listings: RefCell<VecDeque<Vec<u32>>>,
        exited: RefCell<VecDeque<io::Result<Option<ProcessIdentity>>>>,
        running_reads: std::cell::Cell<u32>,
        fail_on_read: Option<u32>,
        fail_after: Option<GroupSignal>,
        leader_exit: io::Result<bool>,
        recorded_leader: Option<ProcessIdentity>,
        leader_after_kill: Option<ProcessIdentity>,
        observation_deadline: Option<tokio::time::Instant>,
        deadline_observed: std::cell::Cell<bool>,
    }

    impl Stubborn {
        fn running() -> Self {
            Self {
                member: Ok(Some(RunningProcess {
                    identity: ProcessIdentity {
                        pid: 43,
                        started_micros: 7,
                    },
                    group: 42,
                })),
                signals: RefCell::default(),
                hidden: std::cell::Cell::new(0),
                probe_error: None,
                exit_on: None,
                listings: RefCell::default(),
                exited: RefCell::default(),
                running_reads: std::cell::Cell::new(0),
                fail_on_read: None,
                fail_after: None,
                leader_exit: Ok(false),
                recorded_leader: None,
                leader_after_kill: None,
                observation_deadline: None,
                deadline_observed: std::cell::Cell::new(false),
            }
        }
    }

    impl Platform for Stubborn {
        fn signal_process_group(&self, leader: u32, signal: GroupSignal) -> io::Result<bool> {
            assert_eq!(leader, 42, "never signal another group");
            self.signals.borrow_mut().push(signal);
            Ok(true)
        }
        fn running_process(&self, pid: u32) -> io::Result<Option<RunningProcess>> {
            let read = self.running_reads.get() + 1;
            self.running_reads.set(read);
            if self.fail_on_read == Some(read)
                || self
                    .fail_after
                    .is_some_and(|signal| self.signals.borrow().contains(&signal))
            {
                if self
                    .observation_deadline
                    .is_some_and(|deadline| tokio::time::Instant::now() >= deadline)
                {
                    assert!(
                        !self.deadline_observed.replace(true),
                        "an unconfirmed stop must not observe again after the kill deadline"
                    );
                }
                return Err(io::Error::from(io::ErrorKind::PermissionDenied));
            }
            if pid == 42 {
                let identity = if self.signals.borrow().contains(&GroupSignal::Kill) {
                    self.leader_after_kill.or(self.recorded_leader)
                } else {
                    self.recorded_leader
                };
                return Ok(identity.map(|identity| RunningProcess {
                    identity,
                    group: 42,
                }));
            }
            if self
                .exit_on
                .is_some_and(|signal| self.signals.borrow().contains(&signal))
            {
                return Ok(None);
            }
            match &self.member {
                Ok(member) => Ok(*member),
                Err(e) => Err(io::Error::from(e.kind())),
            }
        }
        fn exited_member(&self, _: u32, group: u32) -> io::Result<Option<ProcessIdentity>> {
            assert_eq!(group, 42);
            self.exited.borrow_mut().pop_front().unwrap_or(Ok(None))
        }
        fn process_group_members(&self, _group: u32) -> io::Result<Vec<u32>> {
            if let Some(listing) = self.listings.borrow_mut().pop_front() {
                return Ok(listing);
            }
            if self.hidden.get() > 0 {
                self.hidden.set(self.hidden.get() - 1);
                return Ok(vec![]);
            }
            Ok(vec![43])
        }
        fn node_executable(&self, _: &Path) -> PathBuf {
            unreachable!()
        }
        fn create_private_dir(&self, _: &Path) -> io::Result<()> {
            unreachable!()
        }
        fn exclude_from_backup(&self, _: &Path) -> io::Result<()> {
            unreachable!()
        }
        fn own_process_group(&self, _: &mut tokio::process::Command) {
            unreachable!()
        }
        fn own_session(&self, _: &mut tokio::process::Command, _: bool, _: std::os::fd::OwnedFd) {
            unreachable!()
        }
        fn session_members(&self, _: u32) -> std::io::Result<Vec<u32>> {
            unreachable!()
        }
        fn listening_sockets(&self, _: u32) -> std::io::Result<Vec<std::net::SocketAddr>> {
            unreachable!()
        }
        fn signal_process(&self, _: u32, _: GroupSignal) -> std::io::Result<bool> {
            unreachable!()
        }
        fn open_terminal(&self, _: u16, _: u16) -> std::io::Result<crate::Terminal> {
            unreachable!()
        }
        fn resize_terminal(
            &self,
            _: std::os::fd::BorrowedFd<'_>,
            _: u16,
            _: u16,
        ) -> std::io::Result<()> {
            unreachable!()
        }
        fn process_group_alive(&self, _: u32) -> io::Result<bool> {
            if let Some(errno) = self.probe_error {
                return Err(io::Error::from_raw_os_error(errno));
            }
            Ok(self.running_process(43)?.is_some_and(|m| m.group == 42))
        }
        fn exit_cause(&self, _: std::process::ExitStatus) -> ExitCause {
            unreachable!()
        }
        fn child_exited(&self, _: u32) -> io::Result<bool> {
            match &self.leader_exit {
                Ok(exited) => Ok(*exited),
                Err(e) => Err(io::Error::from(e.kind())),
            }
        }
        fn wait_child_exited(&self, _: u32) -> io::Result<()> {
            unreachable!()
        }
        fn user_home(&self) -> io::Result<PathBuf> {
            unreachable!()
        }
        fn login_shell(&self) -> io::Result<PathBuf> {
            unreachable!()
        }
        fn user_id(&self) -> u32 {
            unreachable!()
        }
        fn credential_store(&self, _: &Path) -> PathBuf {
            unreachable!()
        }
        fn system_location(&self, _: &Path) -> Option<SystemLocation> {
            unreachable!()
        }
        fn access_failure(&self, _: &io::Error) -> AccessFailure {
            unreachable!()
        }
        fn directory_identity(&self, _: &Path, _: &std::fs::Metadata) -> io::Result<Identified> {
            unreachable!()
        }
        fn open_externally(&self, _: &Path, _: bool) -> io::Result<()> {
            unreachable!()
        }
        fn rename_exclusive(&self, _: &Path, _: &Path) -> io::Result<()> {
            unreachable!()
        }
        fn move_to_trash(&self, _: &Path) -> io::Result<()> {
            unreachable!()
        }
    }

    const BRIEF: StopPlan = StopPlan {
        grace: Duration::from_millis(30),
        kill_wait: Duration::from_millis(60),
    };

    #[tokio::test]
    async fn visibility_gap_with_a_denied_probe_does_not_confirm_collection() {
        for errno in [libc::EPERM, libc::EACCES] {
            let platform = Stubborn {
                hidden: std::cell::Cell::new(1),
                probe_error: Some(errno),
                ..Stubborn::running()
            };
            let stopped = stop_group(&platform, 42, Leader::Owned, BRIEF).await;
            assert_eq!(platform.process_group_members(42).unwrap(), vec![43]);
            assert!(platform.signals.borrow().is_empty());
            assert!(
                matches!(
                    stopped,
                    GroupStop::Unconfirmed {
                        kind: io::ErrorKind::PermissionDenied,
                        ..
                    }
                ),
                "owned group member 43 is still running after a denied probe; returned {stopped:?}, errno={errno}"
            );
        }
    }

    #[tokio::test]
    async fn an_answering_group_hidden_by_two_listings_stays_unconfirmed() {
        let platform = Stubborn {
            hidden: std::cell::Cell::new(2),
            ..Stubborn::running()
        };

        let stopped = stop_group(&platform, 42, Leader::Owned, BRIEF).await;

        assert!(
            matches!(stopped, GroupStop::Unconfirmed { .. }),
            "{stopped:?}"
        );
        assert!(platform.signals.borrow().is_empty());
        assert_eq!(platform.process_group_members(42).unwrap(), vec![43]);
    }

    #[tokio::test]
    async fn a_dead_listing_cannot_hide_a_live_member_after_a_denied_probe() {
        let platform = Stubborn {
            listings: RefCell::new(VecDeque::from([vec![42]])),
            probe_error: Some(libc::EPERM),
            ..Stubborn::running()
        };

        let stopped = stop_group(&platform, 42, Leader::Owned, BRIEF).await;

        assert!(
            matches!(stopped, GroupStop::Unconfirmed { .. }),
            "{stopped:?}"
        );
        assert!(platform.signals.borrow().is_empty());
        assert_eq!(platform.process_group_members(42).unwrap(), vec![43]);
    }

    fn zombie() -> ProcessIdentity {
        ProcessIdentity {
            pid: 42,
            started_micros: 7,
        }
    }

    fn zombies_with(after: Vec<u32>, proofs: Vec<io::Result<Option<ProcessIdentity>>>) -> Stubborn {
        Stubborn {
            listings: RefCell::new(VecDeque::from([vec![42], vec![42], after])),
            exited: RefCell::new(proofs.into()),
            probe_error: Some(libc::EPERM),
            ..Stubborn::running()
        }
    }

    #[tokio::test]
    async fn only_the_same_verified_zombies_in_both_snapshots_confirm_collection() {
        let platform = zombies_with(vec![42], vec![Ok(Some(zombie())), Ok(Some(zombie()))]);
        assert_eq!(
            stop_group(&platform, 42, Leader::Owned, BRIEF).await,
            GroupStop::Collected { forced: false }
        );
        assert!(platform.signals.borrow().is_empty());
    }

    #[tokio::test]
    async fn changed_or_unverifiable_zombies_never_confirm_a_denied_probe() {
        let changed = ProcessIdentity {
            started_micros: 8,
            ..zombie()
        };
        let cases = [
            (
                "new live member",
                vec![42, 43],
                vec![Ok(Some(zombie())), Ok(Some(zombie())), Ok(None)],
            ),
            ("member disappeared", vec![], vec![Ok(Some(zombie()))]),
            (
                "member moved or vanished",
                vec![42],
                vec![Ok(Some(zombie())), Ok(None)],
            ),
            (
                "identity reused",
                vec![42],
                vec![Ok(Some(zombie())), Ok(Some(changed))],
            ),
            (
                "proof denied",
                vec![42],
                vec![Err(io::Error::from(io::ErrorKind::PermissionDenied))],
            ),
        ];
        for (reason, after, proofs) in cases {
            let platform = zombies_with(after, proofs);
            let stopped = stop_group(&platform, 42, Leader::Owned, BRIEF).await;
            assert!(
                matches!(stopped, GroupStop::Unconfirmed { .. }),
                "{reason}: {stopped:?}"
            );
            assert!(platform.signals.borrow().is_empty(), "{reason}: no signal");
        }
    }

    #[tokio::test]
    async fn a_non_permission_probe_error_is_not_replaced_by_zombie_proof() {
        let platform = Stubborn {
            probe_error: Some(libc::EINTR),
            ..zombies_with(vec![42], vec![Ok(Some(zombie())), Ok(Some(zombie()))])
        };
        let stopped = stop_group(&platform, 42, Leader::Owned, BRIEF).await;
        assert!(
            matches!(
                stopped,
                GroupStop::Unconfirmed {
                    kind: io::ErrorKind::Interrupted,
                    ..
                }
            ),
            "{stopped:?}"
        );
        assert!(platform.signals.borrow().is_empty());
    }

    #[tokio::test(start_paused = true)]
    async fn grace_and_kill_deadlines_do_not_extend_at_the_exact_deadline() {
        use std::future::Future;
        use std::task::{Context, Poll, Waker};
        let platform = Stubborn::running();
        let mut stopping = Box::pin(stop_group(&platform, 42, Leader::Owned, BRIEF));
        let mut context = Context::from_waker(Waker::noop());
        assert!(stopping.as_mut().poll(&mut context).is_pending());
        assert_eq!(*platform.signals.borrow(), vec![GroupSignal::Terminate]);

        tokio::time::advance(BRIEF.grace).await;
        assert!(stopping.as_mut().poll(&mut context).is_pending());
        assert_eq!(
            platform.signals.borrow().get(1),
            Some(&GroupSignal::Kill),
            "grace ended exactly now"
        );

        tokio::time::advance(BRIEF.kill_wait).await;
        assert!(
            matches!(stopping.as_mut().poll(&mut context), Poll::Ready(GroupStop::Lingering(pids)) if pids == vec![43]),
            "stop must end at the kill deadline"
        );
    }

    #[tokio::test]
    async fn a_member_still_running_when_the_kill_wait_ends_is_reported_not_collected() {
        let platform = Stubborn::running();

        let stopped = stop_group(&platform, 42, Leader::Owned, BRIEF).await;

        assert_eq!(stopped, GroupStop::Lingering(vec![43]));
        let signals = platform.signals.borrow();
        assert_eq!(signals[0], GroupSignal::Terminate, "cooperative first");
        assert!(
            signals.len() > 2 && signals[1..].iter().all(|s| *s == GroupSignal::Kill),
            "then kill again and again: {signals:?}"
        );
    }

    #[tokio::test]
    async fn cooperative_and_forced_exits_preserve_which_signal_finished_the_group() {
        for (exit_on, forced) in [(GroupSignal::Terminate, false), (GroupSignal::Kill, true)] {
            let platform = Stubborn {
                exit_on: Some(exit_on),
                ..Stubborn::running()
            };
            let stopped = stop_group(&platform, 42, Leader::Owned, BRIEF).await;
            assert_eq!(stopped, GroupStop::Collected { forced });
            assert_eq!(platform.signals.borrow().last(), Some(&exit_on));
        }
    }

    #[tokio::test]
    async fn an_unverified_recorded_leader_never_receives_a_signal() {
        for plan in [
            BRIEF,
            StopPlan {
                grace: Duration::ZERO,
                ..BRIEF
            },
        ] {
            let platform = Stubborn::running();
            let recorded = ProcessIdentity {
                pid: 42,
                started_micros: 7,
            };
            let stopped = stop_group(&platform, 42, Leader::Recorded(recorded), plan).await;
            assert!(
                matches!(
                    stopped,
                    GroupStop::Unconfirmed {
                        kind: io::ErrorKind::NotFound,
                        forced: false,
                        ..
                    }
                ),
                "{stopped:?}"
            );
            assert!(
                platform.signals.borrow().is_empty(),
                "unverified group must not be signalled"
            );
        }
    }

    fn denied_stop(forced: bool) -> GroupStop {
        GroupStop::Unconfirmed {
            kind: io::ErrorKind::PermissionDenied,
            detail: "probe denied".into(),
            forced,
        }
    }

    #[test]
    fn an_owned_exit_is_confirmed_only_with_both_exit_and_group_proof() {
        for forced in [false, true] {
            let gone = Stubborn {
                member: Ok(None),
                leader_exit: Ok(true),
                ..Stubborn::running()
            };
            assert_eq!(
                confirm_owned_group(&gone, 42, denied_stop(forced)),
                GroupStop::Collected { forced }
            );
            let zombie = Stubborn {
                leader_exit: Ok(true),
                ..zombies_with(vec![42], vec![Ok(Some(zombie())), Ok(Some(zombie()))])
            };
            assert_eq!(
                confirm_owned_group(&zombie, 42, denied_stop(forced)),
                GroupStop::Collected { forced }
            );
        }
        let cases = [
            ("leader still running", Stubborn::running()),
            (
                "leader cannot be observed",
                Stubborn {
                    leader_exit: Err(io::Error::from(io::ErrorKind::PermissionDenied)),
                    ..Stubborn::running()
                },
            ),
            (
                "live descendant",
                Stubborn {
                    leader_exit: Ok(true),
                    ..Stubborn::running()
                },
            ),
            (
                "group still unverifiable",
                Stubborn {
                    member: Ok(None),
                    leader_exit: Ok(true),
                    probe_error: Some(libc::EPERM),
                    ..Stubborn::running()
                },
            ),
        ];
        for (reason, platform) in cases {
            assert_eq!(
                confirm_owned_group(&platform, 42, denied_stop(true)),
                denied_stop(true),
                "{reason}"
            );
            assert!(
                platform.signals.borrow().is_empty(),
                "recheck only observes"
            );
        }
    }

    #[test]
    fn an_owned_exit_does_not_reinterpret_other_failures() {
        let platform = Stubborn {
            member: Ok(None),
            leader_exit: Ok(true),
            ..Stubborn::running()
        };
        for kind in [
            io::ErrorKind::NotFound,
            io::ErrorKind::Interrupted,
            io::ErrorKind::Other,
        ] {
            let stopped = GroupStop::Unconfirmed {
                kind,
                detail: "identity or observation failure".into(),
                forced: true,
            };
            assert_eq!(confirm_owned_group(&platform, 42, stopped.clone()), stopped);
        }
        let lingering = GroupStop::Lingering(vec![43]);
        assert_eq!(
            confirm_owned_group(&platform, 42, lingering.clone()),
            lingering
        );
        assert!(platform.signals.borrow().is_empty());
    }

    #[tokio::test(start_paused = true)]
    async fn an_unconfirmed_stop_keeps_only_a_kill_that_was_actually_attempted() {
        use std::future::Future;
        use std::task::{Context, Poll, Waker};

        let plan = StopPlan {
            grace: Duration::ZERO,
            ..BRIEF
        };
        let before = Stubborn {
            fail_on_read: Some(2),
            ..Stubborn::running()
        };
        let before_started = tokio::time::Instant::now();
        let unconfirmed = stop_group(&before, 42, Leader::Owned, plan).await;
        assert!(
            matches!(unconfirmed, GroupStop::Unconfirmed { forced: false, .. }),
            "{unconfirmed:?}"
        );
        assert!(before.signals.borrow().is_empty());
        assert_eq!(before_started.elapsed(), Duration::ZERO);

        for kill_wait in [BRIEF.kill_wait, Duration::from_millis(2)] {
            let started = tokio::time::Instant::now();
            let after = Stubborn {
                fail_after: Some(GroupSignal::Kill),
                observation_deadline: Some(started + kill_wait),
                ..Stubborn::running()
            };
            let mut stopping = Box::pin(stop_group(
                &after,
                42,
                Leader::Owned,
                StopPlan { kill_wait, ..plan },
            ));
            let mut context = Context::from_waker(Waker::noop());
            assert!(stopping.as_mut().poll(&mut context).is_pending());
            let denied_at = KILL_POLL + Duration::from_micros(500);
            tokio::time::advance(denied_at).await;
            assert!(
                stopping.as_mut().poll(&mut context).is_pending(),
                "denial after a kill keeps observing inside the existing budget"
            );
            tokio::time::advance(kill_wait - denied_at).await;
            let Poll::Ready(unconfirmed) = stopping.as_mut().poll(&mut context) else {
                panic!("a denied observation must stop at the original kill deadline");
            };
            assert_eq!(
                started.elapsed(),
                kill_wait,
                "a denied observation uses only the existing kill deadline"
            );
            assert_eq!(*after.signals.borrow(), vec![GroupSignal::Kill]);
            assert!(
                matches!(
                    unconfirmed,
                    GroupStop::Unconfirmed {
                        kind: io::ErrorKind::PermissionDenied,
                        forced: true,
                        ..
                    }
                ),
                "the attempted kill must survive loss of observation: {unconfirmed:?}"
            );
        }
    }

    #[tokio::test(start_paused = true)]
    async fn a_denied_observation_after_a_kill_waits_for_the_actual_group_exit() {
        let platform = Stubborn {
            fail_on_read: Some(3),
            exit_on: Some(GroupSignal::Kill),
            ..Stubborn::running()
        };
        let started = tokio::time::Instant::now();
        let stopped = stop_group(
            &platform,
            42,
            Leader::Owned,
            StopPlan {
                grace: Duration::ZERO,
                ..BRIEF
            },
        )
        .await;

        assert_eq!(stopped, GroupStop::Collected { forced: true });
        assert_eq!(started.elapsed(), KILL_POLL * 2);
        assert_eq!(
            *platform.signals.borrow(),
            vec![GroupSignal::Kill],
            "the denied interval only observes; it does not signal again"
        );
    }

    #[tokio::test(start_paused = true)]
    async fn a_recorded_leader_replaced_during_a_denied_observation_is_not_signalled_again() {
        let recorded = zombie();
        let platform = Stubborn {
            fail_on_read: Some(4),
            recorded_leader: Some(recorded),
            leader_after_kill: Some(ProcessIdentity {
                started_micros: recorded.started_micros + 1,
                ..recorded
            }),
            ..Stubborn::running()
        };
        let stopped = stop_group(
            &platform,
            42,
            Leader::Recorded(recorded),
            StopPlan {
                grace: Duration::ZERO,
                ..BRIEF
            },
        )
        .await;

        assert!(
            matches!(
                stopped,
                GroupStop::Unconfirmed {
                    kind: io::ErrorKind::NotFound,
                    forced: true,
                    ..
                }
            ),
            "the recovered observation must still check recorded identity: {stopped:?}"
        );
        assert_eq!(*platform.signals.borrow(), vec![GroupSignal::Kill]);
    }

    #[tokio::test(start_paused = true)]
    async fn a_non_permission_error_after_a_kill_remains_immediate() {
        for kind in [
            io::ErrorKind::NotFound,
            io::ErrorKind::Interrupted,
            io::ErrorKind::Other,
        ] {
            let signals = RefCell::new(Vec::new());
            let running = || {
                if signals.borrow().is_empty() {
                    Ok(vec![43])
                } else {
                    Err(GroupStop::Unconfirmed {
                        kind,
                        detail: "observation or identity failed".into(),
                        forced: false,
                    })
                }
            };
            let send = |signal| {
                signals.borrow_mut().push(signal);
                Ok(())
            };
            let started = tokio::time::Instant::now();
            let stopped = forced(&running, &send, BRIEF.kill_wait).await.unwrap_err();

            assert!(
                matches!(
                    stopped,
                    GroupStop::Unconfirmed {
                        kind: actual,
                        forced: true,
                        ..
                    } if actual == kind
                ),
                "{stopped:?}"
            );
            assert_eq!(started.elapsed(), KILL_POLL);
            assert_eq!(*signals.borrow(), vec![GroupSignal::Kill]);
        }
    }

    /// 票 59：列表里还没有那个刚 fork 出来的子进程，但 killpg(0) 仍能送达：不能据空列表报告已收束。
    #[tokio::test]
    async fn an_empty_listing_while_the_group_still_answers_is_not_taken_as_collected() {
        let platform = Stubborn {
            hidden: std::cell::Cell::new(1),
            ..Stubborn::running()
        };

        let stopped = stop_group(&platform, 42, Leader::Owned, BRIEF).await;

        assert_eq!(stopped, GroupStop::Lingering(vec![43]));
        assert_eq!(
            platform.signals.borrow().first(),
            Some(&GroupSignal::Terminate),
            "the stop went on instead of ending at the empty listing"
        );
    }

    #[tokio::test]
    async fn without_a_grace_the_stop_is_a_kill_from_the_start() {
        let platform = Stubborn::running();
        let plan = StopPlan {
            grace: Duration::ZERO,
            ..BRIEF
        };

        let stopped = stop_group(&platform, 42, Leader::Owned, plan).await;

        assert_eq!(stopped, GroupStop::Lingering(vec![43]));
        let signals = platform.signals.borrow();
        assert!(
            signals.iter().all(|s| *s == GroupSignal::Kill),
            "nothing to wait for: {signals:?}"
        );
    }

    #[tokio::test]
    async fn a_member_that_cannot_be_inspected_leaves_the_stop_unconfirmed() {
        let platform = Stubborn {
            member: Err(io::Error::from(io::ErrorKind::PermissionDenied)),
            ..Stubborn::running()
        };

        let stopped = stop_group(&platform, 42, Leader::Owned, BRIEF).await;

        assert!(
            matches!(
                stopped,
                GroupStop::Unconfirmed {
                    kind: io::ErrorKind::PermissionDenied,
                    ..
                }
            ),
            "{stopped:?}"
        );
    }

    #[tokio::test]
    async fn a_member_that_moved_to_another_group_is_not_counted_as_running_in_this_one() {
        let platform = Stubborn {
            member: Ok(Some(RunningProcess {
                identity: ProcessIdentity {
                    pid: 43,
                    started_micros: 7,
                },
                group: 99,
            })),
            ..Stubborn::running()
        };

        let stopped = stop_group(&platform, 42, Leader::Owned, BRIEF).await;

        assert_eq!(stopped, GroupStop::Collected { forced: false });
        assert!(platform.signals.borrow().is_empty(), "nothing to stop");
    }

    #[tokio::test(start_paused = true)]
    async fn a_transient_permission_denial_after_terminate_recovers_as_cooperative_collection() {
        let platform = Stubborn {
            fail_on_read: Some(2),
            exit_on: Some(GroupSignal::Terminate),
            ..Stubborn::running()
        };
        let started = tokio::time::Instant::now();
        let stopped = stop_group(&platform, 42, Leader::Owned, BRIEF).await;

        assert_eq!(stopped, GroupStop::Collected { forced: false });
        assert_eq!(started.elapsed(), GRACE_POLL * 2);
        assert_eq!(
            *platform.signals.borrow(),
            vec![GroupSignal::Terminate],
            "transient denial after terminate only observes inside grace without escalating to kill"
        );
    }

    #[tokio::test(start_paused = true)]
    async fn a_persistent_permission_denial_after_terminate_fails_closed_at_grace_without_kill() {
        use std::future::Future;
        use std::task::{Context, Poll, Waker};

        for grace in [BRIEF.grace, Duration::from_millis(7)] {
            let started = tokio::time::Instant::now();
            let platform = Stubborn {
                fail_after: Some(GroupSignal::Terminate),
                observation_deadline: Some(started + grace),
                ..Stubborn::running()
            };
            let mut stopping = Box::pin(stop_group(
                &platform,
                42,
                Leader::Owned,
                StopPlan { grace, ..BRIEF },
            ));
            let mut context = Context::from_waker(Waker::noop());
            assert!(stopping.as_mut().poll(&mut context).is_pending());
            let denied_at = GRACE_POLL + Duration::from_micros(500);
            tokio::time::advance(denied_at).await;
            assert!(
                stopping.as_mut().poll(&mut context).is_pending(),
                "denial after terminate must keep observing inside the existing grace budget"
            );
            tokio::time::advance(grace - denied_at).await;
            let Poll::Ready(unconfirmed) = stopping.as_mut().poll(&mut context) else {
                panic!(
                    "persistent denial after terminate must stop at the original grace deadline"
                );
            };
            assert_eq!(started.elapsed(), grace);
            assert_eq!(
                *platform.signals.borrow(),
                vec![GroupSignal::Terminate],
                "persistent denial after terminate must never escalate to SIGKILL"
            );
            assert!(
                matches!(
                    unconfirmed,
                    GroupStop::Unconfirmed {
                        kind: io::ErrorKind::PermissionDenied,
                        forced: false,
                        ..
                    }
                ),
                "{unconfirmed:?}"
            );
        }
    }

    #[tokio::test(start_paused = true)]
    async fn a_transient_permission_denial_after_terminate_recovering_to_lingering_members_escalates_to_kill()
     {
        let platform = Stubborn {
            fail_on_read: Some(2),
            exit_on: Some(GroupSignal::Kill),
            ..Stubborn::running()
        };
        let started = tokio::time::Instant::now();
        let stopped = stop_group(&platform, 42, Leader::Owned, BRIEF).await;

        assert_eq!(stopped, GroupStop::Collected { forced: true });
        assert_eq!(started.elapsed(), BRIEF.grace + KILL_POLL);
        assert_eq!(
            *platform.signals.borrow(),
            vec![GroupSignal::Terminate, GroupSignal::Kill],
            "recovered lingering members must still escalate to SIGKILL after grace"
        );
    }

    #[tokio::test(start_paused = true)]
    async fn a_non_permission_error_after_terminate_remains_immediate() {
        for kind in [
            io::ErrorKind::NotFound,
            io::ErrorKind::Interrupted,
            io::ErrorKind::Other,
        ] {
            let signals = RefCell::new(Vec::new());
            let running = || {
                if signals.borrow().is_empty() {
                    Ok(vec![43])
                } else {
                    Err(GroupStop::Unconfirmed {
                        kind,
                        detail: "observation failed".into(),
                        forced: false,
                    })
                }
            };
            let send = |signal| {
                signals.borrow_mut().push(signal);
                Ok(())
            };
            let started = tokio::time::Instant::now();
            let stopped = cooperated(&running, &send, BRIEF.grace, false)
                .await
                .unwrap_err();

            assert!(
                matches!(
                    stopped,
                    GroupStop::Unconfirmed {
                        kind: actual,
                        forced: false,
                        ..
                    } if actual == kind
                ),
                "{stopped:?}"
            );
            assert_eq!(started.elapsed(), GRACE_POLL);
            assert_eq!(*signals.borrow(), vec![GroupSignal::Terminate]);
        }
    }

    #[tokio::test(start_paused = true)]
    async fn suspended_cooperative_resume_sends_term_then_resume_and_escalates_to_kill() {
        let mut platform = Stubborn::running();
        platform.exit_on = Some(GroupSignal::Kill);
        let started = tokio::time::Instant::now();

        let stopped = stop_group_with_policy(
            &platform,
            42,
            Leader::Owned,
            BRIEF,
            SuspendedStopPolicy::CooperativeResume,
        )
        .await;

        assert_eq!(stopped, GroupStop::Collected { forced: true });
        assert_eq!(started.elapsed(), BRIEF.grace + KILL_POLL);
        assert_eq!(
            *platform.signals.borrow(),
            vec![
                GroupSignal::Terminate,
                GroupSignal::Resume,
                GroupSignal::Kill
            ],
            "CooperativeResume must send SIGTERM before SIGCONT and escalate to SIGKILL after grace"
        );
    }

    #[tokio::test(start_paused = true)]
    async fn suspended_force_kill_sends_only_kill_with_zero_resume_and_zero_grace() {
        let mut platform = Stubborn::running();
        platform.exit_on = Some(GroupSignal::Kill);
        let started = tokio::time::Instant::now();

        let stopped = stop_group_with_policy(
            &platform,
            42,
            Leader::Owned,
            BRIEF,
            SuspendedStopPolicy::ForceKill,
        )
        .await;

        assert_eq!(stopped, GroupStop::Collected { forced: true });
        assert_eq!(started.elapsed(), KILL_POLL);
        assert_eq!(
            *platform.signals.borrow(),
            vec![GroupSignal::Kill],
            "ForceKill must send ONLY SIGKILL (no SIGTERM, no SIGCONT)"
        );
    }

    #[test]
    fn owned_leader_signal_requires_child_alive_and_process_present() {
        let mut exited_zombie = Stubborn::running();
        exited_zombie.recorded_leader = Some(ProcessIdentity {
            pid: 42,
            started_micros: 1,
        });
        exited_zombie.leader_exit = Ok(true);
        assert!(
            !signal_verified_group(&exited_zombie, 42, Leader::Owned, GroupSignal::Suspend)
                .unwrap()
        );
        assert!(exited_zombie.signals.borrow().is_empty());

        let mut missing_process = Stubborn::running();
        missing_process.recorded_leader = None;
        missing_process.leader_exit = Ok(false);
        assert!(
            !signal_verified_group(&missing_process, 42, Leader::Owned, GroupSignal::Suspend)
                .unwrap()
        );
        assert!(missing_process.signals.borrow().is_empty());

        let mut alive = Stubborn::running();
        alive.recorded_leader = Some(ProcessIdentity {
            pid: 42,
            started_micros: 1,
        });
        alive.leader_exit = Ok(false);
        assert!(signal_verified_group(&alive, 42, Leader::Owned, GroupSignal::Suspend).unwrap());
        assert_eq!(*alive.signals.borrow(), vec![GroupSignal::Suspend]);
    }
}
