//! 以真实进程运行执行监督器，测试一端扮演宿主的控制 socket（只用合成值）。

use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::time::Duration;

use durio_platform::Platform;
use durio_protocol::PROTOCOL_VERSION;
use durio_protocol::supervisor::{
    ENV_SUPERVISOR_RUN, ENV_SUPERVISOR_SOCKET, ENV_SUPERVISOR_TOKEN, ExecExit, ExecutionGrant,
    SupervisorCommand, SupervisorFrame,
};
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader, Lines};
use tokio::net::unix::{OwnedReadHalf, OwnedWriteHalf};
use tokio::net::{UnixListener, UnixStream};

const TOKEN: &str = "synthetic-supervisor-token";

/// 覆盖率运行（cargo llvm-cov）时让监督器进程也写出覆盖数据；不影响命令环境（命令只拿 Exec 给的环境）。
fn coverage_env() -> Option<(&'static str, std::ffi::OsString)> {
    std::env::var_os("LLVM_PROFILE_FILE").map(|v| ("LLVM_PROFILE_FILE", v))
}
const CANARY: &str = "SYNTHETIC_SUPERVISOR_ENV_CANARY";

struct Host {
    _dir: tempfile::TempDir,
    /// 测试目录的真实路径：其下 `home/` 扮演用户主目录，`home/projects/work/` 是 Workspace（在 home 之下隔一层，
    /// 沿途目录的元数据要靠授权里的上级目录放行）。
    root: PathBuf,
    work: PathBuf,
    child: tokio::process::Child,
    lines: Lines<BufReader<OwnedReadHalf>>,
    write: OwnedWriteHalf,
}

/// 拉起监督器并完成握手。监督器自身环境里放一个合成 canary，验证命令不继承它。
async fn connected() -> Host {
    connected_via(&[]).await
}

/// 同 [`connected`]，但监督器本身经 `launcher` 启动（例如已在另一个 Seatbelt 边界内）。
async fn connected_via(launcher: &[&str]) -> Host {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().canonicalize().unwrap();
    let socket = root.join("s.sock");
    let listener = UnixListener::bind(&socket).unwrap();
    let work = root.join("home/projects/work");
    std::fs::create_dir_all(&work).unwrap();
    let supervisor = env!("CARGO_BIN_EXE_durio-supervisor");
    let (program, args) = match launcher {
        [] => (supervisor, &[][..]),
        [program, args @ ..] => (*program, args),
    };
    let child = tokio::process::Command::new(program)
        .args(args)
        .args((!launcher.is_empty()).then_some(supervisor))
        .env_clear()
        .env(ENV_SUPERVISOR_SOCKET, &socket)
        .env(ENV_SUPERVISOR_TOKEN, TOKEN)
        .env(ENV_SUPERVISOR_RUN, "run-1")
        .envs(coverage_env())
        .env("SUPERVISOR_OWN_VAR", CANARY)
        .stdin(Stdio::null())
        .kill_on_drop(true)
        .spawn()
        .unwrap();
    let (stream, _) = tokio::time::timeout(Duration::from_secs(10), listener.accept())
        .await
        .expect("supervisor connects")
        .unwrap();
    let (read, write) = stream.into_split();
    let mut host = Host {
        work,
        root,
        _dir: dir,
        child,
        lines: BufReader::new(read).lines(),
        write,
    };
    assert_eq!(
        host.next().await,
        SupervisorFrame::Hello {
            protocol_version: PROTOCOL_VERSION,
            run_id: "run-1".into(),
            token: TOKEN.into(),
        }
    );
    host.send(SupervisorCommand::Welcome).await;
    host
}

impl Host {
    async fn send(&mut self, command: SupervisorCommand) {
        let mut line = serde_json::to_vec(&command).unwrap();
        line.push(b'\n');
        self.write.write_all(&line).await.unwrap();
    }

