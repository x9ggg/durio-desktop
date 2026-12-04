//! 票 59：用户停止 Run、撤销批准与删除规则，以及命令进程树的收束。全部经真实入口（`stop_run`、
//! `revoke_approval`、`remove_workspace_rule`）、真实 Pi、中继与执行监督器；停止与最终派发／模型发送的两种顺序
//! 各用可观察条件固定（握手闸门、命令写出的 PID、中继与派发前的接缝），不靠耗时判断顺序。
//! Gateway 的取消一律扣留：宿主不能靠 Provider 回应 abort 来撤回已交出的动作。

use durio_protocol::app::{
    AccessSource, ApprovalAnswer, ApprovalDecision, ApprovalState, StopAnswer, ToolCallView,
};
use durio_protocol::supervisor::ProcessCollection;

use super::approvals::Outside;
use super::pause::pausing;
use super::*;
use crate::relay::SendSeam;

pub(super) mod bounded;

const USER_STOP: &str = "用户请求停止";
const STOP_REFUSAL: &str = "Run 已停止（用户请求停止），命令未执行";

fn stopping(answer: Result<StopAnswer, String>) -> RunSummary {
    match answer {
        Ok(StopAnswer::Stopping { run }) => run,
        other => panic!("the stop takes effect: {other:?}"),
    }
}

impl Fx {
    /// 扣留 Gateway 的取消：Provider 对 abort 的回应不能替宿主撤回已交出的动作。
    fn withhold_cancels(&self) {
        self.withhold_cancels
            .store(true, std::sync::atomic::Ordering::SeqCst);
    }

    fn run(&self, run_id: &str) -> RunSummary {
        self.manager.run_detail(run_id).unwrap().unwrap().run
    }

    /// 等 Run 的收束未决数变为 `count`。
    async fn unsettled(&self, run_id: &str, count: i64) -> RunSummary {
        for _ in 0..400 {
            let run = self.run(run_id);
            if run.unsettled_processes == count {
                return run;
            }
            tokio::time::sleep(Duration::from_millis(25)).await;
        }
        panic!(
            "unsettled processes never became {count}: {:?}",
            self.run(run_id)
        );
    }
}

// ---- 停止与最终派发：停止在派发之前（握手闸门扣住监督器）----

/// 宿主正等执行监督器握手（ToolCall 已登记、命令尚未交出）时用户停止 Run。返回结束的 ToolCall 与 Run。
async fn stop_while_the_supervisor_starts(gate: GatedSupervisor) -> (ToolCallView, RunDetail) {
    let fx = fx_supervised(Model::Fake, GatewayLaunch::development, gate.program()).await;
    fx.withhold_cancels();

    let run = fx.start("durio-fake:shell-ok");
    let tool = fx.tool_registered(&run.id).await;
    let shown = stopping(fx.manager.stop_run(&run.id));
    let ended = fx.tool_ended(&run.id, &tool.id).await;
    gate.open();
    let detail = fx.finished(&run.id).await;

    assert_eq!(
        shown.stop_request.as_ref().map(|s| s.reason.as_str()),
        Some(USER_STOP),
        "the stop request is recorded when it is accepted"
    );
    assert_eq!(
        ended.state,
        ToolCallState::NotStarted {
            detail: STOP_REFUSAL.into()
        },
        "refused before dispatch without waiting for the handshake"
    );
    assert_eq!(ended.host_stop.as_deref(), Some(USER_STOP));
    assert!(!ended.stop_requested, "the Provider's cancel never arrived");
    assert_eq!(
        ended.collection, None,
        "nothing was started, so nothing to collect"
    );
    assert!(
        !fx.workspace.join("durio-ran.log").exists(),
        "the command never ran"
    );
    assert_eq!(
        fx.upstream.captured().await.len(),
        1,
        "no follow-up request"
    );
    assert!(!matches!(detail.run.status, RunStatus::Completed));
    assert_eq!(detail.run.unsettled_processes, 0);
    fx.shutdown().await;
    (ended, detail)
}

#[tokio::test]
async fn a_stop_while_the_supervisor_is_starting_never_hands_the_command_over_and_nothing_follows()
{
    stop_while_the_supervisor_starts(GatedSupervisor::new()).await;
}

#[tokio::test]
async fn a_stop_while_the_supervisor_is_failing_its_handshake_still_reads_as_the_stop() {
    let (_, detail) = stop_while_the_supervisor_starts(GatedSupervisor::exiting()).await;
    assert!(detail.run.stop_request.is_some());
}

