//! 票 72：Gateway 崩溃与宿主重启后的核对。Gateway 用假脚本（按协议握手、发事件后退出）或真实 Gateway；宿主重启经
//! 真实入口（同一应用数据区上再次启动），强杀用子进程 SIGKILL。

use crate::gateway::RestartPolicy;

mod quit;
mod user_release;

use super::*;

/// 重启很快（测试不等部署默认的 1 s），窗口内次数足够多。
fn quick_restart(delay_ms: u64) -> Option<RestartPolicy> {
    Some(RestartPolicy {
        delays: vec![Duration::from_millis(delay_ms)],
        window: Duration::from_secs(60),
        limit: 100,
    })
}

impl Fx {
    /// 等 Gateway 连上一个不是 `previous` 的实例，返回它的身份。
    async fn connected_after(&self, previous: Option<&str>) -> String {
        let mut status = self.gateway.as_ref().unwrap().status();
        let connected = status.wait_for(|u| {
            matches!(&u.status, GatewayStatus::Connected { gateway_instance_id, .. }
                if Some(gateway_instance_id.as_str()) != previous)
        });
        let update = tokio::time::timeout(Duration::from_secs(20), connected)
            .await
            .expect("no new instance connected")
            .unwrap()
            .clone();
        let GatewayStatus::Connected {
            gateway_instance_id,
            ..
        } = update.status
        else {
            unreachable!()
        };
        gateway_instance_id
    }

    /// 等宿主可以受理新 Run（Gateway 已连上）。
    async fn ready_for_runs(&self) {
        for _ in 0..400 {
            if self.manager.readiness().blocked.is_none() {
                return;
            }
            tokio::time::sleep(Duration::from_millis(25)).await;
        }
        panic!("never ready: {:?}", self.manager.readiness().blocked);
    }
}

/// 票 56 交接：同一连接上断开之前已收到的事件先生效，再处理断开。假 Gateway 收到 startRun 后连发 40 段输出与
/// 结束事件，随即关闭连接并退出：事件循环同时有帧与断开可处理时，不能先按断开结束 Run 而让结束事件只记录不生效。
#[tokio::test]
async fn events_received_before_a_disconnect_take_effect_before_the_disconnect_is_handled() {
    let fx = fx_with(Model::Fake, |area| GatewayLaunch {
        restart: quick_restart(20),
        ..fake_gateway(
            area,
            FAKE_PI,
            r#"s.on('data', (d) => { for (const line of String(d).split('\n').filter(Boolean)) {
                 const f = JSON.parse(line);
                 if (f.type !== 'startRun') continue;
                 ev(f.runId, { type: 'started' });
                 for (let i = 0; i < 40; i++) ev(f.runId, { type: 'output', delta: 'x' });
                 ev(f.runId, { type: 'finished', outcome: { kind: 'completed', text: 'DONE' } });
                 s.end(() => process.exit(0));
               } });"#,
        )
    })
    .await;

    let mut previous = None;
    for round in 0..3 {
        // 每轮用一个新实例：上一轮的实例在发完事件后退出，在它上面受理的 Run 会随它断开而失败（这是正确的）。
        previous = Some(fx.connected_after(previous.as_deref()).await);
        fx.ready_for_runs().await;
        let run = fx.start("hello");
        let detail = fx.finished(&run.id).await;
        assert_eq!(
            detail.run.status,
            RunStatus::Completed,
            "round {round}: the finish received before the disconnect takes effect"
        );
        assert_eq!(detail.run.output.as_deref(), Some("DONE"));
    }
    fx.shutdown().await;
}

/// 连接恢复不等于原执行恢复：Gateway 运行中崩溃（重启退避为 0，断开、重启与新连接的状态可能合并成一次通知），
/// 断开时执行中的 Run 记为 Gateway 阶段失败；重启连上的新实例不接手它，宿主也不向新实例重发它；新输入在新实例上
/// 受理并照常结束。
#[tokio::test]
async fn a_run_cut_off_by_a_gateway_crash_stays_failed_after_the_restart_and_new_runs_use_the_new_instance()
 {
    let marker = tempfile::tempdir().unwrap();
    let starts = marker.path().join("starts");
    let script = format!(
        r#"const fs = require('node:fs'); const mine = [];
           s.on('data', (d) => {{ for (const line of String(d).split('\n').filter(Boolean)) {{
             const f = JSON.parse(line);
             if (f.type !== 'startRun') continue;
             fs.appendFileSync({starts:?}, process.pid + ' ' + f.runId + '\n');
             ev(f.runId, {{ type: 'started' }});
             const first = fs.readFileSync({starts:?}, 'utf8').trim().split('\n').length === 1;
             if (first) setTimeout(() => process.exit(3), 100);
             else ev(f.runId, {{ type: 'finished', outcome: {{ kind: 'completed', text: 'SECOND' }} }});
           }} }});"#
    );
    let fx = fx_with(Model::Fake, |area| GatewayLaunch {
        restart: quick_restart(0),
        ..fake_gateway(area, FAKE_PI, &script)
    })
    .await;

    let cut = fx.start("first");
    let failed = fx.finished(&cut.id).await;
    fx.ready_for_runs().await;
    let next = fx.start("second");
    let completed = fx.finished(&next.id).await;

    assert!(
        matches!(
            &failed.run.status,
            RunStatus::Failed { stage: RunFailureStage::Gateway, detail } if detail.contains("Gateway 已断开")
        ),
        "{:?}",
        failed.run.status
    );
    assert_eq!(completed.run.status, RunStatus::Completed);
    assert_eq!(completed.run.output.as_deref(), Some("SECOND"));
    let after = fx.manager.run_detail(&cut.id).unwrap().unwrap();
    assert_eq!(
        after.run.status, failed.run.status,
        "not resumed by the restart"
    );
    let starts = std::fs::read_to_string(&starts).unwrap();
    let lines: Vec<(&str, &str)> = starts.lines().map(|l| l.split_once(' ').unwrap()).collect();
    assert_eq!(lines.len(), 2, "{starts}");
    assert_ne!(
        lines[0].0, lines[1].0,
        "the second run went to a new instance"
    );
    assert_eq!(
        (lines[0].1, lines[1].1),
        (cut.id.as_str(), next.id.as_str()),
        "the cut-off run was never sent to the new instance"
    );
    fx.shutdown().await;
}

