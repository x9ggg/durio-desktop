//! 停止入口的有限协议夹具。命令只在监督器协议上模拟，不运行命令文本；不派生进程、不忽略 OS TERM。
//! Pending 的真实组只含测试自己创建的有限进程，成员观察不会把枚举结果交给信号函数。

use super::*;

pub(in crate::run_manager::tests) struct BoundedSupervisor {
    dir: tempfile::TempDir,
}

impl BoundedSupervisor {
    pub(in crate::run_manager::tests) fn new() -> Self {
        use std::os::unix::fs::PermissionsExt;
        let dir = tempfile::tempdir().unwrap();
        let script = dir.path().join("supervisor.cjs");
        let source = r#"
const fs = require('node:fs');
const net = require('node:net');
const readline = require('node:readline');
const directory = DIRECTORY;
const run = process.env.DURIO_SUPERVISOR_RUN;
const path = name => directory + '/' + run + '-' + name;
const mark = name => fs.writeFileSync(path(name), 'observed');
setTimeout(() => { mark('expired'); process.exit(91); }, 15000);
const socket = net.connect(process.env.DURIO_SUPERVISOR_SOCKET);
const send = frame => socket.write(JSON.stringify(frame) + '\n');
socket.on('connect', () => send({type: 'hello', protocolVersion: VERSION,
    runId: run, token: process.env.DURIO_SUPERVISOR_TOKEN}));
socket.on('end', () => { mark('closed'); process.exit(0); });
const active = new Map();
const services = new Map();
function takePending() {
    const pending = directory + '/pending.json';
    if (!fs.existsSync(pending)) return null;
    const process = JSON.parse(fs.readFileSync(pending));
    fs.unlinkSync(pending);
    return process;
}
const started = (execId, process) => send({type: 'started', execId, leader: process.pid, startedMicros: process.started});
const pendingCollection = process => ({state: 'pending', running: process.running ? [process.pid] : [], detail: 'probe unavailable'});
readline.createInterface({input: socket}).on('line', line => {
    const frame = JSON.parse(line);
    if (frame.type === 'exec') {
        mark('dispatched');
        const process = takePending();
        if (process) {
            started(frame.execId, process);
            send({type: 'finished', execId: frame.execId, exit: null, output: 'result unknown',
                collection: pendingCollection(process)});
        } else active.set(frame.execId, false);
    } else if (frame.type === 'spawn') {
        const process = takePending();
        if (!process) throw Error('no owned pending group');
        services.set(frame.execId, process);
        started(frame.execId, process);
    } else if (frame.type === 'stop') {
        mark('stopped');
        if (active.has(frame.execId)) active.set(frame.execId, true);
        const service = services.get(frame.execId);
        if (service) {
            send({type: 'exited', execId: frame.execId, exit: {kind: 'code', code: 5},
                collection: pendingCollection(service)});
            services.delete(frame.execId);
        }
    }
});
setInterval(() => {
    if (!fs.existsSync(path('go'))) return;
    for (const [execId, stopped] of active) {
        send({type: 'finished', execId, exit: {kind: 'code', code: stopped ? 5 : 0}, output: 'bounded result',
            collection: {state: 'collected', forced: false}});
        active.delete(execId);
    }
}, 10);
"#
        .replace("DIRECTORY", &serde_json::to_string(dir.path()).unwrap())
        .replace("VERSION", &durio_protocol::PROTOCOL_VERSION.to_string());
        std::fs::write(&script, source).unwrap();
        let program = dir.path().join("supervisor");
        std::fs::write(
            &program,
            format!(
                "#!/bin/sh\ncase \"$DURIO_SUPERVISOR_RUN\" in self-check-*) exec '{}' ;; esac\nexec '{}' '{}'\n",
                supervisor_program().display(),
                crate::test_support::pinned_node().display(),
                script.display(),
            ),
        )
        .unwrap();
        std::fs::set_permissions(&program, std::fs::Permissions::from_mode(0o700)).unwrap();
        Self { dir }
    }

    pub(in crate::run_manager::tests) fn program(&self) -> PathBuf {
        self.dir.path().join("supervisor")
    }

    fn mark(&self, run: &str, name: &str) -> PathBuf {
        self.dir.path().join(format!("{run}-{name}"))
    }

