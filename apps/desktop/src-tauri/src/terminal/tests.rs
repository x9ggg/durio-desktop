//! 宿主一侧的终端：经真实的执行监督器、Seatbelt 与进程（只用合成值）。终端会话、进程实例与 Run 分开；
//! 输入、尺寸与停止只对当前实例生效；停止请求与实际结局分开记下；授权与边界与 Run 的命令相同。

use std::time::Duration;

use durio_platform::Platform;
use durio_protocol::app::IsolationCheck;
use durio_protocol::supervisor::{ExecExit, OutputStream, ProcessCollection, TermSize};
use durio_protocol::terminal::{
    StartTerminal, TerminalAnswer, TerminalMode, TerminalOutput, TerminalState, TerminalView,
};

use super::*;
use crate::data_area::AppDataArea;
use crate::store::NewInstance;
use crate::supervisor::{SupervisorHub, SupervisorLaunch};
use crate::test_support::{registered_toolchain, supervisor_program};
use crate::workspace::{ProtectedDirs, Workbench};

const SIZE: TermSize = TermSize { rows: 24, cols: 80 };

struct Fx {
    _data: tempfile::TempDir,
    exec_area: tempfile::TempDir,
    _tools: tempfile::TempDir,
    _project: tempfile::TempDir,
    area: Arc<AppDataArea>,
    /// 当前 Workspace 的根目录（真实路径）。
    workspace: std::path::PathBuf,
    workspace_id: String,
    store: Arc<Mutex<CoreStore>>,
    hub: Arc<SupervisorHub>,
    terminals: Arc<Terminals>,
    events: Arc<Mutex<Vec<UiEvent>>>,
}

async fn fx() -> Fx {
    fx_checked(true).await
}

/// `self_check`：宿主启动时的隔离自检是否已运行（并通过）。
async fn fx_checked(self_check: bool) -> Fx {
    let data = tempfile::tempdir().unwrap();
    let exec_area = tempfile::tempdir().unwrap();
    let tools = tempfile::tempdir().unwrap();
    let project = tempfile::tempdir().unwrap();
    let area = Arc::new(AppDataArea::acquire(data.path()).unwrap());
    let mut core = CoreStore::open(area.clone()).unwrap().0;
    let workspace = project.path().canonicalize().unwrap();
    let workspace_id = core
        .register_workspace(workspace.to_str().unwrap())
        .unwrap()
        .id;
    let store = Arc::new(Mutex::new(core));
    let toolchain = registered_toolchain(tools.path(), &area, exec_area.path(), &store).await;
    let launch = SupervisorLaunch {
        program: supervisor_program(),
        exec_area: exec_area.path().to_path_buf(),
    };
    let hub = Arc::new(SupervisorHub::start(area.clone(), launch).unwrap());
    if self_check {
        assert_eq!(hub.self_check().await, IsolationCheck::Passed);
    }
    let home = durio_platform::current().user_home().unwrap();
    let workbench = Arc::new(Workbench::new(
        store.clone(),
        ProtectedDirs::new(&home, area.root()),
    ));
    let events: Arc<Mutex<Vec<UiEvent>>> = Arc::default();
    let seen = events.clone();
    let terminals = Terminals::new(TerminalDeps {
        store: store.clone(),
        supervisors: hub.clone(),
        toolchain,
        workbench,
        notify: Arc::new(move |event| seen.lock().unwrap().push(event)),
    });
    Fx {
        _data: data,
        exec_area,
        _tools: tools,
        _project: project,
        area,
        workspace,
        workspace_id,
        store,
        hub,
        terminals,
        events,
    }
}

fn pty(command: &str) -> StartTerminal {
    StartTerminal {
        command: command.into(),
        mode: TerminalMode::Pty { size: SIZE },
    }
}

fn pipes(command: &str) -> StartTerminal {
    StartTerminal {
        command: command.into(),
        mode: TerminalMode::Pipes,
    }
}

impl Fx {
    async fn start(&self, request: StartTerminal) -> TerminalView {
        self.terminals.start(&request).await.unwrap()
    }