// ---- 停止与最终派发：派发在停止之前（命令写出 PID 证明已在运行）----

#[tokio::test]
async fn a_stop_after_dispatch_asks_the_command_to_exit_first_and_keeps_its_real_exit() {
    let fx = fx().await;
    fx.withhold_cancels();

    let run = fx.start("durio-fake:shell-trapped");
    let (tool_id, _, shell) = fx.slow_command_running(&run.id).await;
    stopping(fx.manager.stop_run(&run.id));
    let tool = fx.tool_ended(&run.id, &tool_id).await;
    let detail = fx.finished(&run.id).await;

    assert_eq!(
        tool.state,
        ToolCallState::Exited {
            exit_code: 5,
            signal: None
        },
        "the command exited on its own when asked to; that exit is what is kept"
    );
    assert_eq!(
        tool.collection,
        Some(ProcessCollection::Collected { forced: false })
    );
    assert_eq!(tool.host_stop.as_deref(), Some(USER_STOP));
    assert_eq!(tool.process_leader, Some(shell));
    assert!(
        fx.records(&tool_id)
            .output
            .unwrap()
            .contains("SYNTHETIC_TERMINATED"),
        "what it printed while stopping is kept"
    );
    assert!(gone(shell).await);
    assert_eq!(
        fx.upstream.captured().await.len(),
        1,
        "no follow-up request"
    );
    assert_eq!(detail.run.stop_request.as_ref().unwrap().reason, USER_STOP);
    fx.shutdown().await;
}

#[tokio::test]
async fn a_background_writer_that_ignores_the_stop_is_killed_after_the_grace_and_writes_no_more() {
    let fx = fx().await;
    fx.withhold_cancels();

    let run = fx.start("durio-fake:shell-writer");
    let (tool_id, _, shell) = fx.slow_command_running(&run.id).await;
    let writer = pid_in(&fx.workspace, "durio-writer.pid").await;
    let log = fx.workspace.join("durio-writer.log");
    // PID 由父 shell 写出；子 shell 的首次日志才证明它已经安装忽略 TERM 的 trap。
    tokio::time::timeout(Duration::from_secs(10), async {
        while !std::fs::read_to_string(&log).is_ok_and(|written| !written.is_empty()) {
            tokio::time::sleep(Duration::from_millis(25)).await;
        }
    })
    .await
    .expect("the writer never wrote after installing its TERM trap");
    stopping(fx.manager.stop_run(&run.id));
    let tool = fx.tool_ended(&run.id, &tool_id).await;

    assert_eq!(
        tool.state,
        ToolCallState::Exited {
            exit_code: 143,
            signal: Some(15)
        },
        "the shell ended on the cooperative stop"
    );
    assert_eq!(
        tool.collection,
        Some(ProcessCollection::Collected { forced: true }),
        "the writer left behind had to be killed"
    );
    assert!(gone(shell).await && gone(writer).await);
    let written = std::fs::read_to_string(&log).unwrap();
    tokio::time::sleep(Duration::from_millis(200)).await;
    assert_eq!(
        std::fs::read_to_string(&log).unwrap(),
        written,
        "nothing writes any more"
    );
    fx.finished(&run.id).await;
    fx.shutdown().await;
}

/// 用户停止落在派发点核对生命周期之后、命令入队之前：只能整体在入队之前或之后生效。
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_user_stop_between_the_dispatch_check_and_the_enqueue_never_lets_the_command_through() {
    let (fx, race) = a_stop_racing_the_dispatch(|manager, run_id| {
        let _ = manager.stop_run(run_id);
    })
    .await;
    race.assert_one_side_won(STOP_REFUSAL);
    fx.shutdown().await;
}

/// Run 结束时只停止它自己的在途命令：另一个 Run 的命令照常运行、自然结束。
#[tokio::test]
async fn stopping_one_run_leaves_the_command_of_another_run_running() {
    let fx = fx().await;
    fx.withhold_cancels();
    // 另一个不重叠的 Workspace：两个 Run 的命令同时运行，互不等写入归属。
    let elsewhere = tempfile::tempdir().unwrap();
    let other = fx
        .store
        .lock()
        .unwrap()
        .register_workspace(elsewhere.path().to_str().unwrap())
        .unwrap()
        .id;
    let first = fx.start("durio-fake:shell-gated");
    let (first_tool, _, shell) = fx.slow_command_running(&first.id).await;
    let second = match fx
        .manager
        .start_run(&new_turn(&other, "durio-fake:shell-trapped", &key()))
    {
        Ok(RunAcceptance::Accepted { run, .. }) => run,
        other => panic!("accepted: {other:?}"),
    };
    pid_in(&elsewhere.path().canonicalize().unwrap(), "durio-shell.pid").await;

    stopping(fx.manager.stop_run(&second.id));
    fx.finished(&second.id).await;
    let still_running = fx.run(&first.id).status == RunStatus::Running && alive(shell);
    std::fs::write(fx.workspace.join("durio-go"), "").unwrap();
    let tool = fx.tool_ended(&first.id, &first_tool).await;

    assert!(still_running, "the other run's command was not touched");
    assert_eq!(
        tool.state,
        ToolCallState::Exited {
            exit_code: 5,
            signal: None
        }
    );
    assert_eq!(tool.host_stop, None);
    fx.finished(&first.id).await;
    fx.shutdown().await;
}

