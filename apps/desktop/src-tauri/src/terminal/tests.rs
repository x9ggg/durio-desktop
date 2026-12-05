//! 宿主一侧的终端：经真实的执行监督器、Seatbelt 与进程（只用合成值）。终端会话、进程实例与 Run 分开；
//! 输入、尺寸与停止只对当前实例生效；停止请求与实际结局分开记下；授权与边界与 Run 的命令相同。

use std::time::Duration;

use durio_platform::Platform;
use durio_protocol::app::IsolationCheck;
use durio_protocol::supervisor::{ExecExit, OutputStream, ProcessCollection, TermSize};
use durio_protocol::terminal::{
    ServiceState, StartTerminal, TerminalAnswer, TerminalMode, TerminalOutput, TerminalState,
    TerminalView,
};

use super::*;
use crate::data_area::AppDataArea;
use crate::store::NewInstance;
use crate::supervisor::{SupervisorHub, SupervisorLaunch};
use crate::test_support::{
    SERVE_PL, answer_from, free_port, registered_toolchain, supervisor_program,
};
use crate::workspace::{ProtectedDirs, Workbench};

const SIZE: TermSize = TermSize { rows: 24, cols: 80 };

mod git_environment;
mod managed_jobs;
mod quit;
mod review_boundaries;

struct Fx {
    /// 只有原有长寿命夹具需要兜底清理；有限命令变异 scope 不发清理信号。
    cleanup_on_drop: bool,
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
    writes: Arc<crate::write_lease::WriteCoordinator>,
    terminals: Arc<Terminals>,
    events: Arc<Mutex<Vec<UiEvent>>>,
    /// 宿主要求在外部浏览器打开的地址（测试不真的打开浏览器）。
    opened: Arc<Mutex<Vec<String>>>,
}

async fn fx() -> Fx {
    fx_checked(true).await
}

/// `self_check`：宿主启动时的隔离自检是否已运行（并通过）。
async fn fx_checked(self_check: bool) -> Fx {
    fx_with_program(self_check, supervisor_program()).await
}

async fn fx_with_program(self_check: bool, program: std::path::PathBuf) -> Fx {
    fx_in_home(self_check, program, None).await
}

async fn fx_in_home(
    self_check: bool,
    program: std::path::PathBuf,
    home: Option<std::path::PathBuf>,
) -> Fx {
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
        program,
        exec_area: exec_area.path().to_path_buf(),
    };
    let home = home.unwrap_or_else(|| data.path().join("synthetic-account-home"));
    std::fs::create_dir_all(&home).unwrap();
    let hub = Arc::new(SupervisorHub::start(area.clone(), launch, home.clone()));
    if self_check {
        assert_eq!(hub.self_check().await, IsolationCheck::Passed);
    }
    let workbench = Arc::new(Workbench::new(
        store.clone(),
        ProtectedDirs::new(&home, area.root()),
    ));
    let events: Arc<Mutex<Vec<UiEvent>>> = Arc::default();
    let seen = events.clone();
    let opened: Arc<Mutex<Vec<String>>> = Arc::default();
    let browser = opened.clone();
    let writes = crate::write_lease::WriteCoordinator::new();
    let terminals = Terminals::new(TerminalDeps {
        store: store.clone(),
        supervisors: hub.clone(),
        toolchain,
        workbench,
        writes: writes.clone(),
        notify: Arc::new(move |event| seen.lock().unwrap().push(event)),
        open_url: Arc::new(move |url| {
            browser.lock().unwrap().push(url.to_owned());
            Ok(())
        }),
    });
    Fx {
        cleanup_on_drop: true,
        _data: data,
        exec_area,
        _tools: tools,
        _project: project,
        area,
        workspace,
        workspace_id,
        store,
        hub,
        writes,
        terminals,
        events,
        opened,
    }
}

/// 用例在停止进程之前失败时，测试的运行时随之丢弃，执行监督器随句柄被强制结束，交互会话来不及收束而成为孤儿
/// （票 65 诊断）：夹具按记录的组长收回仍未结束的实例（组与会话里的进程）。用例被外部强杀时仍会残留。
impl Drop for Fx {
    fn drop(&mut self) {
        if !self.cleanup_on_drop {
            return;
        }
        let store = self.store.lock().unwrap_or_else(|e| e.into_inner());
        crate::test_support::kill_unended_terminals(&store);
    }
}

async fn finite_fx() -> Fx {
    let mut fx = fx().await;
    fx.cleanup_on_drop = false;
    fx
}

#[tokio::test]
async fn finite_control_keeps_both_inputs_rejects_pipe_resize_and_restarts_only_after_the_end() {
    let fx = finite_fx().await;
    let command = "printf 'READY\\n'; read -r -t 2 first; printf 'FIRST:%s\\n' \"$first\"; \
                   read -r -t 2 second; printf 'SECOND:%s\\n' \"$second\"; exit 4";
    let started = fx.start(pipes(command)).await;
    let id = &started.instance.instance_id;
    fx.until_output(id, OutputStream::Stdout, "READY").await;
    assert!(matches!(
        fx.terminals.resize(id, SIZE),
        TerminalAnswer::Refused { .. }
    ));
    assert_eq!(
        fx.terminals.input(id, "one\n", false),
        TerminalAnswer::Accepted
    );
    fx.until_output(id, OutputStream::Stdout, "FIRST:one").await;
    assert_eq!(
        fx.terminals.input(id, "two\n", true),
        TerminalAnswer::Accepted
    );
    let ended = fx.ended(&started.session_id).await;
    assert!(matches!(
        ended.instance.state,
        TerminalState::Exited {
            exit: Some(ExecExit::Code { code: 4 })
        }
    ));
    assert!(fx.text(id, OutputStream::Stdout).contains("SECOND:two"));

    let active = fx
        .start(pty("printf 'READY\\n'; read -r -t 2 ignored; exit 0"))
        .await;
    fx.until_output(
        &active.instance.instance_id,
        OutputStream::Terminal,
        "READY",
    )
    .await;
    assert_eq!(
        fx.terminals.resize(&active.instance.instance_id, SIZE),
        TerminalAnswer::Accepted
    );
    let restarted = tokio::time::timeout(
        Duration::from_secs(2),
        fx.terminals.restart(&active.session_id, None),
    )
    .await
    .expect("a completed stop wakes its restart without waiting for the entire collection budget")
    .expect("the previous instance must end before the replacement is returned");
    assert_ne!(restarted.instance.instance_id, active.instance.instance_id);
    assert_eq!(restarted.instance.seq, 2);
    // 新实例没有输入也会在 read 的有限期限后自行结束。
    fx.ended(&active.session_id).await;
}

#[test]
fn widening_each_independent_grant_dimension_requires_a_restart() {
    let base = ExecutionGrant {
        read_write: vec!["/work".into()],
        read_only: vec![],
        home: "/synthetic/home".into(),
        denied: vec![],
        mach_services: vec![],
        listen: vec![],
    };
    assert!(!widened(&base, &base));
    for dimension in 0..3 {
        let mut now = base.clone();
        match dimension {
            0 => now.read_write.push("/extra-write".into()),
            1 => now.read_only.push("/extra-read".into()),
            _ => now.mach_services.push("synthetic-service".into()),
        }
        assert!(widened(&base, &now), "grant dimension {dimension} grew");
        assert!(
            !widened(&now, &base),
            "a narrower grant is not pending expansion"
        );
    }
}

