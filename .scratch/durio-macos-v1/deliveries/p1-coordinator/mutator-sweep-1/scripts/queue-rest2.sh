#!/bin/bash
# 第二段队列（HEAD 65f557c6，归属 checks/attrib-65f557c6.json，全部套 cap2.sh 900）：
#   b4-rm：run_manager.rs 按票分三段（上次只有看门狗记录、无结果）；票 61 的 run_manager.rs 行并入第三段；
#   b7-61：票 61 其余文件；b8-64：票 64（宿主文件用全量 durio-desktop；平台／监督器 crate 文件用
#     platform＋supervisor＋desktop 三包测试，因宿主终端用例经 test_support 现场构建监督器）；
#   redo：b3-53…56 中因 ENOSPC 无效或未加上限而中断的批次（原输出保留，新输出加 -redo 后缀）。
# 已有含 "# 耗时" 的输出就跳过；每批开始前看磁盘，可用 < 5 GiB 停止。用法：bash queue-rest2.sh [BATCH_PREFIX]
set -u
cd "$(dirname "$0")/.."
source "$HOME/.cargo/env"
export MS_ATTRIB=checks/attrib-65f557c6.json MS_CAP=900
FULL='cargo test -q -p durio-desktop'
TRI='cargo test -q -p durio-platform -p durio-supervisor -p durio-desktop -- --test-threads=4'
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
b4-rm/mutator-run_manager-s1|$R/run_manager.rs|56|\$FULL
b4-rm/mutator-run_manager-s2|$R/run_manager.rs|53,55,59,62|\$FULL
b4-rm/mutator-run_manager-s3|$R/run_manager.rs|57,58,60,61|\$FULL
b7-61/mutator-files|$R/run_manager/files.rs|61|\$FULL
b7-61/mutator-pause|$R/run_manager/pause.rs|61|\$FULL
b7-61/mutator-file_tools|$R/file_tools.rs|61|\$FULL
b7-61/mutator-store-tool_steps|$R/store/tool_steps.rs|61|\$FULL
b7-61/mutator-store-tools|$R/store/tools.rs|61|\$FULL
b8-64/mutator-terminal|$R/terminal.rs|64|\$FULL
b8-64/mutator-store-terminals|$R/store/terminals.rs|64|\$FULL
b8-64/mutator-platform-macos|crates/platform/src/macos.rs|64|\$TRI
b8-64/mutator-platform-group|crates/platform/src/group.rs|64|\$TRI
b8-64/mutator-supervisor-interactive|crates/supervisor/src/interactive.rs|64|\$TRI
b8-64/mutator-supervisor-lib|crates/supervisor/src/lib.rs|64|\$TRI
b8-64/mutator-supervisor-main|crates/supervisor/src/main.rs|64|\$TRI
b3-53/mutator-baseline-redo|$R/baseline.rs|53|\$FULL
b3-53/mutator-write_lease-redo|$R/write_lease.rs|53|\$FULL
b3-54/mutator-toolchain-redo|$R/toolchain.rs|54|cargo test -q -p durio-desktop -- toolchain:: store::
b3-54/mutator-store-toolchain-redo|$R/store/toolchain.rs|54|cargo test -q -p durio-desktop -- toolchain:: store::
b3-54/mutator-platform-macos-redo|crates/platform/src/macos.rs|54|cargo test -q -p durio-platform
b3-55/mutator-supervisor-redo|$R/supervisor.rs|55,59|cargo test -q -p durio-desktop -- supervisor:: host::
b3-56/mutator-store-events-redo|$R/store/events.rs|56|\$FULL
LIST
