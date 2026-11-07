//! 55：真实自检的 loopback 队列阳性与合成账户目录下的 Seatbelt 阴性。

use std::os::fd::AsRawFd;
use std::panic::AssertUnwindSafe;

use futures_util::FutureExt;

use super::*;

pub(super) fn isolated_hub(dirs: &Dirs) -> SupervisorHub {
    let account_home = dirs.work.path().join("account-home");
    for protected in ["Library/Keychains", "Library/ProtectedDirs"] {
        std::fs::create_dir_all(account_home.join(protected)).unwrap();
    }
    let mut hub = dirs.hub(supervisor_program());
    hub.test_account_home(account_home);
    hub
}

pub(super) async fn capture<F: Future>(future: F) -> std::thread::Result<F::Output> {
    AssertUnwindSafe(future).catch_unwind().await
}

/// 使用 61 的只读启动记录，不另建进程注册或信号清理入口。
async fn owned_resources_ended(hub: &SupervisorHub, dirs: &Dirs) -> Result<(), String> {
    let processes = unpoisoned(&hub.test_processes())
        .clone()
        .into_iter()
        .collect::<Result<Vec<_>, _>>()?;
    if processes.is_empty() {
        return Err("the real self-check did not register a Supervisor".into());
    }
    let platform = durio_platform::current();
    let deadline = tokio::time::Instant::now() + Duration::from_secs(5);
    loop {
        let stopped = supervisors_stopped(&platform, &processes)?;
        let tmp_empty = tmp_empty(dirs)?;
        if stopped && tmp_empty {
            println!(
                "probe_fixture_complete: owned={processes:?} not_live=true tmp_empty=true extra_pid_cleanup=false"
            );
            return Ok(());
        }
        if tokio::time::Instant::now() >= deadline {
            return Err(format!(
                "owned self-check resources did not settle: stopped={stopped}, tmp_empty={tmp_empty}"
            ));
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
}

fn supervisors_stopped(
    platform: &impl Platform,
    processes: &[durio_platform::RunningProcess],
) -> Result<bool, String> {
    let mut stopped = true;
    for process in processes {
        match platform
            .running_process(process.identity.pid)
            .map_err(|error| error.to_string())?
        {
            None => {}
            Some(current) if current.identity == process.identity => stopped = false,
            Some(current) => {
                return Err(format!(
                    "owned Supervisor identity changed: {process:?} -> {current:?}"
                ));
            }
        }
    }
    Ok(stopped)
}

fn tmp_empty(dirs: &Dirs) -> Result<bool, String> {
    match std::fs::read_dir(dirs.exec_area.path().join("tmp")) {
        Ok(mut entries) => Ok(entries.next().is_none()),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(true),
        Err(error) => Err(error.to_string()),
    }
}

/// 先等待正常 Drop/close 路径并关闭接收任务，再交还业务结果供断言。
pub(super) async fn finish<T>(
    mut hub: SupervisorHub,
    dirs: &Dirs,
    observed: std::thread::Result<T>,
) -> T {
    let settled = owned_resources_ended(&hub, dirs).await;
    hub.close();
    let accepted = (&mut hub.accept).await;
    assert!(
        match accepted {
            Ok(()) => true,
            Err(error) => error.is_cancelled(),
        },
        "probe fixture INVALID: the owned accept task did not join after close"
    );
    assert!(settled.is_ok(), "probe fixture INVALID: {settled:?}");
    observed.unwrap_or_else(|panic| std::panic::resume_unwind(panic))
}

/// 只注入已完成握手并在该 fd 上可读的连接，不消费或替换产品 accept。
fn queued_connection(listener: &std::net::TcpListener) -> std::net::TcpStream {
    let address = listener.local_addr().unwrap();
    let connector = std::thread::spawn(move || {
        std::net::TcpStream::connect_timeout(&address, Duration::from_secs(2))
    });
    let connected = connector.join().unwrap().unwrap();
    assert_eq!(connected.peer_addr().unwrap(), address);
    let mut ready = libc::pollfd {
        fd: listener.as_raw_fd(),
        events: libc::POLLIN,
        revents: 0,
    };
    // SAFETY: ready 指向一个有效 pollfd；listener 在调用期间及产品 accept 前一直持有同一 fd。
    let queued = unsafe { libc::poll(&mut ready, 1, 2_000) };
    assert_eq!(queued, 1, "probe fixture INVALID: no queued connection");
    assert_ne!(ready.revents & libc::POLLIN, 0);
    println!(
        "probe_queue_ready: listener={address} peer={:?} same_owned_fd={} connector_joined=true",
        connected.local_addr().unwrap(),
        listener.as_raw_fd()
    );
    connected
}

#[tokio::test]
async fn a_queued_loopback_connection_fails_the_real_isolation_self_check() {
    let dirs = Dirs::new();
    let mut hub = isolated_hub(&dirs);
    hub.test_queued_loopback = Some(queued_connection);

    let observed = capture(async {
        let checked = hub.self_check().await;
        (checked, hub.isolation())
    })
    .await;
    let (checked, isolation) = finish(hub, &dirs, observed).await;

    assert_eq!(
        checked,
        IsolationCheck::Failed {
            detail: "边界内的命令连上了 loopback".into(),
        },
        "the real probe must reject a connection already in its own listener's queue"
    );
    assert_eq!(isolation, checked);
    assert!(!dirs.data.path().join("self-check").exists());
    assert!(!dirs.exec_area.path().join("self-check").exists());
}