    fn view(&self, session_id: &str) -> TerminalView {
        self.terminals
            .list()
            .unwrap()
            .into_iter()
            .find(|t| t.session_id == session_id)
            .expect("the session is listed")
    }

    fn output(&self, instance_id: &str) -> TerminalOutput {
        self.terminals.output(instance_id)
    }

    /// 该实例到目前为止某一路的输出（原始字节解码）。
    fn text(&self, instance_id: &str, stream: OutputStream) -> String {
        let bytes: Vec<u8> = self
            .output(instance_id)
            .chunks
            .iter()
            .filter(|c| c.stream == stream)
            .flat_map(|c| decode(&c.data))
            .collect();
        String::from_utf8_lossy(&bytes).into_owned()
    }

    async fn until_output(&self, instance_id: &str, stream: OutputStream, needle: &str) {
        for _ in 0..800 {
            if self.text(instance_id, stream).contains(needle) {
                return;
            }
            tokio::time::sleep(Duration::from_millis(25)).await;
        }
        panic!(
            "{needle:?} never appeared; got {:?}",
            self.text(instance_id, stream)
        );
    }

    /// 等会话的当前实例满足 `done`。
    async fn until(&self, session_id: &str, done: impl Fn(&TerminalView) -> bool) -> TerminalView {
        for _ in 0..800 {
            let view = self.view(session_id);
            if done(&view) {
                return view;
            }
            tokio::time::sleep(Duration::from_millis(25)).await;
        }
        panic!("never reached; last {:?}", self.view(session_id));
    }

    async fn ended(&self, session_id: &str) -> TerminalView {
        self.until(session_id, |v| v.instance.ended_at.is_some())
            .await
    }

    async fn running(&self, session_id: &str) -> TerminalView {
        self.until(session_id, |v| v.instance.state == TerminalState::Running)
            .await
    }

    /// 以 SQL 保存一条合成的 Workspace 规则（不经审批流程），返回规则身份。
    fn save_rule(&self, path: &std::path::Path) -> i64 {
        let store = self.store.lock().unwrap();
        store.inject_failure_for_test(&format!(
            "PRAGMA foreign_keys = OFF;
             INSERT INTO workspace_rule (workspace_id, path, action, purpose, approval_id, saved_at)
             VALUES ('{ws}', '{path}', 'write', 'synthetic', 'synthetic-approval', 0);
             INSERT INTO workspace_rule_set (workspace_id, version) VALUES ('{ws}', 1)
             ON CONFLICT (workspace_id) DO UPDATE SET version = version + 1;
             PRAGMA foreign_keys = ON;",
            ws = self.workspace_id,
            path = path.display()
        ));
        store
            .workspace_rules(&self.workspace_id)
            .unwrap()
            .1
            .last()
            .unwrap()
            .id
    }
}

fn decode(data: &str) -> Vec<u8> {
    use base64::Engine;
    base64::engine::general_purpose::STANDARD
        .decode(data)
        .unwrap()
}

fn alive(pid: u32) -> bool {
    durio_platform::current()
        .running_process(pid)
        .is_ok_and(|p| p.is_some())
}