// ---- 宿主重启后的核对（真实入口：同一应用数据区上再次启动宿主）----

use std::sync::Arc as StdArc;

use durio_protocol::supervisor::ProcessCollection;

use crate::host::{Host, Launched};
use crate::model_service::ModelSources;
use crate::store::{OUTCOME_UNKNOWN, RUN_INTERRUPTED};

/// 在 `data` 上启动宿主（上次的宿主已不在）。
async fn reopen(data: &std::path::Path, exec: &std::path::Path) -> Box<Host> {
    let area = StdArc::new(AppDataArea::reacquire(data).unwrap());
    let Launched::Ready(host) = Host::start(
        area,
        GatewayLaunch::development,
        SupervisorLaunch {
            program: supervisor_program(),
            exec_area: exec.to_path_buf(),
        },
        ModelSources::unconfigured(),
        Box::new(|_| {}),
    )
    .await
    .unwrap() else {
        panic!("a ready store starts the host");
    };
    host
}

/// 等 Run 的第一个 ToolCall 满足 `wanted`。
async fn first_call_where(
    host: &Host,
    run_id: &str,
    wanted: impl Fn(&durio_protocol::app::ToolCallView) -> bool,
) -> durio_protocol::app::ToolCallView {
    for _ in 0..600 {
        let call = host.runs.run_detail(run_id).unwrap().unwrap().tool_calls[0].clone();
        if wanted(&call) {
            return call;
        }
        tokio::time::sleep(Duration::from_millis(25)).await;
    }
    panic!(
        "the call never got there: {:?}",
        host.runs.run_detail(run_id).unwrap().unwrap().tool_calls
    );
}

fn collected(call: &durio_protocol::app::ToolCallView) -> bool {
    matches!(call.collection, Some(ProcessCollection::Collected { .. }))
}

/// 等 Workspace 的写入归属可以取得（遗留写入者收束后释放）。
async fn writable(host: &Host, root: &std::path::Path) -> bool {
    let scope = crate::write_lease::WriteScope::new(root, None);
    tokio::time::timeout(Duration::from_secs(10), host.runs.writes().acquire(scope))
        .await
        .is_ok()
}

fn still_held(host: &Host, root: &std::path::Path) -> bool {
    use futures_util::FutureExt;
    let scope = crate::write_lease::WriteScope::new(root, None);
    host.runs.writes().acquire(scope).now_or_never().is_none()
}

/// 子进程：真实 Pi 交出一条长命令；命令进程的身份记下之后，先强杀执行监督器、再以 SIGKILL 结束本进程（宿主崩溃，
/// 没有任何收束；命令的进程组成为孤儿）。
#[tokio::test]
#[ignore = "由 a_host_killed_mid_command_reopens_with_its_records_kept_the_outcome_unknown_and_its_orphan_collected 以子进程运行"]
async fn a_host_with_a_command_running_then_killed() {
    let fx = fx().await;
    let run = fx.start("durio-fake:shell-slow");
    let (_, supervisor, shell) = fx.slow_command_running(&run.id).await;
    for _ in 0..400 {
        let detail = fx.manager.run_detail(&run.id).unwrap().unwrap();
        if detail.tool_calls[0].process_leader.is_some() {
            break;
        }
        tokio::time::sleep(Duration::from_millis(25)).await;
    }
    unsafe { libc::kill(supervisor as libc::pid_t, libc::SIGKILL) };
    crate::test_support::report_and_die(
        &[shell],
        &[
            &fx.data,
            fx.exec_area.path(),
            &fx.workspace,
            fx.tools.path(),
        ],
    );
}

/// 实际强杀与重启（票 72 验收第 2、4、6 条）：宿主与执行监督器在命令运行中被 SIGKILL，命令的进程组成为孤儿。
/// 重开后：已受理的记录都在；Run 按宿主重启结束（不重连、不重放，继续要用新 Run）；命令的结局未知、不补造；
/// 按记下的身份（组长 pid 与启动时刻）确认孤儿仍是原进程后收束它；收束之前 Workspace 写入归属保持，之后记下批次
/// 结果并释放。
#[test]
fn a_host_killed_mid_command_reopens_with_its_records_kept_the_outcome_unknown_and_its_orphan_collected()
 {
    let child = crate::test_support::KilledChild::run(
        "run_manager::tests::recovery::a_host_with_a_command_running_then_killed",
    );
    let shell = child.pids[0];
    let (data, exec, workspace) = (
        child.leftovers[0].clone(),
        child.leftovers[1].clone(),
        child.leftovers[2].clone(),
    );
    assert!(alive(shell), "the command outlived its host and supervisor");
    let runtime = tokio::runtime::Runtime::new().unwrap();
    runtime.block_on(async {
        let host = reopen(&data, &exec).await;
        assert!(matches!(
            host.startup.previous_exit,
            durio_protocol::app::PreviousExit::Abnormal { .. }
        ));
        let runs = host.runs.runs().unwrap();
        assert_eq!(runs.len(), 1);
        let run = &runs[0];

        assert_eq!(
            run.input, "durio-fake:shell-slow",
            "the accepted input is kept"
        );
        assert!(
            run.model_request_count >= 1,
            "the recorded model call is kept"
        );
        assert_eq!(
            run.status,
            RunStatus::Failed {
                stage: RunFailureStage::Gateway,
                detail: RUN_INTERRUPTED.into()
            }
        );
        assert!(run.reconciled_at.is_some());
        let call = &host.runs.run_detail(&run.id).unwrap().unwrap().tool_calls[0];
        assert_eq!(
            call.state,
            durio_protocol::app::ToolCallState::Unknown {
                detail: OUTCOME_UNKNOWN.into()
            }
        );
        assert_eq!(call.process_leader, Some(shell));

        let settled = first_call_where(&host, &run.id, collected).await;
        assert!(!alive(shell), "the orphan of the dead run was collected");
        assert!(
            matches!(
                settled.collection,
                Some(ProcessCollection::Collected { .. })
            ),
            "{:?}",
            settled.collection
        );
        assert!(writable(&host, &workspace).await, "released once collected");
        let batches = host.review.batches(&run.workspace_id).unwrap();
        assert!(
            batches
                .iter()
                .any(|b| b.run_id == run.id && b.result.is_some()),
            "the batch result was recorded after the writer settled: {batches:?}"
        );
        host.shutdown().await;
    });
    drop(child);
}

