#!/bin/zsh
# 普通 hook 的产品分支（pnpm check）在最终候选 clean 工作树上运行；本树独立 ./target。
set -u
umask 022
source "$HOME/.cargo/env"
W=/Users/nineofour/.codex/worktrees/durio-p1-review-fix-a9928e98/Durio-desktop
H=$W/.scratch/checks/native-final-run-20261109/03-ordinary-hook
cd $W
{ echo "head=$(git rev-parse HEAD)"; echo "tree=$(git rev-parse HEAD^{tree})"; echo "productDirty=$(git status --porcelain -- . ':!.scratch' | wc -l | tr -d ' ')"; echo "startedAt=$(date -u +%FT%TZ)"; df -h / | tail -1; } > $H/before.txt
export CARGO_TARGET_DIR=$W/target CARGO_BUILD_JOBS=2 RUST_TEST_THREADS=4
pnpm check > $H/stdout.txt 2> $H/stderr.txt
rc=$?
echo $rc > $H/exit.txt
{ echo "head=$(git rev-parse HEAD)"; echo "productDirty=$(git status --porcelain -- . ':!.scratch' | wc -l | tr -d ' ')"; echo "endedAt=$(date -u +%FT%TZ)"; df -h / | tail -1; } > $H/after.txt
exit $rc
