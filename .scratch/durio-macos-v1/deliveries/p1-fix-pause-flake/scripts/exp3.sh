#!/bin/bash
# 机制放大：以 cargo 对新鲜构建的做法（删除 target/debug/durio-supervisor 再从 deps 复制）高频替换监督器二进制，
# 同时跑目标用例（测试进程不自己构建）。usage: exp3.sh OUTDIR ROUNDS PAR
source "$HOME/.cargo/env"
ROOT=/Users/nineofour/.codex/worktrees/durio-p1-fix-pause-flake/Durio-desktop
cd $ROOT/apps/desktop/src-tauri
BIN=$(find $ROOT/target/debug/deps -maxdepth 1 -name "durio_desktop-*" -type f -perm -u+x -print0 | xargs -0 ls -t | head -1)
SUP=$ROOT/target/debug/durio-supervisor
SRC=$(find $ROOT/target/debug/deps -maxdepth 1 -name "durio_supervisor-*" -type f -perm -u+x ! -name "*.*" -print0 | xargs -0 ls -t | head -1)
cmp -s $SUP $SRC || { echo "uplifted binary differs from $SRC"; exit 1; }
OUT=$1; ROUNDS=$2; PAR=$3; mkdir -p $OUT
( while [ ! -e $OUT/stop ]; do rm -f $SUP; cp $SRC $SUP; sleep 0.05; done ) &
for r in $(seq 1 $ROUNDS); do pids=(); for p in $(seq 1 $PAR); do
  ( CARGO=/usr/bin/true "$BIN" run_manager::tests::pause::a_resume_whose_checks_fail_keeps_the_run_paused_until_they_pass --exact > $OUT/r$r-p$p.txt 2>&1; echo "exit=$?" >> $OUT/r$r-p$p.txt ) &
  pids+=($!)
done; wait "${pids[@]}"; done
touch $OUT/stop; wait
cmp -s $SUP $SRC && echo "supervisor binary restored"
total=$(ls $OUT/r*.txt | wc -l)
echo "total=$total pass=$(grep -l 'exit=0' $OUT/r*.txt | wc -l) symptom(Completed+未写入)=$(grep -l 'PROBE tool_calls' $OUT/r*.txt | wc -l) isolation-failed-at-setup=$(grep -l '隔离自检：Failed' $OUT/r*.txt | wc -l)"
