//! 评审 3、5：真实规则删除与终端入队、Agent Stop 与用户接管的两种顺序。
use durio_protocol::control::ServiceRequest;
use durio_protocol::supervisor::{ExecExit, ProcessCollection};
use durio_protocol::terminal::{
    InstanceOwner, StartTerminal, TerminalAnswer, TerminalMode, TerminalState, TerminalView,
};

use super::approvals::{OUTSIDE_WRITE, Outside};
use super::services::{Asking, collected, serving};
use super::stop::bounded::BoundedSupervisor;
use super::*;
use crate::terminal::{AGENT_STOP, AgentStopBoundary, FollowBoundary, REVOKED};
use crate::test_support::{SERVE_PL, free_port};

async fn finite_review_fx() -> Fx {
    let mut fx = fx().await;
    fx.extra_cleanup = false;
    fx
}

fn finite_asking(fx: &Fx) -> Asking<'_> {
    let asking = Asking::new(fx);
    std::fs::write(
        asking.outside.workspace.join("serve.pl"),
        format!("alarm 30;\n{SERVE_PL}"),
    )
    .unwrap();
    asking
}

async fn close_review(mut fx: Fx) {
    let terminal_problems = fx.terminals.close().await;
    fx.manager.close_supervisors();
    let gateway = fx.gateway.take().unwrap().shutdown().await;
    let supervisors = fx.manager.supervisor_completion().await;
    let upstream = fx.upstream.shutdown().await;
    assert!(terminal_problems.is_empty(), "{terminal_problems:?}");
    assert!(gateway.problems().is_empty(), "{gateway:?}");
    assert!(supervisors.problems().is_empty(), "{supervisors:?}");
    upstream.expect("the owned fake upstream shut down normally");
}

async fn saved_external_rule(fx: &Fx) -> (Outside, i64) {
    let outside = fx.outside();
    let (run, _) = fx.approved_in(&outside, OUTSIDE_WRITE, true).await;
    fx.finished(&run.id).await;
    fx.wait_workspace_idle(&outside.workspace_id).await;
    let saved = fx.manager.workspace_rules(&outside.workspace_id).unwrap();
    assert_eq!(saved.rules.len(), 1);
    (outside, saved.rules[0].id)
}

async fn start_pipes(fx: &Fx, workspace_id: &str, command: String) -> TerminalView {
    fx.terminals
        .start(&StartTerminal {
            workspace_id: workspace_id.to_string(),
            command,
            mode: TerminalMode::Pipes,
            service_port: None,
            read_only: None,
        })
        .await
        .unwrap()
}

async fn terminal_ended(fx: &Fx, session: &str) -> TerminalView {
    for _ in 0..400 {
        let view = fx
            .terminals
            .list()
            .unwrap()
            .into_iter()
            .find(|t| t.session_id == session)
            .expect("registered terminal");
        if view.instance.ended_at.is_some() {
            return view;
        }
        tokio::time::sleep(Duration::from_millis(25)).await;
    }
    panic!("the finite terminal never returned its outcome");
}

#[tokio::test]
async fn a_rule_removed_before_terminal_dispatch_cannot_authorize_its_command() {
    let fx = finite_review_fx().await;
    let (outside, rule) = saved_external_rule(&fx).await;
    let manager = Arc::downgrade(&fx.manager);
    assert!(
        fx.terminals
            .before_user_dispatch
            .set(Box::new(move || {
                let manager = manager.upgrade().unwrap();
                let rules = manager
                    .remove_workspace_rule(rule)
                    .expect("rule deletion completed before dispatch");
                assert!(rules.rules.is_empty());
            }))
            .is_ok()
    );

    let escaped = outside.dir.join("late-terminal.txt");
    let started = start_pipes(
        &fx,
        &outside.workspace_id,
        format!(
            "printf 'entered\\n' > terminal-entered.txt; printf 'old rule\\n' > '{}'",
            escaped.display()
        ),
    )
    .await;
    let ended = terminal_ended(&fx, &started.session_id).await;
    let bytes = std::fs::read_to_string(&escaped).ok();
    let entered = std::fs::read_to_string(outside.workspace.join("terminal-entered.txt")).unwrap();
    close_review(fx).await;

    assert_eq!(
        entered, "entered\n",
        "the terminal did dispatch in its Workspace"
    );
    assert!(
        bytes.is_none() && ended.instance.access.is_empty(),
        "a terminal handed over a removed grant: outside bytes {bytes:?}; access {:?}",
        ended.instance.access
    );
}

#[tokio::test]
async fn a_dispatched_terminal_stops_on_rule_deletion_and_refuses_new_stdin() {
    terminal_rule_stop(false).await;
}

#[tokio::test]
async fn a_dispatched_terminal_refuses_new_stdin_even_when_the_revocation_stop_cannot_be_recorded()
{
    terminal_rule_stop(true).await;
}