#[tokio::test]
async fn finite_ended_instances_never_become_restart_pending_when_a_rule_is_added() {
    let fx = finite_fx().await;
    let started = fx.start(pipes("exit 0")).await;
    fx.ended(&started.session_id).await;
    let extra = tempfile::tempdir().unwrap();
    fx.save_rule(&extra.path().canonicalize().unwrap());
    assert!(!fx.view(&started.session_id).instance.restart_pending);
}

#[tokio::test]
async fn finite_restart_keeps_waiting_for_a_result_within_the_collection_budget() {
    let program = tempfile::tempdir().unwrap();
    let script = program.path().join("finite-supervisor.cjs");
    let source = r#"
        const net = require('node:net');
        const readline = require('node:readline');
        const socket = net.connect(process.env.DURIO_SUPERVISOR_SOCKET);
        const send = frame => socket.write(JSON.stringify(frame) + '\n');
        setTimeout(() => process.exit(91), 8000);
        socket.on('error', () => process.exit(92));
        socket.on('close', () => process.exit(0));
        socket.on('connect', () => send({type:'hello', protocolVersion:PROTOCOL_VERSION,
            runId:process.env.DURIO_SUPERVISOR_RUN, token:process.env.DURIO_SUPERVISOR_TOKEN}));
        readline.createInterface({input:socket}).on('line', line => {
            const command = JSON.parse(line);
            if (command.type === 'spawn') {
                // 不报 Started：这个协议夹具从不伪造真实 PID，也不启动任何项目命令。
                send({type:'output',execId:command.execId,stream:'stdout',data:[82,69,65,68,89,10]});
            }
            if (command.type === 'stop') {
                setTimeout(() => send({type:'exited',execId:command.execId,
                    exit:{kind:'code',code:0},collection:{state:'collected',forced:false}}), 2000);
            }
        });
    "#.replace("PROTOCOL_VERSION", &durio_protocol::PROTOCOL_VERSION.to_string());
    std::fs::write(&script, source).unwrap();
    let quote =
        |path: &std::path::Path| format!("'{}'", path.display().to_string().replace('\'', "'\\''"));
    let wrapper = program.path().join("finite-supervisor");
    std::fs::write(&wrapper, format!(
        "#!/bin/sh\ncase \"$DURIO_SUPERVISOR_RUN\" in\nself-check-*) exec {} ;;\n*) exec {} {} ;;\nesac\n",
        quote(&supervisor_program()), quote(&crate::test_support::pinned_node()), quote(&script),
    )).unwrap();
    std::fs::set_permissions(
        &wrapper,
        std::os::unix::fs::PermissionsExt::from_mode(0o755),
    )
    .unwrap();
    let mut fx = fx_with_program(true, wrapper).await;
    fx.cleanup_on_drop = false;
    let started = fx.start(pipes("finite protocol fixture")).await;
    fx.until_output(&started.instance.instance_id, OutputStream::Stdout, "READY")
        .await;
    let restarted = fx
        .terminals
        .restart(&started.session_id, None)
        .await
        .expect("a result arriving after two seconds is still inside the stop/collection budget");
    assert_eq!(restarted.instance.seq, 2);
    assert_ne!(restarted.instance.instance_id, started.instance.instance_id);
    fx.terminals.close().await;
}

