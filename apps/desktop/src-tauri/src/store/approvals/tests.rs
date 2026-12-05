//! 审批与规则的持久记录：只转出一次、重复与迟到答复、保存规则与版本、启动时过时、回读与失败。

use durio_protocol::app::{ApprovalResource, RunDetail};

use super::*;
use crate::store::runs::tests::{Fx, accept, fx};
use crate::store::tools::NewToolCall;

/// 在 Run 上登记一次已提出的 ToolCall（第 `n` 个），返回其身份。
fn call(fx: &mut Fx, run_id: &str, n: u32) -> String {
    let (request, model_call) = (format!("{run_id}-q{n}"), format!("call_{n}"));
    fx.store
        .conn
        .execute_batch(&format!(
            "INSERT INTO model_request VALUES ('{request}', '{run_id}', {n}, 'agent', 1);
             INSERT INTO tool_call_proposal VALUES ('{run_id}', '{model_call}', '{request}');"
        ))
        .unwrap();
    fx.store
        .register_tool_call(&NewToolCall {
            run_id,
            provider_call_id: &format!("{model_call}|fc"),
            model_call_id: &model_call,
            tool: "bash",
            command: "cat ../outside/x",
            workspace_root: "/ws",
            executor: "executionSupervisor",
            proposed_by: &request,
        })
        .unwrap()
}

fn resource(path: &str, action: AccessAction) -> Resource {
    Resource {
        requested: format!("../{path}"),
        resolved: format!("/real/{path}"),
        action,
        identity: format!("vol:{path}"),
    }
}

fn request(fx: &mut Fx, run_id: &str, tool_call_id: &str, resources: &[Resource]) -> String {
    fx.store
        .request_approval(&NewApproval {
            run_id,
            tool_call_id,
            resources,
            purpose: "read the synthetic secret",
            expires_at: 9_000_000_000_000,
        })
        .unwrap()
}

fn detail(fx: &Fx, run_id: &str) -> RunDetail {
    fx.store.run_detail(run_id).unwrap().unwrap()
}

fn approve(save_as_rule: bool) -> ApprovalDecision {
    ApprovalDecision::Approve { save_as_rule }
}

#[test]
fn a_pending_approval_reads_back_with_its_operation_resources_purpose_deadline_and_rule_version() {
    let mut fx = fx();
    let run = accept(&mut fx, "r1");
    let tool = call(&mut fx, "r1", 1);
    let outside = resource("outside", AccessAction::Write);

    let id = request(&mut fx, "r1", &tool, std::slice::from_ref(&outside));

    let [approval] = &detail(&fx, "r1").approvals[..] else {
        panic!("one approval");
    };
    assert_eq!(approval.id, id);
    assert_eq!(
        (approval.run_id.as_str(), approval.tool_call_id.as_str()),
        ("r1", tool.as_str())
    );
    assert_eq!(approval.command, "cat ../outside/x");
    assert_eq!(
        approval.resources,
        [ApprovalResource {
            requested: "../outside".into(),
            resolved: "/real/outside".into(),
            action: AccessAction::Write,
        }]
    );
    assert_eq!(approval.purpose, "read the synthetic secret");
    assert_eq!(approval.rule_version, 0, "no rules saved yet");
    assert_eq!(approval.expires_at, 9_000_000_000_000);
    assert!(approval.requested_at > 0);
    assert_eq!(approval.state, ApprovalState::Pending);
    assert_eq!(fx.store.approval(&id).unwrap().as_ref(), Some(approval));
    assert_eq!(
        fx.store.approval_target(&id).unwrap(),
        Some(ApprovalTarget {
            run_id: run.id,
            provider_call_id: "call_1|fc".into(),
            keeps: false,
        })
    );
    assert_eq!(fx.store.approval_target("missing").unwrap(), None);
    assert_eq!(fx.store.approved_resources("r1").unwrap(), []);
}