fn binding() -> durio_protocol::app::ProviderBinding {
    durio_protocol::app::ProviderBinding {
        agent_provider: "pi-sdk".into(),
        sdk_package: "pkg".into(),
        sdk_version: "1".into(),
        adapter_version: "1".into(),
        service_id: None,
        model_service: "svc".into(),
        model_id: "m".into(),
        protocol: "openai-responses".into(),
        upstream_base_url: "http://127.0.0.1:1/v1".into(),
        relay_endpoint: "http://127.0.0.1:2/runs/r/v1".into(),
        credential_source: None,
        model_source: None,
        parameters: None,
    }
}

/// 在应用数据区 `data` 里留下上次执行中的 Run `r`：一条已交出的命令，记下的进程为 `process`（None：身份不明），以及
/// 它在 `root` 上打开的、基线完整的批次。上次的宿主没有正常退出。
fn left_running(
    data: &std::path::Path,
    root: &std::path::Path,
    process: Option<(u32, Option<u64>)>,
) {
    let area = StdArc::new(AppDataArea::acquire(data).unwrap());
    let (mut store, _) = CoreStore::open(area.clone()).unwrap();
    let workspace = store.register_workspace(root.to_str().unwrap()).unwrap();
    store
        .accept_run(crate::store::NewRun {
            run_id: "r",
            workspace_id: &workspace.id,
            input: "hi",
            binding: &binding(),
        })
        .unwrap();
    store.inject_failure_for_test(
        "INSERT INTO model_request VALUES ('q', 'r', 1, 'agent', 1);
         INSERT INTO tool_call_proposal VALUES ('r', 'call_1', 'q');",
    );
    let tool = store
        .register_tool_call(&crate::store::NewToolCall {
            run_id: "r",
            provider_call_id: "call_1|fc",
            model_call_id: "call_1",
            tool: "bash",
            command: "sleep 30",
            workspace_root: root.to_str().unwrap(),
            executor: "executionSupervisor",
            proposed_by: "q",
        })
        .unwrap();
    store.mark_tool_handed_over(&tool, true).unwrap();
    if let Some((leader, started)) = process {
        store.set_tool_call_process(&tool, leader, started).unwrap();
    }
    let batch = store.begin_change_batch("r").unwrap();
    store
        .record_baseline(
            &batch,
            root.to_str().unwrap(),
            &crate::baseline::Capture::default(),
        )
        .unwrap();
}

/// PID 复用（票 72 验收第 5 条）：记下的组长 pid 现在是另一个进程（启动时刻不同）。重开后不当作原进程、不发信号；
/// 它的组仍有运行中的成员时收束未确认、Workspace 写入归属保持；那个进程自己结束后才确认收束并释放。
#[tokio::test]
async fn a_recorded_leader_whose_pid_now_belongs_to_another_process_is_never_signalled_and_holds_the_workspace_until_it_ends()
 {
    use std::os::unix::process::CommandExt;
    let (data, project) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let root = project.path().canonicalize().unwrap();
    let mut other = std::process::Command::new("/bin/sleep")
        .arg("30")
        .process_group(0)
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .spawn()
        .unwrap();
    left_running(data.path(), &root, Some((other.id(), Some(1))));

    let host = reopen(data.path(), &data.path().join("exec")).await;
    let checked = first_call_where(&host, "r", |c| {
        matches!(&c.collection, Some(ProcessCollection::Pending { detail, .. }) if detail != crate::store::COLLECTION_CHECKING)
    })
    .await;
    tokio::time::sleep(Duration::from_millis(500)).await;

    assert!(
        other.try_wait().unwrap().is_none(),
        "never signalled: {:?}",
        checked.collection
    );
    assert!(still_held(&host, &root), "the workspace stays held");
    other.kill().unwrap();
    other.wait().unwrap();
    let settled = first_call_where(&host, "r", collected).await;
    assert_eq!(
        settled.collection,
        Some(ProcessCollection::Collected { forced: false })
    );
    assert!(
        writable(&host, &root).await,
        "released once the group is empty"
    );
    host.shutdown().await;
}

/// 身份不明（交出之后没收到启动回报）：不能核对、不发信号，收束一直未确认，Workspace 写入归属保持（票 59；解除入口
/// 待裁定，见交付目录 design-question.md）。
#[tokio::test]
async fn a_handed_over_command_whose_process_was_never_identified_stays_unconfirmed_and_holds_the_workspace()
 {
    let (data, project) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let root = project.path().canonicalize().unwrap();
    left_running(data.path(), &root, None);

    let host = reopen(data.path(), &data.path().join("exec")).await;
    tokio::time::sleep(Duration::from_millis(500)).await;

    let call = &host.runs.run_detail("r").unwrap().unwrap().tool_calls[0];
    assert_eq!(
        call.collection,
        Some(ProcessCollection::Pending {
            running: vec![],
            detail: crate::store::IDENTITY_UNKNOWN.into()
        })
    );
    assert!(still_held(&host, &root));
    host.shutdown().await;
}

