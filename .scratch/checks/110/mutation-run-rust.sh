#!/bin/zsh
# 票 110 的 Rust 手工变异：基线 rust-green-final/，final-mutant-* 在它之后运行（mutant-* 是基线不在前的第一轮，比较 INVALID，见 invalid/）；还原后 touch，避免 cargo 继续用变异体产物。
set -u
cd /Users/nineofour/Durio-desktop/.claude/worktrees/impl-110
pad=/private/tmp/claude-501/-Users-nineofour-Durio-desktop/160d1e8c-250d-4889-abc0-ac82fd74b373/scratchpad
f=apps/desktop/src-tauri/src/git_read.rs
mutate() {
  cp $f $pad/t110-git_read.rs.bak
  python3 -I -c "
import sys
p,o,n=sys.argv[1:]
s=open(p).read();assert s.count(o)==1,o;open(p,'w').write(s.replace(o,n))" $f "$2" "$3"
  git diff --stat -- $f
  scripts/agent-checks/heavy.sh pnpm --silent check:evidence run .scratch/checks/110/plans/rust-mutant.json .scratch/checks/110/final-mutant-$1
  cp $pad/t110-git_read.rs.bak $f; touch $f
}
# r1 第一次写成 `=> None` 两臂类型推不出，COMPILE_ERROR（mutant-r1-branch-commit-none/），不算结论；改写如下。
mutate r1b-branch-commit-none "GitHead::Branch { .. } => repo.head().ok().and_then(|head| head.target())," "GitHead::Branch { .. } => repo.head().ok().and_then(|head| head.target()).filter(|_| false),"
mutate r2-detached-commit-kept "GitHead::Detached { .. } => None," "GitHead::Detached { .. } => repo.head().ok().and_then(|head| head.target()),"
mutate r3-index-never-locked ".join(\"index.lock\")
            .try_exists()
            .map_err(read_error)?," ".join(\"index.lock\")
            .try_exists()
            .map_err(read_error)?
            && false,"
git status --short
