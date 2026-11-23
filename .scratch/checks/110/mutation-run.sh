#!/bin/zsh
# 票 110 的手工变异：逐个改写源码，跑与 green-final/ 相同的计划（mutant 阶段），再用备份还原并 touch。
set -u
cd /Users/nineofour/Durio-desktop/.claude/worktrees/impl-110
pad=/private/tmp/claude-501/-Users-nineofour-Durio-desktop/160d1e8c-250d-4889-abc0-ac82fd74b373/scratchpad
mutate() {
  f=apps/desktop/src/$2
  cp $f $pad/t110-$2.bak
  python3 -I -c "
import sys
p,o,n=sys.argv[1:]
s=open(p).read();assert s.count(o)==1,o;open(p,'w').write(s.replace(o,n))" $f "$3" "$4"
  git diff --stat -- $f
  pnpm --silent check:evidence run .scratch/checks/110/plans/panel-mutant.json .scratch/checks/110/mutant-$1
  cp $pad/t110-$2.bak $f; touch $f
}
mutate m1-repository-not-compared gitPanelView.ts "(basis.state === 'ready' && JSON.stringify(basis.repository) === JSON.stringify(status.repository))" "basis.state === 'ready'"
mutate m2-failed-read-same gitPanelView.ts "  if (status?.state === 'ready')" "  if (status?.state === 'failed') return true;
  if (status?.state === 'ready')"
mutate m3-cleared-same gitPanelView.ts "  if (status?.state === 'ready')" "  if (status === undefined) return true;
  if (status?.state === 'ready')"
mutate m4-reread-sets-no-basis gitPanelView.ts "{ ...s.state, working: false, basis }" "{ ...s.state, working: false }"
mutate m5-refusal-without-basis gitPanelView.ts "        basis: s.shown,
" ""
mutate m6-removal-keeps-blocked gitPanelView.ts "showPanel(s, { workspaceId, working });" "showPanel(s, { ...s.state, notice: undefined });"
mutate m7-shown-not-recorded gitPanelView.ts "  s.shown = status;
" ""
mutate m8-not-repository-always-same gitPanelView.ts "status?.state === 'notRepository' && (basis === undefined || basis.state === 'notRepository')" "status?.state === 'notRepository'"
mutate m9-tree-returns-no-status gitTreeView.ts "  work.pending.resolve(status);" "  work.pending.resolve(undefined);"
mutate m10-head-only gitPanelView.ts "JSON.stringify(basis.repository) === JSON.stringify(status.repository)" "JSON.stringify([basis.repository.head, basis.repository.branchCommit]) === JSON.stringify([status.repository.head, status.repository.branchCommit])"
mutate m11-notice-everywhere gitPanelView.ts "return state.noticeFor === place ? state.notice : undefined;" "return state.notice;"
git status --short