// ---- 停止与最终模型发送（中继的发送判定）----

/// 在中继的 `seam` 处停止该 Run。返回结束的 Run 详情与上游收到的请求数。
async fn stop_at_the_relay(seam: SendSeam) -> (RunDetail, usize) {
    let fx = fx().await;
    fx.withhold_cancels();
    let manager = Arc::downgrade(&fx.manager);
    fx.manager.relay.set_send_seam(
        seam,
        Box::new(move |run_id| {
            stopping(manager.upgrade().unwrap().stop_run(run_id));
        }),
    );

    let run = fx.start("hello");
    let detail = fx.finished(&run.id).await;
    let sent = fx.upstream.captured().await.len();
    fx.shutdown().await;
    assert_eq!(detail.run.stop_request.as_ref().unwrap().reason, USER_STOP);
    (detail, sent)
}

#[tokio::test]
async fn a_stop_before_the_relay_decides_to_send_keeps_the_request_from_the_upstream() {
    let (detail, sent) = stop_at_the_relay(SendSeam::BeforeDecision).await;

    assert_eq!(sent, 0, "nothing reached the upstream after the stop");
    assert_eq!(
        detail.model_requests,
        [],
        "no model request is recorded as sent"
    );
    assert!(!matches!(detail.run.status, RunStatus::Completed));
}

#[tokio::test]
async fn a_request_the_relay_decided_to_send_before_the_stop_reaches_the_upstream_and_keeps_its_record()
 {
    let (detail, sent) = stop_at_the_relay(SendSeam::AfterDecision).await;

    assert_eq!(sent, 1, "it was already handed over when the stop came");
    let attempts = Fx::attempts(&detail);
    assert_eq!(attempts.len(), 1);
    assert_ne!(
        attempts[0].state,
        AttemptState::InFlight,
        "its real end is recorded"
    );
}

// ---- 停止请求本身记不下来 ----

#[tokio::test]
async fn when_the_stop_request_cannot_be_recorded_the_stop_still_holds_and_the_gap_is_shown() {
    let gate = GatedSupervisor::new();
    let fx = fx_supervised(Model::Fake, GatewayLaunch::development, gate.program()).await;
    fx.withhold_cancels();
    let run = fx.start("durio-fake:shell-ok");
    let tool = fx.tool_registered(&run.id).await;
    fx.store.lock().unwrap().inject_failure_for_test(
        "CREATE TRIGGER fail_stop BEFORE UPDATE OF stop_requested_at ON run
         BEGIN SELECT RAISE(ABORT, 'injected stop record failure'); END",
    );

    let refused = fx.manager.stop_run(&run.id);
    let ended = fx.tool_ended(&run.id, &tool.id).await;
    gate.open();
    let detail = fx.finished(&run.id).await;

    let Err(why) = refused else {
        panic!("an unrecorded stop is not reported as accepted: {refused:?}");
    };
    assert!(why.contains("injected stop record failure"), "{why}");
    assert_eq!(
        ended.state,
        ToolCallState::NotStarted {
            detail: STOP_REFUSAL.into()
        },
        "the stop still keeps the command from running"
    );
    assert!(!fx.workspace.join("durio-ran.log").exists());
    assert!(
        detail
            .run
            .trace_gap
            .unwrap()
            .contains("injected stop record failure")
    );
    assert_eq!(detail.run.stop_request, None, "no request is made up");
    fx.shutdown().await;
}

// ---- Provider 不确认停止 ----

