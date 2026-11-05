#!/bin/bash
# 用法：cap.sh SECONDS CMD...  —— 超过 SECONDS 时向本进程组发 SIGKILL（mutator 为每个测试命令新建会话，
# 进程组即该次测试命令的同组进程），退出码非零，mutator 记 KILLED（与它自己的超时处理相同）。
# 守望子进程逐秒轮询，命令结束后 1 s 内自行退出，不留孤儿 sleep。
limit=$1; shift
"$@" &
child=$!
pgid=$(ps -o pgid= -p $$ | tr -d ' ')
( for ((i = 0; i < limit; i++)); do sleep 1; kill -0 "$child" 2>/dev/null || exit 0; done
  echo "cap.sh: ${limit}s 上限已到，结束进程组 $pgid" >&2; kill -KILL -- -"$pgid" ) &
wait "$child"; rc=$?
exit "$rc"
