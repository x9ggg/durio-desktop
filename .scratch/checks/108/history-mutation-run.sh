#!/bin/zsh
# 票 108 提交历史重读的手工变异：逐个改写 gitHistoryView.ts，跑同一计划，再用备份还原并 touch。
set -u
cd /Users/nineofour/Durio-desktop/.claude/worktrees/impl-108
f=apps/desktop/src/gitHistoryView.ts
bak=/private/tmp/claude-501/-Users-nineofour-Durio-desktop/160d1e8c-250d-4889-abc0-ac82fd74b373/scratchpad/t108-gitHistoryView.ts.bak
cp $f $bak
mutate() {
  python3 -I -c "
import sys
p,o,n=sys.argv[1:]
s=open(p).read();assert s.count(o)==1,o;open(p,'w').write(s.replace(o,n))" $f "$2" "$3"
  git diff --stat -- $f
  pnpm --silent check:evidence run .scratch/checks/108/history-mutant-plan.json .scratch/checks/108/history-$1
  cp $bak $f; touch $f
}
mutate hm01-reread-clears "    const mine = (rereading = Symbol());" "    const mine = (rereading = Symbol());
    emit({ ...emptyHistory(), busy: true });"
mutate hm02-failure-kept "(next.error === undefined && samePage(next.page, first))" "(next.error !== undefined || samePage(next.page, first))"
mutate hm03-same-replaces "if (mine !== rereading || (next.error === undefined && samePage(next.page, first))) return;" "if (mine !== rereading) return;"
mutate hm04-different-kept "samePage(next.page, first))) return;" "true)) return;"
mutate hm05-different-keeps-details "    show(next, FIRST_PAGE);" "    show({ ...view, page: next.page, busy: false }, FIRST_PAGE);"
mutate hm06-refresh-keeps "    rereading = Symbol();
    await load(FIRST_PAGE, emptyHistory());" "    rereading = Symbol();
    if (first) return reread();
    await load(FIRST_PAGE, emptyHistory());"
mutate hm07-failure-keeps-first "if (next.error !== undefined) first = undefined;
    else if" "if"
mutate hm08-older-reread-wins "if (mine !== rereading || (" "if (("
mutate hm09-refresh-leaves-reread "    rereading = Symbol();
    await load(" "    await load("
mutate hm10-offset-ignored "    a.next?.offset === b.next?.offset &&
" ""
mutate hm11-length-ignored "    a.commits.length === b.commits.length &&
" ""
mutate hm12-sha-ignored "commit.sha === b.commits[index]?.sha" "true"
mutate hm13-dispose-leaves-reread "    revision = Symbol();
    rereading = Symbol();
  }" "    revision = Symbol();
  }"
mutate hm14-first-never-set "    else if (request.kind === 'page' && request.cursor === null) first = next.page;
" ""
mutate hm15-later-page-becomes-first "request.kind === 'page' && request.cursor === null" "request.kind === 'page'"
mutate hm16-head-ignored "    a.next?.head === b.next?.head &&
" ""
cmp $f $bak && echo restored