/// 连续重开不能把上次核对后仍身份不明的命令遗忘：界面与 Workspace 互斥须继续表达同一未决事实。
#[test]
fn an_unidentified_command_still_holds_the_workspace_after_a_second_host_restart() {
    let (data, project, exec) = (
        tempfile::tempdir().unwrap(),
        tempfile::tempdir().unwrap(),
        tempfile::tempdir().unwrap(),
    );
    let root = project.path().canonicalize().unwrap();
    left_running(data.path(), &root, None);

    for restart in 1..=2 {
        // 每次退出运行时，确保上个 Host 的任务与应用数据区句柄都已释放后才再次启动。
        let runtime = tokio::runtime::Runtime::new().unwrap();
        let (call, row, held) = runtime.block_on(async {
            let host = reopen(data.path(), exec.path()).await;
            let detail = host.runs.run_detail("r").unwrap().unwrap();
            let row = crate::test_support::node_run_row(&detail.run);
            let held = still_held(&host, &root);
            host.shutdown().await;
            (detail.tool_calls[0].clone(), row, held)
        });
        drop(runtime);
        assert!(matches!(call.state, ToolCallState::Unknown { .. }));
        assert!(matches!(
            call.collection,
            Some(ProcessCollection::Pending { .. })
        ));
        assert!(
            row.contains("停止未决") && row.contains("Workspace 写入占用保持"),
            "restart {restart}: {row}"
        );
        assert!(
            held,
            "restart {restart}: the UI still says held but the pending command no longer holds Workspace writes: {row}"
        );
    }
}

/// 只写合成持久事实：一个已结束 Run、完整基线，以及用户／Run／作业的实例。
/// `exited` 专门覆盖结局已记、收束独立未决的情况；没有运行或重放这个合成命令。
fn left_instance(data: &std::path::Path, root: &std::path::Path, owner: &str, exited: bool) {
    use crate::store::{NewInstance, NewJob, NewSession, TerminalEnd};
    use durio_protocol::supervisor::{ExecExit, ExecutionGrant};

    let area = StdArc::new(AppDataArea::acquire(data).unwrap());
    let (mut store, _) = CoreStore::open(area).unwrap();
    let workspace = store.register_workspace(root.to_str().unwrap()).unwrap();
    store
        .accept_run(crate::store::NewRun {
            run_id: "r",
            workspace_id: &workspace.id,
            input: "synthetic instance recovery",
            binding: &binding(),
        })
        .unwrap();
    if owner != "user" {
        let batch = store.begin_change_batch("r").unwrap();
        store
            .record_baseline(
                &batch,
                root.to_str().unwrap(),
                &crate::baseline::Capture::default(),
            )
            .unwrap();
        store.release_change_batches("r").unwrap();
    }
    store.finish_run("r", &RunStatus::Completed, None).unwrap();
    let grant = ExecutionGrant {
        read_write: vec![root.to_str().unwrap().into()],
        read_only: vec![],
        home: root.to_str().unwrap().into(),
        denied: vec![],
        mach_services: vec![],
        listen: vec![],
    };
    store
        .begin_terminal(
            &NewSession {
                id: "s",
                workspace_id: &workspace.id,
                command: "synthetic; never executed",
                pty: false,
                service_port: None,
            },
            &NewInstance {
                id: "i",
                session_id: "s",
                grant: &grant,
                access: &[],
                run_id: (owner != "user").then_some("r"),
            },
        )
        .unwrap();
    if owner == "job" {
        store
            .hand_over_instance(&NewJob {
                id: "j",
                grant_id: "grant-j",
                instance_id: "i",
                source_run_id: Some("r"),
                workspace_id: &workspace.id,
                command_json: r#"{"kind":"shell","script":"synthetic; never executed"}"#,
                cwd: workspace.root_path.as_str(),
                grant: &grant,
                access: &[],
                write_scope_json: "{}",
                read_only_verified: false,
                grant_expires_at: None,
            })
            .unwrap();
    }
    if exited {
        store
            .end_terminal_instance(
                "i",
                &TerminalEnd::Exited(Some(ExecExit::Code { code: 5 })),
                Some(&ProcessCollection::Pending {
                    running: vec![],
                    detail: "synthetic collection fault".into(),
                }),
            )
            .unwrap();
    }
}

