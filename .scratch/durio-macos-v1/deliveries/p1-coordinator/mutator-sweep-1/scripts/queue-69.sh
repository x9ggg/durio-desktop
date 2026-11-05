#!/bin/bash
# 票 69 批次（快进到 codex/p1-remaining 之后；归属见 checks/attrib-69.json）。已有含 "# 耗时" 的输出就跳过。
set -u
cd "$(dirname "$0")/.."
source "$HOME/.cargo/env"
export MS_ATTRIB=checks/attrib-69.json
R=apps/desktop/src-tauri/src
while IFS='|' read -r name file cap cmd; do
  out="checks/${name}.txt"
  if [[ -f "$out" ]] && grep -q '^# 耗时' "$out"; then echo "skip $name"; continue; fi
  mkdir -p "$(dirname "$out")"
  [[ -f "$out" ]] && mv "$out" "${out%.txt}-interrupted-$(date +%s).txt"
  MS_CAP=$cap python3 scripts/run2.py "$out" "$file" 69 "$cmd"
done <<LIST
b5-69/mutator-model_settings|$R/model_settings.rs|900|cargo test -q -p durio-desktop
b5-69/mutator-store-model_settings|$R/store/model_settings.rs|900|cargo test -q -p durio-desktop
b5-69/mutator-platform-keychain|crates/platform/src/keychain.rs|900|cargo test -q -p durio-platform
LIST