#[tokio::test]
async fn a_provider_that_never_confirms_the_stop_is_ended_by_the_host_after_its_grace() {
    // 假 Gateway：收到 startRun 只报告开始，忽略 abortRun。
    let fx = fx_with(Model::Fake, |area| {
        fake_gateway(
            area,
            r#"[{ id: 'pi-sdk', sdkPackage: 'fake', sdkVersion: '0', adapterVersion: '0' }]"#,
            r#"s.on('data', (d) => { for (const line of String(d).split('\n').filter(Boolean)) {
                 const f = JSON.parse(line); if (f.type === 'startRun') ev(f.runId, { type: 'started' }); } });"#,
        )
    })
    .await;

    let run = fx.start("hello");
    stopping(fx.manager.stop_run(&run.id));
    let repeated = fx.manager.stop_run(&run.id);
    let detail = fx.finished(&run.id).await;

    assert!(
        matches!(repeated, Ok(StopAnswer::Repeated { .. })),
        "{repeated:?}"
    );
    let RunStatus::Aborted { detail: why } = &detail.run.status else {
        panic!("ended by the host: {:?}", detail.run.status);
    };
    assert!(why.contains("未在"), "{why}");
    assert!(
        matches!(fx.manager.stop_run(&run.id), Ok(StopAnswer::Ended { .. })),
        "nothing left to stop"
    );
    fx.shutdown().await;
}

// ---- 撤销批准 ----

impl Fx {
    /// 在 `outside` 里开始一个声明了越界资源的 Run，批准（`save` 时保存为规则）并返回 Run 与审批。
    pub(super) async fn approved_in(
        &self,
        outside: &Outside,
        input: &str,
        save: bool,
    ) -> (RunSummary, String) {
        let run = self.start_in(outside, input);
        let approval = self.approval_requested(&run.id, 1).await;
        let answer = self
            .manager
            .answer_approval(
                &approval.id,
                &ApprovalDecision::Approve { save_as_rule: save },
            )
            .unwrap();
        assert!(
            matches!(answer, ApprovalAnswer::Applied { .. }),
            "{answer:?}"
        );
        (run, approval.id)
    }
}

#[tokio::test]
async fn revoking_an_approval_stops_the_command_that_depends_on_it_and_the_run_goes_on() {
    let fx = fx().await;
    fx.withhold_cancels();
    let outside = fx.outside();
    let (run, approval) = fx
        .approved_in(&outside, "durio-fake:outside-slow", false)
        .await;
    let shell = pid_in(&outside.workspace, "durio-shell.pid").await;

    let revoked = fx.manager.revoke_approval(&approval).unwrap();
    let tool = fx.tool_ended(&run.id, &fx.only_tool(&run.id).id).await;
    let late = fx
        .manager
        .answer_approval(
            &approval,
            &ApprovalDecision::Approve {
                save_as_rule: false,
            },
        )
        .unwrap();
    let detail = fx.finished(&run.id).await;

    assert!(
        matches!(&revoked, ApprovalAnswer::Applied { approval } if matches!(approval.state, ApprovalState::Revoked { .. })),
        "{revoked:?}"
    );
    assert_eq!(
        tool.state,
        ToolCallState::Exited {
            exit_code: 6,
            signal: None
        },
        "the dependent command was asked to stop and its real exit kept"
    );
    assert!(
        tool.host_stop
            .as_deref()
            .unwrap_or_default()
            .contains("授权已撤销"),
        "{:?}",
        tool.host_stop
    );
    assert!(gone(shell).await);
    assert!(
        matches!(late, ApprovalAnswer::Refused { .. }),
        "a late approval does not bring it back: {late:?}"
    );
    assert_eq!(
        detail.run.stop_request, None,
        "revoking narrows the grant; it does not stop the run"
    );
    assert_eq!(detail.run.status, RunStatus::Completed, "Pi went on");
    fx.shutdown().await;
}

#[tokio::test]
async fn an_approval_revoked_after_authorization_but_before_dispatch_keeps_the_command_from_running()
 {
    let fx = fx().await;
    fx.withhold_cancels();
    let outside = fx.outside();
    let manager = Arc::downgrade(&fx.manager);
    let seam: DispatchChecked = Box::new(move |key: &ToolKey| {
        let manager = manager.upgrade().unwrap();
        let detail = manager.run_detail(&key.0).unwrap().unwrap();
        manager.revoke_approval(&detail.approvals[0].id).unwrap();
    });
    assert!(fx.manager.authorized_seam.set(seam).is_ok());

    let (run, _) = fx
        .approved_in(&outside, "durio-fake:outside-write", false)
        .await;
    let tool = fx.tool_ended(&run.id, &fx.only_tool(&run.id).id).await;
    fx.finished(&run.id).await;

    let ToolCallState::NotStarted { detail } = &tool.state else {
        panic!("refused at the dispatch point: {:?}", tool.state);
    };
    assert!(detail.contains("授权已撤销"), "{detail}");
    assert!(
        tool.access
            .iter()
            .any(|a| matches!(a.source, AccessSource::Approval { .. })),
        "the grant it was authorized with named the approval"
    );
    assert_eq!(outside.written(), None, "nothing was written outside");
    assert!(!outside.ran());
    fx.shutdown().await;
}