#[test]
fn an_answer_takes_effect_once_a_repeat_changes_nothing_and_a_different_answer_is_refused() {
    let mut fx = fx();
    accept(&mut fx, "r1");
    let tool = call(&mut fx, "r1", 1);
    let outside = resource("outside", AccessAction::Write);
    let id = request(&mut fx, "r1", &tool, std::slice::from_ref(&outside));

    let (first, approved) = fx
        .store
        .decide_approval(&id, &approve(false))
        .unwrap()
        .unwrap();
    assert_eq!(first, Decided::Applied);
    let ApprovalState::Approved {
        decided_at,
        saved_as_rule: false,
    } = approved.state
    else {
        panic!("{approved:?}");
    };
    assert!(decided_at > 0);

    let (again, unchanged) = fx
        .store
        .decide_approval(&id, &approve(false))
        .unwrap()
        .unwrap();
    assert_eq!((again, &unchanged), (Decided::Repeated, &approved));
    for different in [ApprovalDecision::Deny, approve(true)] {
        let (refused, unchanged) = fx.store.decide_approval(&id, &different).unwrap().unwrap();
        assert_eq!((refused, &unchanged), (Decided::Refused, &approved));
    }
    assert_eq!(
        fx.store.approved_resources("r1").unwrap(),
        [(id.clone(), vec![outside])]
    );
    assert_eq!(
        fx.store.workspace_rules(&fx.workspace_id).unwrap(),
        (0, vec![]),
        "nothing saved without the explicit choice"
    );
    assert_eq!(
        fx.store
            .decide_approval("missing", &approve(false))
            .unwrap(),
        None
    );

    let other = call(&mut fx, "r1", 2);
    let denied_id = request(&mut fx, "r1", &other, &[resource("b", AccessAction::Read)]);
    let (denied, view) = fx
        .store
        .decide_approval(&denied_id, &ApprovalDecision::Deny)
        .unwrap()
        .unwrap();
    assert_eq!(denied, Decided::Applied);
    assert!(
        matches!(view.state, ApprovalState::Denied { .. }),
        "{view:?}"
    );
    assert_eq!(
        fx.store
            .decide_approval(&denied_id, &ApprovalDecision::Deny)
            .unwrap()
            .unwrap()
            .0,
        Decided::Repeated
    );
    assert_eq!(
        fx.store.approved_resources("r1").unwrap().len(),
        1,
        "a denied approval grants nothing"
    );
}

#[test]
fn a_timeout_or_staleness_ends_only_a_pending_approval_and_later_answers_are_refused() {
    let mut fx = fx();
    accept(&mut fx, "r1");
    let (t1, t2, t3) = (
        call(&mut fx, "r1", 1),
        call(&mut fx, "r1", 2),
        call(&mut fx, "r1", 3),
    );
    let r = [resource("outside", AccessAction::Read)];
    let (expiring, stale, answered) = (
        request(&mut fx, "r1", &t1, &r),
        request(&mut fx, "r1", &t2, &r),
        request(&mut fx, "r1", &t3, &r),
    );

    let expired = fx
        .store
        .end_approval(&expiring, ApprovalEnd::Expired)
        .unwrap();
    assert!(
        matches!(expired, ApprovalState::Expired { .. }),
        "{expired:?}"
    );
    let ended = fx
        .store
        .end_approval(&stale, ApprovalEnd::Stale("Run 已结束"))
        .unwrap();
    assert!(
        matches!(&ended, ApprovalState::Stale { detail, .. } if detail == "Run 已结束"),
        "{ended:?}"
    );
    fx.store
        .decide_approval(&answered, &approve(false))
        .unwrap();
    let kept = fx
        .store
        .end_approval(&answered, ApprovalEnd::Expired)
        .unwrap();
    assert!(
        matches!(kept, ApprovalState::Approved { .. }),
        "an answer that came first stands: {kept:?}"
    );
    assert!(matches!(
        fx.store
            .end_approval(&expiring, ApprovalEnd::Stale("x"))
            .unwrap(),
        ApprovalState::Expired { .. }
    ));

    for late in [&expiring, &stale] {
        let (refused, view) = fx
            .store
            .decide_approval(late, &approve(true))
            .unwrap()
            .unwrap();
        assert_eq!(refused, Decided::Refused, "a late approval does not apply");
        assert!(!matches!(view.state, ApprovalState::Approved { .. }));
    }
    assert_eq!(
        fx.store.approved_resources("r1").unwrap(),
        [(answered, r.to_vec())]
    );
    assert_eq!(fx.store.workspace_rules(&fx.workspace_id).unwrap().0, 0);
}