fn check_restarted_instances(owner: &str, existing_result: bool) {
    use durio_protocol::terminal::{InstanceOwner, TerminalState};

    for exited in [false, true] {
        let (data, project, exec) = (
            tempfile::tempdir().unwrap(),
            tempfile::tempdir().unwrap(),
            tempfile::tempdir().unwrap(),
        );
        let root = project.path().canonicalize().unwrap();
        left_instance(data.path(), &root, owner, exited);
        if existing_result {
            let area = StdArc::new(AppDataArea::reacquire(data.path()).unwrap());
            let (mut store, _) = CoreStore::open(area).unwrap();
            let batch = store.run_detail("r").unwrap().unwrap().change_batches[0]
                .id
                .clone();
            // 模拟旧实现曾在析构时写过的快照；它不提供任何进程收束证据。
            store
                .record_batch_result(
                    &batch,
                    root.to_str().unwrap(),
                    &crate::baseline::Capture::default(),
                )
                .unwrap();
        }
        let mut previous = None;
        for restart in 1..=3 {
            let runtime = tokio::runtime::Runtime::new().unwrap();
            let (instance, held, has_result) = runtime.block_on(async {
                let host = reopen(data.path(), exec.path()).await;
                let instance = host
                    .runs
                    .store()
                    .unwrap()
                    .terminal_instance("i")
                    .unwrap()
                    .unwrap()
                    .view
                    .instance;
                let held = still_held(&host, &root);
                let workspace = host.runs.run_detail("r").unwrap().unwrap().run.workspace_id;
                let has_result = host
                    .review
                    .batches(&workspace)
                    .unwrap()
                    .iter()
                    .any(|b| b.result.is_some());
                host.shutdown().await;
                (instance, held, has_result)
            });
            drop(runtime);
            assert!(matches!(
                instance.collection,
                Some(ProcessCollection::Pending { .. })
            ));
            assert_eq!(
                held,
                owner != "user",
                "{owner}, exited={exited}, restart {restart}: unresolved Run/job instances hold actual Workspace writes"
            );
            assert_eq!(
                has_result, existing_result,
                "shutdown cannot manufacture a settled batch result"
            );
            assert!(match (&instance.owner, owner) {
                (InstanceOwner::User, "user") => true,
                (InstanceOwner::Run { run_id }, "run") => run_id == "r",
                (
                    InstanceOwner::Job {
                        job_id,
                        source_run_id,
                        ..
                    },
                    "job",
                ) => job_id == "j" && source_run_id.as_deref() == Some("r"),
                _ => false,
            });
            if exited {
                assert_eq!(
                    instance.state,
                    TerminalState::Exited {
                        exit: Some(durio_protocol::supervisor::ExecExit::Code { code: 5 })
                    }
                );
            } else {
                assert!(matches!(instance.state, TerminalState::Lost { .. }));
            }
            if let Some(previous) = &previous {
                assert_eq!(
                    &instance, previous,
                    "recovery does not rewrite an ended instance"
                );
            }
            previous = Some(instance);
        }
    }
}

#[test]
fn a_run_instance_keeps_its_writes_and_outcome_across_restarts() {
    check_restarted_instances("run", false);
}

#[test]
fn a_background_job_keeps_its_source_runs_writes_and_outcome_across_restarts() {
    check_restarted_instances("job", false);
}

#[test]
fn a_user_terminal_stays_pending_across_restarts_without_claiming_agent_writes() {
    check_restarted_instances("user", false);
}

#[test]
fn a_background_job_with_a_prior_batch_result_still_holds_writes_across_restarts() {
    check_restarted_instances("job", true);
}

/// 模拟旧实现提前留下结果；实际退出与 Pending 独立登记，不运行或重放合成命令。
fn prior_result_writer(
    data: &std::path::Path,
    root: &std::path::Path,
    owner: &str,
    departed: Option<u32>,
) -> String {
    if owner == "tool" {
        left_running(data, root, departed.map(|pid| (pid, Some(1))));
    } else {
        left_instance(data, root, owner, true);
    }
    let area = StdArc::new(AppDataArea::reacquire(data).unwrap());
    let (mut store, _) = CoreStore::open(area.clone()).unwrap();
    let detail = store.run_detail("r").unwrap().unwrap();
    let batch = detail.change_batches[0].id.clone();
    let blobs = crate::blob_store::BlobStore::new(area);
    if owner == "tool" {
        let output = blobs.put(b"synthetic saved output", "text/plain").unwrap();
        store
            .finish_tool_call(
                &detail.tool_calls[0].id,
                &crate::store::ToolCallEnd {
                    git_effects: None,
                    state: &crate::store::ToolEnd::Exited {
                        exit_code: 5,
                        signal: None,
                    },
                    output: Some(&output),
                    stop_requested: false,
                    host_stop: None,
                    process: Some((
                        departed,
                        &ProcessCollection::Pending {
                            running: vec![],
                            detail: "synthetic collection fault".into(),
                        },
                    )),
                },
            )
            .unwrap();
        store.release_change_batches("r").unwrap();
        store.finish_run("r", &RunStatus::Completed, None).unwrap();
    } else if let Some(pid) = departed {
        store.set_terminal_process("i", pid, Some(1)).unwrap();
    }
    let capture =
        crate::baseline::capture(root, &crate::redact::Redactor::default(), &blobs, &|_| {})
            .unwrap();
    assert!(capture.complete());
    store
        .record_batch_result(&batch, root.to_str().unwrap(), &capture)
        .unwrap();
    batch
}

