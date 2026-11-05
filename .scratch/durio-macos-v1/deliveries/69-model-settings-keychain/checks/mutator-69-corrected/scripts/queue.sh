#!/bin/bash
# 票 69 修正口径复跑（改编自 mutator-sweep-1/scripts/queue-69.sh）：同一口径、同一 900 s 进程组上限，位点见 sites.json。
set -u
cd "$(dirname "$0")/.."
source "$HOME/.cargo/env"
R=apps/desktop/src-tauri/src
while IFS='|' read -r name file cap cmd; do
  out="${name}.txt"
  if [[ -f "$out" ]] && grep -q '^# 耗时' "$out"; then echo "skip $name"; continue; fi
  MS_CAP=$cap python3 scripts/run2.py "$out" "$file" 69 "$cmd"
done <<LIST
mutator-platform-keychain|crates/platform/src/keychain.rs|900|cargo test -q -p durio-platform
mutator-store-model_settings|$R/store/model_settings.rs|900|cargo test -q -p durio-desktop
mutator-model_settings|$R/model_settings.rs|900|cargo test -q -p durio-desktop
LIST