#[test]
fn saving_a_rule_is_part_of_the_approval_and_bumps_the_workspace_rule_version() {
    let mut fx = fx();
    accept(&mut fx, "r1");
    let tool = call(&mut fx, "r1", 1);
    let both = [
        resource("outside", AccessAction::Write),
        resource("cache", AccessAction::Read),
    ];
    let first = request(&mut fx, "r1", &tool, &both);

    let (_, view) = fx
        .store
        .decide_approval(&first, &approve(true))
        .unwrap()
        .unwrap();
    assert!(matches!(
        view.state,
        ApprovalState::Approved {
            saved_as_rule: true,
            ..
        }
    ));
    let (version, rules) = fx.store.workspace_rules(&fx.workspace_id).unwrap();
    assert_eq!(version, 1);
    let saved: Vec<(&str, AccessAction, &str, &str)> = rules
        .iter()
        .map(|r| {
            (
                r.path.as_str(),
                r.action,
                r.purpose.as_str(),
                r.approval_id.as_deref().unwrap(),
            )
        })
        .collect();
    assert_eq!(
        saved,
        [
            (
                "/real/outside",
                AccessAction::Write,
                "read the synthetic secret",
                first.as_str()
            ),
            (
                "/real/cache",
                AccessAction::Read,
                "read the synthetic secret",
                first.as_str()
            ),
        ]
    );
    assert!(rules.iter().all(|r| r.saved_at > 0));

    let run2 = accept(&mut fx, "r2");
    let tool2 = call(&mut fx, "r2", 1);
    let second = request(&mut fx, "r2", &tool2, &[resource("x", AccessAction::Read)]);
    assert_eq!(
        fx.store.approval(&second).unwrap().unwrap().rule_version,
        1,
        "a request records the rule version it was made under"
    );
    fx.store.decide_approval(&second, &approve(true)).unwrap();
    assert_eq!(fx.store.workspace_rules(&fx.workspace_id).unwrap().0, 2);
    assert_eq!(
        fx.store.approved_resources(&run2.id).unwrap().len(),
        1,
        "approvals are per Run"
    );
}

#[test]
fn approvals_still_pending_when_the_host_starts_again_are_stale_and_never_approved() {
    let mut fx = fx();
    accept(&mut fx, "r1");
    accept(&mut fx, "r2");
    let (t1, t2) = (call(&mut fx, "r1", 1), call(&mut fx, "r2", 1));
    let r = [resource("outside", AccessAction::Read)];
    let (pending, answered) = (
        request(&mut fx, "r1", &t1, &r),
        request(&mut fx, "r2", &t2, &r),
    );
    fx.store
        .decide_approval(&answered, &ApprovalDecision::Deny)
        .unwrap();

    let touched = fx.store.stale_pending_approvals("宿主已重启").unwrap();

    assert_eq!(touched, ["r1"]);
    assert!(matches!(
        fx.store.approval(&pending).unwrap().unwrap().state,
        ApprovalState::Stale { ref detail, .. } if detail == "宿主已重启"
    ));
    assert!(matches!(
        fx.store.approval(&answered).unwrap().unwrap().state,
        ApprovalState::Denied { .. }
    ));
    assert_eq!(
        fx.store
            .decide_approval(&pending, &approve(false))
            .unwrap()
            .unwrap()
            .0,
        Decided::Refused
    );
}

