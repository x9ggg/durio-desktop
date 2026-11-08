#!/bin/bash
# RUSTC_WORKSPACE_WRAPPER：只给 N 宿主 bin crate（durio_desktop_nf，非 --test）加 LLVM 覆盖插桩。
# 普通 A、监督器、平台库和测试编译不受影响。每次插桩追加一行到 $NF_RUSTC_LOG 作为实际证据。
set -euo pipefail
rustc=$1
shift
crate=""
is_test=0
prev=""
for arg in "$@"; do
  if [[ $prev == "--crate-name" ]]; then crate=$arg; fi
  if [[ $arg == "--test" ]]; then is_test=1; fi
  prev=$arg
done
if [[ $crate == "durio_desktop_nf" && $is_test == 0 ]]; then
  printf '%s instrument-coverage %s\n' "$crate" "$(date +%s)" >>"${NF_RUSTC_LOG:?NF_RUSTC_LOG is required}"
  exec "$rustc" "$@" -C instrument-coverage -C debuginfo=line-tables-only
fi
exec "$rustc" "$@"