#[tokio::test]
async fn a_pty_terminal_streams_its_output_takes_input_and_a_resize_and_keeps_its_real_exit() {
    let fx = fx().await;
    let started = fx
        .start(pty(
            "stty size; read line; stty size; echo \"got:$line\"; exit 4",
        ))
        .await;
    let instance = started.instance.instance_id.clone();
    assert_ne!(
        started.session_id, instance,
        "the session and its process are two identities"
    );
    assert!(started.pty);
    assert_eq!(started.instance.seq, 1);

    // 输出在进程结束前就到了：是流式的。
    fx.until_output(&instance, OutputStream::Terminal, "24 80")
        .await;
    assert_eq!(
        fx.terminals.resize(
            &instance,
            TermSize {
                rows: 30,
                cols: 100
            }
        ),
        TerminalAnswer::Accepted
    );
    assert_eq!(
        fx.terminals.input(&instance, "hello\r", false),
        TerminalAnswer::Accepted
    );
    let ended = fx.ended(&started.session_id).await;

    assert_eq!(
        ended.instance.state,
        TerminalState::Exited {
            exit: Some(ExecExit::Code { code: 4 })
        }
    );
    assert_eq!(
        ended.instance.collection,
        Some(ProcessCollection::Collected { forced: false })
    );
    let text = fx.text(&instance, OutputStream::Terminal);
    assert!(text.contains("30 100"), "{text}");
    assert!(text.contains("got:hello"), "{text}");
    let output = fx.output(&instance);
    assert!(
        output
            .chunks
            .iter()
            .all(|c| c.stream == OutputStream::Terminal),
        "a PTY gives one byte stream, not two"
    );
    let indices: Vec<u64> = output.chunks.iter().map(|c| c.index).collect();
    assert_eq!(indices, (0..indices.len() as u64).collect::<Vec<_>>());
    let events = fx.events.lock().unwrap();
    assert!(
        events
            .iter()
            .any(|e| matches!(e, UiEvent::TerminalOutput(c) if c.instance_id == instance)),
        "output is also pushed as it arrives"
    );
}

#[tokio::test]
async fn a_pipes_terminal_keeps_stdout_and_stderr_apart_and_its_signal_and_takes_closed_input() {
    let fx = fx().await;
    let started = fx
        .start(pipes("echo out; echo err >&2; cat; kill -USR1 $$"))
        .await;
    let instance = started.instance.instance_id.clone();
    assert!(!started.pty);
    fx.until_output(&instance, OutputStream::Stderr, "err")
        .await;
    assert_eq!(
        fx.terminals.input(&instance, "typed\n", true),
        TerminalAnswer::Accepted
    );
    let ended = fx.ended(&started.session_id).await;

    assert_eq!(
        ended.instance.state,
        TerminalState::Exited {
            exit: Some(ExecExit::Signal { signal: 30 })
        }
    );
    assert_eq!(fx.text(&instance, OutputStream::Stdout), "out\ntyped\n");
    assert_eq!(fx.text(&instance, OutputStream::Stderr), "err\n");
    assert!(matches!(
        fx.terminals.resize(&instance, SIZE),
        TerminalAnswer::Refused { .. }
    ));
}

#[tokio::test]
async fn after_a_restart_input_resize_and_stop_for_the_old_instance_are_refused_and_never_reach_the_new_one()
 {
    let fx = fx().await;
    let first = fx.start(pipes("cat >> got.txt")).await;
    let old = first.instance.instance_id.clone();
    fx.running(&first.session_id).await;

    let restarted = fx.terminals.restart(&first.session_id, None).await.unwrap();
    let new = restarted.instance.instance_id.clone();
    assert_ne!(new, old);
    assert_eq!(restarted.session_id, first.session_id);
    assert_eq!(restarted.instance.seq, 2);

    for answer in [
        fx.terminals.input(&old, "OLD\n", false),
        fx.terminals.resize(&old, SIZE),
        fx.terminals.stop(&old),
    ] {
        assert!(
            matches!(answer, TerminalAnswer::Refused { .. }),
            "{answer:?}"
        );
    }
    assert_eq!(
        fx.terminals.input(&new, "NEW\n", true),
        TerminalAnswer::Accepted
    );
    let ended = fx.ended(&first.session_id).await;
    assert_eq!(
        ended.instance.state,
        TerminalState::Exited {
            exit: Some(ExecExit::Code { code: 0 })
        }
    );
    assert_eq!(
        std::fs::read_to_string(fx.workspace.join("got.txt")).unwrap(),
        "NEW\n"
    );
    // 旧实例：重启的停止请求与它的实际结局分开记下。
    let store = fx.store.lock().unwrap();
    let old_end = store
        .terminal_instance_for_test(&old)
        .expect("the old instance is kept");
    assert_eq!(old_end.stop_reason.as_deref(), Some(RESTART));
    assert!(old_end.stop_requested_at.is_some());
    assert_eq!(
        old_end.state,
        TerminalState::Exited {
            exit: Some(ExecExit::Signal { signal: 15 })
        }
    );
    assert!(matches!(
        old_end.collection,
        Some(ProcessCollection::Collected { .. })
    ));
}

