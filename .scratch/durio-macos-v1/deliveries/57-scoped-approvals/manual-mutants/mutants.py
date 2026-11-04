# 票 57 手工变异：mutator 不生成的结构性变异。用法：python3 mutants.py apply <名称> | list
import sys
RM = 'apps/desktop/src-tauri/src/run_manager.rs'
GW = 'packages/gateway/src/piRuns.ts'
MUTANTS = {
    # 启动时不把上次待批的审批记为过时
    'm1-no-startup-stale': (RM, 's.stale_pending_approvals(RESTARTED)', 's.approved_resources("").map(|_| Vec::<String>::new())'),
    # 答复前不核对原操作是否已停止
    'm2-no-halted-before-answer': (RM, '        if let Some(why) = &halted {\n            store\n                .end_approval(approval_id, ApprovalEnd::Stale(why))', '        if let Some(why) = halted.as_ref().filter(|_| false) {\n            store\n                .end_approval(approval_id, ApprovalEnd::Stale(why))'),
    # 交出前不核对声明的资源
    'm3-no-declared-recheck': (RM, '        if let Some(changed) = declared.iter().find(|resource| {', '        if let Some(changed) = declared.iter().filter(|_| false).find(|resource| {'),
    # 本 Run 的批准不进入之后命令的授权
    'm4-no-run-approvals': (RM, '        for (approval_id, resources) in approved {', '        for (approval_id, resources) in approved.into_iter().filter(|_| false) {'),
    # 未通过重验的规则也进入授权
    'm5-rules-not-revalidated': (RM, '            .filter(|rule| approvals::rule_problem(&rule.path, &denied).is_none())', '            .filter(|rule| approvals::rule_problem(&rule.path, &denied).is_none() || true)'),
    # Gateway 不把声明的资源与用途交给宿主
    'g1-declared-dropped': (GW, '          ...declared,', '          ...NOTHING_DECLARED,'),
}
if sys.argv[1] == 'list':
    print('\n'.join(MUTANTS))
else:
    path, old, new = MUTANTS[sys.argv[2]]
    s = open(path).read()
    assert s.count(old) == 1, sys.argv[2]
    open(path, 'w').write(s.replace(old, new))
