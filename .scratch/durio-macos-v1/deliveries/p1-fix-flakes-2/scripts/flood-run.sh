#!/bin/bash
# flood-run.sh FLOODSCRIPT OUTDIR TESTNAME N [BIN]：先起 300 线程的 flood 20 s，再串行跑 N 次指定监督器用例，记录帧耗时。
S=/private/tmp/claude-501/-Users-nineofour-Durio-desktop/808ad549-c781-46a4-b39b-4dbe42dfdaa8/scratchpad/flk2
FL=$1; X=$2; T=$3; N=$4; BIN=${5:-$S/bin/sup-tests-diag}
mkdir -p $X; rm -f $S/stop-flood
python3 -I $FL $S/flood-$(basename $X) 300 $X/flood.log $S/stop-flood & FP=$!
sleep 20
cd /Users/nineofour/.codex/worktrees/durio-p1-fix-flakes-2/Durio-desktop/crates/supervisor
for i in $(seq 1 $N); do
  uptime | awk '{print "load", $(NF-2)}' > $X/run-$i.log
  DIAG_DIR=$X $BIN --exact $T --nocapture >> $X/run-$i.log 2>&1; echo "exit=$?" >> $X/run-$i.log
done
touch $S/stop-flood; wait $FP
awk '{split($2,a,"="); print a[2]}' $X/flood.log | sort -n | awk '{v[NR]=$1} END {print "flood n="NR, "median="v[int(NR/2)], "p95="v[int(NR*0.95)], "max="v[NR]}' > $X/summary.txt
for i in $(seq 1 $N); do echo "$i $(head -1 $X/run-$i.log) $(grep -h 'Elapsed after\|type":"finished' $X/run-$i.log | cut -c1-48 | tr '\n' ' ') $(grep exit= $X/run-$i.log)"; done >> $X/summary.txt
cat $X/summary.txt