#[tokio::test]
async fn a_stop_is_recorded_apart_from_the_real_end_and_takes_the_whole_group() {
    let fx = fx().await;
    let marker = fx.workspace.join("child.pid");
    let started = fx
        .start(pty(&format!(
            "sleep 60 & echo $! > {}; wait",
            marker.display()
        )))
        .await;
    let running = fx.running(&started.session_id).await;
    let leader = running.instance.leader.unwrap();
    let child: u32 = loop {
        if let Ok(text) = std::fs::read_to_string(&marker)
            && text.ends_with('\n')
        {
            break text.trim().parse().unwrap();
        }
        tokio::time::sleep(Duration::from_millis(25)).await;
    };

    assert_eq!(
        fx.terminals.stop(&running.instance.instance_id),
        TerminalAnswer::Accepted
    );
    let stopping = fx.view(&started.session_id);
    assert_eq!(stopping.instance.stop_reason.as_deref(), Some(USER_STOP));
    let ended = fx.ended(&started.session_id).await;

    assert_eq!(
        ended.instance.state,
        TerminalState::Exited {
            exit: Some(ExecExit::Signal { signal: 15 })
        }
    );
    assert!(matches!(
        ended.instance.collection,
        Some(ProcessCollection::Collected { .. })
    ));
    assert!(!alive(child) && !alive(leader));
}

#[tokio::test]
async fn leaving_the_view_does_not_end_the_process_and_coming_back_reads_the_same_instance_and_output()
 {
    let fx = fx().await;
    let started = fx.start(pty("echo first; read line; echo second")).await;
    let instance = started.instance.instance_id.clone();
    fx.until_output(&instance, OutputStream::Terminal, "first")
        .await;
    let leader = fx
        .running(&started.session_id)
        .await
        .instance
        .leader
        .unwrap();

    // 界面关掉视图：宿主这边什么都不做。稍后重新打开，读回的是同一个仍在运行的实例与它的输出。
    tokio::time::sleep(Duration::from_millis(300)).await;
    let reopened = fx.view(&started.session_id);
    assert_eq!(reopened.instance.instance_id, instance);
    assert_eq!(reopened.instance.state, TerminalState::Running);
    assert!(alive(leader));
    assert!(fx.text(&instance, OutputStream::Terminal).contains("first"));

    fx.terminals.input(&instance, "x\r", false);
    fx.ended(&started.session_id).await;
    assert!(
        fx.text(&instance, OutputStream::Terminal)
            .contains("second")
    );
}

#[tokio::test]
async fn a_terminal_runs_under_the_same_grant_and_boundary_as_a_run_command() {
    let fx = fx().await;
    let forbidden = fx.area.root().join("core.db");
    let started = fx
        .start(pipes(&format!(
            "echo inside > inside.txt; cat '{}'; echo rc=$?; read line",
            forbidden.display()
        )))
        .await;
    let instance = started.instance.instance_id.clone();
    fx.until_output(&instance, OutputStream::Stdout, "rc=")
        .await;

    assert_eq!(
        std::fs::read_to_string(fx.workspace.join("inside.txt")).unwrap(),
        "inside\n"
    );
    let stderr = fx.text(&instance, OutputStream::Stderr);
    assert!(stderr.contains("Operation not permitted"), "{stderr}");
    assert!(fx.text(&instance, OutputStream::Stdout).contains("rc=1"));
    // 仍在运行时比较：本实例的临时目录还在，两边的路径都是实际路径。
    let basis = registered_basis(&fx);
    let expected = fx
        .hub
        .authorize(&instance, fx.workspace.to_str().unwrap(), &basis)
        .grant;
    let recorded = fx
        .store
        .lock()
        .unwrap()
        .terminal(&started.session_id)
        .unwrap()
        .unwrap()
        .grant;
    assert_eq!(
        recorded, expected,
        "the same default scope a Run's command gets"
    );
    let data_area = fx.area.root().canonicalize().unwrap();
    assert!(recorded.denied.iter().any(|d| data_area.starts_with(d)));
    fx.terminals.input(&instance, "", true);
    fx.ended(&started.session_id).await;
    let _ = &fx.exec_area;
}