fn check_pending_prior_result(owner: &str) {
    use durio_protocol::app::{
        AcceptChanges, AcceptOutcome, AcceptRefusal, AcceptScope, ConflictChoice, RestoreChanges,
        RestoreOutcome, RestoreRefusal, ShownFile,
    };

    let (data, project, exec) = (
        tempfile::tempdir().unwrap(),
        tempfile::tempdir().unwrap(),
        tempfile::tempdir().unwrap(),
    );
    let root = project.path().canonicalize().unwrap();
    let content = "synthetic prior result\n";
    std::fs::write(root.join("edit.txt"), content).unwrap();
    let batch = prior_result_writer(data.path(), &root, owner, None);

    let runtime = tokio::runtime::Runtime::new().unwrap();
    let (outcomes, acceptance_rows, visible_files, diff, restore, restores) =
        runtime.block_on(async {
            let host = reopen(data.path(), exec.path()).await;
            let (workspace, collection) = {
                let store = host.runs.store().unwrap();
                let detail = store.run_detail("r").unwrap().unwrap();
                assert_eq!(detail.run.status, RunStatus::Completed);
                let collection = if owner == "tool" {
                    assert_eq!(
                        detail.tool_calls[0].state,
                        ToolCallState::Exited {
                            exit_code: 5,
                            signal: None,
                        }
                    );
                    detail.tool_calls[0].collection.clone()
                } else {
                    let instance = store.terminal_instance("i").unwrap().unwrap().view.instance;
                    assert_eq!(
                        instance.state,
                        durio_protocol::terminal::TerminalState::Exited {
                            exit: Some(durio_protocol::supervisor::ExecExit::Code { code: 5 }),
                        }
                    );
                    instance.collection
                };
                (detail.run.workspace_id, collection)
            };
            assert!(matches!(
                collection,
                Some(ProcessCollection::Pending { .. })
            ));
            assert!(
                still_held(&host, &root),
                "the actual Workspace write lock is held"
            );
            let reviews = host.review.batches(&workspace).unwrap();
            let review = reviews.iter().find(|row| row.batch_id == batch).unwrap();
            assert!(
                review.result.is_some(),
                "the historical result remains recorded"
            );
            let visible_files = review.files.len();
            let diff = host.review.diff(&batch, "edit.txt");
            let outcomes: Vec<_> = [AcceptScope::File, AcceptScope::Batch]
                .into_iter()
                .map(|scope| {
                    host.review
                        .accept(&AcceptChanges {
                            batch_id: batch.clone(),
                            scope,
                            files: vec![ShownFile {
                                path: "edit.txt".into(),
                                version: crate::review::tests::file_version(content),
                                object_identity: None,
                                rename_source: None,
                            }],
                        })
                        .unwrap()
                })
                .collect();
            let restore = host
                .restore
                .restore(&RestoreChanges {
                    batch_id: batch.clone(),
                    scope: AcceptScope::Batch,
                    paths: vec![],
                    on_conflict: ConflictChoice::HoldBatch,
                })
                .await
                .unwrap();
            let (acceptance_rows, restores) = {
                let store = host.runs.store().unwrap();
                (
                    store.row_count_for_test("change_acceptance"),
                    store.restores(&batch).unwrap(),
                )
            };
            host.shutdown().await;
            (
                outcomes,
                acceptance_rows,
                visible_files,
                diff,
                restore,
                restores,
            )
        });
    drop(runtime);

    assert_eq!(
        (outcomes, acceptance_rows, visible_files),
        (
            vec![
                AcceptOutcome::Refused {
                    reason: AcceptRefusal::NotSettled
                };
                2
            ],
            0,
            0
        ),
        "{owner}: a historical result does not settle a Pending writer or permit Review acceptance"
    );
    assert!(diff.unwrap_err().contains("写入者尚未收束"));
    let reason = if owner == "tool" {
        RestoreRefusal::StopPending { run_id: "r".into() }
    } else {
        RestoreRefusal::WriterActive
    };
    assert_eq!(restore, RestoreOutcome::Refused { reason });
    assert!(restores.is_empty(), "a refusal leaves no restore record");
    assert_eq!(
        std::fs::read_to_string(root.join("edit.txt")).unwrap(),
        content
    );
}

#[test]
fn a_prior_result_cannot_be_accepted_while_its_recovered_writer_is_pending() {
    check_pending_prior_result("job");
}

#[test]
fn a_prior_result_cannot_be_accepted_while_its_exited_run_terminal_is_pending() {
    check_pending_prior_result("run");
}

#[test]
fn a_prior_result_cannot_be_accepted_while_its_exited_tool_call_is_pending() {
    check_pending_prior_result("tool");
}

/// 内存占用未重建也不能把持久未决误当已收束，或在恢复准备入口 panic。
#[tokio::test]
async fn a_prior_result_with_a_pending_job_cannot_prepare_restore_without_an_in_memory_lease() {
    use durio_protocol::app::{
        AcceptScope, ConflictChoice, RestoreChanges, RestoreOutcome, RestoreRefusal,
    };
    let (data, project) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let root = project.path().canonicalize().unwrap();
    std::fs::write(root.join("edit.txt"), "prior result\n").unwrap();
    let batch = prior_result_writer(data.path(), &root, "job", None);
    let area = StdArc::new(AppDataArea::reacquire(data.path()).unwrap());
    let (store, _) = CoreStore::open(area.clone()).unwrap();
    let store = StdArc::new(std::sync::Mutex::new(store));
    let restore = crate::restore::Restore::new(
        store.clone(),
        StdArc::new(crate::blob_store::BlobStore::new(area)),
        crate::buffers::Buffers::new(store.clone(), StdArc::new(|_| {})),
        crate::write_lease::WriteCoordinator::new(),
    );
    let outcome = restore
        .restore(&RestoreChanges {
            batch_id: batch.clone(),
            scope: AcceptScope::Batch,
            paths: vec![],
            on_conflict: ConflictChoice::HoldBatch,
        })
        .await
        .unwrap();
    assert_eq!(
        outcome,
        RestoreOutcome::Refused {
            reason: RestoreRefusal::NotSettled
        }
    );
    assert!(store.lock().unwrap().restores(&batch).unwrap().is_empty());
    assert_eq!(
        std::fs::read_to_string(root.join("edit.txt")).unwrap(),
        "prior result\n"
    );
}

