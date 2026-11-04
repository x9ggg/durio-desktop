#!/bin/bash
# CPU 压力：N 个忙循环进程，直到 STOP_FILE 出现；各自 PID 写入 PIDS_FILE，结束时按 PID 收回。
# 用法：stress.sh N STOP_FILE PIDS_FILE
n=$1 stop=$2 pids=$3
: > "$pids"
for i in $(seq 1 "$n"); do
  /usr/bin/yes > /dev/null &
  echo $! >> "$pids"
done
while [ ! -e "$stop" ]; do sleep 1; done
while read -r p; do kill "$p" 2>/dev/null; done < "$pids"
wait
