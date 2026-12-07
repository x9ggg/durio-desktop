//! 以真实进程运行执行监督器，测试一端扮演宿主的控制 socket（只用合成值）。

use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::time::Duration;

use durio_platform::Platform;
use durio_protocol::PROTOCOL_VERSION;
use durio_protocol::supervisor::{
    ENV_SUPERVISOR_RUN, ENV_SUPERVISOR_SOCKET, ENV_SUPERVISOR_TOKEN, ExecExit, ExecutionGrant,
    ProcessCollection, SupervisorCommand, SupervisorFrame,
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
    connected_scoped(launcher, true).await
}

async fn connected_scoped(launcher: &[&str], kill_on_drop: bool) -> Host {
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
        .kill_on_drop(kill_on_drop)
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
        host.next_frame().await,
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

    async fn next_frame(&mut self) -> SupervisorFrame {
        let line = tokio::time::timeout(Duration::from_secs(20), self.lines.next_line())
            .await
            .expect("a frame in time")
            .unwrap()
            .expect("connection open");
        serde_json::from_str(&line).unwrap()
    }

    /// 下一个结果帧（跳过命令启动的身份帧）。
    async fn next(&mut self) -> SupervisorFrame {
        loop {
            match self.next_frame().await {
                SupervisorFrame::Started { .. } => {}
                frame => return frame,
            }
        }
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
            listen: vec![],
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
    /// 宿主离开：关闭控制连接，等监督器收束命令后退出。
    async fn hang_up(self) -> std::process::ExitStatus {
        let Host {
            mut child,
            write,
            lines,
            ..
        } = self;
        drop((write, lines));
        tokio::time::timeout(Duration::from_secs(10), child.wait())
            .await
            .expect("supervisor exits once every member of the command's group is gone")
            .unwrap()
    }

    /// 执行一条命令，等它写出 `ready`（返回其内容）后请它在 `grace_ms` 内停止。
    async fn stop_once_ready(
        &mut self,
        exec_id: u64,
        command: &str,
        ready: &str,
        grace_ms: u64,
    ) -> String {
        self.send(self.exec(exec_id, command)).await;
        let text = wait_for_file(&self.work.join(ready)).await;
        self.send(SupervisorCommand::Stop {
            exec_id,
            grace_ms,
            force_if_suspended: false,
        })
        .await;
        text
    }

    async fn run(&mut self, command: SupervisorCommand) -> (ExecExit, String) {
        let (exit, output, _) = self.run_collected(command).await;
        (exit, output)
    }

    /// 同 [`Host::run`]，另返回收束结果。
    async fn run_collected(
        &mut self,
        command: SupervisorCommand,
    ) -> (ExecExit, String, ProcessCollection) {
        self.send(command).await;
        self.finished().await
    }

    async fn finished(&mut self) -> (ExecExit, String, ProcessCollection) {
        let SupervisorFrame::Finished {
            exit,
            output,
            collection,
            ..
        } = self.next().await
        else {
            panic!("expected Finished");
        };
        let exit = exit.unwrap_or_else(|| panic!("the leader exited; collection: {collection:?}"));
        (exit, output, collection)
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

/// 进程限时内消失。收到终止信号的进程先在内核里退出（`ps` 状态 E）、再等 launchd 回收，期间仍能收到 `kill -0`；
/// 负载下这段时间可以很长，所以等它消失，而不是在收束结果到达的那一刻取样。
async fn gone(pid: &str) -> bool {
    for _ in 0..200 {
        if !alive(pid) {
            return true;
        }
        tokio::time::sleep(Duration::from_millis(25)).await;
    }
    false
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
        collection,
    } = host.next().await
    else {
        panic!("expected Finished");
    };
    assert_eq!((exec_id, exit), (1, Some(ExecExit::Code { code: 7 })));
    assert_eq!(collection, ProcessCollection::Collected { forced: false });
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
        SupervisorCommand::Stop {
            exec_id: 1,
            grace_ms: 2000,
            force_if_suspended: false,
        },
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
async fn a_stop_reaches_the_whole_process_group_of_that_command_and_asks_it_to_exit_first() {
    let mut host = connected().await;
    let background = host
        .stop_once_ready(2, "sleep 30 & echo $! > bg.pid; wait", "bg.pid", 2000)
        .await;

    let (exit, _, collection) = host.finished().await;
    assert_eq!(
        exit,
        ExecExit::Signal { signal: 15 },
        "terminated, not killed"
    );
    assert_eq!(collection, ProcessCollection::Collected { forced: false });
    assert!(gone(&background).await, "the background child is gone too");
}

/// 票 59：命令进程启动即回报组长与启动时刻，宿主据此在控制通道断开后仍能核对它的进程组。
#[tokio::test]
async fn a_started_command_reports_its_leader_and_start_before_its_result() {
    let mut host = connected().await;
    host.send(host.exec(8, "echo $$ > shell.pid; exit 4")).await;

    let SupervisorFrame::Started {
        exec_id,
        leader,
        started_micros,
    } = host.next_frame().await
    else {
        panic!("the start is reported first");
    };
    let (exit, _, collection) = host.finished().await;

    assert_eq!(exec_id, 8);
    let shell = std::fs::read_to_string(host.work.join("shell.pid")).unwrap();
    assert_eq!(
        leader.to_string(),
        shell.trim(),
        "the leader is the command's shell"
    );
    assert!(started_micros.is_some_and(|t| t > 0), "{started_micros:?}");
    assert_eq!(exit, ExecExit::Code { code: 4 });
    assert_eq!(collection, ProcessCollection::Collected { forced: false });
}

/// 票 59：协作退出——命令在宽限期内响应停止自行退出，保留它的真实退出与输出，不再强制终止。
#[tokio::test]
async fn a_command_that_exits_on_the_stop_within_the_grace_keeps_its_own_exit() {
    let mut host = connected().await;
    host.stop_once_ready(
        9,
        "trap 'echo TERMINATED; exit 5' TERM; echo $$ > shell.pid; while :; do sleep 0.05; done",
        "shell.pid",
        5000,
    )
    .await;

    let (exit, output, collection) = host.finished().await;
    assert_eq!(exit, ExecExit::Code { code: 5 });
    assert!(output.contains("TERMINATED"), "{output}");
    assert_eq!(collection, ProcessCollection::Collected { forced: false });
}

/// 组长响应停止、正在退出时，组里已没有运行中的成员，但内核要等它的内存回收完才把退出交给 waitid：
/// 回报的仍是它的实际退出，不是“未退出”。组长持有数百 MB 已写入的内存，回收用时长于收束的探测间隔。
#[tokio::test]
async fn a_leader_still_exiting_when_its_group_is_empty_reports_its_real_exit() {
    let mut host = connected().await;
    host.stop_once_ready(
        11,
        r#"exec /usr/bin/perl -e '$x = "a" x 600_000_000; open F, ">held"; print F "1\n"; close F; sleep 30'"#,
        "held",
        5000,
    )
    .await;

    let (exit, _, collection) = host.finished().await;
    assert_eq!(exit, ExecExit::Signal { signal: 15 });
    assert_eq!(collection, ProcessCollection::Collected { forced: false });
    assert!(host.hang_up().await.success());
}

/// 票 59：组长响应停止退出后，忽略 SIGTERM 的后台 writer 在宽限期满后被强制终止；在此之前组长保持未回收
/// （僵尸），组号不会被复用，强制终止不会落到无关进程上。
#[tokio::test]
async fn a_background_writer_that_ignores_the_stop_is_killed_after_the_grace_while_the_leader_is_held()
 {
    let mut host = connected().await;
    let exec = host.exec(
        10,
        "(trap '' TERM; while :; do echo x >> writer.log; sleep 0.02; done) & echo $! > writer.pid; \
         echo $$ > shell.pid; wait",
    );
    host.send(exec).await;
    let shell = wait_for_file(&host.work.join("shell.pid")).await;
    let writer = wait_for_file(&host.work.join("writer.pid")).await;
    // writer 写出第一行时已在忽略 SIGTERM（trap 在循环之前）；只看到 pid 时它可能还没运行到 trap。
    wait_for_file(&host.work.join("writer.log")).await;

    host.send(SupervisorCommand::Stop {
        exec_id: 10,
        grace_ms: 1500,
        force_if_suspended: false,
    })
    .await;
    tokio::time::sleep(Duration::from_millis(500)).await;
    let leader_during_grace = process_state(&shell);
    let writer_during_grace = alive(&writer);

    let (exit, _, collection) = host.finished().await;
    assert!(
        leader_during_grace.contains('Z'),
        "the leader exited on the stop but is not reaped yet: {leader_during_grace:?}"
    );
    assert!(writer_during_grace, "the writer ignored the stop");
    assert_eq!(exit, ExecExit::Signal { signal: 15 });
    assert_eq!(collection, ProcessCollection::Collected { forced: true });
    assert!(gone(&writer).await, "the writer was killed after the grace");
    let written = std::fs::read_to_string(host.work.join("writer.log")).unwrap();
    tokio::time::sleep(Duration::from_millis(200)).await;
    assert_eq!(
        std::fs::read_to_string(host.work.join("writer.log")).unwrap(),
        written,
        "nothing writes any more"
    );
}

fn process_state(pid: &str) -> String {
    let out = std::process::Command::new("/bin/ps")
        .args(["-o", "stat=", "-p", pid])
        .output()
        .unwrap();
    String::from_utf8_lossy(&out.stdout).trim().to_owned()
}

/// 没有后台作业：命令结束时，它留在后台的进程随进程组一起终止。
#[tokio::test]
async fn what_a_command_leaves_running_in_the_background_ends_with_it() {
    let mut host = connected().await;

    let (exit, _, collection) = host
        .run_collected(host.exec(6, "sleep 30 & echo $! > bg.pid; exit 0"))
        .await;

    assert_eq!(exit, ExecExit::Code { code: 0 });
    assert_eq!(
        collection,
        ProcessCollection::Collected { forced: true },
        "what was left behind was stopped by force"
    );
    let background = std::fs::read_to_string(host.work.join("bg.pid")).unwrap();
    assert!(
        gone(background.trim()).await,
        "the background child outlived its command"
    );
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

    assert!(host.hang_up().await.success());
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

    assert!(host.hang_up().await.success());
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
    // 新写出的可执行文件第一次 exec 要等系统登记它的来源（syspolicyd），新文件多时可达十几秒，与边界无关：
    // 先在边界外各执行一次，下面只看边界放行与拒绝什么。
    for fresh in [tools.join("bin/greet"), unlisted.clone()] {
        let warmed = std::process::Command::new(&fresh).output().unwrap();
        assert!(warmed.status.success(), "{}", fresh.display());
    }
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

// ---- 交互进程（票 64）----

use durio_protocol::supervisor::{OutputStream, TermSize};

/// 交互进程到目前为止的输出（按来源）与结局。
#[derive(Default)]
struct Streamed {
    stdout: Vec<u8>,
    stderr: Vec<u8>,
    terminal: Vec<u8>,
    /// 出现过的来源，按第一次出现的顺序。
    streams: Vec<OutputStream>,
}

impl Streamed {
    fn text(bytes: &[u8]) -> String {
        String::from_utf8_lossy(bytes).into_owned()
    }

    fn push(&mut self, stream: OutputStream, data: Vec<u8>) {
        if !self.streams.contains(&stream) {
            self.streams.push(stream);
        }
        match stream {
            OutputStream::Stdout => self.stdout.extend(data),
            OutputStream::Stderr => self.stderr.extend(data),
            OutputStream::Terminal => self.terminal.extend(data),
        }
    }
}

impl Host {
    fn spawn(&self, exec_id: u64, command: &str, terminal: Option<TermSize>) -> SupervisorCommand {
        let SupervisorCommand::Exec {
            cwd, env, grant, ..
        } = self.exec(exec_id, command)
        else {
            unreachable!()
        };
        SupervisorCommand::Spawn {
            exec_id,
            command: durio_protocol::supervisor::ProcessCommand::Shell {
                script: command.into(),
            },
            cwd,
            env,
            grant,
            terminal,
        }
    }

    /// 收该交互进程的输出，直到 `until` 对已收到的输出成立；进程先结束即失败。
    async fn output_until(&mut self, streamed: &mut Streamed, until: impl Fn(&Streamed) -> bool) {
        while !until(streamed) {
            match self.next_frame().await {
                SupervisorFrame::Output { stream, data, .. } => streamed.push(stream, data),
                SupervisorFrame::Started { .. } => {}
                other => panic!(
                    "expected more output, got {other:?}; so far {:?} / {:?}",
                    Streamed::text(&streamed.terminal),
                    Streamed::text(&streamed.stdout)
                ),
            }
        }
    }

    /// 收完输出直到交互进程结束；返回其退出与收束结果。
    async fn exited(&mut self, streamed: &mut Streamed) -> (Option<ExecExit>, ProcessCollection) {
        loop {
            match self.next_frame().await {
                SupervisorFrame::Output { stream, data, .. } => streamed.push(stream, data),
                SupervisorFrame::Started { .. } => {}
                SupervisorFrame::Exited {
                    exit, collection, ..
                } => return (exit, collection),
                other => panic!("expected Exited, got {other:?}"),
            }
        }
    }

    async fn leader_of_next_start(&mut self) -> u32 {
        match self.next_frame().await {
            SupervisorFrame::Started { leader, .. } => leader,
            other => panic!("expected Started, got {other:?}"),
        }
    }
}

const SIZE: TermSize = TermSize { rows: 24, cols: 80 };

/// 有限命令 scope 的监督器身份；失败时只 TERM 自己拉起且身份仍相同的正 PID，不使用 Child::kill 或组信号。
struct FiniteOwner(durio_platform::ProcessIdentity);

impl FiniteOwner {
    fn of(host: &Host) -> Self {
        let pid = host.child.id().unwrap();
        let process = durio_platform::current()
            .running_process(pid)
            .unwrap()
            .unwrap();
        assert_eq!(process.identity.pid, pid);
        Self(process.identity)
    }
}

impl Drop for FiniteOwner {
    fn drop(&mut self) {
        let platform = durio_platform::current();
        if platform
            .running_process(self.0.pid)
            .is_ok_and(|p| p.is_some_and(|p| p.identity == self.0))
        {
            let _ = platform.signal_process(self.0.pid, durio_platform::GroupSignal::Terminate);
        }
    }
}

async fn finite_exited(
    host: &mut Host,
    out: &mut Streamed,
) -> (Option<ExecExit>, ProcessCollection) {
    loop {
        match host.next_frame().await {
            SupervisorFrame::Output { stream, data, .. } => {
                assert!(
                    !data.is_empty(),
                    "EOF ends a stream rather than producing empty output frames"
                );
                out.push(stream, data);
            }
            SupervisorFrame::Exited {
                exit, collection, ..
            } => return (exit, collection),
            SupervisorFrame::Started { .. } => {}
            other => panic!("finite command must retain its real result: {other:?}"),
        }
    }
}

#[tokio::test]
async fn finite_interactive_input_and_output_keep_their_bytes_and_real_end() {
    let mut host = connected_scoped(&[], false).await;
    let _owner = FiniteOwner::of(&host);
    for (exec_id, terminal) in [(81, None), (82, Some(SIZE))] {
        let script = "read -r -t 2 first; printf 'FIRST:%s\\n' \"$first\"; \
                      read -r -t 2 second; printf 'SECOND:%s\\n' \"$second\"; exit 4";
        host.send(host.spawn(exec_id, script, terminal)).await;
        host.send(SupervisorCommand::Input {
            exec_id,
            data: b"one\n".to_vec(),
            close: false,
        })
        .await;
        let mut out = Streamed::default();
        host.output_until(&mut out, |o| {
            Streamed::text(if terminal.is_some() {
                &o.terminal
            } else {
                &o.stdout
            })
            .contains("FIRST:one")
        })
        .await;
        host.send(SupervisorCommand::Input {
            exec_id,
            data: b"two\n".to_vec(),
            close: true,
        })
        .await;
        let (exit, collection) = finite_exited(&mut host, &mut out).await;
        let text = Streamed::text(if terminal.is_some() {
            &out.terminal
        } else {
            &out.stdout
        });
        assert!(
            text.contains("SECOND:two"),
            "both inputs reach the finite command: {text}"
        );
        assert_eq!(exit, Some(ExecExit::Code { code: 4 }));
        assert_eq!(collection, ProcessCollection::Collected { forced: false });
    }
    assert!(host.hang_up().await.success());
}

#[tokio::test]
async fn finite_interactive_boundary_failure_is_never_reported_as_an_executed_command() {
    let mut host = connected_scoped(
        &["/usr/bin/sandbox-exec", "-p", "(version 1)(allow default)"],
        false,
    )
    .await;
    let _owner = FiniteOwner::of(&host);
    for (exec_id, terminal) in [(83, None), (84, Some(SIZE))] {
        host.send(host.spawn(exec_id, "printf forbidden > ran.txt", terminal))
            .await;
        loop {
            match host.next_frame().await {
                SupervisorFrame::StartFailed { detail, .. } => {
                    assert!(detail.contains("无法进入执行边界"), "{detail}");
                    break;
                }
                SupervisorFrame::Output { data, .. } => {
                    assert!(
                        !data.is_empty(),
                        "EOF ends a failed-boundary stream without empty frames"
                    );
                }
                SupervisorFrame::Started { .. } => {}
                other => panic!("a failed boundary must be reported before execution: {other:?}"),
            }
        }
    }
    assert!(!host.work.join("ran.txt").exists());
    assert!(host.hang_up().await.success());
}

#[tokio::test]
async fn a_terminal_process_gets_a_terminal_of_the_given_size_follows_a_resize_and_reads_input() {
    let mut host = connected().await;
    let script = "test -t 0 && test -t 1 && echo IS_A_TTY; stty size; read line; stty size; \
                  echo \"GOT:$line\"";
    host.send(host.spawn(1, script, Some(SIZE))).await;
    let mut out = Streamed::default();

    // 读之前的输出已经到达：输出是流式的，不等进程结束。
    host.output_until(&mut out, |o| Streamed::text(&o.terminal).contains("24 80"))
        .await;
    host.send(SupervisorCommand::Resize {
        exec_id: 1,
        size: TermSize {
            rows: 30,
            cols: 100,
        },
    })
    .await;
    host.send(SupervisorCommand::Input {
        exec_id: 1,
        data: b"hello\r".to_vec(),
        close: false,
    })
    .await;
    let (exit, collection) = host.exited(&mut out).await;

    let text = Streamed::text(&out.terminal);
    assert!(text.contains("IS_A_TTY"), "{text}");
    assert!(
        text.contains("30 100"),
        "the resize reached the terminal: {text}"
    );
    assert!(text.contains("GOT:hello"), "{text}");
    assert_eq!(
        out.streams,
        vec![OutputStream::Terminal],
        "one byte stream, not split"
    );
    assert_eq!(exit, Some(ExecExit::Code { code: 0 }));
    assert_eq!(collection, ProcessCollection::Collected { forced: false });
    // 让监督器正常退出（覆盖率运行时它才写出覆盖数据）。
    assert!(host.hang_up().await.success());
}

#[tokio::test]
async fn without_a_terminal_stdout_and_stderr_stay_apart_and_input_can_be_closed() {
    let mut host = connected().await;
    let script = "echo out; echo err >&2; cat; test -t 0 || echo NOT_A_TTY";
    host.send(host.spawn(2, script, None)).await;
    let mut out = Streamed::default();
    host.output_until(&mut out, |o| !o.stdout.is_empty() && !o.stderr.is_empty())
        .await;

    host.send(SupervisorCommand::Input {
        exec_id: 2,
        data: b"typed\n".to_vec(),
        close: true,
    })
    .await;
    let (exit, _) = host.exited(&mut out).await;

    assert_eq!(Streamed::text(&out.stdout), "out\ntyped\nNOT_A_TTY\n");
    assert_eq!(Streamed::text(&out.stderr), "err\n");
    assert!(out.terminal.is_empty());
    assert_eq!(exit, Some(ExecExit::Code { code: 0 }));
    // 让监督器正常退出（覆盖率运行时它才写出覆盖数据）。
    assert!(host.hang_up().await.success());
}

#[tokio::test]
async fn an_interactive_process_keeps_its_real_nonzero_exit_or_signal() {
    let mut host = connected().await;
    for (exec_id, terminal) in [(3, None), (4, Some(SIZE))] {
        host.send(host.spawn(exec_id, "echo bye; exit 3", terminal))
            .await;
        let (exit, _) = host.exited(&mut Streamed::default()).await;
        assert_eq!(exit, Some(ExecExit::Code { code: 3 }), "{terminal:?}");
    }
    for (exec_id, terminal) in [(5, None), (6, Some(SIZE))] {
        host.send(host.spawn(exec_id, "kill -USR1 $$", terminal))
            .await;
        let (exit, _) = host.exited(&mut Streamed::default()).await;
        assert_eq!(exit, Some(ExecExit::Signal { signal: 30 }), "{terminal:?}");
    }
    // 让监督器正常退出（覆盖率运行时它才写出覆盖数据）。
    assert!(host.hang_up().await.success());
}

#[tokio::test]
async fn a_stop_ends_an_interactive_process_and_its_whole_group() {
    let mut host = connected().await;
    let marker = host.work.join("child.pid");
    let script = format!(
        "sleep 60 & echo $! > {}; echo READY; wait",
        marker.display()
    );
    host.send(host.spawn(7, &script, Some(SIZE))).await;
    let leader = host.leader_of_next_start().await;
    let mut out = Streamed::default();
    host.output_until(&mut out, |o| Streamed::text(&o.terminal).contains("READY"))
        .await;
    let child = wait_for_file(&marker).await;

    host.send(SupervisorCommand::Stop {
        exec_id: 7,
        grace_ms: 200,
        force_if_suspended: false,
    })
    .await;
    let (exit, collection) = host.exited(&mut out).await;

    assert_eq!(exit, Some(ExecExit::Signal { signal: 15 }));
    assert!(
        matches!(collection, ProcessCollection::Collected { .. }),
        "{collection:?}"
    );
    assert!(!alive(&child), "the background child went with the group");
    assert_group_gone(leader).await;
    // 让监督器正常退出（覆盖率运行时它才写出覆盖数据）。
    assert!(host.hang_up().await.success());
}

#[tokio::test]
async fn an_interactive_process_runs_inside_the_same_boundary_and_cannot_open_another_terminal() {
    let mut host = connected().await;
    let outside = host.root.join("outside.txt");
    let script = format!(
        "env; echo x > {}; /usr/bin/script -q /dev/null /usr/bin/true; echo pty=$?",
        outside.display()
    );
    host.send(host.spawn(8, &script, Some(SIZE))).await;
    let mut out = Streamed::default();
    host.exited(&mut out).await;

    let text = Streamed::text(&out.terminal);
    assert!(text.contains(DENIED), "{text}");
    assert!(!outside.exists());
    assert!(!text.contains("pty=0"), "{text}");
    for secret in [CANARY, TOKEN] {
        assert!(!text.contains(secret), "{secret} leaked: {text}");
    }
    // 让监督器正常退出（覆盖率运行时它才写出覆盖数据）。
    assert!(host.hang_up().await.success());
}

#[tokio::test]
async fn an_interactive_process_whose_boundary_cannot_be_entered_never_starts() {
    let mut host =
        connected_via(&["/usr/bin/sandbox-exec", "-p", "(version 1)(allow default)"]).await;
    for (exec_id, terminal) in [(9, None), (10, Some(SIZE))] {
        host.send(host.spawn(exec_id, "echo RAN > ran.txt", terminal))
            .await;
        let detail = loop {
            match host.next_frame().await {
                SupervisorFrame::StartFailed { detail, .. } => break detail,
                SupervisorFrame::Output { .. } | SupervisorFrame::Started { .. } => {}
                other => panic!("{other:?}"),
            }
        };
        assert!(detail.contains("无法进入执行边界"), "{detail}");
    }
    assert!(!host.work.join("ran.txt").exists());
    // 让监督器正常退出（覆盖率运行时它才写出覆盖数据）。
    assert!(host.hang_up().await.success());
}

#[tokio::test]
async fn a_terminal_process_knows_its_terminal_name_and_can_use_dev_tty() {
    let mut host = connected().await;
    let script = "tty; echo TTY_RC=$?; exec 9<>/dev/tty && echo DEVTTY_OK";
    host.send(host.spawn(12, script, Some(SIZE))).await;
    let mut out = Streamed::default();
    host.exited(&mut out).await;

    let text = Streamed::text(&out.terminal);
    assert!(
        text.contains("/dev/ttys"),
        "ttyname finds the assigned device: {text}"
    );
    assert!(text.contains("TTY_RC=0"), "{text}");
    assert!(text.contains("DEVTTY_OK"), "{text}");
    assert!(host.hang_up().await.success());
}

#[tokio::test]
async fn a_terminal_process_can_read_and_set_its_terminal_attributes() {
    let mut host = connected().await;
    let script = "stty size 2>&1; echo SIZE_RC=$?; stty -echo 2>&1; echo SET_RC=$?";
    host.send(host.spawn(13, script, Some(SIZE))).await;
    let mut out = Streamed::default();
    host.exited(&mut out).await;

    let text = Streamed::text(&out.terminal);
    assert!(text.contains("24 80"), "{text}");
    assert!(
        text.contains("SIZE_RC=0"),
        "reading the size is an ioctl on the device: {text}"
    );
    assert!(text.contains("SET_RC=0"), "{text}");
    assert!(host.hang_up().await.success());
}

#[tokio::test]
async fn a_stop_also_ends_jobs_an_interactive_shell_put_in_their_own_process_groups() {
    let mut host = connected().await;
    let marker = host.work.join("job.pid");
    host.send(host.spawn(14, "exec /bin/bash -i", Some(SIZE)))
        .await;
    let leader = host.leader_of_next_start().await;
    let line = format!("sleep 600 & echo $! > {}\r", marker.display());
    host.send(SupervisorCommand::Input {
        exec_id: 14,
        data: line.into_bytes(),
        close: false,
    })
    .await;
    let job = wait_for_file(&marker).await;
    let group = process_group_of(&job);
    assert_ne!(
        group,
        leader.to_string(),
        "job control put the job in its own group"
    );

    host.send(SupervisorCommand::Stop {
        exec_id: 14,
        grace_ms: 200,
        force_if_suspended: false,
    })
    .await;
    let mut out = Streamed::default();
    let (_, collection) = host.exited(&mut out).await;

    let still_running = alive(&job);
    if still_running {
        std::process::Command::new("/bin/kill")
            .args(["-9", &job])
            .status()
            .unwrap();
    }
    assert!(
        !still_running,
        "the job outlived the stopped terminal: {collection:?}"
    );
    assert!(
        matches!(collection, ProcessCollection::Collected { .. }),
        "{collection:?}"
    );
    assert!(host.hang_up().await.success());
}

fn process_group_of(pid: &str) -> String {
    let out = std::process::Command::new("/bin/ps")
        .args(["-o", "pgid=", "-p", pid])
        .output()
        .unwrap();
    String::from_utf8_lossy(&out.stdout).trim().to_owned()
}

#[tokio::test]
async fn suspend_and_resume_control_an_interactive_process_group_and_emit_acks() {
    let mut host = connected().await;
    let ready = host.work.join("ready.txt");
    let ticks = host.work.join("ticks.log");
    let script = format!(
        "echo ok > {}; while :; do printf x >> {}; sleep 0.02; done",
        ready.display(),
        ticks.display()
    );
    host.send(host.spawn(20, &script, None)).await;
    let _leader = host.leader_of_next_start().await;
    wait_for_file(&ready).await;

    host.send(SupervisorCommand::Suspend { exec_id: 20 }).await;
    loop {
        match host.next_frame().await {
            SupervisorFrame::Suspended { exec_id: 20 } => break,
            SupervisorFrame::Output { .. } => {}
            other => panic!("expected Suspended, got {other:?}"),
        }
    }
    tokio::time::sleep(Duration::from_millis(80)).await;
    let paused_len = std::fs::read(&ticks).unwrap_or_default().len();
    tokio::time::sleep(Duration::from_millis(100)).await;
    assert_eq!(
        std::fs::read(&ticks).unwrap_or_default().len(),
        paused_len,
        "process stopped writing while suspended"
    );

    host.send(SupervisorCommand::Resume { exec_id: 20 }).await;
    loop {
        match host.next_frame().await {
            SupervisorFrame::Resumed { exec_id: 20 } => break,
            SupervisorFrame::Output { .. } => {}
            other => panic!("expected Resumed, got {other:?}"),
        }
    }
    let mut grew = false;
    for _ in 0..50 {
        if std::fs::read(&ticks).unwrap_or_default().len() > paused_len {
            grew = true;
            break;
        }
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    assert!(grew, "process resumed writing after SIGCONT");

    host.send(SupervisorCommand::Stop {
        exec_id: 20,
        grace_ms: 500,
        force_if_suspended: false,
    })
    .await;
    let mut out = Streamed::default();
    let (_, collection) = host.exited(&mut out).await;
    assert!(matches!(collection, ProcessCollection::Collected { .. }));
    assert!(host.hang_up().await.success());
}

#[tokio::test]
async fn stopping_a_suspended_non_writer_uses_term_plus_cont_cooperatively() {
    let mut host = connected().await;
    let ready = host.work.join("ready.txt");
    let handled = host.work.join("handled.txt");
    let script = format!(
        "trap 'echo term-ok > {}; exit 0' TERM; echo ok > {}; while :; do sleep 0.05; done",
        handled.display(),
        ready.display()
    );
    host.send(host.spawn(21, &script, None)).await;
    let _leader = host.leader_of_next_start().await;
    wait_for_file(&ready).await;

    host.send(SupervisorCommand::Suspend { exec_id: 21 }).await;
    loop {
        match host.next_frame().await {
            SupervisorFrame::Suspended { exec_id: 21 } => break,
            SupervisorFrame::Output { .. } => {}
            other => panic!("expected Suspended, got {other:?}"),
        }
    }

    host.send(SupervisorCommand::Stop {
        exec_id: 21,
        grace_ms: 2000,
        force_if_suspended: false,
    })
    .await;
    let mut out = Streamed::default();
    let (exit, collection) = host.exited(&mut out).await;

    assert_eq!(collection, ProcessCollection::Collected { forced: false });
    assert_eq!(exit, Some(ExecExit::Code { code: 0 }));
    assert_eq!(
        std::fs::read_to_string(&handled).unwrap_or_default().trim(),
        "term-ok"
    );
    assert!(host.hang_up().await.success());
}

#[tokio::test]
async fn stopping_a_suspended_writer_forces_sigkill_with_zero_extra_writes_and_rejects_late_resume()
{
    let mut host = connected().await;
    let ready = host.work.join("ready.txt");
    let log = host.work.join("writes.log");
    let leaked = host.work.join("leaked.txt");
    let script = format!(
        "trap 'echo leaked > {}; exit 0' TERM; echo ok > {}; while :; do printf w >> {}; sleep 0.02; done",
        leaked.display(),
        ready.display(),
        log.display()
    );
    host.send(host.spawn(22, &script, None)).await;
    let _leader = host.leader_of_next_start().await;
    wait_for_file(&ready).await;
    tokio::time::sleep(Duration::from_millis(60)).await;

    // 同一批发送 Suspend → Stop(force_if_suspended: true) → 迟到 Resume，验证单状态机严格序列化与零额外写盘。
    host.send(SupervisorCommand::Suspend { exec_id: 22 }).await;
    loop {
        match host.next_frame().await {
            SupervisorFrame::Suspended { exec_id: 22 } => break,
            SupervisorFrame::Output { .. } => {}
            other => panic!("expected Suspended, got {other:?}"),
        }
    }
    tokio::time::sleep(Duration::from_millis(80)).await;
    let snapshot = std::fs::read(&log).unwrap_or_default();

    let mut race_batch = Vec::new();
    for command in [
        SupervisorCommand::Stop {
            exec_id: 22,
            grace_ms: 2000,
            force_if_suspended: true,
        },
        SupervisorCommand::Resume { exec_id: 22 },
    ] {
        race_batch.extend(serde_json::to_vec(&command).unwrap());
        race_batch.push(b'\n');
    }
    host.write.write_all(&race_batch).await.unwrap();

    let mut saw_resumed = false;
    let (exit, collection) = loop {
        match host.next_frame().await {
            SupervisorFrame::Resumed { .. } => saw_resumed = true,
            SupervisorFrame::Output { .. } => {}
            SupervisorFrame::Exited {
                exit, collection, ..
            } => break (exit, collection),
            other => panic!("unexpected frame: {other:?}"),
        }
    };

    assert!(!saw_resumed, "late Resume after Stop must be rejected");
    assert_eq!(collection, ProcessCollection::Collected { forced: true });
    assert_eq!(exit, Some(ExecExit::Signal { signal: 9 }));
    assert!(!leaked.exists(), "SIGCONT must never be sent to writer");
    assert_eq!(
        std::fs::read(&log).unwrap_or_default(),
        snapshot,
        "suspended writer must produce zero extra disk writes on forced stop"
    );
    assert!(host.hang_up().await.success());
}

#[tokio::test]
async fn ping_reports_active_execs_and_preempts_heavy_output_flood() {
    let mut host = connected().await;
    // Empty idle Ping returns empty active_execs.
    host.send(SupervisorCommand::Ping {
        seq: 1,
        sent_monotonic_ms: 10,
        connection_epoch: 1,
    })
    .await;
    assert_eq!(
        host.next_frame().await,
        SupervisorFrame::Pong {
            seq: 1,
            connection_epoch: 1,
            active_execs: vec![],
        }
    );

    // Spawn two noisy/long interactive execs so stdout floods the normal outgoing queue.
    host.send(host.spawn(
        30,
        "yes 'flood-line-0123456789abcdef' | head -n 5000; sleep 30",
        None,
    ))
    .await;
    host.send(host.spawn(12, "sleep 30", None)).await;
    let mut started_count = 0;
    while started_count < 2 {
        match host.next_frame().await {
            SupervisorFrame::Started { .. } => started_count += 1,
            SupervisorFrame::Output { .. } => {}
            other => panic!("unexpected frame while starting: {other:?}"),
        }
    }

    // Send Ping while Output flood is underway; Pong must arrive promptly (never starved) with sorted active_execs [12, 30].
    host.send(SupervisorCommand::Ping {
        seq: 2,
        sent_monotonic_ms: 50,
        connection_epoch: 4,
    })
    .await;
    let pong = tokio::time::timeout(Duration::from_secs(3), async {
        loop {
            match host.next_frame().await {
                SupervisorFrame::Pong {
                    seq,
                    connection_epoch,
                    active_execs,
                } => return (seq, connection_epoch, active_execs),
                SupervisorFrame::Output { .. } => {}
                other => panic!("unexpected frame waiting for Pong: {other:?}"),
            }
        }
    })
    .await
    .expect("Pong must not be starved by Output flood");
    assert_eq!(pong, (2, 4, vec![12, 30]));

    host.send(SupervisorCommand::Stop {
        exec_id: 30,
        grace_ms: 500,
        force_if_suspended: true,
    })
    .await;
    host.send(SupervisorCommand::Stop {
        exec_id: 12,
        grace_ms: 500,
        force_if_suspended: true,
    })
    .await;
    assert!(host.hang_up().await.success());
}

#[tokio::test]
async fn stop_first_racing_with_in_flight_suspend_rejects_suspend_and_collects_cleanly() {
    let mut host = connected().await;
    let ready = host.work.join("stop-race.ready");
    let script = format!("echo ok > {}; sleep 30", ready.display());
    host.send(host.spawn(23, &script, None)).await;
    let _leader = host.leader_of_next_start().await;
    wait_for_file(&ready).await;

    // 同一批发送 Stop → 迟到 Suspend，验证状态机进入 Stopping 后拒绝 Suspend 并正常收束。
    let mut race_batch = Vec::new();
    for command in [
        SupervisorCommand::Stop {
            exec_id: 23,
            grace_ms: 1000,
            force_if_suspended: false,
        },
        SupervisorCommand::Suspend { exec_id: 23 },
    ] {
        race_batch.extend(serde_json::to_vec(&command).unwrap());
        race_batch.push(b'\n');
    }
    host.write.write_all(&race_batch).await.unwrap();

    let mut saw_suspended = false;
    let (exit, collection) = loop {
        match host.next_frame().await {
            SupervisorFrame::Suspended { .. } => saw_suspended = true,
            SupervisorFrame::Output { .. } => {}
            SupervisorFrame::Exited {
                exit, collection, ..
            } => break (exit, collection),
            other => panic!("unexpected frame during stop-before-suspend race: {other:?}"),
        }
    };
    assert!(
        !saw_suspended,
        "Suspend racing after Stop must never emit Suspended"
    );
    assert!(
        matches!(collection, ProcessCollection::Collected { .. }),
        "process must collect cleanly: {collection:?}"
    );
    assert!(exit.is_some());
    assert!(host.hang_up().await.success());
}

#[tokio::test]
async fn pong_never_omits_exec_id_before_finished_or_exited_is_written_on_wire() {
    let mut host = connected().await;
    let mut seq = 1u64;

    // 1. 一次性 Exec（含大量输出后以退出码 17 结束）在伴随 Output 洪流排队期间高频并发 Ping：
    //    在收到 Finished { exec_id: 41 } 之前，任何 Pong 绝不得省略 41；
    //    并在 Finished(41) 写出后确认终态清理生效（后续 Pong 不再包含 41）。
    let exec_gate = host.work.join("exec-41.go");
    host.send(host.exec(
        41,
        "while [ ! -f exec-41.go ]; do sleep 0.01; done; yes 'payload-line-0123456789' | head -n 4000; exit 17",
    ))
    .await;
    let mut saw_started = false;
    while !saw_started {
        match host.next_frame().await {
            SupervisorFrame::Started { exec_id: 41, .. } => saw_started = true,
            other => panic!("expected Started(41), got {other:?}"),
        }
    }

    // 先在 Exec(41) 明确存活时核验首个 Pong，确保不会因命令提前结束而退化为 0 次检查。
    let mut pongs_before_finished = 0usize;
    let first_ping = seq;
    seq += 1;
    host.send(SupervisorCommand::Ping {
        seq: first_ping,
        sent_monotonic_ms: first_ping * 10,
        connection_epoch: 1,
    })
    .await;
    match host.next_frame().await {
        SupervisorFrame::Pong {
            seq: pong_seq,
            active_execs,
            ..
        } => {
            assert_eq!(pong_seq, first_ping);
            assert!(
                active_execs.contains(&41),
                "Pong omitted exec 41 before Finished was written on wire: {active_execs:?}"
            );
            pongs_before_finished += 1;
        }
        other => panic!("expected initial Pong for exec 41, got {other:?}"),
    }

    // 启动伴随交互输出洪流（exec 40），确保普通通道 outgoing 存在排队压力，使 Finished(41) 排在 Output 之后。
    host.send(host.spawn(
        40,
        "yes 'bg-flood-0123456789abcdef' | head -n 24000; sleep 30",
        None,
    ))
    .await;
    let mut saw_flood_output = false;
    while !saw_flood_output {
        match host.next_frame().await {
            SupervisorFrame::Started { exec_id: 40, .. } => {}
            SupervisorFrame::Output { exec_id: 40, .. } => saw_flood_output = true,
            other => panic!("unexpected frame while starting background flood: {other:?}"),
        }
    }

    // 放行 Exec(41)，使用有界超时 + 轻微节拍让 outgoing 稳定推进，同时高频 Ping 贯穿终态切换。
    write_file(&exec_gate, "go\n");
    let mut saw_finished = false;
    let mut finished_exit = None;
    let deadline = tokio::time::Instant::now() + Duration::from_secs(15);
    while tokio::time::Instant::now() < deadline {
        let ping_seq = seq;
        seq += 1;
        host.send(SupervisorCommand::Ping {
            seq: ping_seq,
            sent_monotonic_ms: ping_seq * 10,
            connection_epoch: 1,
        })
        .await;
        loop {
            match host.next_frame().await {
                SupervisorFrame::Pong {
                    seq: pong_seq,
                    active_execs,
                    ..
                } => {
                    assert_eq!(pong_seq, ping_seq);
                    if !saw_finished {
                        assert!(
                            active_execs.contains(&41),
                            "Pong omitted exec 41 before Finished was written on wire: {active_execs:?}"
                        );
                        pongs_before_finished += 1;
                    }
                    break;
                }
                SupervisorFrame::Finished {
                    exec_id: 41, exit, ..
                } => {
                    saw_finished = true;
                    finished_exit = exit;
                }
                SupervisorFrame::Output { exec_id: 40, .. } => {}
                other => panic!("unexpected frame: {other:?}"),
            }
        }
        if saw_finished {
            break;
        }
        tokio::time::sleep(Duration::from_millis(2)).await;
    }
    assert!(saw_finished, "must receive real Finished(41)");
    assert!(
        pongs_before_finished >= 2,
        "must verify Pong before Finished(41) across transition, got {pongs_before_finished}"
    );
    assert_eq!(finished_exit, Some(ExecExit::Code { code: 17 }));

    // Finished(41) 已落线：再发一次 Ping，确认 running.finish_sent(41) 已移出 41。
    let post_finished_ping = seq;
    seq += 1;
    host.send(SupervisorCommand::Ping {
        seq: post_finished_ping,
        sent_monotonic_ms: post_finished_ping * 10,
        connection_epoch: 1,
    })
    .await;
    loop {
        match host.next_frame().await {
            SupervisorFrame::Pong {
                seq: pong_seq,
                active_execs,
                ..
            } => {
                assert_eq!(pong_seq, post_finished_ping);
                assert!(
                    !active_execs.contains(&41),
                    "Pong still contained exec 41 after Finished was written on wire: {active_execs:?}"
                );
                break;
            }
            SupervisorFrame::Output { exec_id: 40, .. } => {}
            other => panic!("unexpected frame waiting for post-Finished Pong: {other:?}"),
        }
    }

    // 收束伴随洪流进程 40，确保不向第二阶段泄漏残留帧。
    host.send(SupervisorCommand::Stop {
        exec_id: 40,
        grace_ms: 500,
        force_if_suspended: true,
    })
    .await;
    loop {
        match host.next_frame().await {
            SupervisorFrame::Exited { exec_id: 40, .. } => break,
            SupervisorFrame::Output { exec_id: 40, .. } => {}
            other => panic!("unexpected frame stopping background flood 40: {other:?}"),
        }
    }

    // 2. 交互式 Spawn（含输出洪流后以退出码 23 结束）同理：
    //    收到 Exited(42) 前 Pong 绝不省略 42；收到 Exited(42) 后确认 42 已被移出。
    host.send(host.spawn(
        42,
        "yes 'spawn-flood-0123456789' | head -n 6000; exit 23",
        None,
    ))
    .await;
    let _ = host.leader_of_next_start().await;
    let mut pongs_before_exited = 0usize;
    let mut saw_exited = false;
    let mut exited_code = None;
    let deadline = tokio::time::Instant::now() + Duration::from_secs(15);
    while tokio::time::Instant::now() < deadline {
        let ping_seq = seq;
        seq += 1;
        host.send(SupervisorCommand::Ping {
            seq: ping_seq,
            sent_monotonic_ms: ping_seq * 10,
            connection_epoch: 1,
        })
        .await;
        loop {
            match host.next_frame().await {
                SupervisorFrame::Pong {
                    seq: pong_seq,
                    active_execs,
                    ..
                } => {
                    assert_eq!(pong_seq, ping_seq);
                    if !saw_exited {
                        assert!(
                            active_execs.contains(&42),
                            "Pong omitted exec 42 before Exited was written on wire: {active_execs:?}"
                        );
                        pongs_before_exited += 1;
                    }
                    break;
                }
                SupervisorFrame::Exited {
                    exec_id: 42, exit, ..
                } => {
                    saw_exited = true;
                    exited_code = exit;
                }
                SupervisorFrame::Output { exec_id: 42, .. } => {}
                other => panic!("unexpected frame: {other:?}"),
            }
        }
        if saw_exited {
            break;
        }
        tokio::time::sleep(Duration::from_millis(2)).await;
    }
    assert!(saw_exited, "must receive real Exited(42)");
    assert!(
        pongs_before_exited >= 1,
        "must verify at least one Pong before Exited(42)"
    );
    assert_eq!(exited_code, Some(ExecExit::Code { code: 23 }));

    // Exited(42) 已落线：再发一次 Ping，确认 running.finish_sent(42) 已移出 42。
    let post_exited_ping = seq;
    host.send(SupervisorCommand::Ping {
        seq: post_exited_ping,
        sent_monotonic_ms: post_exited_ping * 10,
        connection_epoch: 1,
    })
    .await;
    match host.next_frame().await {
        SupervisorFrame::Pong {
            seq: pong_seq,
            active_execs,
            ..
        } => {
            assert_eq!(pong_seq, post_exited_ping);
            assert!(
                !active_execs.contains(&42),
                "Pong still contained exec 42 after Exited was written on wire: {active_execs:?}"
            );
        }
        other => panic!("expected post-Exited Pong for exec 42, got {other:?}"),
    }

    assert!(host.hang_up().await.success());
}