    async fn next(&mut self) -> SupervisorFrame {
        let line = tokio::time::timeout(Duration::from_secs(20), self.lines.next_line())
            .await
            .expect("a frame in time")
            .unwrap()
            .expect("connection open");
        serde_json::from_str(&line).unwrap()
    }

    fn exec(&self, exec_id: u64, command: &str) -> SupervisorCommand {
        SupervisorCommand::Exec {
            exec_id,
            command: command.into(),
            cwd: self.work.to_str().unwrap().into(),
            env: vec![
                ("HOME".into(), "/synthetic/home".into()),
                ("PATH".into(), "/usr/bin:/bin".into()),
            ],
            grant: self.grant(),
        }
    }

    /// 只授予 Workspace 读写的授权；主目录是测试目录下的 `home/`。
    fn grant(&self) -> ExecutionGrant {
        ExecutionGrant {
            read_write: vec![self.work.display().to_string()],
            read_only: vec![],
            home: self.root.join("home").display().to_string(),
            denied: vec![],
            mach_services: vec![],
        }
    }

    fn exec_with(&self, exec_id: u64, command: &str, grant: ExecutionGrant) -> SupervisorCommand {
        let SupervisorCommand::Exec { cwd, env, .. } = self.exec(exec_id, command) else {
            unreachable!()
        };
        SupervisorCommand::Exec {
            exec_id,
            command: command.into(),
            cwd,
            env,
            grant,
        }
    }

    /// 执行一条命令并等它结束，返回退出与输出。
    async fn run(&mut self, command: SupervisorCommand) -> (ExecExit, String) {
        self.send(command).await;
        let SupervisorFrame::Finished { exit, output, .. } = self.next().await else {
            panic!("expected Finished");
        };
        (exit, output)
    }
}

const DENIED: &str = "Operation not permitted";

fn write_file(path: &Path, text: &str) {
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, text).unwrap();
}

async fn wait_for_file(path: &Path) -> String {
    for _ in 0..400 {
        if let Ok(text) = std::fs::read_to_string(path)
            && text.ends_with('\n')
        {
            return text.trim().to_owned();
        }
        tokio::time::sleep(Duration::from_millis(25)).await;
    }
    panic!("{} never appeared", path.display());
}

fn alive(pid: &str) -> bool {
    std::process::Command::new("/bin/kill")
        .args(["-0", pid])
        .stderr(Stdio::null())
        .status()
        .unwrap()
        .success()
}

#[tokio::test]
async fn a_command_runs_in_its_cwd_with_only_the_given_environment_and_reports_output_and_exit() {
    let mut host = connected().await;
    let exec = host.exec(1, "echo out; echo err >&2; pwd; env; exit 7");
    host.send(exec).await;

    let SupervisorFrame::Finished {
        exec_id,
        exit,
        output,
    } = host.next().await
    else {
        panic!("expected Finished");
    };
    assert_eq!((exec_id, exit), (1, ExecExit::Code { code: 7 }));
    let lines: Vec<&str> = output.lines().collect();
    assert_eq!(&lines[..3], ["out", "err", host.work.to_str().unwrap()]);
    let names: Vec<&str> = lines[3..]
        .iter()
        .filter_map(|l| l.split_once('=').map(|(name, _)| name))
        .collect();
    let mut names = names;
    names.sort_unstable();
    assert_eq!(names, ["HOME", "PATH", "PWD", "SHLVL", "_"]);
    assert!(output.contains("HOME=/synthetic/home"));
    for secret in [CANARY, TOKEN, "DURIO_SUPERVISOR"] {
        assert!(!output.contains(secret), "{secret} leaked into the command");
    }
}