    async fn observed(&self, run: &str, name: &str) {
        for _ in 0..400 {
            if self.mark(run, name).exists() {
                return;
            }
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
        panic!("bounded supervisor never observed {name} for {run}");
    }

    async fn stopped_before_provider_grace(&self, run: &str) -> bool {
        // 时钟不前进，release 的延迟停止不能冒充 stop_run 已经停止在途命令。
        tokio::time::pause();
        let until = std::time::Instant::now() + Duration::from_secs(4);
        while !self.mark(run, "stopped").exists() && std::time::Instant::now() < until {
            tokio::task::yield_now().await;
        }
        let stopped = self.mark(run, "stopped").exists();
        tokio::time::resume();
        stopped
    }

    fn finish(&self, run: &str) {
        std::fs::write(self.mark(run, "go"), "finish").unwrap();
    }
    fn pending_group(&self, running: bool) -> tokio::process::Child {
        let mut command = tokio::process::Command::new("/bin/sleep");
        command.arg("5");
        self.launch_group(command, running)
    }

    pub(in crate::run_manager::tests) fn pending_service_group(&self) -> tokio::process::Child {
        let mut command = tokio::process::Command::new("/usr/bin/perl");
        command
            .args([
                "-e",
                "for (1 .. 2000) { exit if -e $ARGV[0]; select undef, undef, undef, .01; }",
            ])
            .arg(self.dir.path().join("release-service"));
        self.launch_group(command, true)
    }

    pub(in crate::run_manager::tests) fn release_service_group(&self) {
        std::fs::write(self.dir.path().join("release-service"), "finish").unwrap();
    }

    fn launch_group(
        &self,
        mut command: tokio::process::Command,
        running: bool,
    ) -> tokio::process::Child {
        use durio_platform::Platform;
        let platform = durio_platform::current();
        command
            .stdin(std::process::Stdio::null())
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null());
        platform.own_process_group(&mut command);
        let child = command.spawn().unwrap();
        let pid = child.id().unwrap();
        let process = platform.running_process(pid).unwrap().unwrap();
        assert_eq!(process.group, pid);
        std::fs::write(self.dir.path().join("pending.json"), serde_json::to_vec(&serde_json::json!({"pid": pid, "started": process.identity.started_micros, "running": running})).unwrap()).unwrap();
        child
    }
}

#[tokio::test]
async fn a_stopped_run_preserves_its_late_result_and_leaves_another_run_untouched() {
    let bounded = BoundedSupervisor::new();
    let fx = fx_supervised(Model::Fake, GatewayLaunch::development, bounded.program()).await;
    fx.withhold_cancels();
    let other = tempfile::tempdir().unwrap();
    let workspace = fx
        .store
        .lock()
        .unwrap()
        .register_workspace(other.path().to_str().unwrap())
        .unwrap()
        .id;
    let first = fx.start("durio-fake:shell-ok");
    let second = match fx
        .manager
        .start_run(&new_turn(&workspace, "durio-fake:shell-ok", &key()))
        .unwrap()
    {
        RunAcceptance::Accepted { run, .. } => run,
        other => panic!("accepted: {other:?}"),
    };
    bounded.observed(&first.id, "dispatched").await;
    bounded.observed(&second.id, "dispatched").await;
    let first_tool = fx.only_tool(&first.id).id;
    stopping(fx.manager.stop_run(&first.id));
    let stopped_immediately = bounded.stopped_before_provider_grace(&first.id).await;
    fx.finished(&first.id).await;
    // 已结束的 Run 仍须让在途命令用完整宽限交回真实结果；控制通道不能被安全网过早关闭。
    tokio::time::sleep(Duration::from_millis(2700)).await;
    let first_closed_early = bounded.mark(&first.id, "closed").exists();
    let second_was_stopped = bounded.mark(&second.id, "stopped").exists();
    bounded.finish(&first.id);
    bounded.finish(&second.id);
    let first_result = fx.tool_ended(&first.id, &first_tool).await;
    let second_result = fx.finished(&second.id).await;
    fx.shutdown().await;
    assert!(
        stopped_immediately,
        "the stop must reach its in-flight command before the Provider grace expires"
    );
    assert!(
        !first_closed_early,
        "a late result still within the effective grace must stay observable"
    );
    assert!(
        !second_was_stopped,
        "stopping and releasing one run must leave another run's command untouched"
    );
    assert_eq!(
        first_result.state,
        ToolCallState::Exited {
            exit_code: 5,
            signal: None
        },
        "keep the command's actual result after the Run ended"
    );
    assert_eq!(
        second_result.tool_calls[0].state,
        ToolCallState::Exited {
            exit_code: 0,
            signal: None
        }
    );
    assert_eq!(second_result.tool_calls[0].host_stop, None);
}

