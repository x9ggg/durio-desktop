#!/bin/zsh
# 票 113 第二轮评审修复后的手工变异：判定收到 isGitComparison 一处后，重做 m5，并改写这条判定本身。
# 计划与 green-after-code-review/ 相同（mutant 阶段）；每次用备份还原并 touch。
set -u
cd /Users/nineofour/Durio-desktop/.claude/worktrees/impl-113
pad=/private/tmp/claude-501/-Users-nineofour-Durio-desktop/d7093434-126c-49ce-afdf-0e9022c06253/scratchpad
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
mutate r2-m5-any-choice-git "isGitComparison(choice) && status?.state === 'failed'" "status?.state === 'failed'"
mutate r2-m8-every-choice-reads-git "  return choice in GIT_COMPARISONS;" "  return true;"
git status --short
