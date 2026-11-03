#!/bin/bash
# 负载复现：WORKERS 个进程并发、各自重复运行同一测试 ROUNDS 次；记录每次结果与耗时。
# 另起观察者：每 0.5 s 查找存活 ≥ 5 s 的 durio-supervisor（正常一轮 < 2 s），对其进程树、管道与调用栈拍快照。
# 用法：load-repro.sh TEST_BINARY OUT_DIR [WORKERS] [ROUNDS] [TEST_NAME]
set -u
bin=$1 out=$2 workers=${3:-4} rounds=${4:-25}
test=${5:-when_the_control_connection_ends_running_commands_stop_and_the_supervisor_exits}
mkdir -p "$out/snapshots"
uptime > "$out/load-start.txt"
watch() {
  while [ ! -e "$out/done" ]; do
    ps -axo pid=,etime=,comm= | awk '$3 ~ /durio-supervisor$/ { split($2, t, ":"); s = t[1] * 60 + t[2]; if (length(t) == 2 && s >= 5) print $1 }' |
      while read -r pid; do
        snap="$out/snapshots/supervisor-$pid"
        [ -e "$snap.ps.txt" ] && continue
        {
          date '+%T'; uptime
          echo "## 全部相关进程（pid ppid pgid stat etime command）"
          ps -axo pid,ppid,pgid,stat,etime,command | grep -E "durio-supervisor|sandbox-exec|/bin/bash -c|sleep 30" | grep -v grep
        } > "$snap.ps.txt"
        lsof -p "$pid" > "$snap.lsof.txt" 2>&1
        # 持有同一管道的其他进程
        for p in $(pgrep -f "sleep 30"); do echo "== $p"; lsof -p "$p" 2>/dev/null | grep -E "PIPE|pipe"; done > "$snap.sleep-pipes.txt"
        sample "$pid" 1 -file "$snap.sample.txt" > /dev/null 2>&1
      done
    sleep 0.5
  done
}
watch &
watcher=$!
pids=()
for w in $(seq 1 "$workers"); do
  (
    for r in $(seq 1 "$rounds"); do
      start=$(perl -MTime::HiRes=time -e 'printf "%.3f", time')
      "$bin" --exact "$test" --test-threads 1 > "$out/w$w-r$r.log" 2>&1
      code=$?
      end=$(perl -MTime::HiRes=time -e 'printf "%.3f", time')
      echo "$w $r $code $(echo "$end - $start" | bc)" >> "$out/results.txt"
      [ $code -eq 0 ] && rm "$out/w$w-r$r.log"
    done
  ) &
  pids+=($!)
done
wait "${pids[@]}"
touch "$out/done"; wait "$watcher"
uptime > "$out/load-end.txt"
awk '{n++; if ($3 != 0) f++} END {printf "runs=%d failures=%d\n", n, f}' "$out/results.txt" | tee "$out/summary.txt"
