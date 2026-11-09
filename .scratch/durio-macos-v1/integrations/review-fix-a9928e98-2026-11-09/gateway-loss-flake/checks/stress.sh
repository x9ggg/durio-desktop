#!/bin/zsh
# 整个循环由一次 lockf 包裹。最多 N 次全量 desktop 测试（--test-threads 16），目标用例非 PASS 即停。
set -u
cd /Users/nineofour/.codex/worktrees/durio-p1-repair53-batch-user-provenance/Durio-desktop
source ~/.cargo/env
umask 022
export CARGO_TARGET_DIR=$PWD/target CARGO_BUILD_JOBS=2 CARGO_INCREMENTAL=0
C=.scratch/checks/gateway-loss-flake-20261109
N=${1:-8}; PLAN=${2:-$C/stress-plan.json}; TAG=${3:-stress}
log() { print -r -- "$(date '+%H:%M:%S') $*" >> $C/run.log; }
log "$TAG start N=$N plan=$PLAN avail $(df -h / | awk 'NR==2{print $4}')"
for i in $(seq 1 $N); do
  pnpm -s check:evidence run $PLAN $C/$TAG-$i > $C/$TAG-$i.out 2>&1
  rc=$?
  r=$(grep -h 'test result' $C/$TAG-$i/stdout.txt 2>/dev/null | tr '\n' ' ')
  t=$(grep -h 'when_the_gateway_is_lost_the_runs_server_is_taken_down_with_it \.\.\.' $C/$TAG-$i/stdout.txt 2>/dev/null)
  log "$TAG-$i exit=$rc $(tail -1 $C/$TAG-$i.out) | $t | $r"
  if grep -q 'gateway_is_lost.* FAILED' $C/$TAG-$i/stdout.txt 2>/dev/null; then log "$TAG STOP: target failed at $i"; break; fi
done
log "$TAG end"