// ---- 删除 Workspace 规则 ----

#[tokio::test]
async fn removing_a_rule_stops_what_depends_on_it_bumps_the_version_and_the_next_run_asks_again() {
    let fx = fx().await;
    fx.withhold_cancels();
    let outside = fx.outside();
    let (first, _) = fx
        .approved_in(&outside, "durio-fake:outside-write", true)
        .await;
    fx.finished(&first.id).await;
    let saved = fx.manager.workspace_rules(&outside.workspace_id).unwrap();
    let rule = saved.rules[0].id;

    let second = fx.start_in(&outside, "durio-fake:outside-slow");
    let shell = pid_in(&outside.workspace, "durio-shell.pid").await;
    let rules = fx.manager.remove_workspace_rule(rule).unwrap();
    let tool = fx
        .tool_ended(&second.id, &fx.only_tool(&second.id).id)
        .await;
    fx.finished(&second.id).await;
    let third = fx.start_in(&outside, "durio-fake:outside-write");
    let asked = fx.approval_requested(&third.id, 1).await;
    fx.manager
        .answer_approval(&asked.id, &ApprovalDecision::Deny)
        .unwrap();
    fx.finished(&third.id).await;

    assert_eq!(
        rules.version,
        saved.version + 1,
        "removing changes the rule set"
    );
    assert_eq!(rules.rules, [], "the removed rule no longer applies");
    assert!(
        tool.access
            .iter()
            .any(|a| matches!(a.source, AccessSource::Rule { rule_id, .. } if rule_id == rule)),
        "the second run ran on the rule"
    );
    assert_eq!(
        tool.state,
        ToolCallState::Exited {
            exit_code: 6,
            signal: None
        }
    );
    assert!(
        tool.host_stop
            .as_deref()
            .unwrap_or_default()
            .contains("授权已撤销"),
        "{:?}",
        tool.host_stop
    );
    assert!(gone(shell).await);
    assert!(matches!(asked.state, ApprovalState::Pending), "asked again");
    fx.shutdown().await;
}

// ---- 收束未确认：身份不明的孤儿不误杀，Workspace 保持占用 ----

#[tokio::test]
async fn orphans_whose_leader_is_gone_are_left_alone_and_hold_the_workspace_until_they_are_gone() {
    let fx = fx().await;
    let first = fx.start("durio-fake:shell-orphan");
    let (tool_id, supervisor, shell) = fx.slow_command_running(&first.id).await;
    let orphan = pid_in(&fx.workspace, "durio-writer.pid").await;
    // 监督器先停住（不能再收束），组长被强杀成为僵尸，再强杀监督器：组长随之被回收，后台成员成为孤儿，
    // 而宿主没有任何办法证明组号仍属于这个组。
    signal(supervisor, "-STOP");
    signal(shell, "-KILL");
    assert!(zombie(shell).await);
    signal(supervisor, "-KILL");
    let tool = fx.tool_ended(&first.id, &tool_id).await;
    let run = fx.finished(&first.id).await.run;
    let orphan_survived = alive(orphan);

    let second = fx.start("durio-fake:shell-ok");
    let waiting = fx.tool_registered(&second.id).await;
    tokio::time::sleep(Duration::from_millis(800)).await;
    let ran_while_held = fx.workspace.join("durio-ran.log").exists();
    let still_waiting = fx
        .tool_ended_within(&second.id, &waiting.id)
        .await
        .is_none();
    signal(orphan, "-KILL");
    fx.unsettled(&first.id, 0).await;
    let done = fx.finished(&second.id).await;
    let settled = fx
        .manager
        .run_detail(&first.id)
        .unwrap()
        .unwrap()
        .tool_calls
        .remove(0);

    assert!(
        matches!(tool.state, ToolCallState::Unknown { .. }),
        "{:?}",
        tool.state
    );
    assert_eq!(tool.process_leader, Some(shell));
    let Some(ProcessCollection::Pending { detail, .. }) = &tool.collection else {
        panic!("collection unconfirmed: {:?}", tool.collection);
    };
    assert!(detail.contains("不是记录的那个进程"), "{detail}");
    assert!(
        orphan_survived,
        "a process the host cannot vouch for is not killed"
    );
    assert_eq!(
        run.unsettled_processes, 1,
        "the run ended with its process collection unconfirmed"
    );
    assert!(
        !ran_while_held && still_waiting,
        "the workspace stayed held"
    );
    assert_eq!(
        settled.collection,
        Some(ProcessCollection::Collected { forced: false }),
        "found gone later; the host never signalled it"
    );
    assert_eq!(
        done.tool_calls[0].state,
        ToolCallState::Exited {
            exit_code: 0,
            signal: None
        }
    );
    fx.shutdown().await;
}