#[tokio::test]
async fn finite_session_members_keep_collection_pending_until_the_last_job_exits_naturally() {
    use tokio::io::AsyncBufReadExt;
    let fx = finite_fx().await;
    let started = fx.start(pipes("exit 0")).await;
    let session = started.session_id.clone();
    fx.ended(&session).await;
    // 只 fork 一个有限寿命作业。组长自行退出后，它留在同一 session 的另一组，2 秒后自然结束。
    let (_keep, pass) = std::io::pipe().unwrap();
    let mut command = tokio::process::Command::new("/usr/bin/perl");
    command.args(["-e", "my $p=fork(); die unless defined($p); if (!$p) { setpgrp(0,0); sleep 2; exit 0; } print qq($p\\n);"])
        .env_clear().stdin(std::process::Stdio::null()).stdout(std::process::Stdio::piped()).stderr(std::process::Stdio::null());
    let platform = durio_platform::current();
    platform.own_session(&mut command, false, pass.into());
    let mut leader = command.spawn().unwrap();
    drop(command);
    let session_pid = leader.id().unwrap();
    let mut line = String::new();
    tokio::io::BufReader::new(leader.stdout.take().unwrap())
        .read_line(&mut line)
        .await
        .unwrap();
    let job: u32 = line.trim().parse().unwrap();
    let identity = tokio::time::timeout(Duration::from_secs(1), async {
        loop {
            if let Some(process) = platform.running_process(job).unwrap()
                && process.group == job
            {
                break process;
            }
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
    })
    .await
    .expect("the finite child enters its own process group");
    assert_eq!(identity.identity.pid, job);
    assert_ne!(identity.group, session_pid);
    assert!(leader.wait().await.unwrap().success());
    let grant = fx
        .store
        .lock()
        .unwrap()
        .terminal(&session)
        .unwrap()
        .unwrap()
        .grant;
    let instance_id = "finite-session-job";
    fx.store
        .lock()
        .unwrap()
        .add_terminal_instance(&NewInstance {
            id: instance_id,
            session_id: &session,
            grant: &grant,
            access: &[],
            run_id: None,
        })
        .unwrap();
    let follow = Follow {
        runtime: tokio::runtime::Handle::current(),
        area: fx.terminals.area.clone(),
        store: fx.store.clone(),
        detach_meta: Arc::default(),
        supervisor: None,
        outputs: Arc::default(),
        notify: Arc::new(|_| {}),
        session_id: session.clone(),
        instance_id: instance_id.into(),
        run_id: None,
        write_scopes: Arc::new(Mutex::new(vec![crate::write_lease::WriteScope::new(
            &fx.workspace,
            None,
        )])),
        is_background_job: Arc::new(AtomicBool::new(false)),
        read_only_verified: Arc::new(AtomicBool::new(false)),
        started: Arc::new(AtomicBool::new(true)),
        service: None,
        hold: Arc::default(),
        kept: Arc::default(),
        settling: Arc::default(),
        watch_exit: None,
        completion: Arc::default(),
    };
    follow.end(ExecOutcome::Finished {
        exit: Some(ExecExit::Code { code: 0 }),
        output: String::new(),
        collection: ProcessCollection::Collected { forced: false },
        process: Some(crate::supervisor::ExecProcess {
            leader: session_pid,
            started_micros: None,
        }),
    });
    assert!(matches!(fx.view(&session).instance.collection,
        Some(ProcessCollection::Pending { ref running, .. }) if running.contains(&job)));
    tokio::time::sleep(SETTLE_PROBE * 3).await;
    assert_eq!(platform.running_process(job).unwrap(), Some(identity));
    assert!(
        matches!(
            fx.view(&session).instance.collection,
            Some(ProcessCollection::Pending { .. })
        ),
        "an empty leader group cannot release a session with a live job"
    );
    assert!(fx.terminals.restart(&session, None).await.is_err());
    // 返回成员列表始终只用于断言。没有 TERM、组信号或 KILL 清理；等已知有限作业自行结束。
    for _ in 0..120 {
        if platform.running_process(job).unwrap().is_none() {
            break;
        }
        tokio::time::sleep(Duration::from_millis(25)).await;
    }
    assert!(platform.running_process(job).unwrap().is_none());
    fx.until(&session, |v| {
        matches!(
            v.instance.collection,
            Some(ProcessCollection::Collected { .. })
        )
    })
    .await;
}

fn pty(command: &str) -> StartTerminal {
    StartTerminal {
        workspace_id: String::new(),
        command: command.into(),
        mode: TerminalMode::Pty { size: SIZE },
        service_port: None,
        read_only: None,
    }
}

fn pipes(command: &str) -> StartTerminal {
    StartTerminal {
        workspace_id: String::new(),
        command: command.into(),
        mode: TerminalMode::Pipes,
        service_port: None,
        read_only: None,
    }
}

fn pipes_in(workspace_id: &str, command: &str) -> StartTerminal {
    StartTerminal {
        workspace_id: workspace_id.into(),
        command: command.into(),
        mode: TerminalMode::Pipes,
        service_port: None,
        read_only: None,
    }
}

impl Fx {
    fn in_workspace(&self, mut request: StartTerminal) -> StartTerminal {
        if request.workspace_id.is_empty() {
            request.workspace_id = self.workspace_id.clone();
        }
        request
    }

    async fn start(&self, request: StartTerminal) -> TerminalView {
        let request = self.in_workspace(request);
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
        .unwrap()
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

    let refused = fx
        .terminals
        .start(&fx.in_workspace(pty("echo RAN > ran.txt")))
        .await;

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

    fx.terminals
        .revoke_rule(rule, || {
            fx.store
                .lock()
                .unwrap()
                .remove_workspace_rule(rule)
                .map_err(|e| e.to_string())
        })
        .unwrap();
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
            run_id: None,
        })
        .unwrap();
    let follow = Follow {
        runtime: tokio::runtime::Handle::current(),
        area: fx.terminals.area.clone(),
        store: fx.store.clone(),
        detach_meta: Arc::default(),
        supervisor: None,
        outputs: Arc::default(),
        notify: Arc::new(|_| {}),
        session_id: session.clone(),
        instance_id: instance_id.into(),
        run_id: None,
        write_scopes: Arc::new(Mutex::new(vec![crate::write_lease::WriteScope::new(
            &fx.workspace,
            None,
        )])),
        is_background_job: Arc::new(AtomicBool::new(false)),
        read_only_verified: Arc::new(AtomicBool::new(false)),
        started: Arc::new(AtomicBool::new(true)),
        service: None,
        hold: Arc::default(),
        kept: Arc::default(),
        settling: Arc::default(),
        watch_exit: None,
        completion: Arc::default(),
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

    fx.terminals.close().await;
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

/// 会话首进程是测试自己拉起、开了新会话的 sh：它把一个 sleep 放进另一个进程组后自己退出。返回会话首进程（已退出的
/// 组长）、那个仍在会话里的进程，以及要保持到用例结束的管道。
async fn session_left_with_a_job() -> (u32, u32, std::io::PipeReader) {
    let dir = tempfile::tempdir().unwrap();
    let marker = dir.path().join("job.pid");
    let script = format!(
        "/usr/bin/perl -e \"setpgrp(0,0); open(F,'>{}'); print F \\$\\$; close F; sleep 60\" &",
        marker.display()
    );
    let (keep, pass) = std::io::pipe().unwrap();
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
    (leader, job, keep)
}

#[tokio::test]
async fn a_collection_reported_while_its_session_still_runs_is_recorded_as_unconfirmed() {
    let fx = fx().await;
    let started = fx.start(pipes("exit 0")).await;
    let session = started.session_id.clone();
    fx.ended(&session).await;
    // 组长的进程组已空，会话里却仍有进程在运行，回报却说已收束。
    let (leader, job, _keep) = session_left_with_a_job().await;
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
            run_id: None,
        })
        .unwrap();
    let follow = Follow {
        runtime: tokio::runtime::Handle::current(),
        area: fx.terminals.area.clone(),
        store: fx.store.clone(),
        detach_meta: Arc::default(),
        supervisor: None,
        outputs: Arc::default(),
        notify: Arc::new(|_| {}),
        session_id: session.clone(),
        instance_id: instance_id.into(),
        run_id: None,
        write_scopes: Arc::new(Mutex::new(vec![crate::write_lease::WriteScope::new(
            &fx.workspace,
            None,
        )])),
        is_background_job: Arc::new(AtomicBool::new(false)),
        read_only_verified: Arc::new(AtomicBool::new(false)),
        started: Arc::new(AtomicBool::new(true)),
        service: None,
        hold: Arc::default(),
        kept: Arc::default(),
        settling: Arc::default(),
        watch_exit: None,
        completion: Arc::default(),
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
            run_id: None,
        })
        .unwrap();
    let follow = Follow {
        runtime: tokio::runtime::Handle::current(),
        area: fx.terminals.area.clone(),
        store: fx.store.clone(),
        detach_meta: Arc::default(),
        supervisor: None,
        outputs: Arc::default(),
        notify: Arc::new(|_| {}),
        session_id: session.clone(),
        instance_id: "synthetic-never-started".into(),
        run_id: None,
        write_scopes: Arc::new(Mutex::new(vec![crate::write_lease::WriteScope::new(
            &fx.workspace,
            None,
        )])),
        is_background_job: Arc::new(AtomicBool::new(false)),
        read_only_verified: Arc::new(AtomicBool::new(false)),
        started: Arc::new(AtomicBool::new(true)),
        service: None,
        hold: Arc::default(),
        kept: Arc::default(),
        settling: Arc::default(),
        watch_exit: None,
        completion: Arc::default(),
    };
    follow.end(ExecOutcome::StartFailed(
        "无法进入执行边界，命令未运行".into(),
    ));

    let restarted = fx.terminals.restart(&session, None).await.unwrap();
    assert_eq!(restarted.instance.seq, 3);
}

// ---- 开发服务器（票 65） ----

fn service(command: &str, port: u16) -> StartTerminal {
    StartTerminal {
        service_port: std::num::NonZeroU16::new(port),
        ..pipes(command)
    }
}

/// 无关进程（测试自己）在 `port` 上监听并对连接回 HTTP 应答；返回它答过的连接数。线程随测试进程结束。
fn unrelated_server(port: u16) -> Arc<std::sync::atomic::AtomicUsize> {
    use std::io::Write;
    let listener = std::net::TcpListener::bind(("127.0.0.1", port)).unwrap();
    let answered: Arc<std::sync::atomic::AtomicUsize> = Arc::default();
    let count = answered.clone();
    std::thread::spawn(move || {
        for mut stream in listener.incoming().flatten() {
            let _ = stream.write_all(b"HTTP/1.0 200 OK\r\nContent-Length: 9\r\n\r\nunrelated");
            count.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        }
    });
    answered
}

impl Fx {
    fn write_server(&self) {
        std::fs::write(self.workspace.join("serve.pl"), SERVE_PL).unwrap();
    }

    fn service_state(&self, session_id: &str) -> ServiceState {
        self.view(session_id).service.expect("a dev server").state
    }

    async fn until_service(
        &self,
        session_id: &str,
        done: impl Fn(&ServiceState) -> bool,
    ) -> TerminalView {
        self.until(session_id, |v| {
            v.service.as_ref().is_some_and(|s| done(&s.state))
        })
        .await
    }
}