/// 同一历史结果的写入者经真实空组核实后，展示、接受与恢复重新可用；不靠清空 Pending 绕过核对。
#[tokio::test]
async fn a_prior_result_can_be_reviewed_accepted_and_restored_after_its_writer_is_collected() {
    use durio_protocol::app::{
        AcceptChanges, AcceptOutcome, AcceptScope, ConflictChoice, RestoreChanges, RestoreOutcome,
        RestoreState,
    };
    use std::os::unix::process::CommandExt;

    for owner in ["tool", "run", "job"] {
        let (data, project, exec) = (
            tempfile::tempdir().unwrap(),
            tempfile::tempdir().unwrap(),
            tempfile::tempdir().unwrap(),
        );
        let root = project.path().canonicalize().unwrap();
        let content = "synthetic prior result\n";
        std::fs::write(root.join("edit.txt"), content).unwrap();
        let mut departed = std::process::Command::new("/usr/bin/true")
            .process_group(0)
            .spawn()
            .unwrap();
        assert!(departed.wait().unwrap().success());
        let batch = prior_result_writer(data.path(), &root, owner, Some(departed.id()));
        let historical = {
            let area = StdArc::new(AppDataArea::reacquire(data.path()).unwrap());
            let (store, _) = CoreStore::open(area).unwrap();
            store.review_batch(&batch).unwrap().unwrap().result.unwrap()
        };

        let host = reopen(data.path(), exec.path()).await;
        assert!(
            writable(&host, &root).await,
            "{owner}: confirmed empty group releases writes"
        );
        let workspace = {
            let store = host.runs.store().unwrap();
            assert!(!store.batch_has_unsettled_writers(&batch).unwrap());
            let row = store.review_batch(&batch).unwrap().unwrap();
            assert_eq!(
                row.result.as_ref(),
                Some(&historical),
                "the prior result stays history"
            );
            store.run_detail("r").unwrap().unwrap().run.workspace_id
        };
        let files = host.review.batches(&workspace).unwrap()[0].files.clone();
        let diff = host.review.diff(&batch, "edit.txt");
        let accepted = host
            .review
            .accept(&AcceptChanges {
                batch_id: batch.clone(),
                scope: AcceptScope::Batch,
                files: files.iter().map(crate::review::tests::shown_file).collect(),
            })
            .unwrap();
        let restored = host
            .restore
            .restore(&RestoreChanges {
                batch_id: batch.clone(),
                scope: AcceptScope::Batch,
                paths: vec![],
                on_conflict: ConflictChoice::HoldBatch,
            })
            .await
            .unwrap();
        host.shutdown().await;

        assert_eq!(
            files.len(),
            1,
            "{owner}: the collected writer permits review"
        );
        assert!(diff.is_ok(), "{owner}: {diff:?}");
        assert!(
            matches!(accepted, AcceptOutcome::Accepted { .. }),
            "{owner}: {accepted:?}"
        );
        assert!(
            matches!(restored, RestoreOutcome::Done { ref restore } if restore.state == RestoreState::Restored),
            "{owner}: {restored:?}"
        );
        assert!(
            !root.join("edit.txt").exists(),
            "restored to the absent baseline"
        );
    }
}

/// 已有可核对的组号，且实际组已空：自动收束后应记录结果、释放占用；后续启动不能重新挡住新写入者。
#[test]
fn a_gone_job_group_releases_its_batch_and_stays_released_across_restarts() {
    use std::os::unix::process::CommandExt;
    let (data, project, exec) = (
        tempfile::tempdir().unwrap(),
        tempfile::tempdir().unwrap(),
        tempfile::tempdir().unwrap(),
    );
    let root = project.path().canonicalize().unwrap();
    left_instance(data.path(), &root, "job", true);
    // 自己启动且已正常退出、已 wait 的独立组；不是通过信号或父进程消失推断其结局。
    let mut departed = std::process::Command::new("/usr/bin/true")
        .process_group(0)
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .spawn()
        .unwrap();
    assert!(departed.wait().unwrap().success());
    let area = StdArc::new(AppDataArea::reacquire(data.path()).unwrap());
    let (mut store, _) = CoreStore::open(area).unwrap();
    store
        .set_terminal_process("i", departed.id(), Some(1))
        .unwrap();
    drop(store);

    for restart in 1..=3 {
        let runtime = tokio::runtime::Runtime::new().unwrap();
        runtime.block_on(async {
            let host = reopen(data.path(), exec.path()).await;
            assert!(
                writable(&host, &root).await,
                "restart {restart}: the empty group releases actual writes"
            );
            let workspace = {
                let stored = host.runs.store().unwrap();
                let instance = stored
                    .terminal_instance("i")
                    .unwrap()
                    .unwrap()
                    .view
                    .instance;
                assert!(matches!(
                    instance.collection,
                    Some(ProcessCollection::Collected { .. })
                ));
                assert_eq!(
                    instance.state,
                    durio_protocol::terminal::TerminalState::Exited {
                        exit: Some(durio_protocol::supervisor::ExecExit::Code { code: 5 }),
                    }
                );
                stored.run_detail("r").unwrap().unwrap().run.workspace_id
            };
            assert!(host.review.batches(&workspace).unwrap()[0].result.is_some());
            host.shutdown().await;
        });
        drop(runtime);
    }
}

/// HeldBatch 析构沿用的真实结果入口：退出宿主不等于写入者收束，不能捕获一个看似最终的结果。
#[test]
fn a_batch_result_is_not_recorded_while_its_recovered_writer_is_unconfirmed() {
    let (data, project) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let root = project.path().canonicalize().unwrap();
    left_instance(data.path(), &root, "job", true);
    let area = StdArc::new(AppDataArea::reacquire(data.path()).unwrap());
    let (store, _) = CoreStore::open(area.clone()).unwrap();
    let blobs = crate::blob_store::BlobStore::new(area);
    let batch = store.run_detail("r").unwrap().unwrap().change_batches[0]
        .id
        .clone();
    let store = std::sync::Mutex::new(store);

    let recorded =
        crate::review::record_result(&store, &blobs, &batch, &crate::redact::Redactor::default());

    assert!(
        recorded.is_err(),
        "a result cannot be final while collection is Pending"
    );
    let stored = store.lock().unwrap();
    let workspace = stored.run_detail("r").unwrap().unwrap().run.workspace_id;
    assert!(
        stored.review_batches(&workspace).unwrap()[0]
            .result
            .is_none()
    );
}

