#!/bin/bash
# rep.sh BIN TESTNAME PROCS ROUNDS OUTDIR STRESS
BIN=$1; T=$2; P=$3; R=$4; OUT=$5; ST=${6:-0}
S=/private/tmp/claude-501/-Users-nineofour-Durio-desktop/808ad549-c781-46a4-b39b-4dbe42dfdaa8/scratchpad/flk2
mkdir -p "$OUT"
pids=()
for ((i=0;i<ST;i++)); do /bin/sh -c 'while :; do :; done' & pids+=($!); done
echo "stress pids: ${pids[*]}" > "$OUT/stress.txt"
uptime >> "$OUT/load.txt"
for r in $(seq 1 $R); do
  wk=()
  for w in $(seq 1 $P); do
    ( cd /Users/nineofour/.codex/worktrees/durio-p1-fix-flakes-2/Durio-desktop/apps/desktop/src-tauri && DURIO_TEST_SUPERVISOR=$S/bin/durio-supervisor "$BIN" --exact "$T" --nocapture > "$OUT/w$w-r$r.log" 2>&1; echo "exit=$?" >> "$OUT/w$w-r$r.log" ) & wk+=($!)
  done
  wait "${wk[@]}"
  uptime >> "$OUT/load.txt"
done
for p in "${pids[@]}"; do kill $p; done
pass=$(grep -l "exit=0" $OUT/w*.log | wc -l); total=$(ls $OUT/w*.log | wc -l)
echo "pass $pass / $total" | tee "$OUT/summary.txt"
grep -l "exit=[^0]" $OUT/w*.log | tee -a "$OUT/summary.txt"
