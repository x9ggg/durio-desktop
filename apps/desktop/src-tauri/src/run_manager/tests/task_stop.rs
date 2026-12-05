//! 票 174：
//! 1. 单作业专属监督器拓扑：`dev_server` 从启动即使用独立 `tmp/<instance_id>` 与 `GIT_CONFIG_GLOBAL`，
//!    来源 Run 结束并清理 `tmp/<run_id>` 后已接管作业仍保持通道、临时目录与输出完整；
//!    对非专属监督器的普通 Run 一次性 `bash` 命令明确拒绝原地转后台。
//! 2. 任务级停止 `stop_task(task_id, include_background_jobs)`：逐项停止目标 Task 的活跃／暂停 Run 并取消其排队 Run，
//!    严格不触碰同 Project 其他 Task 与 Session Fork；`include_background_jobs == false` 单列关联作业且保留运行，
//!    `true` 一并收束；授权撤销连带停止无条件覆盖关联作业（含挂起态）。

use std::path::PathBuf;
use std::time::Duration;

use durio_protocol::app::{QueueItemState, RunAcceptance, RunStatus, TaskStopItemKind};
use durio_protocol::control::ServiceRequest;
use durio_protocol::terminal::{InstanceOwner, TerminalAnswer};

use super::services::{Asking, collected, serving};
use super::*;
use crate::test_support::free_port;

async fn add_extra_workspace(fx: &Fx) -> (tempfile::TempDir, String) {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("durio-marker.txt"), "MARKER\n").unwrap();
    let project_id = fx
        .store
        .lock()
        .unwrap()
        .current_project()
        .unwrap()
        .unwrap()
        .project
        .id;
    let home = fx.data.join("synthetic-account-home");
    let workbench = crate::workspace::Workbench::new(
        fx.store.clone(),
        crate::workspace::ProtectedDirs::new(&home, fx.area.root()),
    );
    let durio_protocol::app::AddWorkspace::Added { view, .. } = workbench
        .add_workspace(&project_id, async { Ok(Some(dir.path().to_path_buf())) })
        .await
    else {
        panic!("expected extra workspace added");
    };
    (dir, view.workspace.id)
}