impl Fx {
    /// 短时间内 ToolCall 是否离开 running（没有离开时为 None）。
    async fn tool_ended_within(&self, run_id: &str, tool_id: &str) -> Option<ToolCallView> {
        let detail = self.manager.run_detail(run_id).unwrap().unwrap();
        detail
            .tool_calls
            .into_iter()
            .find(|t| t.id == tool_id && t.state != ToolCallState::Running)
    }
}

// ---- 与暂停（票 58）交叉：已暂停的 Run 被停止或撤销 ----

/// 暂停扣住的调用随停止得到答复：Provider 自己确认停止并结束该 Run，不用等宿主的宽限到期；暂停随之结束。
fn ended_by_the_provider(detail: &RunDetail) {
    if let RunStatus::Aborted { detail: why } = &detail.run.status {
        assert!(
            !why.contains("未在"),
            "the held reply reached the Provider, which ended the run itself: {why}"
        );
    }
    assert_eq!(detail.run.pause, None, "the pause ended with the stop");
    assert_eq!(detail.run.stop_request.as_ref().unwrap().reason, USER_STOP);
}

#[tokio::test]
async fn stopping_a_run_paused_at_the_dispatch_point_answers_the_held_call_without_dispatching_it()
{
    let gate = GatedSupervisor::new();
    let fx = fx_supervised(Model::Fake, GatewayLaunch::development, gate.program()).await;
    let run = fx.start("durio-fake:shell-ok");
    let tool = fx.tool_registered(&run.id).await;
    fx.batch_open(&run.id).await;
    pausing(fx.pause(&run.id));
    gate.open();
    fx.until_paused(&run.id).await;

    stopping(fx.manager.stop_run(&run.id));
    let ended = fx.tool_ended(&run.id, &tool.id).await;
    let detail = fx.finished(&run.id).await;

    assert_eq!(
        ended.state,
        ToolCallState::NotStarted {
            detail: STOP_REFUSAL.into()
        }
    );
    assert!(
        !fx.workspace.join("durio-ran.log").exists(),
        "never dispatched"
    );
    assert_eq!(
        fx.upstream.captured().await.len(),
        1,
        "no follow-up request"
    );
    ended_by_the_provider(&detail);
    fx.shutdown().await;
}

#[tokio::test]
async fn stopping_a_run_whose_finished_result_is_held_by_the_pause_hands_it_over_and_ends() {
    let fx = fx().await;
    let run = fx.start("durio-fake:shell-gated");
    let (tool_id, _, _) = fx.slow_command_running(&run.id).await;
    pausing(fx.pause(&run.id));
    std::fs::write(fx.workspace.join("durio-go"), "").unwrap();
    fx.until_paused(&run.id).await;

    stopping(fx.manager.stop_run(&run.id));
    let detail = fx.finished(&run.id).await;

    let tool = detail.tool_calls.iter().find(|t| t.id == tool_id).unwrap();
    assert_eq!(
        tool.state,
        ToolCallState::Exited {
            exit_code: 5,
            signal: None
        },
        "the result that finished while paused is kept"
    );
    ended_by_the_provider(&detail);
    fx.shutdown().await;
}

