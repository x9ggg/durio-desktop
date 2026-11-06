#!/bin/bash
# 剩余批次（快进到 65f557c6 之后）：b3-57…63 沿用 queue.sh 的 LIST 与测试命令，归属改用新 HEAD 上重算的
# checks/attrib-65f557c6.json（scripts/attrib.py 原样运行），所有批次都套 cap2.sh 900（MS_CAP=900，run3.py，逐次记录 .caplog）。
# 已有含 "# 耗时" 的输出就跳过；每批开始前看磁盘，可用 < 5 GiB 停止。
# 用法：bash queue-rest.sh [BATCH_PREFIX]
set -u
cd "$(dirname "$0")/.."
source "$HOME/.cargo/env"
export MS_ATTRIB=checks/attrib-65f557c6.json MS_CAP=900
V='cargo test -q -p durio-desktop verification -- --test-threads=4'
FULL='cargo test -q -p durio-desktop'
R=apps/desktop/src-tauri/src
while IFS='|' read -r name file tickets cmd; do
  [[ -z "$name" || "$name" == \#* ]] && continue
  [[ -n "${1:-}" && "$name" != "$1"* ]] && continue
  out="checks/${name}.txt"
  if [[ -f "$out" ]] && grep -q '^# 耗时' "$out"; then echo "skip $name"; continue; fi
  avail=$(df -g / | awk 'NR==2 {print $4}')
  echo "$(date '+%F %T') $name 开始前可用 ${avail} GiB"
  if (( avail < 5 )); then echo "可用不足 5 GiB，停止"; exit 4; fi
  mkdir -p "$(dirname "$out")"
  [[ -f "$out" ]] && mv "$out" "${out%.txt}-interrupted-$(date +%s).txt"
  eval "c=\"$cmd\""
  python3 scripts/run3.py "$out" "$file" "$tickets" "$c"
done <<LIST
b3-57/mutator-approvals|$R/approvals.rs|57|\$FULL
b3-57/mutator-store-approvals|$R/store/approvals.rs|57,59|\$FULL
b3-58/mutator-pause|$R/run_manager/pause.rs|58|\$FULL
b3-58/mutator-store-pauses|$R/store/pauses.rs|58|\$FULL
b3-59/mutator-platform-group|crates/platform/src/group.rs|59|cargo test -q -p durio-platform -p durio-supervisor
b3-59/mutator-platform-macos|crates/platform/src/macos.rs|59|cargo test -q -p durio-platform -p durio-supervisor
b3-59/mutator-supervisor-main|crates/supervisor/src/main.rs|59|cargo test -q -p durio-supervisor
b3-59/mutator-relay|$R/relay.rs|59|\$FULL
b3-59/mutator-gateway|$R/gateway.rs|59|\$FULL
b3-59/mutator-store-runs|$R/store/runs.rs|59,60|\$FULL
b3-60/mutator-turn_context|$R/turn_context.rs|60|cargo test -q -p durio-desktop turn_context::
b3-60/mutator-store-turns|$R/store/turns.rs|60|cargo test -q -p durio-desktop store::
b3-62/mutator-review|$R/review.rs|62,63|cargo test -q -p durio-desktop -- review:: restore:: store::batches store::review what_a_command_left a_batch_result_is_recorded
b3-62/mutator-store-review|$R/store/review.rs|62|cargo test -q -p durio-desktop -- review:: store::batches store::review what_a_command_left a_batch_result_is_recorded
b3-63/mutator-restore|$R/restore.rs|63|cargo test -q -p durio-desktop -- restore:: review::
b3-63/mutator-store-restore|$R/store/restore.rs|63|cargo test -q -p durio-desktop -- restore:: review::
b3-63/mutator-host|$R/host.rs|63|\$FULL
LIST
