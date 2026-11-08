#!/bin/zsh
# 整个脚本由一次 lockf 包裹：check-1、合并提交的普通 hook、定向 llvm-cov 同在一个重型窗口内。
set -u
cd /Users/nineofour/.codex/worktrees/durio-p1-repair70-url-target/Durio-desktop
source ~/.cargo/env
umask 022
export CARGO_TARGET_DIR=$PWD/target CARGO_BUILD_JOBS=2 CARGO_INCREMENTAL=0
C=.scratch/checks/int70-merge-20261109
log() { print -r -- "$(date '+%H:%M:%S') $*" >> $C/run.log; }
avail_kib() { df -k / | awk 'NR==2{print $4}'; }
log "start; avail $(df -h / | awk 'NR==2{print $4}')"
log "write-tree $(git write-tree)"
pnpm -s check:evidence run $C/check-plan.json $C/check-1 > $C/check-1.out 2>&1
rc=$?; log "check-1 exit=$rc"
if [ $rc -ne 0 ]; then log "STOP: check-1 failed"; exit 1; fi
mkdir -p $C/hook-1
git commit -F $C/merge-message.txt > $C/hook-1/hook.stdout.txt 2> $C/hook-1/hook.stderr.txt
rc=$?; print $rc > $C/hook-1/hook.exit; log "hook-1 exit=$rc head=$(git rev-parse HEAD) tree=$(git rev-parse 'HEAD^{tree}')"
a=$(avail_kib); log "before llvm-cov avail_kib=$a"
if [ $a -lt 4194304 ]; then log "SKIP llvm-cov: available < 4 GiB"; exit 0; fi
LCOV=$PWD/target/coverage/rust/apps__desktop__src-tauri/lcov.info
mkdir -p ${LCOV:h}
cargo llvm-cov --lcov --output-path $LCOV -p durio-desktop -- --test-threads 4 \
  relay:: model_service:: model_settings:: run_manager::tests::model_policy:: > $C/llvm-cov.log 2>&1
rc=$?; log "llvm-cov exit=$rc"
if [ $rc -eq 0 ]; then
  gzip -kc $LCOV > $C/llvm-cov.lcov.info.gz
  crapper --use-existing-coverage apps/desktop/src-tauri/src/model_service.rs apps/desktop/src-tauri/src/relay.rs \
    apps/desktop/src-tauri/src/relay/tests/send_boundary.rs > $C/crapper.txt 2>&1
  log "crapper exit=$?"
fi
log "end; avail $(df -h / | awk 'NR==2{print $4}')"
