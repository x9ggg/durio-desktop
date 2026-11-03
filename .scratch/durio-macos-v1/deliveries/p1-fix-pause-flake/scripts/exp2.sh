#!/bin/bash
# 自然触发：同一测试进程里目标用例与两个以子进程运行夹具的用例并发（子进程按 test_support 的 Once 真实执行 cargo build）。
# usage: exp2.sh OUTDIR ROUNDS PAR
source "$HOME/.cargo/env"
ROOT=/Users/nineofour/.codex/worktrees/durio-p1-fix-pause-flake/Durio-desktop
cd $ROOT/apps/desktop/src-tauri
BIN=$(find $ROOT/target/debug/deps -maxdepth 1 -name "durio_desktop-*" -type f -perm -u+x -print0 | xargs -0 ls -t | head -1)
OUT=$1; ROUNDS=$2; PAR=${3:-1}; mkdir -p $OUT
for r in $(seq 1 $ROUNDS); do pids=(); for p in $(seq 1 $PAR); do
  ( "$BIN" --exact run_manager::tests::pause::a_resume_whose_checks_fail_keeps_the_run_paused_until_they_pass \
      run_manager::tests::replay::an_accepted_submission_survives_a_forced_exit_of_the_host \
      run_manager::tests::a_fake_gateway_does_not_outlive_a_killed_test_process > $OUT/r$r-p$p.txt 2>&1; echo "exit=$?" >> $OUT/r$r-p$p.txt ) &
  pids+=($!)
done; wait "${pids[@]}"; done
total=$(ls $OUT/r*.txt | wc -l)
echo "total=$total pass=$(grep -l 'exit=0' $OUT/r*.txt | wc -l) target-symptom=$(grep -l 'PROBE tool_calls' $OUT/r*.txt | wc -l) ran3=$(grep -l '3 passed\|2 passed; 1 failed' $OUT/r*.txt | wc -l)"
grep -h "\.\.\. FAILED" $OUT/r*.txt | sort | uniq -c