#[tokio::test]
async fn a_dev_server_is_ready_only_once_its_own_listener_answers_and_the_browser_opens_that_address()
 {
    let fx = fx().await;
    fx.write_server();
    let port = free_port();
    let url = format!("http://127.0.0.1:{port}/");

    let started = fx
        .start(service(
            &format!("exec /usr/bin/perl serve.pl 127.0.0.1 {port}"),
            port,
        ))
        .await;
    let session = started.session_id.clone();
    let instance = started.instance.instance_id.clone();
    let ready = fx
        .until_service(&session, |s| matches!(s, ServiceState::Ready { .. }))
        .await;
    let opened = fx.terminals.open_service(&instance);

    let record = fx
        .store
        .lock()
        .unwrap()
        .terminal(&session)
        .unwrap()
        .unwrap();
    assert_eq!(
        record.grant.listen,
        vec![port],
        "the exception names only its port"
    );
    let shown = ready.service.unwrap();
    assert_eq!(shown.port, port);
    assert_eq!(shown.state, ServiceState::Ready { url: url.clone() });
    assert_eq!(shown.ready_address, Some(format!("127.0.0.1:{port}")));
    assert_eq!(opened, TerminalAnswer::Accepted);
    assert_eq!(*fx.opened.lock().unwrap(), vec![url.clone()]);
    fx.until_output(&instance, OutputStream::Stdout, "listening on")
        .await;
    // 就绪核对的那次请求，服务先记一行再应答；这一行经监督器的输出管道送达，可能晚于宿主看到应答。
    fx.until_output(&instance, OutputStream::Stdout, "request")
        .await;
    // 核对结论不变时不再通知界面（每次核对都通知会让列表反复重读）。
    let changes = || {
        fx.events
            .lock()
            .unwrap()
            .iter()
            .filter(|e| matches!(e, UiEvent::TerminalChanged(c) if c.session_id == session))
            .count()
    };
    let steady = changes();
    let requests = || {
        fx.text(&instance, OutputStream::Stdout)
            .matches("request")
            .count()
    };
    let asked = requests();
    tokio::time::sleep(Duration::from_millis(500)).await;
    assert_eq!(changes(), steady, "a steady ready check notified again");
    // 就绪之后只核对监听归属，不再向服务发请求（否则开发服务器的日志被核对请求淹没）。
    assert_eq!(requests(), asked, "the ready server kept being asked");

    // 就绪后自行退出：服务状态与实例的实际结局一致，记下的就绪地址仍在，浏览器不再为它打开。
    std::fs::write(fx.workspace.join("stop-serving"), "").unwrap();
    // 像浏览器一样再请求一次：合成服务应答完这个请求就退出。
    let last = tokio::task::spawn_blocking(move || {
        use std::io::{Read, Write};
        let mut stream = std::net::TcpStream::connect(("127.0.0.1", port)).unwrap();
        stream.write_all(b"GET / HTTP/1.0\r\n\r\n").unwrap();
        let mut text = String::new();
        let _ = stream.read_to_string(&mut text);
        text
    })
    .await
    .unwrap();
    assert!(last.ends_with("ok"), "{last}");
    let ended = fx.ended(&session).await;
    let after = fx.terminals.open_service(&instance);

    assert_eq!(
        ended.instance.state,
        TerminalState::Exited {
            exit: Some(ExecExit::Code { code: 0 })
        }
    );
    let service = ended.service.unwrap();
    assert_eq!(service.state, ServiceState::Exited);
    assert_eq!(service.ready_address, Some(format!("127.0.0.1:{port}")));
    assert!(matches!(after, TerminalAnswer::Refused { .. }), "{after:?}");
    assert_eq!(fx.opened.lock().unwrap().len(), 1);
}

#[tokio::test]
async fn a_port_held_by_another_process_refuses_the_start_and_leaves_that_process_serving() {
    let fx = fx().await;
    let port = free_port();
    let answered = unrelated_server(port);

    let refused = fx
        .terminals
        .start(&fx.in_workspace(service("exec /bin/sleep 30", port)))
        .await;

    let detail = refused.expect_err("an occupied port starts nothing");
    assert!(
        detail.contains(&port.to_string()) && detail.contains("占用"),
        "{detail}"
    );
    assert!(
        fx.terminals.list().unwrap().is_empty(),
        "no session was recorded"
    );
    assert!(
        answer_from(port).ends_with("unrelated"),
        "the other process still serves"
    );
    assert!(answered.load(std::sync::atomic::Ordering::SeqCst) >= 1);
}

#[tokio::test]
async fn a_listener_that_is_not_the_instances_own_never_makes_it_ready_and_a_stop_spares_it() {
    let fx = fx().await;
    let port = free_port();
    let started = fx.start(service("exec /bin/sleep 30", port)).await;
    let session = started.session_id.clone();
    let instance = started.instance.instance_id.clone();
    fx.running(&session).await;
    // 实例启动之后，一个无关进程占住了这个端口并正常应答 HTTP。
    let answered = unrelated_server(port);

    let unconfirmed = fx
        .until_service(&session, |s| matches!(s, ServiceState::Unconfirmed { .. }))
        .await;
    let opened = fx.terminals.open_service(&instance);
    let stop = fx.terminals.stop(&instance);
    let ended = fx.ended(&session).await;

    let ServiceState::Unconfirmed { detail } = unconfirmed.service.unwrap().state else {
        unreachable!()
    };
    assert!(detail.contains(&port.to_string()), "{detail}");
    assert!(
        answered.load(std::sync::atomic::Ordering::SeqCst) == 0,
        "readiness never asked the unrelated server"
    );
    assert!(
        matches!(opened, TerminalAnswer::Refused { .. }),
        "{opened:?}"
    );
    assert!(fx.opened.lock().unwrap().is_empty());
    assert_eq!(stop, TerminalAnswer::Accepted);
    assert!(
        matches!(ended.service.unwrap().state, ServiceState::Failed { .. }),
        "stopped before it was ever ready"
    );
    assert!(
        answer_from(port).ends_with("unrelated"),
        "the stop spared the unrelated server"
    );
}

#[tokio::test]
async fn a_server_that_cannot_listen_on_its_port_fails_before_it_is_ready() {
    let fx = fx().await;
    fx.write_server();
    let (port, other) = (free_port(), free_port());

    // 服务改用了另一个端口：没有那个端口的例外，监听被边界拒绝，进程在就绪前退出。
    let started = fx
        .start(service(
            &format!("exec /usr/bin/perl serve.pl 127.0.0.1 {other}"),
            port,
        ))
        .await;
    let ended = fx.ended(&started.session_id).await;

    assert!(
        matches!(ended.instance.state, TerminalState::Exited { exit: Some(ExecExit::Code { code }) } if code != 0),
        "{:?}",
        ended.instance.state
    );
    let service = ended.service.unwrap();
    assert!(
        matches!(service.state, ServiceState::Failed { .. }),
        "{:?}",
        service.state
    );
    assert_eq!(service.ready_address, None);
    assert!(
        fx.text(&started.instance.instance_id, OutputStream::Stderr)
            .contains("listen: Operation not permitted"),
        "{}",
        fx.text(&started.instance.instance_id, OutputStream::Stderr)
    );
}

#[tokio::test]
async fn a_server_listening_beyond_loopback_is_not_ready_and_says_so() {
    let fx = fx().await;
    fx.write_server();
    let port = free_port();

    let started = fx
        .start(service(
            &format!("exec /usr/bin/perl serve.pl 0.0.0.0 {port}"),
            port,
        ))
        .await;
    let session = started.session_id.clone();
    fx.until_output(
        &started.instance.instance_id,
        OutputStream::Stdout,
        "listening on",
    )
    .await;
    let unconfirmed = fx
        .until_service(
            &session,
            |s| matches!(s, ServiceState::Unconfirmed { detail } if detail.contains("0.0.0.0")),
        )
        .await;
    // 核对本身把它判为越出例外（立即未确认），而不是没起来、等期限到了才未确认。
    let leader = unconfirmed.instance.leader.expect("the server's leader");
    let found = super::service::owned(&durio_platform::current(), leader, port);
    fx.terminals.stop(&started.instance.instance_id);
    fx.ended(&session).await;

    let ServiceState::Unconfirmed { detail } = unconfirmed.service.unwrap().state else {
        unreachable!()
    };
    assert!(detail.contains(&format!("0.0.0.0:{port}")), "{detail}");
    assert!(
        found.is_err_and(|not| not.beyond),
        "the wildcard listener is beyond the exception"
    );
    assert!(fx.opened.lock().unwrap().is_empty());
}

