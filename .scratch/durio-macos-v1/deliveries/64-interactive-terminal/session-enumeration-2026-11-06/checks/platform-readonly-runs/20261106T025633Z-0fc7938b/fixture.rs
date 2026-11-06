//! 独立只读API探针。返回列表只用于断言，不交给任何信号或清理入口。

use std::collections::{BTreeMap, BTreeSet};
use std::os::unix::process::CommandExt;
use std::process::{Child, Command, Stdio};

use durio_platform::Platform;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Seen {
    pid: u32,
    started_micros: u64,
    group: u32,
    session: u32,
}

fn seen(pid: u32) -> Option<Seen> {
    if pid == 0 {
        return None;
    }
    let pid_c = libc::pid_t::try_from(pid).ok()?;
    // SAFETY: 只读内核快照；缓冲是完整proc_bsdinfo，大小如实给出。
    let mut info: libc::proc_bsdinfo = unsafe { std::mem::zeroed() };
    let size = std::mem::size_of::<libc::proc_bsdinfo>() as libc::c_int;
    let filled = unsafe {
        libc::proc_pidinfo(
            pid_c,
            libc::PROC_PIDTBSDINFO,
            0,
            (&raw mut info).cast(),
            size,
        )
    };
    if filled != size || info.pbi_pid != pid || info.pbi_status == libc::SZOMB {
        return None;
    }
    // SAFETY: getsid/getpgid只读取指定正PID的内核状态；已消失时忽略它。
    let (session, group) = unsafe { (libc::getsid(pid_c), libc::getpgid(pid_c)) };
    if session <= 0 || group <= 0 {
        return None;
    }
    Some(Seen {
        pid,
        started_micros: info.pbi_start_tvsec * 1_000_000 + info.pbi_start_tvusec,
        group: group as u32,
        session: session as u32,
    })
}

fn witness() -> BTreeMap<u32, Seen> {
    // /bin/ps是独立只读参考；直接执行固定程序，不经过shell或用户配置。
    let output = Command::new("/bin/ps")
        .args(["-axo", "pid="])
        .env_clear()
        .output()
        .expect("read-only ps witness starts");
    assert!(output.status.success(), "read-only ps witness succeeds");
    let mut result = BTreeMap::new();
    for word in String::from_utf8(output.stdout).unwrap().split_whitespace() {
        if let Ok(pid) = word.parse()
            && let Some(process) = seen(pid)
        {
            result.insert(pid, process);
        }
    }
    let me = unsafe { libc::getpid() } as u32;
    assert!(result.contains_key(&me), "witness sees its own live PID");
    result
}

fn check_members(
    kind: &str,
    target: u32,
    own: u32,
    actual: Vec<u32>,
    before: BTreeMap<u32, Seen>,
    after: BTreeMap<u32, Seen>,
    belongs: impl Fn(&Seen) -> u32,
) {
    let mut stable = BTreeSet::new();
    for (&pid, value) in &before {
        if belongs(value) == target && after.get(&pid) == Some(value) {
            stable.insert(pid);
        }
    }
    let returned: BTreeSet<u32> = actual.iter().copied().collect();
    println!(
        "readonly {kind}: own={own}, target={target}, stable={stable:?}, returned={returned:?}"
    );
    assert!(
        stable.contains(&own),
        "own identity is stable across witness snapshots"
    );
    assert!(
        returned.contains(&own),
        "the returned members include the caller's live identity"
    );
    assert!(
        stable.is_subset(&returned),
        "all independently stable members are returned"
    );
    assert_eq!(returned.len(), actual.len(), "members are listed once");
    for pid in returned {
        assert!(
            pid > 0,
            "a member is a positive process identity, never PID0"
        );
        if let Some(now) = seen(pid) {
            assert_eq!(
                belongs(&now),
                target,
                "returned identity {now:?} belongs to {kind} {target}"
            );
        }
    }
}

#[test]
fn readonly_group_members_have_the_requested_identity() {
    let own = unsafe { libc::getpid() } as u32;
    let me = seen(own).expect("caller identity can be read");
    let before = witness();
    let actual = durio_platform::current()
        .process_group_members(me.group)
        .expect("query caller's process group");
    let after = witness();
    check_members("group", me.group, own, actual, before, after, |p| p.group);
}

#[test]
fn readonly_session_members_have_the_requested_identity() {
    let own = unsafe { libc::getpid() } as u32;
    let me = seen(own).expect("caller identity can be read");
    println!("readonly session query caller={me:?}");
    let before = witness();
    let actual = match durio_platform::current().session_members(me.session) {
        Ok(members) => members,
        Err(error) => {
            diagnose_session(me.session);
            panic!("query caller's session: {error:?}");
        }
    };
    let after = witness();
    check_members("session", me.session, own, actual, before, after, |p| {
        p.session
    });
}

