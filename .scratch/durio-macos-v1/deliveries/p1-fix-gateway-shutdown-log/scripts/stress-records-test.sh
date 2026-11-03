#!/bin/bash
# 用 W 个并发进程各跑 N 次偶发用例 both_output_streams_reach_the_log_as_complete_records，统计失败次数。
# 用法：stress-records-test.sh N [W]；从仓库根目录运行，先 source "$HOME/.cargo/env"。
# 设 BIN 可改用指定测试二进制（例如 llvm-cov 插桩构建），此时不再调用 cargo。
# 设 LOAD=k 时另起 k 个后台循环反复跑整个测试二进制（全部用例）作为负载，模拟 `cargo llvm-cov --workspace`；
# 压测结束即停止负载。插桩二进制请同时设 LLVM_PROFILE_FILE 到临时目录。
set -u
N=${1:-50}
W=${2:-4}
TEST=gateway::tests::both_output_streams_reach_the_log_as_complete_records
BIN=${BIN:-$(cargo test -p durio-desktop --no-run --message-format=json 2>/dev/null \
  | python3 -c 'import json,sys
for l in sys.stdin:
  m=json.loads(l)
  if m.get("reason")=="compiler-artifact" and m.get("executable") and m["target"]["name"]=="durio-desktop" and m["profile"]["test"]: print(m["executable"])')}
echo "binary: $BIN"
echo "source sha256: $(shasum -a 256 apps/desktop/src-tauri/src/gateway.rs)"
echo "workers: $W, runs per worker: $N, start: $(date -u +%FT%TZ)"
run() { local fails=0; for _ in $(seq 1 "$N"); do
  if ! out=$("$BIN" --exact "$TEST" 2>&1); then
    fails=$((fails+1))
    echo "worker $1 failure: $(printf '%s\n' "$out" | grep -m2 -E 'panicked|records incomplete|assertion' | cut -c1-120 | tr '\n' ' ')"
  fi; done; echo "worker $1: $fails/$N failed"; }
LOAD=${LOAD:-0}
STOP=$(mktemp -u)
load() { while [ ! -e "$STOP" ]; do "$BIN" >/dev/null 2>&1; done; }
echo "background full-suite loops: $LOAD"
LOADERS=()
for _ in $(seq 1 "$LOAD"); do load & LOADERS+=($!); done
WORKERS=()
for w in $(seq 1 "$W"); do run "$w" & WORKERS+=($!); done
wait "${WORKERS[@]}"
touch "$STOP"
[ "$LOAD" -gt 0 ] && wait "${LOADERS[@]}"
rm -f "$STOP"
echo "end: $(date -u +%FT%TZ)"