#[tokio::test]
async fn a_kill_that_arrives_with_its_exec_stops_the_command_before_it_starts() {
    let mut host = connected().await;
    let marker = host.work.join("marker.txt");
    // 宿主在同一次写入里交出 Exec 与紧随其后的 Kill（评审 ST-01 的输入）。
    let mut batch = Vec::new();
    for command in [
        host.exec(1, "sleep 0.15; printf 'EXECUTED\\n' > marker.txt"),
        SupervisorCommand::Kill { exec_id: 1 },
    ] {
        batch.extend(serde_json::to_vec(&command).unwrap());
        batch.push(b'\n');
    }
    host.write.write_all(&batch).await.unwrap();

    let SupervisorFrame::StartFailed { exec_id, detail } = host.next().await else {
        panic!("a killed command does not start");
    };
    assert_eq!(exec_id, 1);
    assert!(detail.contains("终止"), "{detail}");
    tokio::time::sleep(Duration::from_millis(400)).await;
    assert!(!marker.exists(), "the command never ran");
}

#[tokio::test]
async fn kill_stops_the_whole_process_group_of_that_command() {
    let mut host = connected().await;
    let exec = host.exec(2, "sleep 30 & echo $! > bg.pid; wait");
    host.send(exec).await;
    let background = wait_for_file(&host.work.join("bg.pid")).await;

    host.send(SupervisorCommand::Kill { exec_id: 2 }).await;

    let SupervisorFrame::Finished { exec_id, exit, .. } = host.next().await else {
        panic!("expected Finished");
    };
    assert_eq!((exec_id, exit), (2, ExecExit::Signal { signal: 9 }));
    assert!(!alive(&background), "the background child is gone too");
}

/// 没有后台作业：命令结束时，它留在后台的进程随进程组一起终止。
#[tokio::test]
async fn what_a_command_leaves_running_in_the_background_ends_with_it() {
    let mut host = connected().await;

    let (exit, _) = host
        .run(host.exec(6, "sleep 30 & echo $! > bg.pid; exit 0"))
        .await;

    assert_eq!(exit, ExecExit::Code { code: 0 });
    let background = std::fs::read_to_string(host.work.join("bg.pid")).unwrap();
    for _ in 0..200 {
        if !alive(background.trim()) {
            return;
        }
        tokio::time::sleep(Duration::from_millis(25)).await;
    }
    panic!("the background child outlived its command");
}

#[tokio::test]
async fn a_command_that_cannot_start_is_reported_as_such() {
    let mut host = connected().await;
    let SupervisorCommand::Exec {
        command,
        env,
        grant,
        ..
    } = host.exec(3, "true")
    else {
        unreachable!()
    };
    host.send(SupervisorCommand::Exec {
        exec_id: 3,
        command,
        cwd: "/nonexistent/durio-workspace".into(),
        env,
        grant,
    })
    .await;

    let SupervisorFrame::StartFailed { exec_id, detail } = host.next().await else {
        panic!("expected StartFailed");
    };
    assert_eq!(exec_id, 3);
    assert!(!detail.is_empty());
}

#[tokio::test]
async fn when_the_control_connection_ends_running_commands_stop_and_the_supervisor_exits() {
    let mut host = connected().await;
    let exec = host.exec(4, "echo $$ > shell.pid; sleep 30");
    host.send(exec).await;
    let shell = wait_for_file(&host.work.join("shell.pid")).await;

    let Host {
        mut child,
        write,
        lines,
        work: _work,
        root: _root,
        _dir,
    } = host;
    drop((write, lines));

    let status = tokio::time::timeout(Duration::from_secs(10), child.wait())
        .await
        .expect("supervisor exits when the host goes away")
        .unwrap();
    assert!(status.success());
    assert!(!alive(&shell), "the running command was stopped");
}