#[tokio::test]
async fn when_control_of_a_ready_server_is_lost_its_state_is_unconfirmed() {
    let fx = fx().await;
    fx.write_server();
    let port = free_port();
    let started = fx
        .start(service(
            &format!("exec /usr/bin/perl serve.pl 127.0.0.1 {port}"),
            port,
        ))
        .await;
    let session = started.session_id.clone();
    fx.until_service(&session, |s| matches!(s, ServiceState::Ready { .. }))
        .await;
    let supervisor = fx
        .terminals
        .supervisor_pid_for_test(&started.instance.instance_id)
        .unwrap();

    durio_platform::current()
        .signal_process_group(supervisor, durio_platform::GroupSignal::Kill)
        .unwrap();
    let ended = fx.ended(&session).await;

    assert!(matches!(ended.instance.state, TerminalState::Lost { .. }));
    assert!(
        matches!(fx.service_state(&session), ServiceState::Unconfirmed { .. }),
        "{:?}",
        fx.service_state(&session)
    );
}

#[test]
fn the_service_state_follows_the_instances_real_end_before_any_check() {
    use super::service::{Check, state};
    use durio_protocol::terminal::TerminalInstanceView;
    let at = |s: TerminalState| TerminalInstanceView {
        instance_id: "i".into(),
        seq: 1,
        state: s,
        started_at: 0,
        leader: None,
        suspended_at: None,
        stop_requested_at: None,
        stop_reason: None,
        ended_at: None,
        collection: None,
        user_release: None,
        access: vec![],
        restart_pending: false,
        owner: durio_protocol::terminal::InstanceOwner::User,
    };
    let ready = Check::Ready("[::1]:5173".parse().unwrap());
    let unconfirmed = Check::Unconfirmed("没有应答".into());
    let exited = TerminalState::Exited { exit: None };
    let failed = |detail: &str| ServiceState::Failed {
        detail: detail.into(),
    };

    assert_eq!(
        state(&at(TerminalState::Starting), None, Some(&ready)),
        ServiceState::Starting
    );
    assert_eq!(
        state(&at(TerminalState::Running), None, None),
        ServiceState::Starting
    );
    assert_eq!(
        state(&at(TerminalState::Running), None, Some(&Check::Checking)),
        ServiceState::Starting
    );
    assert_eq!(
        state(&at(TerminalState::Running), None, Some(&ready)),
        ServiceState::Ready {
            url: "http://[::1]:5173/".into()
        }
    );
    assert_eq!(
        state(
            &at(TerminalState::Running),
            Some("[::1]:5173"),
            Some(&unconfirmed)
        ),
        ServiceState::Unconfirmed {
            detail: "没有应答".into()
        }
    );
    assert_eq!(
        state(&at(exited.clone()), Some("[::1]:5173"), Some(&ready)),
        ServiceState::Exited
    );
    assert_eq!(
        state(&at(exited), None, Some(&ready)),
        failed("就绪之前已退出")
    );
    assert_eq!(
        state(
            &at(TerminalState::StartFailed {
                detail: "无法进入执行边界".into()
            }),
            None,
            None
        ),
        failed("无法进入执行边界")
    );
    assert_eq!(
        state(
            &at(TerminalState::Lost {
                detail: "宿主已重新启动".into()
            }),
            Some("[::1]:5173"),
            None
        ),
        ServiceState::Unconfirmed {
            detail: "宿主已重新启动".into()
        }
    );
}

/// 只应答一次就关掉监听、进程继续运行的服务。
const SERVE_ONCE_PL: &str = r#"use IO::Socket::INET;
my $s = IO::Socket::INET->new(LocalAddr => "127.0.0.1", LocalPort => $ARGV[0], Listen => 5, ReuseAddr => 1)
    or die "listen: $!\n";
my $c = $s->accept;
my $request = <$c>;
print $c "HTTP/1.0 200 OK\r\nContent-Length: 2\r\n\r\nok";
close $c;
close $s;
sleep 30;
"#;

#[tokio::test]
async fn a_ready_server_whose_listener_goes_away_is_unconfirmed_at_once_and_never_starting_again() {
    let fx = fx().await;
    std::fs::write(fx.workspace.join("serve-once.pl"), SERVE_ONCE_PL).unwrap();
    let port = free_port();
    let started = fx
        .start(service(
            &format!("exec /usr/bin/perl serve-once.pl {port}"),
            port,
        ))
        .await;
    let session = started.session_id.clone();

    // 逐次读回状态，直到未确认：就绪之后不能再回到启动中（核对期限只管从未就绪的实例）。
    let mut seen = Vec::new();
    for _ in 0..4000 {
        let state = fx.service_state(&session);
        if seen.last() != Some(&state) {
            seen.push(state.clone());
        }
        if matches!(state, ServiceState::Unconfirmed { .. }) {
            break;
        }
        tokio::time::sleep(Duration::from_millis(5)).await;
    }
    fx.terminals.stop(&started.instance.instance_id);
    fx.ended(&session).await;

    let ready = seen
        .iter()
        .position(|s| matches!(s, ServiceState::Ready { .. }))
        .unwrap_or_else(|| panic!("never ready: {seen:?}"));
    assert!(
        seen[ready..].iter().all(|s| *s != ServiceState::Starting),
        "{seen:?}"
    );
    let Some(ServiceState::Unconfirmed { detail }) = seen.last() else {
        panic!("{seen:?}")
    };
    assert!(detail.contains("没有在端口"), "{detail}");
}

#[test]
fn a_listener_beyond_the_exception_is_unconfirmed_at_once_and_a_missing_one_only_when_overdue() {
    use super::service::{Check, NotReady, conclude};
    let address = "127.0.0.1:5173".parse().unwrap();
    let missing = || NotReady {
        detail: "没有监听".into(),
        beyond: false,
    };
    let beyond = || NotReady {
        detail: "在 0.0.0.0:5173 上监听".into(),
        beyond: true,
    };

    assert_eq!(conclude(Ok(address), false, false), Check::Ready(address));
    assert_eq!(conclude(Err(missing()), false, false), Check::Checking);
    assert_eq!(
        conclude(Err(missing()), false, true),
        Check::Unconfirmed("没有监听".into())
    );
    assert_eq!(
        conclude(Err(missing()), true, false),
        Check::Unconfirmed("没有监听".into())
    );
    assert_eq!(
        conclude(Err(beyond()), false, false),
        Check::Unconfirmed("在 0.0.0.0:5173 上监听".into())
    );
}

