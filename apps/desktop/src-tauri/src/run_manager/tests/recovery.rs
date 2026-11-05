//! 票 72：Gateway 崩溃与宿主重启后的核对。Gateway 用假脚本（按协议握手、发事件后退出）或真实 Gateway；宿主重启经
//! 真实入口（同一应用数据区上再次启动），强杀用子进程 SIGKILL。

use crate::gateway::RestartPolicy;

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
    let area = StdArc::new(AppDataArea::acquire(data).unwrap());
    let Launched::Ready(host) = Host::start(
        area,
        GatewayLaunch::development,
        SupervisorLaunch::development(exec.to_path_buf()),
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