#[tokio::test]
async fn revoking_an_approval_given_while_paused_refuses_the_held_call_and_the_pause_stays() {
    let fx = fx().await;
    let outside = fx.outside();
    let run = fx.start_in(&outside, "durio-fake:outside-write");
    let asked = fx.approval_requested(&run.id, 1).await;
    let pause = pausing(fx.pause(&run.id));
    fx.until_paused(&run.id).await;
    fx.manager
        .answer_approval(
            &asked.id,
            &ApprovalDecision::Approve {
                save_as_rule: false,
            },
        )
        .unwrap();
    // 让等审批的那一步先看到批准、转去等继续（没有可观察的事实区分这两处等待，只能留出时间；首轮 RED 里撤销
    // 紧跟批准，等审批的那一步直接读到了已撤销）。
    tokio::time::sleep(Duration::from_millis(500)).await;

    fx.manager.revoke_approval(&asked.id).unwrap();
    let tool = fx.tool_ended(&run.id, &fx.only_tool(&run.id).id).await;
    let still_paused = fx.pause_now(&run.id);
    fx.resume(&run.id, &pause);
    let detail = fx.finished(&run.id).await;

    let ToolCallState::NotStarted { detail: why } = &tool.state else {
        panic!("refused while held: {:?}", tool.state);
    };
    assert!(why.contains("授权已撤销"), "{why}");
    assert!(
        matches!(
            still_paused,
            Some(durio_protocol::app::RunPause::Paused { .. })
        ),
        "revoking narrows the grant; the run stays paused: {still_paused:?}"
    );
    assert_eq!((outside.written(), outside.ran()), (None, false));
    assert_eq!(
        detail.run.output.as_deref(),
        Some("SYNTHETIC_OUTSIDE_REFUSED")
    );
    fx.shutdown().await;
}

impl Fx {
    /// 该 Run 暂停记录的结束方式（按受理顺序）。
    fn pause_ends(&self, run_id: &str) -> Vec<Option<String>> {
        let store = self.store.lock().unwrap();
        store.pause_ends_for_test(run_id)
    }
}

/// 停止生效时暂停随之结束（结束方式 stopped），宿主给界面的视图先是正在停止、收束之后是已停止，不再显示暂停。
async fn a_stop_ends_the_pause(paused: bool) {
    let fx = fx().await;
    fx.withhold_cancels();
    let run = fx.start("durio-fake:shell-gated");
    let (tool_id, _, _) = fx.slow_command_running(&run.id).await;
    let pause = pausing(fx.pause(&run.id));
    if paused {
        std::fs::write(fx.workspace.join("durio-go"), "").unwrap();
        fx.until_paused(&run.id).await;
    }

    let shown = stopping(fx.manager.stop_run(&run.id));
    let row = crate::test_support::node_run_row(&shown);
    fx.tool_ended(&run.id, &tool_id).await;
    let detail = fx.finished(&run.id).await;

    assert_eq!(
        shown.pause, None,
        "the host no longer shows it paused: {:?}",
        shown.pause
    );
    assert!(shown.stop_request.is_some());
    assert!(
        row.contains("正在停止"),
        "the run row says it is stopping: {row}"
    );
    assert!(!row.contains("暂停"), "and not that it is paused: {row}");
    assert_eq!(detail.run.pause, None);
    let ended = crate::test_support::node_run_row(&detail.run);
    assert!(ended.contains("已按请求停止"), "{ended}");
    assert_eq!(fx.pause_ends(&run.id), [Some("stopped".to_owned())]);
    let late = fx.resume(&run.id, &pause).outcome;
    assert!(
        matches!(&late, durio_protocol::app::RunControlOutcome::NeedsRebuild { detail } if detail.contains("停止")),
        "a stopped run cannot be resumed: {late:?}"
    );
    fx.shutdown().await;
}

#[tokio::test]
async fn stopping_a_paused_run_ends_its_pause_and_it_reads_as_stopping_then_stopped() {
    a_stop_ends_the_pause(true).await;
}

#[tokio::test]
async fn stopping_a_run_still_pausing_ends_its_pause_and_it_reads_as_stopping_then_stopped() {
    a_stop_ends_the_pause(false).await;
}

/// 票 65 探针（不修，只确认是否成立）：应用退出时 Run 仍在运行的一次性命令会不会成为孤儿。按 `Host::shutdown` 的顺序
/// 收束 Gateway、关闭监督器控制 socket 与终端实例，然后丢弃运行时（应用随即退出）；观察命令的 shell 是否还活着。
/// 结论记在票 65 交付 README；默认不运行（`--ignored` 才运行），留下的进程由用例自己收回。
#[test]
#[ignore = "票 65 探针：应用退出时 Run 的一次性命令是否成为孤儿"]
fn probe_a_run_command_still_running_when_the_app_quits() {
    let runtime = tokio::runtime::Runtime::new().unwrap();
    let (shell, fx) = runtime.block_on(async {
        let mut fx = fx().await;
        let run = fx.start("durio-fake:shell-slow");
        let shell = pid_in(&fx.workspace, "durio-shell.pid").await;
        assert!(fx.manager.is_live(&run.id));
        fx.stop_gateway().await;
        fx.manager.close_supervisors();
        fx.terminals.close().await;
        (shell, fx)
    });
    drop(runtime);
    let mut survived = true;
    for _ in 0..200 {
        if !alive(shell) {
            survived = false;
            break;
        }
        std::thread::sleep(Duration::from_millis(25));
    }
    if survived {
        let _ = durio_platform::Platform::signal_process_group(
            &durio_platform::current(),
            shell,
            durio_platform::GroupSignal::Kill,
        );
    }
    drop(fx);
    assert!(
        !survived,
        "the run's command {shell} outlived the host by 5 s"
    );
}