/// 宿主运行时结束（应用退出时 `Host::shutdown` 之后进程退出，或测试结束）而开发服务器仍在运行：先按应用退出的
/// 顺序关闭终端（`Terminals::close`），再丢弃运行时。返回服务的组长与之后它是否还在；仍在时测试按组收回它。
fn leader_after_the_runtime_ends(close_first: bool) -> (u32, bool) {
    let runtime = tokio::runtime::Runtime::new().unwrap();
    let (leader, fx) = runtime.block_on(async {
        let fx = fx().await;
        fx.write_server();
        let port = free_port();
        let started = fx
            .start(service(
                &format!("exec /usr/bin/perl serve.pl 127.0.0.1 {port}"),
                port,
            ))
            .await;
        let ready = fx
            .until_service(&started.session_id, |s| {
                matches!(s, ServiceState::Ready { .. })
            })
            .await;
        if close_first {
            fx.terminals.close().await;
        }
        (ready.instance.leader.unwrap(), fx)
    });
    drop(runtime);
    let mut survived = true;
    for _ in 0..120 {
        if !alive(leader) {
            survived = false;
            break;
        }
        std::thread::sleep(Duration::from_millis(25));
    }
    if survived {
        // 测试夹具自己收回，不留孤儿。
        let _ = durio_platform::current()
            .signal_process_group(leader, durio_platform::GroupSignal::Kill);
    }
    drop(fx);
    (leader, survived)
}

#[test]
fn a_dev_server_still_running_when_the_app_quits_is_collected_not_orphaned() {
    let (leader, survived) = leader_after_the_runtime_ends(true);

    assert!(!survived, "the server {leader} outlived the host");
}

/// 票 65：Run 的开发服务器实例持有该 Run 的写入归属，直到它的进程组与会话确认已收束；收束未确认时一直持有。
#[tokio::test]
async fn what_a_run_instance_holds_is_kept_until_its_collection_is_confirmed() {
    let fx = fx().await;
    let started = fx.start(pipes("exit 0")).await;
    let session = started.session_id.clone();
    fx.ended(&session).await;
    let (leader, job, _keep) = session_left_with_a_job().await;
    let grant = fx
        .store
        .lock()
        .unwrap()
        .terminal(&session)
        .unwrap()
        .unwrap()
        .grant;
    let instance_id = "synthetic-run-instance";
    fx.store
        .lock()
        .unwrap()
        .add_terminal_instance(&NewInstance {
            id: instance_id,
            session_id: &session,
            grant: &grant,
            access: &[],
            run_id: None,
        })
        .unwrap();
    let held = Arc::new(());
    let follow = Follow {
        runtime: tokio::runtime::Handle::current(),
        area: fx.terminals.area.clone(),
        store: fx.store.clone(),
        detach_meta: Arc::default(),
        supervisor: None,
        outputs: Arc::default(),
        notify: Arc::new(|_| {}),
        session_id: session.clone(),
        instance_id: instance_id.into(),
        run_id: None,
        write_scopes: Arc::new(Mutex::new(vec![crate::write_lease::WriteScope::new(
            &fx.workspace,
            None,
        )])),
        is_background_job: Arc::new(AtomicBool::new(false)),
        read_only_verified: Arc::new(AtomicBool::new(false)),
        started: Arc::new(AtomicBool::new(true)),
        service: None,
        hold: Arc::new(Mutex::new(Some(Box::new(held.clone())))),
        kept: Arc::default(),
        settling: Arc::default(),
        watch_exit: None,
        completion: Arc::default(),
    };
    let finished = |leader| ExecOutcome::Finished {
        exit: Some(ExecExit::Code { code: 0 }),
        output: String::new(),
        collection: ProcessCollection::Collected { forced: false },
        process: Some(crate::supervisor::ExecProcess {
            leader,
            started_micros: None,
        }),
    };
    follow.end(finished(leader));

    tokio::time::sleep(SETTLE_PROBE * 6).await;
    assert_eq!(
        Arc::strong_count(&held),
        2,
        "kept while the collection is unconfirmed"
    );

    durio_platform::current()
        .signal_process(job, durio_platform::GroupSignal::Kill)
        .unwrap();
    for _ in 0..200 {
        if Arc::strong_count(&held) == 1 {
            break;
        }
        tokio::time::sleep(SETTLE_PROBE).await;
    }
    assert_eq!(
        Arc::strong_count(&held),
        1,
        "released once its group and session are empty"
    );
    let collected = fx
        .store
        .lock()
        .unwrap()
        .terminal_instance_for_test(instance_id)
        .unwrap();
    assert!(matches!(
        collected.collection,
        Some(ProcessCollection::Collected { .. })
    ));

    // 收束已确认的实例：结局记下时即放开。
    let released = Arc::new(());
    let at_once = Follow {
        instance_id: "synthetic-run-instance-2".into(),
        hold: Arc::new(Mutex::new(Some(Box::new(released.clone())))),
        ..follow
    };
    at_once.end(ExecOutcome::StartFailed("never started".into()));
    assert_eq!(Arc::strong_count(&released), 1);
}