/// 监督器边界故障注入：实际监督器在正常 Seatbelt 边界里运行真实命令，代理保留真实 exit/output，
/// 只扣留 Started 身份并把 collection 变为 Pending；不声称模拟出真实 OS 权限错误。
/// 正常宿主必须分别保存实际退出和未决收束，不能因已记录 exit 而在重开后释放写入占用。
#[tokio::test]
#[ignore = "由 a_recorded_real_exit_with_pending_collection_still_holds_writes_after_restart 以子进程运行"]
async fn a_host_records_a_real_exit_and_an_unidentified_pending_collection_then_dies() {
    let proxy = tempfile::tempdir().unwrap();
    let program = proxy.path().join("proxy-supervisor");
    let script = proxy.path().join("proxy.cjs");
    let socket = proxy.path().join("s");
    let frames = proxy.path().join("actual-frames.jsonl");
    let real = supervisor_program();
    let source = format!(
        r#"const net = require('node:net');
const fs = require('node:fs');
const cp = require('node:child_process');
const target = process.env.DURIO_SUPERVISOR_SOCKET;
const server = net.createServer((worker) => {{
  const host = net.connect(target);
  host.pipe(worker);
  host.on('close', () => worker.end());
  worker.on('close', () => host.end());
  let pending = '';
  worker.on('data', (bytes) => {{
    pending += String(bytes);
    for (;;) {{
      const at = pending.indexOf('\n');
      if (at < 0) break;
      const line = pending.slice(0, at); pending = pending.slice(at + 1);
      if (!line) continue;
      const frame = JSON.parse(line);
      fs.appendFileSync({frames:?}, line + '\n');
      if (frame.type === 'started') continue;
      if (frame.type === 'finished') frame.collection = {{state:'pending', running:[], detail:'test boundary: process collection unconfirmed'}};
      host.write(JSON.stringify(frame) + '\n');
    }}
  }});
}});
server.listen({socket:?}, () => {{
  const worker = cp.spawn({real:?}, [], {{env:{{...process.env,DURIO_SUPERVISOR_SOCKET:{socket:?}}},stdio:'inherit'}});
  worker.on('exit', (code) => process.exit(code ?? 0));
}});
"#,
        frames = frames.display().to_string(),
        socket = socket.display().to_string(),
        real = real.display().to_string(),
    );
    std::fs::write(&script, source).unwrap();
    std::fs::write(
        &program,
        format!(
            "#!/bin/sh\ncase \"$DURIO_SUPERVISOR_RUN\" in self-check-*) exec '{}';; esac\nexec '{}' '{}'\n",
            real.display(),
            crate::test_support::pinned_node().display(),
            script.display(),
        ),
    )
    .unwrap();
    std::fs::set_permissions(
        &program,
        std::os::unix::fs::PermissionsExt::from_mode(0o700),
    )
    .unwrap();
    let mut fx = fx_supervised(Model::Fake, GatewayLaunch::development, program).await;
    let run = fx.start("durio-fake:shell-gated");
    let (tool_id, proxy_pid, _) = fx.slow_command_running(&run.id).await;
    std::fs::write(fx.workspace.join("durio-go"), "").unwrap();
    let call = fx.tool_ended(&run.id, &tool_id).await;
    let run = fx.finished(&run.id).await.run;
    assert_eq!(
        call.state,
        ToolCallState::Exited {
            exit_code: 5,
            signal: None
        }
    );
    assert!(matches!(
        call.collection,
        Some(ProcessCollection::Pending { .. })
    ));
    assert!(
        fx.manager
            .tool_call_records(&call.id)
            .unwrap()
            .output
            .unwrap()
            .contains("SYNTHETIC_EXITED")
    );
    let actual: Vec<serde_json::Value> = std::fs::read_to_string(&frames)
        .unwrap()
        .lines()
        .map(|s| serde_json::from_str(s).unwrap())
        .collect();
    let finished = actual.iter().find(|f| f["type"] == "finished").unwrap();
    assert_eq!(
        finished["exit"],
        serde_json::json!({"kind":"code","code":5})
    );
    assert!(
        finished["output"]
            .as_str()
            .unwrap()
            .contains("SYNTHETIC_EXITED")
    );
    assert_eq!(run.unsettled_processes, 1);
    assert!(crate::test_support::node_run_row(&run).contains("停止未决"));
    use futures_util::FutureExt;
    assert!(
        fx.manager
            .writes()
            .acquire(crate::write_lease::WriteScope::new(&fx.workspace, None))
            .now_or_never()
            .is_none()
    );
    fx.stop_gateway().await;
    fx.manager.close_supervisors();
    assert!(
        gone(proxy_pid).await,
        "the controlled proxy exits after the host closes its connection"
    );
    crate::test_support::report_and_die(
        &[],
        &[
            &fx.data,
            fx.exec_area.path(),
            &fx.workspace,
            fx.tools.path(),
            proxy.path(),
        ],
    );
}

#[test]
fn a_recorded_real_exit_with_pending_collection_still_holds_writes_after_restart() {
    let child = crate::test_support::KilledChild::run(
        "run_manager::tests::recovery::a_host_records_a_real_exit_and_an_unidentified_pending_collection_then_dies",
    );
    let (data, exec, workspace) = (
        &child.leftovers[0],
        &child.leftovers[1],
        &child.leftovers[2],
    );
    for _ in 0..3 {
        let runtime = tokio::runtime::Runtime::new().unwrap();
        let (call, output, row, held) = runtime.block_on(async {
            let host = reopen(data, exec).await;
            let run = host.runs.runs().unwrap().remove(0);
            let call = host
                .runs
                .run_detail(&run.id)
                .unwrap()
                .unwrap()
                .tool_calls
                .remove(0);
            let output = host.runs.tool_call_records(&call.id).unwrap().output;
            let row = crate::test_support::node_run_row(&run);
            let held = still_held(&host, workspace);
            host.shutdown().await;
            (call, output, row, held)
        });
        drop(runtime);
        assert_eq!(
            call.state,
            ToolCallState::Exited {
                exit_code: 5,
                signal: None
            }
        );
        assert!(output.unwrap().contains("SYNTHETIC_EXITED"));
        assert!(matches!(
            call.collection,
            Some(ProcessCollection::Pending { .. })
        ));
        assert!(
            row.contains("停止未决") && row.contains("Workspace 写入占用保持"),
            "{row}"
        );
        assert!(
            held,
            "the real exit stays recorded and the UI says pending, but restart released Workspace writes: {row}"
        );
    }
}
