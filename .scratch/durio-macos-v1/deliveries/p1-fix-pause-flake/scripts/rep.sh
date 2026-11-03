#!/bin/bash
# usage: rep.sh OUTDIR ROUNDS PAR TESTFILTER
source "$HOME/.cargo/env"; export CARGO=${CARGO_OVERRIDE:-cargo}
cd /Users/nineofour/.codex/worktrees/durio-p1-fix-pause-flake/Durio-desktop/apps/desktop/src-tauri
BIN=$(find /Users/nineofour/.codex/worktrees/durio-p1-fix-pause-flake/Durio-desktop/target/debug/deps -maxdepth 1 -name "durio_desktop-*" -type f -perm -u+x -newer /Users/nineofour/.codex/worktrees/durio-p1-fix-pause-flake/Durio-desktop/Cargo.toml -print0 | xargs -0 ls -t | head -1)
OUT=$1; ROUNDS=$2; PAR=$3; F=${4:-run_manager::tests::pause::a_resume_whose_checks_fail_keeps_the_run_paused_until_they_pass}
mkdir -p $OUT
for r in $(seq 1 $ROUNDS); do
  for p in $(seq 1 $PAR); do
    ( "$BIN" "$F" --exact > $OUT/r$r-p$p.txt 2>&1; echo "exit=$?" >> $OUT/r$r-p$p.txt ) &
  done
  wait
done
echo "uptime: $(uptime)"
echo "pass: $(grep -l 'exit=0' $OUT/*.txt | wc -l) fail: $(grep -L 'exit=0' $OUT/*.txt | wc -l)"
