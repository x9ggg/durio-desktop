// measurement-only：先真实有限执行和完整资源收尾，再断言业务事实；不是no-tools gate。
#[tokio::test]
async fn an_out_of_scope_command_waits_for_an_approval_showing_what_it_needs_and_runs_once_approved() {
    let facts = super::measurement_approvals::run(super::measurement_approvals::Scenario::Approved).await;
    let asked = facts.asked.as_ref().expect("outside resource requests an approval");
    assert!(asked.expires_at > asked.requested_at, "approval deadline follows its request");
    let waiting = facts.waiting.as_ref().expect("waiting facts were captured");
    assert!(matches!(waiting.approvals[0].state, ApprovalState::Pending), "approval stays pending before its configured deadline");
    assert!(facts.answer_changed.iter().any(|id| id == &facts.run.id), "answering an approval notifies its owning Run");
    assert_eq!(asked.run_id, facts.run.id);
    assert_eq!(asked.resources, [ApprovalResource { requested: "../durio-outside".into(), resolved: facts.outside_path.clone(), action: AccessAction::Write }]);
    assert_eq!(asked.purpose, PURPOSE);
    assert_eq!(asked.rule_version, 0);
    assert!(matches!(&facts.answer, Some(Ok(ApprovalAnswer::Applied { approval })) if matches!(approval.state, ApprovalState::Approved { saved_as_rule: false, .. })));
    assert_eq!(waiting.tool_calls[0].supervisor_pid, None);
    assert_eq!(waiting.tool_calls[0].grant, None);
    assert_eq!(facts.written.as_deref(), Some("wrote\n"), "an approved unchanged resource executes its finite command once");
    assert!(facts.ran);
    assert_eq!(facts.detail.run.status, RunStatus::Completed);
    assert_eq!(facts.detail.run.output.as_deref(), Some("SYNTHETIC_OUTSIDE_SEEN"));
    let [tool] = &facts.detail.tool_calls[..] else { panic!("one finite tool call"); };
    assert!(matches!(tool.state, ToolCallState::Exited { exit_code: 0, signal: None }));
    assert!(tool.grant.as_ref().unwrap().read_write.contains(&facts.outside_path));
    assert_eq!(tool.access, [GrantedAccess { path: facts.outside_path.clone(), action: AccessAction::Write, source: AccessSource::Approval { approval_id: asked.id.clone() } }]);
    assert!(matches!(facts.repeated, Some(Ok(ApprovalAnswer::Repeated { .. }))));
    assert!(matches!(facts.late, Some(Ok(ApprovalAnswer::Refused { .. }))));
}

#[tokio::test]
async fn a_resource_replaced_while_the_approval_waits_is_not_handed_over_even_once_approved() {
    let facts = super::measurement_approvals::run(super::measurement_approvals::Scenario::ReplacedWithSavedRule).await;
    let rules = facts.rules.as_ref().expect("saved-rule view captured");
    assert_eq!(rules.version, 1);
    assert_eq!(rules.rules.len(), 1);
    assert_eq!(rules.rules[0].path, facts.outside_path);
    assert_eq!(rules.rules[0].problem, None, "replacement directory's path still passes rule revalidation");
    let [tool] = &facts.detail.tool_calls[..] else { panic!("one finite tool call"); };
    assert!(matches!(&tool.state, ToolCallState::NotStarted { detail } if detail.contains("已变化")), "a changed resource is refused even when a saved rule covers its path");
    assert_eq!(tool.grant, None);
    assert_eq!(facts.written, None);
    assert_eq!(facts.moved_written, None);
    assert!(!facts.ran);
}

#[tokio::test]
async fn an_approval_not_answered_in_time_expires_and_its_command_never_runs() {
    let facts = super::measurement_approvals::run(super::measurement_approvals::Scenario::Expired).await;
    assert!(facts.changed_after_shutdown.iter().all(|id| id == &facts.run.id), "expiring an approval notifies only its owning Run");
    let [approval] = &facts.detail.approvals[..] else { panic!("one approval"); };
    assert!(matches!(approval.state, ApprovalState::Expired { .. }));
    let [tool] = &facts.detail.tool_calls[..] else { panic!("one finite tool call"); };
    assert!(matches!(&tool.state, ToolCallState::NotStarted { detail } if detail.contains("超时")));
    assert!(facts.no_dispatch_snapshot);
    assert!(matches!(facts.late, Some(Ok(ApprovalAnswer::Refused { .. }))));
}

#[tokio::test]
async fn when_the_provider_stops_waiting_the_approval_goes_stale_and_a_late_approval_runs_nothing() {
    let facts = super::measurement_approvals::run(super::measurement_approvals::Scenario::ProviderStopped).await;
    assert!(facts.changed_after_shutdown.iter().all(|id| id == &facts.run.id), "stale approval notifications name the owning Run");
    let [approval] = &facts.detail.approvals[..] else { panic!("one approval"); };
    assert!(matches!(&approval.state, ApprovalState::Stale { detail, .. } if detail.contains("Provider 已请求停止")));
    let [tool] = &facts.detail.tool_calls[..] else { panic!("one finite tool call"); };
    assert!(tool.stop_requested);
    assert!(matches!(tool.state, ToolCallState::NotStarted { .. }));
    assert!(facts.no_dispatch_snapshot);
    assert!(matches!(facts.late, Some(Ok(ApprovalAnswer::Refused { .. }))));
}

// 两条缺失的真实必要记录失败入口：baseline本身可能RED；资源proof通过不等于业务契约已通过。
#[tokio::test]
async fn measurement_an_approval_expiry_record_failure_stops_its_own_run_without_dispatch() {
    let facts = super::measurement_approvals::run(super::measurement_approvals::Scenario::ExpiryRecordFailure).await;
    assert!(facts.no_dispatch_snapshot);
    assert!(facts.detail.run.trace_gap.as_deref().is_some_and(|gap| gap.contains("SYNTHETIC_APPROVAL_EXPIRY_RECORD_FAILURE")), "approval expiry recording failure belongs to its actual Run");
    let [tool] = &facts.detail.tool_calls[..] else { panic!("one finite tool call"); };
    assert!(matches!(tool.state, ToolCallState::NotStarted { .. }), "approval expiry recording failure records the ToolCall as not started");
}

#[tokio::test]
async fn measurement_a_stale_approval_record_failure_stops_its_own_run_without_dispatch() {
    let facts = super::measurement_approvals::run(super::measurement_approvals::Scenario::StaleRecordFailure).await;
    assert!(facts.no_dispatch_snapshot);
    assert!(facts.detail.run.trace_gap.as_deref().is_some_and(|gap| gap.contains("SYNTHETIC_APPROVAL_STALE_RECORD_FAILURE")), "stale approval recording failure belongs to its actual Run");
    let [tool] = &facts.detail.tool_calls[..] else { panic!("one finite tool call"); };
    assert!(matches!(tool.state, ToolCallState::NotStarted { .. }), "stale approval recording failure records the ToolCall as not started");
}
