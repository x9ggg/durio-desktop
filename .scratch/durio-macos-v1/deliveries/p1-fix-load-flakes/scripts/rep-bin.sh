#!/bin/bash
# 负载下反复运行一个测试二进制（可带过滤参数），记录每轮退出码、负载与失败用例。
# 用法：rep-bin.sh OUT ROUNDS STRESS_N BIN [ARGS...]
out=$1 rounds=$2 stress=$3 bin=$4; shift 4
here=$(cd "$(dirname "$0")" && pwd)
mkdir -p "$out"
rm -f "$out/stop"
if [ "$stress" -gt 0 ]; then "$here/stress.sh" "$stress" "$out/stop" "$out/stress.pids" 2>/dev/null & sp=$!; sleep 5; fi
for r in $(seq 1 "$rounds"); do
  load=$(sysctl -n vm.loadavg | awk '{print $2}')
  "$bin" "$@" > "$out/r$r.log" 2>&1
  code=$?
  echo "r$r exit=$code load1=$load $(grep -h '\.\.\. FAILED' "$out/r$r.log" | awk '{print $2}' | tr '\n' ' ')" >> "$out/results.txt"
  [ $code -eq 0 ] && rm "$out/r$r.log"
done
touch "$out/stop"; [ -n "${sp:-}" ] && wait "$sp"
awk '{n++; if ($2 != "exit=0") f++} END {printf "runs=%d failed_runs=%d\n", n, f}' "$out/results.txt" > "$out/summary.txt"
grep -o 'exit=[0-9]* .*' "$out/results.txt" | awk '{for (i=3;i<=NF;i++) c[$i]++} END {for (t in c) print c[t], t}' >> "$out/summary.txt"
cat "$out/summary.txt"
