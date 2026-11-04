#!/bin/bash
# 同 rep-bin.sh，但每轮开始前把 target/debug/durio-supervisor 换成一份新写出的副本（新 inode），复现
# `cargo test --workspace` 中 durio-desktop 的 test_support 以 `cargo build -p durio-supervisor` 换掉监督器后，
# 监督器集成测试面对“新文件首次 exec”的条件。用法：rep-fresh-supervisor.sh OUT ROUNDS STRESS_N TARGET_DEBUG BIN [ARGS...]
out=$1 rounds=$2 stress=$3 tdir=$4 bin=$5; shift 5
here=$(cd "$(dirname "$0")" && pwd)
mkdir -p "$out"; rm -f "$out/stop"
if [ "$stress" -gt 0 ]; then "$here/stress.sh" "$stress" "$out/stop" "$out/stress.pids" 2>/dev/null & sp=$!; sleep 5; fi
for r in $(seq 1 "$rounds"); do
  cp "$tdir/durio-supervisor" "$tdir/durio-supervisor.fresh" && mv "$tdir/durio-supervisor.fresh" "$tdir/durio-supervisor"
  load=$(sysctl -n vm.loadavg | awk '{print $2}')
  start=$(perl -MTime::HiRes=time -e 'printf "%.3f", time')
  "$bin" "$@" > "$out/r$r.log" 2>&1
  code=$?
  end=$(perl -MTime::HiRes=time -e 'printf "%.3f", time')
  echo "r$r exit=$code secs=$(echo "$end - $start" | bc) load1=$load $(grep -h '\.\.\. FAILED' "$out/r$r.log" | awk '{print $2}' | tr '\n' ' ')" >> "$out/results.txt"
  [ $code -eq 0 ] && rm "$out/r$r.log"
done
touch "$out/stop"; [ -n "${sp:-}" ] && wait "$sp"
cat "$out/results.txt"