async fn wait_upstream_count(fx: &Fx, expected: usize) {
    for _ in 0..400 {
        if fx.upstream.captured().await.len() >= expected {
            return;
        }
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    panic!(
        "upstream only received {} requests, expected >= {expected}",
        fx.upstream.captured().await.len()
    );
}

async fn run_ended(fx: &Fx, run_id: &str) -> RunDetail {
    for _ in 0..600 {
        let detail = fx.manager.run_detail(run_id).unwrap().unwrap();
        if !matches!(detail.run.status, RunStatus::Accepted | RunStatus::Running) {
            return detail;
        }
        tokio::time::sleep(Duration::from_millis(25)).await;
    }
    panic!("the run {run_id} never ended");
}

async fn instance_until(
    fx: &Fx,
    instance_id: &str,
    done: impl Fn(&TerminalView) -> bool,
) -> TerminalView {
    for _ in 0..400 {
        let view = fx
            .store
            .lock()
            .unwrap()
            .terminal_instance(instance_id)
            .unwrap()
            .expect("terminal instance exists")
            .view;
        if done(&view) {
            return view;
        }
        tokio::time::sleep(Duration::from_millis(25)).await;
    }
    panic!("instance {instance_id} never reached target state");
}

#[tokio::test]
async fn dedicated_job_supervisor_tmpdir_survives_source_run_end_and_ordinary_bash_refuses_background_promotion()
 {
    let fx = fx().await;
    let asking = Asking::new(&fx);
    let port = free_port();
    asking.rule_for(port);
    let run = asking.live_run().await;

    // 1. 启动一个普通 Run 一次性 bash 命令（运行在 Run 共享监督器内），验证原地转后台被明确拒绝。
    let bash_probe = asking.outside.workspace.join("bash-tool-marker.txt");
    let bash_tool = asking
        .hand(&run, |call_id, model_call_id| ToolRequest {
            run_id: run.0.clone(),
            call_id,
            model_call_id,
            tool: SHELL_TOOL,
            command: format!("echo ok > {}", bash_probe.display()),
            access: vec![],
            purpose: String::new(),
            file: None,
            service: None,
        })
        .await;
    assert!(
        matches!(bash_tool.state, ToolCallState::Exited { exit_code: 0, .. }),
        "{bash_tool:?}"
    );
    let bash_tool_id = bash_tool.id;
    let keep_bash_err = fx.manager.keep_service(&bash_tool_id).unwrap_err();
    assert!(
        keep_bash_err.contains("普通 Run 一次性工具调用")
            && keep_bash_err.contains("不支持原地转为独立后台作业"),
        "keep_service on ordinary bash must refuse clearly: {keep_bash_err}"
    );
    let promote_bash_err = fx
        .terminals
        .promote_to_job(&bash_tool_id, None)
        .unwrap_err();
    assert!(
        promote_bash_err.contains("普通 Run 一次性工具调用")
            && promote_bash_err.contains("不支持原地转为独立后台作业"),
        "promote_to_job on ordinary bash must refuse clearly: {promote_bash_err}"
    );

    // 2. 启动 Run 归属 dev_server，打印其 TMPDIR 与 GIT_CONFIG_GLOBAL 到文件，并持续在端口提供 HTTP 服务。
    let env_marker = asking.outside.workspace.join("dev-server-env.txt");
    let cmd = format!(
        "printf 'TMPDIR=%s\\nGIT_CONFIG_GLOBAL=%s\\n' \"$TMPDIR\" \"$GIT_CONFIG_GLOBAL\" > {}; exec /usr/bin/perl serve.pl 127.0.0.1 {port}",
        env_marker.display()
    );
    let tool = asking
        .ask(
            &run,
            ServiceRequest::Start {
                command: cmd,
                port: std::num::NonZeroU16::new(port).unwrap(),
                purpose: "serve with dedicated tmpdir".into(),
            },
        )
        .await;
    assert!(
        matches!(tool.state, ToolCallState::Exited { exit_code: 0, .. }),
        "{tool:?}"
    );
    let service_record = fx
        .terminal_records(&asking.outside.workspace_id)
        .into_iter()
        .find(|r| r.service.as_ref().is_some_and(|s| s.port == port))
        .expect("dev server registered");
    let instance_id = service_record.view.instance.instance_id.clone();

    let env_text = std::fs::read_to_string(&env_marker).expect("dev server wrote env marker");
    let tmp_line = env_text
        .lines()
        .find_map(|l| l.strip_prefix("TMPDIR="))
        .expect("TMPDIR line");
    let git_cfg_line = env_text
        .lines()
        .find_map(|l| l.strip_prefix("GIT_CONFIG_GLOBAL="))
        .expect("GIT_CONFIG_GLOBAL line");
    assert!(
        tmp_line.contains(&instance_id) && !tmp_line.contains(&run.0),
        "dev_server TMPDIR must use dedicated instance_id ({instance_id}), NOT source run_id ({}): {tmp_line}",
        run.0
    );
    assert!(
        git_cfg_line.contains(&instance_id) && PathBuf::from(git_cfg_line).is_file(),
        "dev_server GIT_CONFIG_GLOBAL must live under dedicated instance tmpdir: {git_cfg_line}"
    );

    // 接管为 Background Job，然后结束来源 Run（令 Run 监督器退出并清理 tmp/<run_id>）。
    let kept = fx
        .manager
        .keep_service(&instance_id)
        .expect("keep_service succeeds");
    assert!(matches!(
        kept.instance.owner,
        InstanceOwner::Job {
            read_only_verified: false,
            current_instance: true,
            ..
        }
    ));
    let run_tmp_dir = fx.exec_area.path().join("tmp").join(&run.0);
    fx.manager.stop_run(&run.0).unwrap();
    let ended_run = run_ended(&fx, &run.0).await;
    assert!(
        matches!(ended_run.run.status, RunStatus::Aborted { .. }),
        "{:?}",
        ended_run.run.status
    );

    // 等待 Run 监督器收束并清理其 tmp/<run_id>。
    for _ in 0..100 {
        if !run_tmp_dir.exists() {
            break;
        }
        tokio::time::sleep(Duration::from_millis(25)).await;
    }
    assert!(
        !run_tmp_dir.exists(),
        "source run tmpdir should be cleaned up on run supervisor exit"
    );

    // 已接管作业的独立 TMPDIR、GIT_CONFIG_GLOBAL 与服务进程必须全部完好存续！
    assert!(
        PathBuf::from(tmp_line).is_dir(),
        "kept job's dedicated TMPDIR must survive source run supervisor drop: {tmp_line}"
    );
    assert!(
        PathBuf::from(git_cfg_line).is_file(),
        "kept job's GIT_CONFIG_GLOBAL must survive source run supervisor drop: {git_cfg_line}"
    );
    assert!(
        serving(port),
        "kept job must continue serving after source run ends and cleans tmp/<run_id>"
    );

    assert_eq!(fx.terminals.stop(&instance_id), TerminalAnswer::Accepted);
    instance_until(&fx, &instance_id, collected).await;
    fx.shutdown().await;
}

#[tokio::test]
async fn stop_task_stops_active_paused_and_queued_runs_excludes_other_tasks_and_forks_and_toggles_associated_jobs()
 {
    let fx = fx().await;
    // 并发上限设为 4，确保 Task A、Task B、Session Fork 能同时运行以验证精确隔离。
    fx.manager.set_max_concurrent_runs(4).unwrap();
    let (_dir_b, ws_b) = add_extra_workspace(&fx).await;
    let (_dir_fork, ws_fork) = add_extra_workspace(&fx).await;

    // 1. Task A：先启动一个 Run + 在同 Workspace 启动开发服务器并保留为后台作业。
    let asking = Asking::new(&fx);
    let port = free_port();
    asking.rule_for(port);
    let rule_id = fx
        .manager
        .workspace_rules(&asking.outside.workspace_id)
        .unwrap()
        .rules
        .first()
        .expect("listen rule saved")
        .id;
    let run_a_pair = asking.live_run().await;
    let run_a_id = run_a_pair.0.clone();
    let run_a_summary = fx
        .store
        .lock()
        .unwrap()
        .run_detail(&run_a_id)
        .unwrap()
        .unwrap()
        .run;
    let task_a = run_a_summary.task_id.clone();
    let session_a = run_a_summary.session_id.clone();

    let svc = asking.started(&run_a_pair, port).await;
    let svc_instance_id = svc.instance.instance_id.clone();
    let kept_job = fx
        .manager
        .keep_service(&svc_instance_id)
        .expect("keep service for Task A");
    let InstanceOwner::Job {
        job_id: job_a_id, ..
    } = kept_job.instance.owner
    else {
        panic!("expected job");
    };

    // 同时对 Task A 的 Run 请求暂停，验证 stop_task 一并收束暂停／暂停中的 Run。
    let _ = fx.manager.pause_run(&run_a_id, &key());

    // 2. Task B（同 Project 不同 Task）在 ws_b 运行。
    let run_b = match fx
        .manager
        .start_run(&new_turn(&ws_b, "durio-fake:text-held task-b", &key()))
        .unwrap()
    {
        RunAcceptance::Accepted { run, .. } => run,
        other => panic!("Task B must run concurrently: {other:?}"),
    };
    assert_ne!(run_b.task_id, task_a);

    // 3. Session Fork（同 Session `session_a` 下的另一个 Task）在 ws_fork 运行：
    //    先经正常入口在 ws_fork 启动 Run，再把其 task.session_id 对齐为 session_a 模拟 Session Fork 拓扑。
    let run_fork = match fx
        .manager
        .start_run(&new_turn(
            &ws_fork,
            "durio-fake:text-held session-fork",
            &key(),
        ))
        .unwrap()
    {
        RunAcceptance::Accepted { run, .. } => run,
        other => panic!("Session Fork run must run concurrently: {other:?}"),
    };
    assert_ne!(run_fork.task_id, task_a);
    fx.store.lock().unwrap().inject_failure_for_test(&format!(
        "UPDATE task SET session_id = '{session_a}' WHERE id = '{}';",
        run_fork.task_id
    ));
    wait_upstream_count(&fx, 3).await;

    // 4. 首次调用 stop_task(task_a, include_background_jobs = false)：
    //    - 停止 Task A 的活跃／暂停中 Run；
    //    - 单列关联后台作业并跳过不停止；
    //    - 绝不触碰 Task B 与 Session Fork！
    let report_run_stop = fx
        .manager
        .stop_task(&task_a, false)
        .expect("stop_task(false) succeeds");
    assert_eq!(report_run_stop.task_id, task_a);
    assert!(!report_run_stop.include_background_jobs);
    assert!(
        report_run_stop
            .stopping
            .iter()
            .any(|item| item.kind == TaskStopItemKind::Run && item.id == run_a_id),
        "Task A active/pausing run must be stopping: {report_run_stop:?}"
    );
    assert_eq!(report_run_stop.associated_background_jobs.len(), 1);
    assert_eq!(
        report_run_stop.associated_background_jobs[0].job_id,
        job_a_id
    );
    assert!(
        report_run_stop
            .skipped
            .iter()
            .any(|item| item.kind == TaskStopItemKind::BackgroundJob && item.id == job_a_id),
        "associated background job must be explicitly listed in skipped when include_background_jobs=false: {report_run_stop:?}"
    );

    let ended_a = run_ended(&fx, &run_a_id).await;
    assert!(
        matches!(ended_a.run.status, RunStatus::Aborted { .. }),
        "{:?}",
        ended_a.run.status
    );
    assert!(
        serving(port),
        "associated job must stay running after stop_task(false)"
    );

    // 4b. 在 Task A 的关联可写作业持续持有 Workspace 写锁时，向 Task A 提交下一轮 Turn：
    //     因目标 Workspace 被作业持有写锁，该提交合法进入 run_queue 排队！
    //     再次调用 stop_task(task_a, false) 必须精准取消该排队项、仍保留关联作业运行、且不触碰 Task B 与 Session Fork。
    let queued_a = match fx
        .manager
        .start_run(&TurnSubmission {
            workspace_id: asking.outside.workspace_id.clone(),
            task_id: Some(task_a.clone()),
            input: "durio-fake:text-held queued-on-task-a".into(),
            attachments: vec![],
            gate_decision: None,
            idempotency_key: key(),
        })
        .unwrap()
    {
        RunAcceptance::Queued { queue_item, .. } => queue_item,
        other => {
            panic!("submitting next turn while job holds workspace lease must queue: {other:?}")
        }
    };
    assert_eq!(queued_a.task_id.as_deref(), Some(task_a.as_str()));

    let report_queue_stop = fx
        .manager
        .stop_task(&task_a, false)
        .expect("stop_task(false) cancels queued run cleanly");
    assert!(
        report_queue_stop
            .cancelled_queued
            .iter()
            .any(|item| item.kind == TaskStopItemKind::QueuedRun && item.id == queued_a.id),
        "Task A queued run must be cancelled: {report_queue_stop:?}"
    );
    assert!(
        report_queue_stop
            .skipped
            .iter()
            .any(|item| item.kind == TaskStopItemKind::BackgroundJob && item.id == job_a_id),
        "associated background job remains skipped on include_background_jobs=false"
    );
    assert_eq!(
        fx.store
            .lock()
            .unwrap()
            .queue_item(&queued_a.id)
            .unwrap()
            .unwrap()
            .state,
        QueueItemState::Cancelled
    );
    assert!(
        serving(port),
        "associated job must still stay running after cancelling Task A's queued run"
    );

    // 验证 Task B 与 Session Fork 均毫发无伤！
    for (label, untouched_id) in [("Task B", &run_b.id), ("Session Fork", &run_fork.id)] {
        let detail = fx
            .store
            .lock()
            .unwrap()
            .run_detail(untouched_id)
            .unwrap()
            .unwrap();
        assert_eq!(
            detail.run.ended_at, None,
            "{label} must remain active after stop_task(taskA)"
        );
        assert_eq!(
            detail.run.stop_request, None,
            "{label} must not receive a stop request from stop_task(taskA)"
        );
    }

    // 5. 再测试授权撤销连带停止无条件覆盖挂起态关联作业（用第二个作业验证），同时测试 stop_task(task_a, true) 一并停止原作业。
    let report_with_jobs = fx
        .manager
        .stop_task(&task_a, true)
        .expect("stop_task(true) succeeds");
    assert!(report_with_jobs.include_background_jobs);
    assert!(
        report_with_jobs
            .stopping
            .iter()
            .any(|item| item.kind == TaskStopItemKind::BackgroundJob && item.id == job_a_id),
        "stop_task(true) must stop associated background job: {report_with_jobs:?}"
    );
    instance_until(&fx, &svc_instance_id, collected).await;
    assert!(
        !serving(port),
        "associated job must be stopped after stop_task(true)"
    );

    // 6. 验证挂起态后台作业仍被 Workspace 规则撤销无条件连带停止：
    //    重启 job_a（依赖于 rule_id），挂起它，然后 remove_workspace_rule(rule_id) -> 必须立即收束且标「授权已撤销」。
    let restarted_job = fx
        .terminals
        .restart_background_job(&job_a_id, None)
        .await
        .expect("restart settled job_a before revocation cascade check");
    let restarted_id = restarted_job.instance.instance_id.clone();
    instance_until(&fx, &restarted_id, |v| v.instance.leader.is_some()).await;
    assert_eq!(
        fx.terminals.suspend(&restarted_id),
        TerminalAnswer::Accepted
    );
    instance_until(&fx, &restarted_id, |v| v.instance.suspended_at.is_some()).await;
    fx.manager.remove_workspace_rule(rule_id).unwrap();
    let revoked_view = instance_until(&fx, &restarted_id, collected).await;
    assert_eq!(
        revoked_view.instance.stop_reason.as_deref(),
        Some("授权已撤销")
    );
    assert!(
        !serving(port),
        "revoking rule must unconditionally stop suspended associated job"
    );

    // 清理 Task B 与 Session Fork。
    fx.manager.stop_run(&run_b.id).unwrap();
    fx.manager.stop_run(&run_fork.id).unwrap();
    run_ended(&fx, &run_b.id).await;
    run_ended(&fx, &run_fork.id).await;
    fx.shutdown().await;
}
