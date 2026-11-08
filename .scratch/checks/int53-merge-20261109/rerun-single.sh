#!/bin/zsh
set -u
cd /Users/nineofour/.codex/worktrees/durio-p1-repair53-batch-user-provenance/Durio-desktop
source ~/.cargo/env
umask 022
export CARGO_TARGET_DIR=$PWD/target CARGO_BUILD_JOBS=2 CARGO_INCREMENTAL=0
C=.scratch/checks/int53-merge-20261109
for i in 1 2 3 4 5; do
  cargo test -p durio-desktop --bin durio-desktop -- --exact run_manager::tests::services::when_the_gateway_is_lost_the_runs_server_is_taken_down_with_it > $C/rerun-b-$i.log 2>&1
  rc=$?
  print -r -- "$(date '+%H:%M:%S') rerun-b-$i exit=$rc $(grep -h 'test result' $C/rerun-b-$i.log)" >> $C/run.log
done