async fn terminal_rule_stop(fail_stop_record: bool) {
    let fx = finite_review_fx().await;
    let (outside, rule) = saved_external_rule(&fx).await;
    let before = outside.dir.join("before-revocation.txt");
    let after = outside.dir.join("after-revocation.txt");
    let command = format!(
        "trap '' TERM; printf 'ready\\n' > '{}'; \
        if IFS= read -r -t 5 line; then printf '%s\\n' \"$line\" > '{}'; fi",
        before.display(),
        after.display()
    );
    let started = start_pipes(&fx, &outside.workspace_id, command).await;
    let id = &started.instance.instance_id;
    tokio::time::timeout(Duration::from_secs(10), async {
        while std::fs::read_to_string(&before).as_deref().ok() != Some("ready\n") {
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    })
    .await
    .expect("real command wrote outside through the active rule before deletion");
    if fail_stop_record {
        fx.store
            .lock()
            .unwrap()
            .inject_failure_for_test(super::jobs::REFUSE_STOP_REQUESTS);
    }
    let rules = fx
        .manager
        .remove_workspace_rule(rule)
        .expect("real rule deletion succeeded");
    let input = fx.terminals.input(id, "after revocation\n", true);
    let ended = terminal_ended(&fx, &started.session_id).await;
    let written = std::fs::read_to_string(after).ok();
    close_review(fx).await;

    assert!(rules.rules.is_empty());
    assert_eq!(&ended.instance.instance_id, id);
    let recorded_reason = (!fail_stop_record).then_some(REVOKED);
    assert_eq!(ended.instance.stop_reason.as_deref(), recorded_reason);
    assert!(matches!(
        ended.instance.collection,
        Some(ProcessCollection::Collected { .. })
    ));
    assert!(
        matches!(input, TerminalAnswer::Refused { .. }) && written.is_none(),
        "new stdin crossed a terminal rule revocation: {input:?}; outside bytes {written:?}"
    );
}

#[tokio::test]
async fn a_user_keep_committed_before_agent_stop_keeps_the_job_serving() {
    service_control_order(AgentStopBoundary::BeforeRequest).await;
}

#[tokio::test]
async fn an_agent_stop_registered_before_user_keep_refuses_the_handoff() {
    service_control_order(AgentStopBoundary::AfterRequest).await;
}

async fn service_control_order(keep_at: AgentStopBoundary) {
    let fx = finite_review_fx().await;
    let asking = finite_asking(&fx);
    let port = free_port();
    asking.rule_for(port);
    let run = asking.live_run().await;
    let start = asking.ask(&run, Asking::start(port)).await;
    assert!(matches!(
        start.state,
        ToolCallState::Exited { exit_code: 0, .. }
    ));
    // 从工作台列表认出已就绪的实例，不借用下面要验证的 Run 控制归属检查。
    let server = fx
        .terminals
        .list()
        .unwrap()
        .into_iter()
        .find(|view| {
            view.service
                .as_ref()
                .is_some_and(|service| service.port == port)
        })
        .expect("the started service is visible in the workbench");
    let id = server.instance.instance_id;
    let manager = Arc::downgrade(&fx.manager);
    let (tx, observed) = std::sync::mpsc::channel();
    let target = id.clone();
    assert!(
        fx.terminals
            .agent_stop_boundary
            .set(Box::new(move |boundary| {
                if boundary == keep_at {
                    let manager = manager.upgrade().unwrap();
                    tx.send(manager.keep_service(&target)).unwrap();
                }
            }))
            .is_ok()
    );

    let stop = asking
        .ask(
            &run,
            ServiceRequest::Stop {
                instance_id: id.clone(),
            },
        )
        .await;
    let output = asking.output(&stop).await;
    let keep = observed.try_recv().ok();
    let end = fx
        .terminals
        .list()
        .unwrap()
        .into_iter()
        .find(|t| t.instance.instance_id == id)
        .expect("the same instance remains visible");
    let served = serving(port);
    fx.manager.stop_run(&run.0).unwrap();
    if end.instance.ended_at.is_none() {
        fx.terminals.stop(&id);
        terminal_ended(&fx, &end.session_id).await;
    }
    close_review(fx).await;

    match keep_at {
        AgentStopBoundary::BeforeRequest => {
            assert!(matches!(
                keep.expect("the user Keep reached the pre-request boundary")
                    .unwrap()
                    .instance
                    .owner,
                InstanceOwner::Job { .. }
            ));
            assert!(
                matches!(stop.state, ToolCallState::Exited { exit_code: 1, .. })
                    && end.instance.stop_reason.is_none()
                    && served,
                "old Agent Stop controlled the already kept Job: {:?}; {output}; {:?}; serving={served}",
                stop.state,
                end.instance.stop_reason
            );
        }
        AgentStopBoundary::AfterRequest => {
            assert!(
                matches!(stop.state, ToolCallState::Exited { exit_code: 0, .. }),
                "the owning Run's actual Stop did not succeed: {:?}; {output}",
                stop.state
            );
            let keep = keep.expect("the user Keep reached the registered stop boundary");
            assert!(
                keep.as_ref().is_err_and(|why| why.contains("已请求停止")),
                "{keep:?}"
            );
            assert_eq!(end.instance.stop_reason.as_deref(), Some(AGENT_STOP));
            assert!(collected(&end) && !served);
        }
    }
}

#[tokio::test]
async fn a_service_stop_cannot_report_success_after_control_was_lost() {
    let fx = finite_review_fx().await;
    let asking = finite_asking(&fx);
    let port = free_port();
    asking.rule_for(port);
    let run = asking.live_run().await;
    let server = asking.started(&run, port).await;
    // 正常关闭已登记实例的控制通道，由真实监督器及 Follow 写下 Lost；Run 仍可以发出 Stop。
    assert!(fx.terminals.close().await.is_empty());
    let lost = fx
        .run_service(&asking.outside.workspace_id, &run.0, |v| {
            matches!(v.instance.state, TerminalState::Lost { .. })
        })
        .await;
    assert_eq!(lost.instance.instance_id, server.instance.instance_id);

    let stop = asking
        .ask(
            &run,
            ServiceRequest::Stop {
                instance_id: lost.instance.instance_id,
            },
        )
        .await;
    let output = asking.output(&stop).await;
    fx.manager.stop_run(&run.0).unwrap();
    close_review(fx).await;
    assert!(
        matches!(stop.state, ToolCallState::Exited { exit_code: 2, .. })
            && output.contains("未确认")
            && !output.contains("已停止"),
        "Stop falsely reported a known result for a Lost instance: {:?}; {output}",
        stop.state
    );
}

#[tokio::test]
async fn an_unreceived_service_exit_is_not_success_and_its_late_result_remains_observable() {
    let fx = finite_review_fx().await;
    let asking = finite_asking(&fx);
    let port = free_port();
    asking.rule_for(port);
    let run = asking.live_run().await;
    let probe = fx
        .terminals
        .hold_next_follow_for_test(FollowBoundary::BeforeEnd);
    let server = asking.started(&run, port).await;
    let id = server.instance.instance_id;
    let (stop, actual_outcome) = tokio::join!(
        asking.ask(
            &run,
            ServiceRequest::Stop {
                instance_id: id.clone()
            }
        ),
        tokio::time::timeout(Duration::from_secs(10), probe.reached()),
    );
    actual_outcome
        .expect("the real supervisor returned an exit which the host has not recorded yet");
    let output = asking.output(&stop).await;
    let unresolved = fx.terminals.run_instance(&id, &run.0).unwrap();
    probe.release();
    let actual = fx
        .run_service(&asking.outside.workspace_id, &run.0, collected)
        .await;
    fx.manager.stop_run(&run.0).unwrap();
    close_review(fx).await;

    assert!(matches!(unresolved.instance.state, TerminalState::Running));
    assert_eq!(unresolved.instance.stop_reason.as_deref(), Some(AGENT_STOP));
    assert_eq!(actual.instance.instance_id, id);
    assert!(matches!(
        actual.instance.state,
        TerminalState::Exited { exit: Some(_) }
    ));
    assert!(
        matches!(stop.state, ToolCallState::Exited { exit_code: 2, .. })
            && output.contains("未确认")
            && !output.contains("已停止"),
        "Stop falsely reported success before an actual result was recorded: {:?}; {output}",
        stop.state
    );
}

#[tokio::test]
async fn a_service_exit_with_its_process_collection_still_pending_is_not_a_successful_stop() {
    let bounded = BoundedSupervisor::new();
    let mut fx = fx_supervised(Model::Fake, GatewayLaunch::development, bounded.program()).await;
    fx.extra_cleanup = false;
    let asking = finite_asking(&fx);
    let port = free_port();
    asking.rule_for(port);
    let run = asking.live_run().await;
    let mut group = bounded.pending_service_group();
    let leader = group.id().unwrap();
    let (_, (stop, view)) = tokio::join!(asking.ask(&run, Asking::start(port)), async {
        let active = fx
            .run_service(&asking.outside.workspace_id, &run.0, |v| {
                v.instance.leader == Some(leader)
            })
            .await;
        let id = active.instance.instance_id;
        let stop = asking
            .ask(
                &run,
                ServiceRequest::Stop {
                    instance_id: id.clone(),
                },
            )
            .await;
        (stop, fx.terminals.run_instance(&id, &run.0).unwrap())
    });
    let output = asking.output(&stop).await;
    let still_alive = group.try_wait().unwrap().is_none();
    bounded.release_service_group();
    assert!(group.wait().await.unwrap().success());
    fx.run_service(&asking.outside.workspace_id, &run.0, collected)
        .await;
    fx.manager.stop_run(&run.0).unwrap();
    close_review(fx).await;

    assert!(
        still_alive,
        "the owned finite group was observed before releasing it"
    );
    assert!(matches!(
        view.instance.state,
        TerminalState::Exited {
            exit: Some(ExecExit::Code { code: 5 })
        }
    ));
    assert!(matches!(
        view.instance.collection,
        Some(ProcessCollection::Pending { .. })
    ));
    assert!(
        matches!(stop.state, ToolCallState::Exited { exit_code: 2, .. })
            && output.contains("未确认")
            && !output.contains("已停止"),
        "Stop falsely reported success for a reported exit with pending collection: {:?}; {output}",
        stop.state
    );
}
