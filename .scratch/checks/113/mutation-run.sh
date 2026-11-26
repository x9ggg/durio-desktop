#!/bin/zsh
# 票 113 的手工变异：逐个改写 gitDiffView.ts，跑与 green-final/ 相同的计划（mutant 阶段），再用备份还原并 touch。
set -u
cd /Users/nineofour/Durio-desktop/.claude/worktrees/impl-113
pad=/private/tmp/claude-501/-Users-nineofour-Durio-desktop/d8c4059f-04d6-4f35-9308-1826a63a9131/scratchpad
f=apps/desktop/src/gitDiffView.ts
mutate() {
  cp $f $pad/t113.bak
  python3 -I -c "
import sys
p,o,n=sys.argv[1:]
s=open(p).read();assert s.count(o)==1,o;open(p,'w').write(s.replace(o,n))" $f "$2" "$3"
  git diff --stat -- $f
  pnpm --silent check:evidence run .scratch/checks/113/plans/mutant.json .scratch/checks/113/mutant-$1
  cp $pad/t113.bak $f; touch $f
}
mutate m1-reread-shows-loading "    if (key !== opened) show({ loading: true });" "    show({ loading: true });"
mutate m2-always-keep-shown "JSON.stringify(pane) === JSON.stringify(shown.pane) ? shown.pane : pane" "shown.pane ?? pane"
mutate m3-never-keep-shown "JSON.stringify(pane) === JSON.stringify(shown.pane) ? shown.pane : pane" "pane"
mutate m4-clear-keeps-opened "    opened = undefined;
" ""
mutate m5-any-choice-git "choice in GIT_COMPARISONS && status?.state === 'failed'" "status?.state === 'failed'"
mutate m6-error-ignores-request "  if (request) return view.error;
" ""
mutate m7-no-failure-reason "? gitHeader(status).text : undefined" "? undefined : undefined"
git status --short