fn registered_basis(fx: &Fx) -> durio_protocol::app::ExecutionBasis {
    fx.terminals.toolchain.view().unwrap().execution.unwrap()
}

#[tokio::test]
async fn before_the_isolation_check_has_passed_no_terminal_starts_and_nothing_is_recorded() {
    let fx = fx_checked(false).await;

    let refused = fx.terminals.start(&pty("echo RAN > ran.txt")).await;

    let Err(detail) = refused else {
        panic!("a terminal started before the isolation check passed");
    };
    assert!(detail.contains("隔离自检"), "{detail}");
    assert!(fx.terminals.list().unwrap().is_empty());
    assert!(!fx.workspace.join("ran.txt").exists());
}

#[tokio::test]
async fn a_saved_rule_widens_only_new_terminals_marks_running_ones_restart_pending_and_its_removal_stops_them()
 {
    let fx = fx().await;
    let extra = tempfile::tempdir().unwrap();
    let extra_path = extra.path().canonicalize().unwrap();
    let script = format!(
        "read line; echo x > '{}/w.txt'; echo rc=$?",
        extra_path.display()
    );
    let before = fx.start(pipes(&script)).await;
    fx.running(&before.session_id).await;
    assert!(!fx.view(&before.session_id).instance.restart_pending);

    let rule = fx.save_rule(&extra_path);
    let marked = fx.view(&before.session_id);
    assert!(
        marked.instance.restart_pending,
        "the running instance keeps its old boundary; the new grant needs a restart"
    );
    fx.terminals
        .input(&before.instance.instance_id, "go\n", false);
    let ended = fx.ended(&before.session_id).await;
    assert!(
        fx.text(&ended.instance.instance_id, OutputStream::Stdout)
            .contains("rc=1"),
        "the old instance still cannot write there"
    );
    assert!(
        !ended.instance.restart_pending,
        "only running instances need a restart"
    );

    let after = fx
        .start(pipes(&format!(
            "echo x > '{}/w.txt'; echo rc=$?; read line",
            extra_path.display()
        )))
        .await;
    fx.until_output(&after.instance.instance_id, OutputStream::Stdout, "rc=0")
        .await;
    let view = fx.view(&after.session_id);
    assert!(!view.instance.restart_pending);
    assert_eq!(
        view.instance.access.len(),
        1,
        "the rule is recorded as its source"
    );

    fx.store
        .lock()
        .unwrap()
        .remove_workspace_rule(rule)
        .unwrap();
    fx.terminals.revoke_rule(rule);
    let revoked = fx.ended(&after.session_id).await;
    assert_eq!(revoked.instance.stop_reason.as_deref(), Some(REVOKED));
}

#[tokio::test]
async fn when_its_supervisor_disappears_the_instance_is_lost_and_its_group_is_collected_by_the_host()
 {
    let fx = fx().await;
    let started = fx.start(pty("sleep 60")).await;
    let running = fx.running(&started.session_id).await;
    let leader = running.instance.leader.unwrap();
    let supervisor = fx
        .terminals
        .supervisor_pid_for_test(&running.instance.instance_id)
        .unwrap();

    durio_platform::current()
        .signal_process_group(supervisor, durio_platform::GroupSignal::Kill)
        .unwrap();
    let ended = fx.ended(&started.session_id).await;

    assert!(
        matches!(ended.instance.state, TerminalState::Lost { .. }),
        "{:?}",
        ended.instance.state
    );
    assert!(matches!(
        ended.instance.collection,
        Some(ProcessCollection::Collected { .. })
    ));
    assert!(!alive(leader));
}

