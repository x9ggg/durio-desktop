#!/bin/bash
# usage: full.sh OUTDIR ROUNDS PAR  -- whole durio-desktop test binary, PAR copies concurrently
source "$HOME/.cargo/env"; export CARGO=${CARGO_OVERRIDE:-cargo}
cd /Users/nineofour/.codex/worktrees/durio-p1-fix-pause-flake/Durio-desktop/apps/desktop/src-tauri
BIN=$(find /Users/nineofour/.codex/worktrees/durio-p1-fix-pause-flake/Durio-desktop/target/debug/deps -maxdepth 1 -name "durio_desktop-*" -type f -perm -u+x -print0 | xargs -0 ls -t | head -1)
OUT=$1; ROUNDS=$2; PAR=$3
mkdir -p $OUT
for r in $(seq 1 $ROUNDS); do
  for p in $(seq 1 $PAR); do
    ( "$BIN" > $OUT/r$r-p$p.txt 2>&1; echo "exit=$?" >> $OUT/r$r-p$p.txt ) &
  done
  wait
  echo "round $r: $(uptime)"
done
echo "target failures:"; grep -l "a_resume_whose_checks_fail_keeps_the_run_paused_until_they_pass ... FAILED" $OUT/*.txt | wc -l
echo "any failures:"; grep -h "\.\.\. FAILED" $OUT/*.txt | sort | uniq -c