/// macOS 上一次 killpg 会漏掉与它同时正在 fork 出来的子进程：漏网的子进程留在组里、持有输出管道。
/// 这里四个子 shell 不停派生持有管道的 `sleep 30`（随即自行终止它），控制通道结束时总有子进程正在创建。
#[tokio::test]
async fn when_the_control_connection_ends_children_forked_during_the_stop_are_stopped_too() {
    let mut host = connected().await;
    let exec = host.exec(
        5,
        "for i in 1 2 3 4; do (while :; do sleep 30 & kill $!; done) & done; echo $$ > shell.pid; wait",
    );
    host.send(exec).await;
    let group: u32 = wait_for_file(&host.work.join("shell.pid"))
        .await
        .parse()
        .unwrap();

    let Host {
        mut child,
        write,
        lines,
        work: _work,
        root: _root,
        _dir,
    } = host;
    drop((write, lines));

    let status = tokio::time::timeout(Duration::from_secs(10), child.wait())
        .await
        .expect("supervisor exits once every member of the command's group is gone")
        .unwrap();
    assert!(status.success());
    assert_group_gone(group).await;
}

/// 命令自行结束时，组里仍在不停 fork 的后台成员也要收束干净：收束时总有子进程正在创建，一次 killpg 不够。
#[tokio::test]
async fn a_command_that_ends_while_its_background_children_fork_leaves_nothing_behind() {
    let mut host = connected().await;

    let (exit, _) = host
        .run(host.exec(
            7,
            "for i in 1 2 3 4; do (while :; do sleep 30 & kill $!; done) & done; echo $$ > shell.pid; sleep 0.1",
        ))
        .await;

    assert_eq!(exit, ExecExit::Code { code: 0 });
    let group = std::fs::read_to_string(host.work.join("shell.pid")).unwrap();
    assert_group_gone(group.trim().parse().unwrap()).await;
}

/// 只有 ESRCH 证明组已消失；被终止的成员短暂停留为僵尸时探测会得到 EPERM。
async fn assert_group_gone(group: u32) {
    let platform = durio_platform::current();
    for _ in 0..200 {
        if let Ok(false) = platform.process_group_alive(group) {
            return;
        }
        tokio::time::sleep(Duration::from_millis(25)).await;
    }
    panic!("a member of the command's group outlived it");
}

#[tokio::test]
async fn a_supervisor_rejected_by_the_host_exits_without_running_anything() {
    let (_dir, mut child) = connected_rejected().await;
    let status = tokio::time::timeout(Duration::from_secs(10), child.wait())
        .await
        .expect("exits")
        .unwrap();
    assert!(!status.success());
}

async fn connected_rejected() -> (tempfile::TempDir, tokio::process::Child) {
    let dir = tempfile::tempdir().unwrap();
    let socket = dir.path().join("s.sock");
    let listener = UnixListener::bind(&socket).unwrap();
    let child = tokio::process::Command::new(env!("CARGO_BIN_EXE_durio-supervisor"))
        .env_clear()
        .env(ENV_SUPERVISOR_SOCKET, &socket)
        .env(ENV_SUPERVISOR_TOKEN, TOKEN)
        .env(ENV_SUPERVISOR_RUN, "run-1")
        .envs(coverage_env())
        .kill_on_drop(true)
        .spawn()
        .unwrap();
    let (stream, _): (UnixStream, _) =
        tokio::time::timeout(Duration::from_secs(10), listener.accept())
            .await
            .expect("supervisor connects")
            .unwrap();
    let (read, mut write) = stream.into_split();
    let mut lines = BufReader::new(read).lines();
    lines.next_line().await.unwrap();
    let mut line = serde_json::to_vec(&SupervisorCommand::Rejected {
        detail: "token mismatch".into(),
    })
    .unwrap();
    line.push(b'\n');
    write.write_all(&line).await.unwrap();
    (dir, child)
}

// —— 执行边界（票 55）：命令只经授权生成的 Seatbelt profile 运行。每个拒绝都配一个同样路径形状的阳性对照。

