#!/bin/bash
# 负载下 WORKERS 个进程并发、各自重复运行同一用例 ROUNDS 次，记录每次退出码、耗时与当时负载。
# 用法：rep-par.sh OUT WORKERS ROUNDS STRESS_N BIN TEST_NAME [EXTRA_ARGS...]
out=$1 workers=$2 rounds=$3 stress=$4 bin=$5 test=$6; shift 6
here=$(cd "$(dirname "$0")" && pwd)
mkdir -p "$out"; rm -f "$out/stop"
if [ "$stress" -gt 0 ]; then "$here/stress.sh" "$stress" "$out/stop" "$out/stress.pids" 2>/dev/null & sp=$!; sleep 5; fi
pids=()
for w in $(seq 1 "$workers"); do
  (
    for r in $(seq 1 "$rounds"); do
      load=$(sysctl -n vm.loadavg | awk '{print $2}')
      start=$(perl -MTime::HiRes=time -e 'printf "%.3f", time')
      "$bin" --exact "$test" "$@" > "$out/w$w-r$r.log" 2>&1
      code=$?
      end=$(perl -MTime::HiRes=time -e 'printf "%.3f", time')
      echo "w$w r$r exit=$code secs=$(echo "$end - $start" | bc) load1=$load" >> "$out/results.txt"
      [ $code -eq 0 ] && rm "$out/w$w-r$r.log"
    done
  ) &
  pids+=($!)
done
wait "${pids[@]}"
touch "$out/stop"; [ -n "${sp:-}" ] && wait "$sp"
sed -E 's/.*secs=([0-9.]+).*/\1/' "$out/results.txt" | sort -n > "$out/secs.txt"
n=$(wc -l < "$out/secs.txt"); f=$(grep -vc 'exit=0 ' "$out/results.txt")
echo "runs=$n failures=$f p50=$(sed -n "$((n/2+1))p" "$out/secs.txt")s p90=$(sed -n "$((n*9/10))p" "$out/secs.txt")s max=$(tail -1 "$out/secs.txt")s" > "$out/summary.txt"
cat "$out/summary.txt"
