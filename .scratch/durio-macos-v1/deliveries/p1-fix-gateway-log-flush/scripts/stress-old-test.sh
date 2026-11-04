#!/bin/bash
# 用 4 个并发进程各跑 N 次已知偶发用例，统计失败次数。用法：stress-old-test.sh N
# 从仓库根目录运行；先 cargo test --no-run 构建测试二进制。
set -u
N=${1:-100}
BIN=$(cargo test -p durio-desktop --no-run --message-format=json 2>/dev/null \
  | python3 -c 'import json,sys
for l in sys.stdin:
  m=json.loads(l)
  if m.get("reason")=="compiler-artifact" and m.get("executable") and m["target"]["name"]=="durio-desktop" and m["profile"]["test"]: print(m["executable"])')
echo "binary: $BIN"
run() { local fails=0; for _ in $(seq 1 "$N"); do
  "$BIN" --exact gateway::tests::the_log_writer_finishes_once_both_streams_close >/dev/null 2>&1 || fails=$((fails+1)); done; echo "worker $1: $fails/$N failed"; }
for w in 1 2 3 4; do run $w & done; wait
