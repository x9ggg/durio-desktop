#!/bin/bash
# cap.sh 的逐次记录版。用法：MS_CAPLOG=LOG MS_ROOT=WORKTREE MS_REL=被变异文件相对路径 cap2.sh SECONDS CMD...
# 与 cap.sh 相同：超过 SECONDS 向本进程组发 SIGKILL，退出码非零，mutator 记 KILLED。
# 另外每次调用向 LOG 追加：start（时间、cwd、本次工作副本与原文件的差异 = 当前变异体，基线运行无差异）；
# 结束时 end（耗时、退出码、编译错误行数、失败的用例名（`--- FAILED` 行，字段名沿用 panicked））；触达上限时先写 cap-hit 再结束进程组。
# 只有 start 没有 end/cap-hit 的记录 = 被 mutator 自身的超时（killpg）结束。测试原始输出保存在 LOG.d/<id>.out。
limit=$1; shift
log=${MS_CAPLOG:-/dev/null}; d="$log.d"; mkdir -p "$d"
id="$(date +%Y%m%d-%H%M%S)-$$"; out="$d/$id.out"
{ echo "=== start $id $(date '+%F %T') cwd=$PWD"
  if [[ -n "${MS_REL:-}" ]]; then diff -U0 "$MS_ROOT/$MS_REL" "$PWD/$MS_REL" | grep -E '^[-+@]' | grep -vE '^(\+\+\+|---) ' | sed 's/^/    /'; fi
} >> "$log"
t0=$(date +%s)
"$@" > "$out" 2>&1 &
child=$!
pgid=$(ps -o pgid= -p $$ | tr -d ' ')
( for ((i = 0; i < limit; i++)); do sleep 1; kill -0 "$child" 2>/dev/null || exit 0; done
  echo "=== cap-hit $id $(date '+%F %T') ${limit}s 上限已到，结束进程组 $pgid" >> "$log"
  echo "cap2.sh: ${limit}s 上限已到，结束进程组 $pgid" >&2; kill -KILL -- -"$pgid" ) &
wait "$child"; rc=$?
cat "$out"
ce=$(grep -cE '^error(\[E[0-9]+\]: |: could not compile)' "$out")
fails=$(grep -oE '^[^ ]+ --- FAILED$' "$out" | sed 's/ --- FAILED$//' | sort -u | head -8 | tr '\n' ' ')
echo "=== end $id $(date '+%F %T') $(( $(date +%s) - t0 ))s rc=$rc compile_errors=$ce panicked=[$fails]" >> "$log"
exit "$rc"
