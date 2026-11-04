#!/bin/bash
source "$HOME/.cargo/env"; export CARGO=/usr/bin/true
cd /Users/nineofour/.codex/worktrees/durio-p1-fix-pause-flake/Durio-desktop/apps/desktop/src-tauri
BIN=$(find ../../../target/debug/deps -maxdepth 1 -name "durio_desktop-*" -type f -perm -u+x -print0 | xargs -0 ls -t | head -1)
OUT=$1; N=$2; PAR=$3; mkdir -p $OUT
for r in $(seq 1 $N); do for p in $(seq 1 $PAR); do
 ( $BIN run_manager::tests::pause::a_resume_whose_checks_fail_keeps_the_run_paused_until_they_pass --exact --nocapture > $OUT/r$r-p$p.txt 2>&1; echo "exit=$?" >> $OUT/r$r-p$p.txt ) &
done; wait; done
# order: 2nd supervisor line before PROBE finished?
before=0; after=0
for f in $OUT/*.txt; do
  ln_sup=$(grep -n "执行监督器进程组" $f | sed -n 2p | cut -d: -f1)
  ln_fin=$(grep -n "PROBE finished-returned" $f | cut -d: -f1)
  if [ -n "$ln_sup" ] && [ -n "$ln_fin" ] && [ $ln_sup -lt $ln_fin ]; then before=$((before+1)); else after=$((after+1)); fi
done
echo "run-supervisor line before finished(): $before ; after/missing: $after"