/// 票 147：显式 `workspace_id` 启动到目标 Workspace 根目录，拒绝缺失／已移除／不可用 Workspace；
/// `list_for` 按项目聚合全部根并支持可选过滤，切换项目后活跃终端仍可通过 `list_active` 可见并停止。
#[tokio::test]
async fn explicit_workspace_id_runs_in_target_root_refuses_removed_and_keeps_active_stoppable_across_switch()
 {
    use durio_protocol::app::{AddWorkspace, OpenWorkspace};

    let fx = fx().await;
    let project_id = fx
        .terminals
        .workbench
        .current_project()
        .unwrap()
        .unwrap()
        .project
        .id;

    let extra = tempfile::tempdir().unwrap();
    let api_dir = extra.path().join("api");
    std::fs::create_dir_all(&api_dir).unwrap();
    let api_root = api_dir.canonicalize().unwrap();
    let AddWorkspace::Added { view: api_view, .. } = fx
        .terminals
        .workbench
        .add_workspace(&project_id, async { Ok(Some(api_root.clone())) })
        .await
    else {
        panic!("expected api workspace added to current project");
    };
    let ws_a = fx.workspace_id.clone();
    let ws_b = api_view.workspace.id.clone();

    // 1. While ws_a is active, start a terminal explicitly targeting ws_b.
    let in_b = fx
        .terminals
        .start(&pipes_in(&ws_b, "printf 'from-api\\n' > target-check.txt"))
        .await
        .unwrap();
    assert_eq!(in_b.workspace_id, ws_b);
    assert_eq!(in_b.workspace_label, "api");
    assert!(!in_b.workspace_removed);
    fx.ended(&in_b.session_id).await;
    assert_eq!(
        std::fs::read_to_string(api_root.join("target-check.txt")).unwrap(),
        "from-api\n"
    );
    assert!(
        !fx.workspace.join("target-check.txt").exists(),
        "explicit workspace_id must run in target root, never in the active Workspace"
    );

    // 2. Start a long-running terminal in ws_a, then switch to another Project.
    let running = fx
        .terminals
        .start(&pipes_in(&ws_a, "printf 'READY\\n'; exec /bin/sleep 30"))
        .await
        .unwrap();
    fx.until_output(&running.instance.instance_id, OutputStream::Stdout, "READY")
        .await;

    let other_dir = extra.path().join("other-project");
    std::fs::create_dir_all(&other_dir).unwrap();
    let OpenWorkspace::Opened { .. } = fx
        .terminals
        .workbench
        .open(async { Ok(Some(other_dir.clone())) })
        .await
    else {
        panic!("expected opening other project");
    };

    // 3. Project listing still returns both Workspaces of project 1; optional workspace filter narrows it.
    let all_p1 = fx.terminals.list_for(Some(&project_id), None).unwrap();
    assert_eq!(all_p1.len(), 2);
    assert!(all_p1.iter().any(|t| t.workspace_id == ws_a));
    assert!(
        all_p1
            .iter()
            .any(|t| t.workspace_id == ws_b && t.workspace_label == "api")
    );

    let only_b = fx
        .terminals
        .list_for(Some(&project_id), Some(&ws_b))
        .unwrap();
    assert_eq!(only_b.len(), 1);
    assert_eq!(only_b[0].session_id, in_b.session_id);

    // 4. After switching to another Project, active terminal stays visible via list_active and can be stopped.
    let active = fx.terminals.list_active().unwrap();
    assert!(
        active
            .iter()
            .any(|t| t.instance.instance_id == running.instance.instance_id),
        "switching Project must not hide active terminals: {active:?}"
    );
    assert_eq!(
        fx.terminals.stop(&running.instance.instance_id),
        TerminalAnswer::Accepted
    );
    for _ in 0..400 {
        let view = fx
            .terminals
            .instance_view(&running.instance.instance_id)
            .unwrap();
        if view.instance.ended_at.is_some() {
            break;
        }
        tokio::time::sleep(Duration::from_millis(25)).await;
    }

    // 5. Refuse empty, missing, soft-removed, and unavailable Workspaces without leaving records.
    assert!(fx.terminals.start(&pipes_in("", "exit 0")).await.is_err());
    assert!(
        fx.terminals
            .start(&pipes_in("nonexistent-ws", "exit 0"))
            .await
            .is_err()
    );

    fx.store.lock().unwrap().inject_failure_for_test(&format!(
        "UPDATE workspace SET removed_at = 99999 WHERE id = '{ws_b}'"
    ));
    let removed_err = fx
        .terminals
        .start(&pipes_in(&ws_b, "exit 0"))
        .await
        .expect_err("soft-removed Workspace must be refused");
    assert!(removed_err.contains("不存在或已移除"), "{removed_err}");
    let listed_removed = fx
        .terminals
        .list_for(Some(&project_id), Some(&ws_b))
        .unwrap();
    assert_eq!(listed_removed.len(), 1);
    assert!(listed_removed[0].workspace_removed);

    let gone_dir = extra.path().join("gone-ws");
    std::fs::create_dir_all(&gone_dir).unwrap();
    let AddWorkspace::Added {
        view: gone_view, ..
    } = fx
        .terminals
        .workbench
        .add_workspace(&project_id, async { Ok(Some(gone_dir.clone())) })
        .await
    else {
        panic!("expected gone-ws added");
    };
    std::fs::remove_dir(&gone_dir).unwrap();
    let unavailable_err = fx
        .terminals
        .start(&pipes_in(&gone_view.workspace.id, "exit 0"))
        .await
        .expect_err("unavailable Workspace must be refused");
    assert!(unavailable_err.contains("不可用"), "{unavailable_err}");
    assert!(
        fx.terminals
            .list_for(Some(&project_id), Some(&gone_view.workspace.id))
            .unwrap()
            .is_empty()
    );
}

/// 票 147（审查回归）：Workspace 已软移除或目录不可用时，restart 必须在停止旧实例之前拒绝，不得误杀仍在运行的终端。
#[tokio::test]
async fn restart_refuses_removed_and_unavailable_workspace_without_killing_live_terminal() {
    use durio_protocol::app::AddWorkspace;

    let fx = fx().await;
    let project_id = fx
        .terminals
        .workbench
        .current_project()
        .unwrap()
        .unwrap()
        .project
        .id;

    let extra = tempfile::tempdir().unwrap();
    let dir_removed = extra.path().join("ws-removed");
    let dir_gone = extra.path().join("ws-gone");
    std::fs::create_dir_all(&dir_removed).unwrap();
    std::fs::create_dir_all(&dir_gone).unwrap();
    let AddWorkspace::Added {
        view: v_removed, ..
    } = fx
        .terminals
        .workbench
        .add_workspace(&project_id, async { Ok(Some(dir_removed.clone())) })
        .await
    else {
        panic!("expected ws-removed added");
    };
    let AddWorkspace::Added { view: v_gone, .. } = fx
        .terminals
        .workbench
        .add_workspace(&project_id, async { Ok(Some(dir_gone.clone())) })
        .await
    else {
        panic!("expected ws-gone added");
    };

    // 1. Soft-removed Workspace: live terminal stays alive after restart refusal.
    let live_removed = fx
        .terminals
        .start(&pipes_in(
            &v_removed.workspace.id,
            "printf 'READY\\n'; exec /bin/sleep 30",
        ))
        .await
        .unwrap();
    fx.until_output(
        &live_removed.instance.instance_id,
        OutputStream::Stdout,
        "READY",
    )
    .await;
    fx.store.lock().unwrap().inject_failure_for_test(&format!(
        "UPDATE workspace SET removed_at = 99999 WHERE id = '{}'",
        v_removed.workspace.id
    ));
    let err = fx
        .terminals
        .restart(&live_removed.session_id, None)
        .await
        .expect_err("restart on soft-removed Workspace must be refused");
    assert!(err.contains("不存在或已移除"), "{err}");
    let still_live = fx
        .terminals
        .instance_view(&live_removed.instance.instance_id)
        .unwrap();
    assert!(still_live.instance.ended_at.is_none(), "{still_live:?}");
    assert!(still_live.instance.stop_reason.is_none(), "{still_live:?}");
    assert_eq!(
        fx.terminals.stop(&live_removed.instance.instance_id),
        TerminalAnswer::Accepted
    );
    fx.ended(&live_removed.session_id).await;

    // 2. Unavailable Workspace (directory deleted): live terminal stays alive after restart refusal.
    let live_gone = fx
        .terminals
        .start(&pipes_in(
            &v_gone.workspace.id,
            "printf 'READY\\n'; exec /bin/sleep 30",
        ))
        .await
        .unwrap();
    fx.until_output(
        &live_gone.instance.instance_id,
        OutputStream::Stdout,
        "READY",
    )
    .await;
    std::fs::remove_dir(&dir_gone).unwrap();
    let err = fx
        .terminals
        .restart(&live_gone.session_id, None)
        .await
        .expect_err("restart on unavailable Workspace must be refused");
    assert!(err.contains("不可用"), "{err}");
    let still_live = fx
        .terminals
        .instance_view(&live_gone.instance.instance_id)
        .unwrap();
    assert!(still_live.instance.ended_at.is_none(), "{still_live:?}");
    assert!(still_live.instance.stop_reason.is_none(), "{still_live:?}");
    assert_eq!(
        fx.terminals.stop(&live_gone.instance.instance_id),
        TerminalAnswer::Accepted
    );
    fx.ended(&live_gone.session_id).await;
}

