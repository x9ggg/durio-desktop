#!/bin/zsh
# 集成候选 a38eaf6b 的完整 pnpm check（普通 hook 产品分支）；本树独立 ./target，CARGO_INCREMENTAL=0；经 scripts/agent-checks/heavy.sh。
set -u
umask 022
source "$HOME/.cargo/env"
W=/Users/nineofour/Durio-desktop/.claude/worktrees/native-a38eaf6b
H=/Users/nineofour/Durio-artifacts/2026-11-10/final-a38eaf6b/hook-run
cd $W
{ echo "head=$(git rev-parse HEAD)"; echo "tree=$(git rev-parse HEAD^{tree})"; echo "dirty=$(git status --porcelain | wc -l | tr -d ' ')"; echo "startedAt=$(date -u +%FT%TZ)"; df -h / | tail -1; } > $H/before.txt
export CARGO_TARGET_DIR=$W/target CARGO_BUILD_JOBS=2 RUST_TEST_THREADS=4 CARGO_INCREMENTAL=0
pnpm check > $H/stdout.txt 2> $H/stderr.txt
rc=$?
echo $rc > $H/exit.txt
{ echo "head=$(git rev-parse HEAD)"; echo "dirty=$(git status --porcelain | wc -l | tr -d ' ')"; echo "endedAt=$(date -u +%FT%TZ)"; df -h / | tail -1; } > $H/after.txt
exit $rc