#[tokio::test]
async fn a_command_reads_and_writes_only_where_its_grant_allows() {
    let mut host = connected().await;
    let tools = host.root.join("tools");
    write_file(
        &tools.join("bin/greet"),
        "#!/bin/sh\necho GREETING_FROM_TOOL\n",
    );
    std::fs::set_permissions(
        tools.join("bin/greet"),
        std::os::unix::fs::PermissionsExt::from_mode(0o755),
    )
    .unwrap();
    let elsewhere = host.root.join("elsewhere/secret.txt");
    write_file(&elsewhere, "ELSEWHERE_CANARY\n");
    let unlisted = host.root.join("elsewhere/greet");
    std::fs::copy(tools.join("bin/greet"), &unlisted).unwrap();
    let forbidden = host.work.join("control");
    write_file(&forbidden.join("canary.txt"), "FORBIDDEN_CANARY\n");
    write_file(&host.work.join("own.txt"), "WORKSPACE_CANARY\n");
    let grant = ExecutionGrant {
        read_only: vec![tools.display().to_string()],
        denied: vec![forbidden.display().to_string()],
        ..host.grant()
    };
    let script = format!(
        "cat own.txt; echo made > made.txt && cat made.txt; \
         {tools}/bin/greet; echo x > {tools}/bin/planted; {unlisted}; \
         cat {elsewhere}; cat {forbidden}/canary.txt; echo x > {forbidden}/planted; exit 0",
        tools = tools.display(),
        unlisted = unlisted.display(),
        elsewhere = elsewhere.display(),
        forbidden = forbidden.display(),
    );

    let (exit, output) = host.run(host.exec_with(1, &script, grant)).await;

    assert_eq!(exit, ExecExit::Code { code: 0 });
    for allowed in ["WORKSPACE_CANARY", "made", "GREETING_FROM_TOOL"] {
        assert!(output.contains(allowed), "{allowed} missing: {output}");
    }
    for refused in ["ELSEWHERE_CANARY", "FORBIDDEN_CANARY"] {
        assert!(!output.contains(refused), "{refused} leaked: {output}");
    }
    assert_eq!(output.matches("GREETING_FROM_TOOL").count(), 1, "{output}");
    assert_eq!(output.matches(DENIED).count(), 5, "{output}");
    assert!(!tools.join("bin/planted").exists());
    assert!(!forbidden.join("planted").exists());
    assert_eq!(
        std::fs::read_to_string(host.work.join("made.txt")).unwrap(),
        "made\n"
    );
}

#[tokio::test]
async fn the_home_is_invisible_except_for_the_granted_paths_beneath_it() {
    let mut host = connected().await;
    let home = host.root.join("home");
    write_file(&home.join(".ssh/id_synthetic"), "SSH_CANARY\n");
    write_file(&home.join(".npmrc"), "NPMRC_CANARY\n");
    let script = format!(
        "ls {home}; cat {home}/.ssh/id_synthetic; cat {home}/.npmrc; test -e {home}/.npmrc && echo SEEN; \
         ls {home}/projects/work >/dev/null && echo WORK_LISTED; ls {home}/projects; exit 0",
        home = home.display()
    );

    let (_, output) = host.run(host.exec(1, &script)).await;

    assert!(output.contains("WORK_LISTED"), "{output}");
    for refused in ["SSH_CANARY", "NPMRC_CANARY", "SEEN"] {
        assert!(!output.contains(refused), "{refused} leaked: {output}");
    }
    assert_eq!(output.matches(DENIED).count(), 4, "{output}");
}

