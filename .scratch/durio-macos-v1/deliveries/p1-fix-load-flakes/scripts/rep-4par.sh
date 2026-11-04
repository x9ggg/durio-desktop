#!/bin/bash
# 负载下 4 个测试二进制并发、各重复 ROUNDS 轮（另起 STRESS_N 个忙循环）；记录每轮退出码、负载与失败用例。
# 用法：rep-4par.sh OUT ROUNDS STRESS_N BIN [ARGS...]
out=$1 rounds=$2 stress=$3 bin=$4; shift 4
here=$(cd "$(dirname "$0")" && pwd)
mkdir -p "$out"; rm -f "$out/stop"
"$here/stress.sh" "$stress" "$out/stop" "$out/stress.pids" 2>/dev/null & sp=$!; sleep 5
for w in 1 2 3 4; do
  ( for r in $(seq 1 "$rounds"); do
      l=$(sysctl -n vm.loadavg | awk '{print $2}')
      "$bin" "$@" > "$out/w$w-r$r.log" 2>&1; c=$?
      echo "w$w r$r exit=$c load1=$l $(grep -h '\.\.\. FAILED' "$out/w$w-r$r.log" | awk '{print $2}' | tr '\n' ' ')" >> "$out/results.txt"
      [ $c -eq 0 ] && rm "$out/w$w-r$r.log"
    done ) &
done
wait $(jobs -p | grep -v "^$sp$")
touch "$out/stop"; wait "$sp"
{ echo "runs=$(wc -l < "$out/results.txt") failed_runs=$(grep -vc 'exit=0 ' "$out/results.txt")"
  awk '{for (i=5;i<=NF;i++) c[$i]++} END {for (t in c) print c[t], t}' "$out/results.txt"; } | tee "$out/summary.txt"