fn diagnose_session(session: u32) {
    // 只读诊断：固定大缓冲，初值-7使真实PID0与未写入槽可区分；不发任何信号。
    let mut pids: Vec<libc::pid_t> = vec![-7; 65_536];
    let bytes = (pids.len() * std::mem::size_of::<libc::pid_t>()) as libc::c_int;
    let filled = unsafe { libc::proc_listpids(1, 0, pids.as_mut_ptr().cast(), bytes) };
    if filled < 0 {
        println!(
            "readonly diagnosis proc_listpids error={:?}",
            std::io::Error::last_os_error()
        );
        return;
    }
    let count = (filled as usize / std::mem::size_of::<libc::pid_t>()).min(pids.len());
    let prefix = &pids[..count];
    let zeros: Vec<usize> = prefix
        .iter()
        .enumerate()
        .filter_map(|(i, pid)| (*pid == 0).then_some(i))
        .collect();
    println!(
        "readonly diagnosis filled_bytes={filled}, requested={bytes}, entries={count}, zero_positions={zeros:?}, unwritten_prefix={}",
        prefix.contains(&-7)
    );
    println!("readonly diagnosis proc_all_prefix={prefix:?}");
    for &pid in prefix {
        if pid >= 0 && unsafe { libc::getsid(pid) } == session as libc::pid_t {
            println!(
                "readonly diagnosis selected_pid={pid}, getsid={}, product_running={:?}",
                unsafe { libc::getsid(pid) },
                durio_platform::current().running_process(pid as u32)
            );
        }
    }
}

struct FiniteChild(Child);

impl Drop for FiniteChild {
    fn drop(&mut self) {
        // 仅等待自己创建的有限寿命child；绝不依据被测列表发送信号或清理。
        let _ = self.0.wait();
    }
}

#[test]
fn readonly_a_separate_child_session_lists_its_member() {
    let caller = seen(unsafe { libc::getpid() } as u32).expect("caller identity can be read");
    let mut command = Command::new("/bin/sleep");
    command
        .arg("3")
        .env_clear()
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    // SAFETY: 子进程exec前只调用async-signal-safe的setsid，不访问共享状态。
    unsafe {
        command.pre_exec(|| {
            if libc::setsid() < 0 {
                Err(std::io::Error::last_os_error())
            } else {
                Ok(())
            }
        });
    }
    let mut child = FiniteChild(
        command
            .spawn()
            .expect("finite child starts in its own session"),
    );
    let pid = child.0.id();
    let before = seen(pid).expect("known child identity can be read");
    assert_eq!(before.group, pid, "child leads its own process group");
    assert_eq!(before.session, pid, "child leads its own session");
    assert_ne!(
        before.session, caller.session,
        "caller remains outside child session"
    );
    let actual = durio_platform::current()
        .session_members(before.session)
        .expect("parent queries a separate finite child session");
    let after = seen(pid).expect("finite child is still live after the read-only query");
    println!(
        "readonly separate-session caller={caller:?}, child_before={before:?}, child_after={after:?}, returned={actual:?}"
    );
    assert_eq!(
        before, after,
        "child identity remains stable across the query"
    );
    assert_eq!(
        actual,
        vec![pid],
        "separate child session has only the known child"
    );
    let status = child.0.wait().expect("known finite child exits normally");
    assert!(
        status.success(),
        "child sleep ends normally without any cleanup signal"
    );
    println!("readonly separate-session known_child={pid}, normal_wait={status:?}");
}

#[test]
fn readonly_an_absent_process_group_has_no_members() {
    let absent = libc::pid_t::MAX as u32;
    let before = witness();
    assert!(
        before.values().all(|p| p.group != absent),
        "fixture group is absent before query"
    );
    let actual = durio_platform::current()
        .process_group_members(absent)
        .expect("an absent group is an empty list, not a query error");
    let after = witness();
    assert!(
        after.values().all(|p| p.group != absent),
        "fixture group is absent after query"
    );
    println!("readonly absent group={absent}, returned={actual:?}");
    assert!(actual.is_empty(), "the absent group has no members");
}

#[test]
fn readonly_all_readable_sessions_include_their_stable_members() {
    let before = witness();
    let sessions: BTreeSet<u32> = before.values().map(|p| p.session).collect();
    let queried: Vec<_> = sessions.into_iter().map(|session| {
        (session, durio_platform::current().session_members(session))
    }).collect();
    let after = witness();
    let mut checked = 0;
    for (session, actual) in queried {
        // 权限失败仍是失败事实，不把它变成“空”；只对可读 session 核对稳定成员完整性。
        let Ok(actual) = actual else { continue };
        checked += 1;
        for (&pid, process) in &before {
            if process.session == session && after.get(&pid) == Some(process) {
                assert!(actual.contains(&pid), "readable session {session} omitted stable {process:?}: {actual:?}");
            }
        }
    }
    assert!(checked > 0, "at least the caller's session can be checked");
}

#[test]
fn readonly_the_kernel_init_group_retains_its_positive_leader() {
    let group = || {
        let out = Command::new("/bin/ps").args(["-p", "1", "-o", "pgid="]).env_clear().output().unwrap();
        assert!(out.status.success());
        String::from_utf8(out.stdout).unwrap().trim().parse::<u32>().unwrap()
    };
    let init_group = group();
    assert!(init_group > 0);
    let actual = durio_platform::current().process_group_members(init_group).unwrap();
    assert_eq!(group(), init_group, "init stays in the independently observed group");
    assert!(actual.contains(&1), "PID 1 is a positive process member: {actual:?}");
}