#[tokio::test]
async fn loopback_and_unix_sockets_are_refused_but_the_command_runs_on() {
    let mut host = connected().await;
    let tcp = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    tcp.set_nonblocking(true).unwrap();
    let port = tcp.local_addr().unwrap().port();
    // Workspace 内的 socket：文件规则放行，只剩网络规则可以拒绝它。
    let unix = std::os::unix::net::UnixListener::bind(host.work.join("s.sock")).unwrap();
    unix.set_nonblocking(true).unwrap();
    const UNIX_CLIENT: &str =
        r#"print IO::Socket::UNIX->new(Peer => "s.sock") ? "UNIX_CONNECTED\n" : "unix: $!\n""#;
    let script = format!(
        "exec 3<>/dev/tcp/127.0.0.1/{port}; exec 4<>/dev/tcp/localhost/{port}; \
         /usr/bin/perl -MIO::Socket::UNIX -e '{UNIX_CLIENT}'; echo AFTER"
    );

    let (_, output) = host.run(host.exec(1, &script)).await;

    assert!(output.contains("AFTER"), "{output}");
    assert!(!output.contains("UNIX_CONNECTED"), "{output}");
    for refused in [
        format!("/dev/tcp/127.0.0.1/{port}: {DENIED}"),
        format!("/dev/tcp/localhost/{port}: {DENIED}"),
        format!("unix: {DENIED}"),
    ] {
        assert!(output.contains(&refused), "{refused} missing: {output}");
    }
    assert!(
        tcp.accept().is_err(),
        "nothing reached the loopback listener"
    );
    assert!(unix.accept().is_err(), "nothing reached the unix socket");
}

#[tokio::test]
async fn a_hardlink_from_outside_the_writable_roots_is_refused_and_one_inside_is_not() {
    let mut host = connected().await;
    let tools = host.root.join("tools");
    write_file(&tools.join("lib.txt"), "TOOL_FILE\n");
    write_file(&host.work.join("a.txt"), "A\n");
    let grant = ExecutionGrant {
        read_only: vec![tools.display().to_string()],
        ..host.grant()
    };
    let control = host.work.join("control");
    write_file(&control.join("secret.txt"), "CONTROL\n");
    let grant = ExecutionGrant {
        denied: vec![control.display().to_string()],
        ..grant
    };
    let script = format!(
        "ln a.txt b.txt && echo INSIDE_LINKED; ln {}/lib.txt stolen.txt && echo OUTSIDE_LINKED; \
         ln control/secret.txt taken.txt && echo DENIED_LINKED; exit 0",
        tools.display()
    );

    let (_, output) = host.run(host.exec_with(1, &script, grant)).await;

    assert!(output.contains("INSIDE_LINKED"), "{output}");
    assert!(!output.contains("OUTSIDE_LINKED"), "{output}");
    assert!(!output.contains("DENIED_LINKED"), "{output}");
    assert!(!host.work.join("stolen.txt").exists());
    assert!(!host.work.join("taken.txt").exists());
}

#[tokio::test]
async fn the_command_cannot_read_or_signal_the_supervisor_process_or_open_a_terminal() {
    let mut host = connected().await;
    let script = "/bin/ps -E -p $PPID -o command=; kill -0 $PPID; echo signal=$?; \
                  /usr/bin/script -q /dev/null /usr/bin/true; echo pty=$?";

    let (_, output) = host.run(host.exec(1, script)).await;

    for secret in [CANARY, TOKEN] {
        assert!(!output.contains(secret), "{secret} leaked: {output}");
    }
    assert!(
        output.contains("signal=1"),
        "the supervisor cannot be signalled: {output}"
    );
    assert!(!output.contains("pty=0"), "{output}");
}

#[tokio::test]
async fn a_boundary_that_cannot_be_entered_is_reported_as_never_started() {
    // 监督器自己已在一个 Seatbelt 边界内：Seatbelt 不能嵌套，sandbox-exec 应用不了命令的 profile。
    let mut host =
        connected_via(&["/usr/bin/sandbox-exec", "-p", "(version 1)(allow default)"]).await;
    host.send(host.exec(5, "echo RAN > ran.txt")).await;

    let SupervisorFrame::StartFailed { exec_id, detail } = host.next().await else {
        panic!("a command whose boundary cannot be entered never starts");
    };
    assert_eq!(exec_id, 5);
    assert!(detail.contains("无法进入执行边界"), "{detail}");
    assert!(detail.contains("sandbox"), "the reason is kept: {detail}");
    assert!(!host.work.join("ran.txt").exists());
}
