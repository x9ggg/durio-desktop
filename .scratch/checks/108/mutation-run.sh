#!/bin/zsh
# 票 108 的手工变异：逐个改写 gitTreeView.ts，跑同一计划，再用备份还原并 touch。
set -u
cd /Users/nineofour/Durio-desktop/.claude/worktrees/impl-108
f=apps/desktop/src/gitTreeView.ts
bak=/private/tmp/claude-501/-Users-nineofour-Durio-desktop/160d1e8c-250d-4889-abc0-ac82fd74b373/scratchpad/t108-gitTreeView.ts.bak
cp $f $bak
mutate() {
  python3 -I -c "
import sys
p,o,n=sys.argv[1:]
s=open(p).read();assert s.count(o)==1,o;open(p,'w').write(s.replace(o,n))" $f "$2" "$3"
  git diff --stat
  scripts/agent-checks/heavy.sh pnpm --silent check:evidence run .scratch/checks/108/keep-mutant-plan.json .scratch/checks/108/keep-$1
  cp $bak $f; touch $f
}
mutate m1-file-event-clears "? requestGit(s, true) : Promise" "? requestGit(s) : Promise"
mutate m2-run-change-clears "runChanged: () => requestGit(s, true)" "runChanged: () => requestGit(s)"
mutate m3-failure-kept "if (s.revision === work.revision) showGit" "if (s.revision === work.revision && (status.state !== 'failed' || !s.state.status)) showGit"
mutate m4-keep-inverted "if (!keep) showGit" "if (keep) showGit"
git status --short
cmp $f $bak && echo restored