#[test]
fn an_answer_that_cannot_be_written_changes_nothing() {
    let mut fx = fx();
    accept(&mut fx, "r1");
    let tool = call(&mut fx, "r1", 1);
    let id = request(
        &mut fx,
        "r1",
        &tool,
        &[resource("outside", AccessAction::Write)],
    );
    fx.store.inject_failure_for_test(
        "CREATE TRIGGER no_rule BEFORE INSERT ON workspace_rule
         BEGIN SELECT RAISE(ABORT, 'injected'); END;",
    );

    assert!(fx.store.decide_approval(&id, &approve(true)).is_err());

    assert_eq!(
        fx.store.approval(&id).unwrap().unwrap().state,
        ApprovalState::Pending,
        "the approval and its rule commit together or not at all"
    );
    assert_eq!(
        fx.store.workspace_rules(&fx.workspace_id).unwrap(),
        (0, vec![])
    );
}

// ---- 票 59：撤销批准与删除规则 ----

#[test]
fn a_revoked_approval_grants_nothing_any_more_and_revoking_again_changes_nothing() {
    let mut fx = fx();
    accept(&mut fx, "r1");
    let tool = call(&mut fx, "r1", 1);
    let id = request(
        &mut fx,
        "r1",
        &tool,
        &[resource("outside", AccessAction::Write)],
    );
    fx.store.decide_approval(&id, &approve(false)).unwrap();
    let pending_tool = call(&mut fx, "r1", 2);
    let pending = request(
        &mut fx,
        "r1",
        &pending_tool,
        &[resource("x", AccessAction::Read)],
    );

    let revoked = fx.store.revoke_approval(&id).unwrap();
    let again = fx.store.revoke_approval(&id).unwrap();
    let not_approved = fx.store.revoke_approval(&pending).unwrap();

    let (Decided::Applied, view) = revoked.expect("the approval exists") else {
        panic!("an approved approval is revoked once");
    };
    let ApprovalState::Revoked {
        decided_at,
        revoked_at,
    } = view.state
    else {
        panic!("revoked: {:?}", view.state);
    };
    assert!(decided_at > 0 && revoked_at >= decided_at);
    assert!(matches!(again, Some((Decided::Repeated, _))));
    assert!(
        matches!(&not_approved, Some((Decided::Refused, v)) if v.state == ApprovalState::Pending),
        "only an approval in force can be revoked: {not_approved:?}"
    );
    assert_eq!(
        fx.store.approved_resources("r1").unwrap(),
        [],
        "the revoked approval grants nothing"
    );
    assert!(
        matches!(
            fx.store
                .decide_approval(&id, &approve(false))
                .unwrap()
                .unwrap()
                .0,
            Decided::Refused
        ),
        "a late approval does not bring it back"
    );
    assert_eq!(fx.store.revoke_approval("no-such").unwrap(), None);
}