/// 票 171（P0-3）：审批撤销与 Workspace 规则删除在写核心库失败（如满盘）时，绝不能静默未生效：
/// 必须立即封住内存授权与派发边界、写入本地撤权隔离、停止所有依赖在途命令，并诚实报告耐久写失败。
#[tokio::test]
async fn revoking_approval_and_rule_under_write_failure_still_seals_and_stops_live_execution() {
    let fx = fx().await;
    fx.withhold_cancels();
    let outside = fx.outside();

    // 1. 审批撤销写失败：内存与隔离立即生效，依赖命令仍被停止。
    let (run1, approval) = fx
        .approved_in(&outside, "durio-fake:outside-slow", false)
        .await;
    let shell1 = pid_in(&outside.workspace, "durio-shell.pid").await;
    fx.store.lock().unwrap().inject_failure_for_test(
        "CREATE TRIGGER fail_approval_revoke BEFORE UPDATE OF revoked_at ON approval
         BEGIN SELECT RAISE(ABORT, 'injected approval revoke write failure'); END",
    );

    let err = fx
        .manager
        .revoke_approval(&approval)
        .expect_err("unpersisted approval revocation must report durable-write failure");
    assert!(
        err.contains("injected approval revoke write failure"),
        "{err}"
    );
    assert!(
        fx.store
            .lock()
            .unwrap()
            .quarantine()
            .is_approval_revoked(&approval),
        "approval must be immediately quarantined even when DB write fails"
    );
    assert!(
        fx.store
            .lock()
            .unwrap()
            .approved_resources(&run1.id)
            .unwrap()
            .is_empty(),
        "quarantined approval must no longer authorize execution"
    );
    let tool1 = fx.tool_ended(&run1.id, &fx.only_tool(&run1.id).id).await;
    assert!(
        tool1
            .host_stop
            .as_deref()
            .unwrap_or_default()
            .contains("授权已撤销"),
        "{:?}",
        tool1.host_stop
    );
    assert!(gone(shell1).await);
    fx.finished(&run1.id).await;
    let _ = std::fs::remove_file(outside.workspace.join("durio-shell.pid"));

    // 2. Workspace 规则删除写失败：内存与隔离立即生效，依赖命令仍被停止。
    let (setup_run, _) = fx
        .approved_in(&outside, "durio-fake:outside-write", true)
        .await;
    fx.finished(&setup_run.id).await;
    let rule = fx
        .manager
        .workspace_rules(&outside.workspace_id)
        .unwrap()
        .rules[0]
        .id;

    let run2 = fx.start_in(&outside, "durio-fake:outside-slow");
    let shell2 = pid_in(&outside.workspace, "durio-shell.pid").await;
    fx.store.lock().unwrap().inject_failure_for_test(
        "CREATE TRIGGER fail_rule_remove BEFORE UPDATE OF removed_at ON workspace_rule
         BEGIN SELECT RAISE(ABORT, 'injected rule remove write failure'); END",
    );

    let err = fx
        .manager
        .remove_workspace_rule(rule)
        .expect_err("unpersisted rule removal must report durable-write failure");
    assert!(err.contains("injected rule remove write failure"), "{err}");
    assert!(
        fx.store.lock().unwrap().quarantine().is_rule_revoked(rule),
        "rule must be immediately quarantined even when DB write fails"
    );
    assert!(
        fx.store
            .lock()
            .unwrap()
            .workspace_rules(&outside.workspace_id)
            .unwrap()
            .1
            .is_empty(),
        "quarantined rule must no longer authorize execution"
    );
    let tool2 = fx.tool_ended(&run2.id, &fx.only_tool(&run2.id).id).await;
    assert!(
        tool2
            .host_stop
            .as_deref()
            .unwrap_or_default()
            .contains("授权已撤销"),
        "{:?}",
        tool2.host_stop
    );
    assert!(gone(shell2).await);
    fx.finished(&run2.id).await;
    fx.shutdown().await;
}