#[tokio::test]
async fn a_nonanswering_supervisor_is_closed_after_the_stop_grace() {
    let bounded = BoundedSupervisor::new();
    let fx = fx_supervised(Model::Fake, GatewayLaunch::development, bounded.program()).await;
    fx.withhold_cancels();
    let run = fx.start("durio-fake:shell-ok");
    bounded.observed(&run.id, "dispatched").await;
    let tool = fx.only_tool(&run.id).id;
    stopping(fx.manager.stop_run(&run.id));
    fx.finished(&run.id).await;
    tokio::time::sleep(Duration::from_secs(5)).await;
    let was_closed = bounded.mark(&run.id, "closed").exists();
    // 失败路径也先让有限夹具自然交回，不能留给断言失败后的 Drop 去清理。
    bounded.finish(&run.id);
    let ended = fx.tool_ended(&run.id, &tool).await;
    fx.shutdown().await;
    assert!(
        was_closed,
        "the safety net must close a supervisor that never answers the stop"
    );
    assert!(
        matches!(ended.state, ToolCallState::Unknown { .. }),
        "a closed connection cannot invent a command exit: {:?}",
        ended.state
    );
}

#[tokio::test]
async fn a_pending_collection_holds_the_workspace_until_the_known_group_exits() {
    for running in [false, true] {
        let bounded = BoundedSupervisor::new();
        let fx = fx_supervised(Model::Fake, GatewayLaunch::development, bounded.program()).await;
        let mut child = bounded.pending_group(running);
        let first = fx.start("durio-fake:shell-ok");
        let first_done = fx.finished(&first.id).await;
        let queued = fx.start_queued_in(&fx.workspace_id, "durio-fake:shell-ok");
        tokio::time::sleep(Duration::from_millis(150)).await;
        let dispatched_early = fx
            .store
            .lock()
            .unwrap()
            .queue_item(&queued.id)
            .unwrap()
            .is_some_and(|item| item.run_id.is_some());
        fx.events.lock().unwrap().clear();
        // 只等本测试创建的正 PID 自然退出；不根据枚举所得 PID 发信号，也不使用进程组清理。
        assert!(child.wait().await.unwrap().success());
        fx.unsettled(&first.id, 0).await;
        let second_run_id = fx.wait_queue_dispatched(&queued.id).await;
        bounded.observed(&second_run_id, "dispatched").await;
        let notified = fx
            .events
            .lock()
            .unwrap()
            .contains(&UiEvent::RunChanged(RunChanged {
                run_id: first.id.clone(),
            }));
        bounded.finish(&second_run_id);
        fx.finished(&second_run_id).await;
        let settled = fx.only_tool(&first.id);
        fx.shutdown().await;
        assert_eq!(
            first_done.run.unsettled_processes, 1,
            "an unobservable group remains pending"
        );
        assert!(
            !dispatched_early,
            "a pending writer must retain the Workspace"
        );
        assert!(
            notified,
            "settlement must refresh the originating Run's visible state"
        );
        assert_eq!(
            settled.collection,
            Some(ProcessCollection::Collected { forced: running }),
            "settlement preserves the collection's force fact"
        );
    }
}

#[tokio::test]
async fn settling_a_read_only_command_refreshes_its_originating_run_without_a_change_batch() {
    let bounded = BoundedSupervisor::new();
    let fx = fx_supervised(Model::Fake, GatewayLaunch::development, bounded.program()).await;
    let mut child = bounded.pending_group(false);
    let run = fx.start("durio-fake:read-path durio-path=durio-marker.txt");
    let done = fx.finished(&run.id).await;
    assert!(
        done.change_batches.is_empty(),
        "this read must have no batch-settlement notification to mask a missing process notification"
    );
    assert_eq!(done.run.unsettled_processes, 1);
    fx.events.lock().unwrap().clear();
    assert!(child.wait().await.unwrap().success());
    fx.unsettled(&run.id, 0).await;
    let expected = UiEvent::RunChanged(RunChanged {
        run_id: run.id.clone(),
    });
    for _ in 0..100 {
        if fx.events.lock().unwrap().contains(&expected) {
            break;
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    let refreshed = fx.events.lock().unwrap().contains(&expected);
    fx.shutdown().await;
    assert!(
        refreshed,
        "settling a read-only command must refresh its originating Run, even without a Change Batch"
    );
}
