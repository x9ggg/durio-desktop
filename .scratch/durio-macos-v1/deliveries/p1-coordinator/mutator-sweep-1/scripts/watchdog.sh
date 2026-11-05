#!/bin/bash
# b4（run_manager.rs，已在加 cap.sh 之前启动）的等效上限：mutator-target-2 下的 durio-desktop 测试进程
# 运行超过 900 s 时，结束它所在的进程组（即该变异体的测试命令会话），mutator 据非零退出记 KILLED。
log="$(dirname "$0")/../checks/b4-rm/watchdog.log"
while pgrep -f 'mutator --no-coverage.*run_manager.rs' >/dev/null; do
  ps -eo pid=,pgid=,etime=,command= | grep 'mutator-target-2/debug/deps/durio_desktop-' | grep -v grep |
  while read -r pid pgid etime cmd; do
    secs=$(echo "$etime" | awk -F'[-:]' '{n=NF; s=$n+60*$(n-1); if(n>=3) s+=3600*$(n-2); if(n==4) s+=86400*$1; print s}')
    if [ "$secs" -gt 900 ]; then
      echo "$(date '+%F %T') pid $pid pgid $pgid 运行 ${secs}s，结束进程组" >> "$log"
      kill -KILL -- -"$pgid"
    fi
  done
  sleep 10
done
echo "$(date '+%F %T') b4 mutator 已结束，watchdog 退出" >> "$log"
