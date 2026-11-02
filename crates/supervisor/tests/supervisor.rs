//! 以真实进程运行执行监督器，测试一端扮演宿主的控制 socket（只用合成值）。

use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::time::Duration;

use durio_protocol::PROTOCOL_VERSION;
use durio_protocol::supervisor::{
    ENV_SUPERVISOR_RUN, ENV_SUPERVISOR_SOCKET, ENV_SUPERVISOR_TOKEN, ExecExit, SupervisorCommand,
    SupervisorFrame,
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
    work: PathBuf,
    child: tokio::process::Child,
    lines: Lines<BufReader<OwnedReadHalf>>,
    write: OwnedWriteHalf,
}

/// 拉起监督器并完成握手。监督器自身环境里放一个合成 canary，验证命令不继承它。
async fn connected() -> Host {
    let dir = tempfile::tempdir().unwrap();
    let socket = dir.path().join("s.sock");
    let listener = UnixListener::bind(&socket).unwrap();
    let work = dir.path().join("work");
    std::fs::create_dir(&work).unwrap();
    let child = tokio::process::Command::new(env!("CARGO_BIN_EXE_durio-supervisor"))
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
        work: work.canonicalize().unwrap(),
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
        }
    }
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

#[tokio::test]
async fn a_command_that_cannot_start_is_reported_as_such() {
    let mut host = connected().await;
    let SupervisorCommand::Exec { command, env, .. } = host.exec(3, "true") else {
        unreachable!()
    };
    host.send(SupervisorCommand::Exec {
        exec_id: 3,
        command,
        cwd: "/nonexistent/durio-workspace".into(),
        env,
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