#[tokio::test]
async fn an_unconfirmed_collection_keeps_the_session_occupied_until_its_group_is_seen_empty() {
    let fx = fx().await;
    let started = fx.start(pipes("exit 0")).await;
    let session = started.session_id.clone();
    let first = fx.ended(&session).await;
    // 合成同一会话的下一个实例以「收束未确认」结束：组里还有测试自己拉起的一个进程。
    let mut straggler = tokio::process::Command::new("/bin/sleep")
        .arg("60")
        .process_group(0)
        .spawn()
        .unwrap();
    let group = straggler.id().unwrap();
    let grant = fx
        .store
        .lock()
        .unwrap()
        .terminal(&session)
        .unwrap()
        .unwrap()
        .grant;
    let instance_id = "synthetic-unsettled";
    fx.store
        .lock()
        .unwrap()
        .add_terminal_instance(&NewInstance {
            id: instance_id,
            session_id: &session,
            grant: &grant,
            access: &[],
        })
        .unwrap();
    let follow = Follow {
        store: fx.store.clone(),
        outputs: Arc::default(),
        notify: Arc::new(|_| {}),
        session_id: session.clone(),
        instance_id: instance_id.into(),
    };
    follow.end(ExecOutcome::Finished {
        exit: Some(ExecExit::Code { code: 0 }),
        output: String::new(),
        collection: ProcessCollection::Pending {
            running: vec![group],
            detail: "强制终止后仍有 1 个成员在运行".into(),
        },
        process: Some(crate::supervisor::ExecProcess {
            leader: group,
            started_micros: None,
        }),
    });

    // 核对是按间隔进行的：几个间隔之后组里仍有成员，收束仍未确认。
    tokio::time::sleep(SETTLE_PROBE * 6).await;
    assert!(matches!(
        fx.view(&session).instance.collection,
        Some(ProcessCollection::Pending { .. })
    ));
    let refused = fx.terminals.restart(&session, None).await.unwrap_err();
    assert!(refused.contains("收束未确认"), "{refused}");
    assert_eq!(fx.view(&session).instance.instance_id, instance_id);

    straggler.kill().await.unwrap();
    let settled = fx
        .until(&session, |v| {
            v.instance.collection == Some(ProcessCollection::Collected { forced: true })
        })
        .await;
    assert_eq!(settled.instance.instance_id, instance_id);
    let restarted = fx.terminals.restart(&session, None).await.unwrap();
    assert_eq!(restarted.instance.seq, first.instance.seq + 2);
}

#[test]
fn kept_output_drops_the_oldest_chunks_beyond_the_limit_and_counts_their_bytes() {
    let mut output = Output::default();
    output.push("i1", OutputStream::Terminal, &vec![b'a'; OUTPUT_KEEP]);
    assert_eq!(
        (output.chunks.len(), output.dropped),
        (1, 0),
        "exactly at the limit nothing is dropped"
    );

    let chunk = output.push("i1", OutputStream::Stderr, b"b");
    assert_eq!(chunk.index, 1);
    assert_eq!(decode(&chunk.data), b"b");
    assert_eq!(output.chunks.len(), 1);
    assert_eq!(output.dropped, OUTPUT_KEEP as u64);
    assert_eq!(output.kept, 1);
}

#[tokio::test]
async fn an_instance_the_host_does_not_know_has_no_output_and_nothing_dropped() {
    let fx = fx_checked(false).await;
    assert_eq!(
        fx.terminals.output("unknown"),
        TerminalOutput {
            instance_id: "unknown".into(),
            chunks: vec![],
            dropped_bytes: 0,
        }
    );
}

#[tokio::test]
async fn an_instance_still_running_when_the_app_quits_is_lost_for_that_reason_not_a_run_ending() {
    let fx = fx().await;
    let started = fx.start(pty("sleep 60")).await;
    let leader = fx
        .running(&started.session_id)
        .await
        .instance
        .leader
        .unwrap();

    fx.terminals.close();
    let ended = fx.ended(&started.session_id).await;

    let TerminalState::Lost { detail } = &ended.instance.state else {
        panic!("{:?}", ended.instance.state);
    };
    assert!(detail.contains("应用退出"), "{detail}");
    assert!(!detail.contains("Run"), "a terminal is not a Run: {detail}");
    assert!(matches!(
        ended.instance.collection,
        Some(ProcessCollection::Collected { .. })
    ));
    assert!(!alive(leader));
}

