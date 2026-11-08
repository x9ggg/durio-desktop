#!/bin/zsh
# 第二次（check-1 有一项 services 用例失败，单跑 5/5 通过）。整个脚本由一次 lockf 包裹：check-2 与合并提交的普通 hook 同在一个重型窗口内。
set -u
cd /Users/nineofour/.codex/worktrees/durio-p1-repair53-batch-user-provenance/Durio-desktop
source ~/.cargo/env
umask 022
export CARGO_TARGET_DIR=$PWD/target CARGO_BUILD_JOBS=2 CARGO_INCREMENTAL=0
C=.scratch/checks/int53-merge-20261109
log() { print -r -- "$(date '+%H:%M:%S') $*" >> $C/run.log; }
log "start; avail $(df -h / | awk 'NR==2{print $4}')"
log "write-tree $(git write-tree)"
pnpm -s check:evidence run $C/check-plan.json $C/check-2 > $C/check-2.out 2>&1
rc=$?; log "check-2 exit=$rc"
if [ $rc -ne 0 ]; then log "STOP: check-2 failed"; exit 1; fi
mkdir -p $C/hook-1
git commit -F $C/merge-message.txt > $C/hook-1/hook.stdout.txt 2> $C/hook-1/hook.stderr.txt
rc=$?; print $rc > $C/hook-1/hook.exit; log "hook-1 exit=$rc head=$(git rev-parse HEAD) tree=$(git rev-parse 'HEAD^{tree}')"
log "end; avail $(df -h / | awk 'NR==2{print $4}')"
