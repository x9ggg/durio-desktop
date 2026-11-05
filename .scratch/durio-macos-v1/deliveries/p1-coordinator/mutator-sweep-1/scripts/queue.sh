#!/bin/bash
# 批次队列：顺序执行；已有输出（含 "# 耗时" 行）的批次跳过，便于中断后恢复。
# 用法：bash queue.sh BATCH_PREFIX   （只跑名称以该前缀开头的批次；空 = 全部）
set -u
cd "$(dirname "$0")/.."
V='cargo test -q -p durio-desktop verification -- --test-threads=4'
FULL='cargo test -q -p durio-desktop'
R=apps/desktop/src-tauri/src
while IFS='|' read -r name file tickets cmd; do
  [[ -z "$name" || "$name" == \#* ]] && continue
  [[ -n "${1:-}" && "$name" != "$1"* ]] && continue
  out="checks/${name}.txt"
  if [[ -f "$out" ]] && grep -q '^# 耗时' "$out"; then echo "skip $name"; continue; fi
  mkdir -p "$(dirname "$out")"
  [[ -f "$out" ]] && mv "$out" "${out%.txt}-interrupted-$(date +%s).txt"
  eval "c=\"$cmd\""
  python3 scripts/run.py "$out" "$file" "$tickets" "$c"
done <<LIST
b1-67/mutator-outcome|$R/verification/outcome.rs|67|\$V
b1-67/mutator-plan|$R/verification/plan.rs|67|\$V
b1-67/mutator-inputs|$R/verification/inputs.rs|67|\$V
b1-67/mutator-store-verification|$R/store/verification.rs|67|\$V
b1-67/mutator-turn_context|$R/turn_context.rs|67|cargo test -q -p durio-desktop -- --test-threads=4 turn_context:: verification
b2-68/mutator-verification|$R/verification.rs|68|\$V
b2-68/mutator-judge|$R/verification/judge.rs|68|\$V
b2-68/mutator-repair|$R/verification/repair.rs|68|\$V
b2-68/mutator-decisions|$R/store/verification/decisions.rs|68|\$V
b3-50/mutator-editor|$R/editor.rs|50|cargo test -q -p durio-desktop editor::
b3-51/mutator-editor|$R/editor.rs|51|cargo test -q -p durio-desktop -- buffers:: file_watch:: editor::
b3-51/mutator-buffers|$R/buffers.rs|51|cargo test -q -p durio-desktop -- buffers:: file_watch:: editor::
b3-51/mutator-file_watch|$R/file_watch.rs|51|cargo test -q -p durio-desktop -- buffers:: file_watch:: editor::
b3-51/mutator-store-buffers|$R/store/buffers.rs|51|cargo test -q -p durio-desktop -- buffers:: file_watch:: editor::
b3-52/mutator-project_files|$R/project_files.rs|52|cargo test -q -p durio-desktop project_files::
b3-52/mutator-search|$R/project_files/search.rs|52|cargo test -q -p durio-desktop project_files::
b3-52/mutator-platform-macos|crates/platform/src/macos.rs|52|cargo test -q -p durio-platform --test file_operations
b3-53/mutator-baseline|$R/baseline.rs|53|\$FULL
b3-53/mutator-blob_store|$R/blob_store.rs|53|\$FULL
b3-53/mutator-store-batches|$R/store/batches.rs|53,62|\$FULL
b3-53/mutator-write_lease|$R/write_lease.rs|53|\$FULL
b3-54/mutator-toolchain|$R/toolchain.rs|54|cargo test -q -p durio-desktop -- toolchain:: store::
b3-54/mutator-store-toolchain|$R/store/toolchain.rs|54|cargo test -q -p durio-desktop -- toolchain:: store::
b3-54/mutator-platform-macos|crates/platform/src/macos.rs|54|cargo test -q -p durio-platform
b3-55/mutator-supervisor|$R/supervisor.rs|55,59|cargo test -q -p durio-desktop -- supervisor:: host::
b3-56/mutator-store-events|$R/store/events.rs|56|\$FULL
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
b4-rm/mutator-run_manager|$R/run_manager.rs|53,55,56,57,58,59,60,62|\$FULL
LIST
