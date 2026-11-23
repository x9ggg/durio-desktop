#!/bin/zsh
# 票 108 分支重读的手工变异：逐个改写 gitBranchView.ts，跑同一计划，再用备份还原并 touch。
set -u
cd /Users/nineofour/Durio-desktop/.claude/worktrees/impl-108
f=apps/desktop/src/gitBranchView.ts
bak=/private/tmp/claude-501/-Users-nineofour-Durio-desktop/160d1e8c-250d-4889-abc0-ac82fd74b373/scratchpad/t108-gitBranchView.ts.bak
cp $f $bak
mutate() {
  python3 -I -c "
import sys
p,o,n=sys.argv[1:]
s=open(p).read();assert s.count(o)==1,o;open(p,'w').write(s.replace(o,n))" $f "$2" "$3"
  git diff --stat
  pnpm --silent check:evidence run .scratch/checks/108/branches-mutant-plan.json .scratch/checks/108/branches-$1
  cp $bak $f; touch $f
}
mutate bm1-reread-clears "    return read().then(" "    render({});
    return read().then("
mutate bm2-failure-kept "(e) => mine.show({ error: \`分支读取失败：\${String(e)}\` })" "() => undefined"
mutate bm3-older-wins "    latest.cancel();
    const mine" "    const mine"
mutate bm4-dispose-noop "dispose: () => latest.cancel()" "dispose: () => undefined"
git status --short
cmp $f $bak && echo restored