#[test]
fn removing_a_rule_hides_it_bumps_the_rule_version_and_keeps_its_history() {
    let mut fx = fx();
    accept(&mut fx, "r1");
    let tool = call(&mut fx, "r1", 1);
    let id = request(
        &mut fx,
        "r1",
        &tool,
        &[
            resource("outside", AccessAction::Write),
            resource("cache", AccessAction::Read),
        ],
    );
    fx.store.decide_approval(&id, &approve(true)).unwrap();
    let (before, rules) = fx.store.workspace_rules(&fx.workspace_id).unwrap();
    let (removed, kept) = (rules[0].id, rules[1].id);

    let first = fx.store.remove_workspace_rule(removed).unwrap();
    let again = fx.store.remove_workspace_rule(removed).unwrap();

    assert_eq!(first.as_deref(), Some(fx.workspace_id.as_str()));
    assert_eq!(again, None, "a removed rule is not removed twice");
    let (after, rules) = fx.store.workspace_rules(&fx.workspace_id).unwrap();
    assert_eq!(after, before + 1, "the rule set changed");
    assert_eq!(
        rules.iter().map(|r| r.id).collect::<Vec<_>>(),
        [kept],
        "the removed rule no longer applies"
    );
    let history: i64 = fx
        .store
        .conn
        .query_row(
            "SELECT count(*) FROM workspace_rule WHERE id = ?1 AND removed_at IS NOT NULL",
            [removed],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(history, 1, "the rule's history is kept");
    assert_eq!(fx.store.remove_workspace_rule(9999).unwrap(), None);
}

/// 票 65：批准监听例外时保存的规则是该端口的监听（`localhost:<端口>`），按原动作读回，供之后的 Run 重验。
#[test]
fn an_approved_listen_exception_can_be_saved_as_a_rule_for_that_port() {
    let mut fx = fx();
    accept(&mut fx, "r1");
    let tool = call(&mut fx, "r1", 1);
    let port = Resource {
        requested: "localhost:4173".into(),
        resolved: "localhost:4173".into(),
        action: AccessAction::Listen,
        identity: "tcp:4173".into(),
    };
    let id = request(&mut fx, "r1", &tool, std::slice::from_ref(&port));

    fx.store
        .decide_approval(&id, &approve(true))
        .unwrap()
        .unwrap();

    let workspace = fx.workspace_id.clone();
    let (version, rules) = fx.store.workspace_rules(&workspace).unwrap();
    assert_eq!(version, 1);
    let [rule] = &rules[..] else {
        panic!("one rule: {rules:?}");
    };
    assert_eq!(
        (rule.path.as_str(), rule.action),
        ("localhost:4173", AccessAction::Listen)
    );
    assert_eq!(
        fx.store.approved_resources("r1").unwrap(),
        [(id, vec![port])]
    );
}

/// 票 175：休眠后墙钟已超过 `expires_at` 但尚未被定时器扫掉的待批审批，绝不可再被 `decide_approval` 批准；
/// 必须当场转 `expired` 并返回 `Decided::Refused`，且不写入规则或授予资源。
#[test]
fn decide_approval_refuses_wall_clock_expired_pending_approval_and_marks_expired() {
    let mut fx = fx();
    accept(&mut fx, "r1");
    let tool = call(&mut fx, "r1", 1);
    let outside = resource("outside", AccessAction::Write);
    let past_deadline = now_millis() - 5_000;
    let id = fx
        .store
        .request_approval(&NewApproval {
            run_id: "r1",
            tool_call_id: &tool,
            resources: std::slice::from_ref(&outside),
            purpose: "expired across sleep",
            expires_at: past_deadline,
        })
        .unwrap();

    let (decided, after) = fx
        .store
        .decide_approval(&id, &approve(true))
        .unwrap()
        .unwrap();
    assert_eq!(
        decided,
        Decided::Refused,
        "expired pending approval must be refused by wall clock"
    );
    assert!(
        matches!(after.state, ApprovalState::Expired { .. }),
        "expired pending approval must transition to Expired, got: {:?}",
        after.state
    );
    assert!(fx.store.approved_resources("r1").unwrap().is_empty());
    assert_eq!(fx.store.workspace_rules(&fx.workspace_id).unwrap().0, 0);
}

#[test]
fn expire_due_approvals_only_transitions_due_pending_rows() {
    let mut fx = fx();
    accept(&mut fx, "r1");
    let (t1, t2) = (call(&mut fx, "r1", 1), call(&mut fx, "r1", 2));
    let outside = [resource("outside", AccessAction::Read)];
    let expired_id = fx
        .store
        .request_approval(&NewApproval {
            run_id: "r1",
            tool_call_id: &t1,
            resources: &outside,
            purpose: "past",
            expires_at: now_millis() - 1_000,
        })
        .unwrap();
    let active_id = fx
        .store
        .request_approval(&NewApproval {
            run_id: "r1",
            tool_call_id: &t2,
            resources: &outside,
            purpose: "future",
            expires_at: now_millis() + 60_000,
        })
        .unwrap();

    let affected = fx.store.expire_due_approvals().unwrap();
    assert_eq!(affected, vec!["r1".to_owned()]);
    assert!(matches!(
        fx.store.approval(&expired_id).unwrap().unwrap().state,
        ApprovalState::Expired { .. }
    ));
    assert_eq!(
        fx.store.approval(&active_id).unwrap().unwrap().state,
        ApprovalState::Pending
    );
}