/// 票 171（P0-3）：停止请求落盘失败（模拟满盘 / DB 写失败）时，用户 `stop` 与退出 `request_quit_stop`
/// 绝不能只报错而不发停止信号：必须记录缺口、继续终止运行中实例，并诚实报告「已尝试停止但未落盘」。
#[tokio::test]
async fn stop_and_quit_stop_still_terminate_process_when_stop_write_fails_on_disk_full() {
    let fx = fx().await;
    let first = fx
        .start(pipes("printf 'READY\\n'; exec /bin/sleep 30"))
        .await;
    fx.until_output(&first.instance.instance_id, OutputStream::Stdout, "READY")
        .await;
    let second = fx
        .start(pipes("printf 'READY\\n'; exec /bin/sleep 30"))
        .await;
    fx.until_output(&second.instance.instance_id, OutputStream::Stdout, "READY")
        .await;

    fx.store.lock().unwrap().inject_failure_for_test(
        "CREATE TRIGGER fail_terminal_stop BEFORE UPDATE OF stop_requested_at ON terminal_instance
         BEGIN SELECT RAISE(ABORT, 'injected terminal stop write failure'); END",
    );

    let answer = fx.terminals.stop(&first.instance.instance_id);
    assert!(
        matches!(
            &answer,
            TerminalAnswer::AttemptedUnpersisted { detail, outcome }
                if detail.contains("injected terminal stop write failure")
                    && outcome.dispatch_sealed_or_stop_attempted
                    && !outcome.intent_persisted
                    && !outcome.collection_confirmed
        ),
        "disk-full stop must still attempt stop and report AttemptedUnpersisted: {answer:?}"
    );
    fx.ended(&first.session_id).await;

    let quit_err = fx
        .terminals
        .request_quit_stop(&second.instance.instance_id)
        .expect_err("unpersisted quit stop must report persistence gap honestly");
    assert!(
        quit_err.contains("injected terminal stop write failure"),
        "{quit_err}"
    );
    fx.ended(&second.session_id).await;
    fx.terminals.close().await;
}

/// 票 171（P1-1 / B15）：经真实 `Terminals::launch_for_run` 与真实 `durio-supervisor` 进程退出／收束链路，
/// 验证 `end_terminal_instance` 与 `settle_terminal_collection` 写库失败时绝不静默吞错或释放 `Hold`：
/// 问题必须记入 `terminals.close()` 返回列表，且两个 `Hold` 都必须保留在 `kept` 中。
#[tokio::test]
async fn terminal_follow_write_and_settle_failures_never_swallow_errors_or_drop_holds() {
    use std::sync::atomic::{AtomicBool, Ordering};

    struct DropProbe(Arc<AtomicBool>);
    impl Drop for DropProbe {
        fn drop(&mut self) {
            self.0.store(true, Ordering::SeqCst);
        }
    }

    let fx = finite_fx().await;
    let binding = durio_protocol::app::ProviderBinding {
        agent_provider: "pi-sdk".into(),
        sdk_package: "@earendil-works/pi-coding-agent".into(),
        sdk_version: "1.4.0".into(),
        adapter_version: "0.1.0".into(),
        service_id: None,
        model_service: "synthetic".into(),
        model_id: "fake-model".into(),
        protocol: "openai-responses".into(),
        upstream_base_url: "http://127.0.0.1:1/v1".into(),
        relay_endpoint: "http://127.0.0.1:2/runs/run-terminal-sweep/v1".into(),
        credential_source: None,
        model_source: None,
        parameters: None,
    };
    let run_id = fx
        .store
        .lock()
        .unwrap()
        .accept_run(crate::store::NewRun {
            run_id: "run-terminal-sweep",
            workspace_id: &fx.workspace_id,
            input: "terminal sweep test",
            binding: &binding,
        })
        .unwrap()
        .id;

    let gate_file = fx.workspace.join("go-end");
    let prepared_end = fx
        .terminals
        .prepare(&fx.workspace_id, "inst-end-fail")
        .unwrap();
    let sup_end = Arc::new(fx.hub.spawn("run-terminal-sweep-end").await.unwrap());
    let dropped_end = Arc::new(AtomicBool::new(false));
    let port_end = free_port();
    let _sess_end = fx
        .terminals
        .launch_for_run(
            "inst-end-fail",
            RunService {
                run_id: run_id.clone(),
                workspace_id: fx.workspace_id.clone(),
                root: prepared_end.root,
                command: "while [ ! -f go-end ]; do sleep 0.05; done; exit 0".into(),
                port: port_end,
                authorized: prepared_end.authorized,
                access: prepared_end.access,
                hold: Box::new(DropProbe(dropped_end.clone())),
            },
            sup_end,
        )
        .unwrap();

    // 2. 启动第二个真实进程：组长立即退出并把有限子进程（0.8 秒后自行退出）留在同一会话新进程组，
    // 真实触发 `Pending` → 后台 `settle` → `settle_terminal_collection` 写库路径。
    let gate_settle = fx.workspace.join("go-settle");
    let prepared_settle = fx
        .terminals
        .prepare(&fx.workspace_id, "inst-settle-fail")
        .unwrap();
    let sup_settle = Arc::new(fx.hub.spawn("run-terminal-sweep-settle").await.unwrap());
    let dropped_settle = Arc::new(AtomicBool::new(false));
    let port_settle = free_port();
    let _sess_settle = fx
        .terminals
        .launch_for_run(
            "inst-settle-fail",
            RunService {
                run_id,
                workspace_id: fx.workspace_id.clone(),
                root: prepared_settle.root,
                command: "/usr/bin/perl -e 'while (!-f \"go-settle\") { select(undef,undef,undef,0.05); } my $p=fork(); die unless defined($p); if (!$p) { setpgrp(0,0); open STDIN, \"<\", \"/dev/null\"; open STDOUT, \">\", \"/dev/null\"; open STDERR, \">\", \"/dev/null\"; select(undef,undef,undef,0.6); exit 0; } exit 0;'".into(),
                port: port_settle,
                authorized: prepared_settle.authorized,
                access: prepared_settle.access,
                hold: Box::new(DropProbe(dropped_settle.clone())),
            },
            sup_settle,
        )
        .unwrap();

    fx.store.lock().unwrap().inject_failure_for_test(
        "CREATE TRIGGER fail_end_instance BEFORE UPDATE OF ended_at ON terminal_instance
         WHEN NEW.id = 'inst-end-fail'
         BEGIN SELECT RAISE(ABORT, 'injected end_terminal_instance failure'); END;
         CREATE TRIGGER fail_settle_instance BEFORE UPDATE OF collection ON terminal_instance
         WHEN NEW.id = 'inst-settle-fail' AND json_extract(NEW.collection, '$.state') != 'pending'
         BEGIN SELECT RAISE(ABORT, 'injected settle_terminal_collection failure'); END;",
    );

    // 放行两个真实子进程，等待真实监督器收束与写库触发器命中。
    std::fs::write(&gate_file, "go\n").unwrap();
    std::fs::write(&gate_settle, "go\n").unwrap();

    for _ in 0..200 {
        let (has_end, has_settle) = {
            let guard = unpoisoned(&fx.terminals.completion);
            (
                guard
                    .problems
                    .iter()
                    .any(|p| p.contains("injected end_terminal_instance failure")),
                guard
                    .problems
                    .iter()
                    .any(|p| p.contains("injected settle_terminal_collection failure")),
            )
        };
        if has_end && has_settle {
            break;
        }
        tokio::time::sleep(Duration::from_millis(25)).await;
    }

    let problems = fx.terminals.close().await;
    assert!(
        problems
            .iter()
            .any(|p| p.contains("injected end_terminal_instance failure")),
        "real-supervisor end_terminal_instance failure must surface in close() problems: {problems:?}"
    );
    assert!(
        problems
            .iter()
            .any(|p| p.contains("injected settle_terminal_collection failure")),
        "real-supervisor settle_terminal_collection failure must surface in close() problems: {problems:?}"
    );
    assert!(
        !dropped_end.load(Ordering::SeqCst),
        "hold must be retained when end_terminal_instance fails via real supervisor exit"
    );
    assert!(
        !dropped_settle.load(Ordering::SeqCst),
        "hold must be retained when settle_terminal_collection fails via real supervisor settle"
    );
    assert_eq!(unpoisoned(&fx.terminals.kept).len(), 2);
}
