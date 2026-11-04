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
    Unconfirmed { kind: io::ErrorKind, detail: String },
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
    match stop_within(platform, group, leader, plan).await {
        Ok(stopped) | Err(stopped) => stopped,
    }
}

/// 收束一个会话（票 64）：交互 shell 的作业控制把作业放进各自的进程组，组长的进程组收束之后它们仍可能在运行。
/// 会话里仍有运行中的进程时，先请它们协作退出（宽限期为零时不请求），期满再反复强制终止，直到会话里没有运行中的
/// 进程或 `kill_wait` 到期。只向此刻仍列在该会话里的进程发信号；成员无法查看时无法确认。再次 `setsid` 脱离会话的
/// 进程不在范围内。
pub async fn stop_session(platform: &impl Platform, session: u32, plan: StopPlan) -> GroupStop {
    match session_within(platform, session, plan).await {
        Ok(stopped) | Err(stopped) => stopped,
    }
}

async fn session_within(
    platform: &impl Platform,
    session: u32,
    plan: StopPlan,
) -> Result<GroupStop, GroupStop> {
    let running = || session_running(platform, session);
    let send = |signal| signal_session(platform, session, signal);
    stopped_within(&running, &send, plan).await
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
) -> Result<GroupStop, GroupStop> {
    let running = || running_or_unconfirmed(platform, group);
    let send = |what| signal(platform, group, leader, what);
    stopped_within(&running, &send, plan).await
}

/// 收束一个范围（进程组或会话）：`running` 列出此刻运行中的成员，`send` 向它们发信号。
async fn stopped_within(
    running: &impl Fn() -> Result<Vec<u32>, GroupStop>,
    send: &impl Fn(GroupSignal) -> Result<(), GroupStop>,
    plan: StopPlan,
) -> Result<GroupStop, GroupStop> {
    if running()?.is_empty() || cooperated(running, send, plan.grace).await? {
        return Ok(GroupStop::Collected { forced: false });
    }
    forced(running, send, plan.kill_wait).await
}

/// 请成员协作退出，宽限期内已没有运行中的成员即为 true。没有宽限期时不请求（例如命令已自行结束、残留的成员
/// 不再等待），直接强制终止。
async fn cooperated(
    running: &impl Fn() -> Result<Vec<u32>, GroupStop>,
    send: &impl Fn(GroupSignal) -> Result<(), GroupStop>,
    grace: Duration,
) -> Result<bool, GroupStop> {
    if grace.is_zero() {
        return Ok(false);
    }
    send(GroupSignal::Terminate)?;
    let grace_ends = tokio::time::Instant::now() + grace;
    while tokio::time::Instant::now() < grace_ends {
        tokio::time::sleep(GRACE_POLL).await;
        if running()?.is_empty() {
            return Ok(true);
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
    loop {
        let running = running()?;
        if running.is_empty() {
            return Ok(GroupStop::Collected { forced: true });
        }
        if tokio::time::Instant::now() >= kill_ends {
            return Ok(GroupStop::Lingering(running));
        }
        send(GroupSignal::Kill)?;
        tokio::time::sleep(KILL_POLL).await;
    }
}

/// 组里此刻运行中的成员（已退出、尚未回收的不算；已转到别的组的不算）。只观察，不发信号。
///
/// 列出成员之后才出现的子进程（父进程正在 fork 时躲过了信号，之后父进程才退出）不在列表里：列表里没有运行中的
/// 成员时再以 killpg(0) 确认，仍有存活成员能收到信号就重新列出（只剩尚未回收的已退出成员时为 EPERM，组已消失为
/// ESRCH，都不算存活）。
pub fn running_members(platform: &impl Platform, group: u32) -> io::Result<Vec<u32>> {
    let running = listed_running(platform, group)?;
    if !running.is_empty() || !matches!(platform.process_group_alive(group), Ok(true)) {
        return Ok(running);
    }
    listed_running(platform, group)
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
    }
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;
    use std::path::{Path, PathBuf};

    use super::*;
    use crate::{AccessFailure, ExitCause, Identified, RunningProcess, SystemLocation};

    /// 组里一个成员永远在运行（例如无权终止它），或无法查看：只记录发出的信号。`hidden` 次列出成员时它还不在
    /// 列表里（父进程 fork 时躲过信号、列出之后才出现的子进程）。
    struct Stubborn {
        member: io::Result<Option<RunningProcess>>,
        signals: RefCell<Vec<GroupSignal>>,
        hidden: std::cell::Cell<u32>,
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
            }
        }
    }

    impl Platform for Stubborn {
        fn signal_process_group(&self, _leader: u32, signal: GroupSignal) -> io::Result<bool> {
            self.signals.borrow_mut().push(signal);
            Ok(true)
        }
        fn running_process(&self, _pid: u32) -> io::Result<Option<RunningProcess>> {
            match &self.member {
                Ok(member) => Ok(*member),
                Err(e) => Err(io::Error::from(e.kind())),
            }
        }
        fn process_group_members(&self, _group: u32) -> io::Result<Vec<u32>> {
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
            Ok(matches!(&self.member, Ok(Some(m)) if m.group == 42))
        }
        fn exit_cause(&self, _: std::process::ExitStatus) -> ExitCause {
            unreachable!()
        }
        fn child_exited(&self, _: u32) -> io::Result<bool> {
            unreachable!()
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
}
