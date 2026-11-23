#!/bin/zsh
# 票 112 的手工变异（final-* 为拆出 rereadAfterOperation 后的源码；无前缀的目录是拆分前的同一组变异）：逐个改写源码，跑与 green/ 相同的计划，再用备份还原并 touch。
set -u
cd /Users/nineofour/Durio-desktop/.claude/worktrees/impl-112
pad=/private/tmp/claude-501/-Users-nineofour-Durio-desktop/160d1e8c-250d-4889-abc0-ac82fd74b373/scratchpad
mutate() {
  f=apps/desktop/src/$2
  cp $f $pad/t112-$2.bak
  python3 -I -c "
import sys
p,o,n=sys.argv[1:]
s=open(p).read();assert s.count(o)==1,o;open(p,'w').write(s.replace(o,n))" $f "$3" "$4"
  git diff --stat
  scripts/agent-checks/heavy.sh pnpm --silent check:evidence run .scratch/checks/112/mutant-plan.json .scratch/checks/112/final-$1
  cp $pad/t112-$2.bak $f; touch $f
}
mutate m1-panel-reread-clears gitTreeView.ts "panelChanged: () => requestGit(s, true)" "panelChanged: () => requestGit(s)"
mutate m2-manual-refresh-keeps gitTreeView.ts "refresh: () => requestGit(s)," "refresh: () => requestGit(s, true),"
mutate m3-working-ends-before-reread gitPanelView.ts "    workspaceId,
    working: true," "    workspaceId,
    working: false,"
mutate m4-working-never-ends gitPanelView.ts "if (revision === s.revision) showPanel(s, { ...s.state, working: false });" ""
mutate m5-old-reread-ends-new-operation gitPanelView.ts "if (revision === s.revision) showPanel" "showPanel"
mutate m6-result-dropped-after-reread gitPanelView.ts "showPanel(s, { ...s.state, working: false });" "showPanel(s, initialGitPanelState(workspaceId));"
mutate m7-recheck-before-reread gitPanelView.ts "  await rereadAfterOperation(s);
  if (result?.movedFiles) await s.port.moved?.();" "  if (result?.movedFiles) await s.port.moved?.();
  await rereadAfterOperation(s);"
git status --short