#[tokio::test]
async fn a_collection_reported_while_its_session_still_runs_is_recorded_as_unconfirmed() {
    let fx = fx().await;
    let started = fx.start(pipes("exit 0")).await;
    let session = started.session_id.clone();
    fx.ended(&session).await;
    // 会话首进程是测试自己拉起、开了新会话的 sh：它把一个 sleep 放进另一个进程组后自己退出。
    // 组长的进程组已空，会话里却仍有进程在运行，回报却说已收束。
    let dir = tempfile::tempdir().unwrap();
    let marker = dir.path().join("job.pid");
    let script = format!(
        "/usr/bin/perl -e \"setpgrp(0,0); open(F,'>{}'); print F \\$\\$; close F; sleep 60\" &",
        marker.display()
    );
    let (_keep, pass) = std::io::pipe().unwrap();
    let mut command = tokio::process::Command::new("/bin/sh");
    command.args(["-c", &script]);
    durio_platform::current().own_session(&mut command, false, pass.into());
    let mut first_of_session = command.spawn().unwrap();
    let leader = first_of_session.id().unwrap();
    first_of_session.wait().await.unwrap();
    let job: u32 = loop {
        if let Ok(text) = std::fs::read_to_string(&marker)
            && !text.is_empty()
        {
            break text.trim().parse().unwrap();
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    };
    let grant = fx
        .store
        .lock()
        .unwrap()
        .terminal(&session)
        .unwrap()
        .unwrap()
        .grant;
    let instance_id = "synthetic-session";
    fx.store
        .lock()
        .unwrap()
        .add_terminal_instance(&NewInstance {
            id: instance_id,
            session_id: &session,
            grant: &grant,
            access: &[],
        })
        .unwrap();
    let follow = Follow {
        store: fx.store.clone(),
        outputs: Arc::default(),
        notify: Arc::new(|_| {}),
        session_id: session.clone(),
        instance_id: instance_id.into(),
    };
    follow.end(ExecOutcome::Finished {
        exit: Some(ExecExit::Code { code: 0 }),
        output: String::new(),
        collection: ProcessCollection::Collected { forced: false },
        process: Some(crate::supervisor::ExecProcess {
            leader,
            started_micros: None,
        }),
    });

    let recorded = fx.view(&session).instance.collection;
    assert!(
        matches!(&recorded, Some(ProcessCollection::Pending { running, .. }) if running.contains(&job)),
        "{recorded:?}"
    );
    // 组长的进程组早已空了：只看进程组就会马上记为已收束。
    tokio::time::sleep(SETTLE_PROBE * 6).await;
    assert!(matches!(
        fx.view(&session).instance.collection,
        Some(ProcessCollection::Pending { .. })
    ));
    assert!(fx.terminals.restart(&session, None).await.is_err());

    durio_platform::current()
        .signal_process(job, durio_platform::GroupSignal::Kill)
        .unwrap();
    fx.until(&session, |v| {
        matches!(
            v.instance.collection,
            Some(ProcessCollection::Collected { .. })
        )
    })
    .await;
}

#[tokio::test]
async fn an_instance_that_never_started_does_not_occupy_its_session() {
    let fx = fx().await;
    let started = fx.start(pipes("exit 0")).await;
    let session = started.session_id.clone();
    fx.ended(&session).await;
    let grant = fx
        .store
        .lock()
        .unwrap()
        .terminal(&session)
        .unwrap()
        .unwrap()
        .grant;
    fx.store
        .lock()
        .unwrap()
        .add_terminal_instance(&NewInstance {
            id: "synthetic-never-started",
            session_id: &session,
            grant: &grant,
            access: &[],
        })
        .unwrap();
    let follow = Follow {
        store: fx.store.clone(),
        outputs: Arc::default(),
        notify: Arc::new(|_| {}),
        session_id: session.clone(),
        instance_id: "synthetic-never-started".into(),
    };
    follow.end(ExecOutcome::StartFailed(
        "无法进入执行边界，命令未运行".into(),
    ));

    let restarted = fx.terminals.restart(&session, None).await.unwrap();
    assert_eq!(restarted.instance.seq, 3);
}
