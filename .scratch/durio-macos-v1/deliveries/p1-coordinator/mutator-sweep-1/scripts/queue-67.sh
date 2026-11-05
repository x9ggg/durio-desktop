#!/bin/bash
# 票 67 补跑：verification.rs 中归属票 67 的行（b2-68 只跑了票 68 的行）。归属沿用 checks/attrib.json（ff82a86a；
# 该文件 ff82a86a..f6fe8e5c 无改动，行号不变）。测试命令与 b1-67 相同。已有含 "# 耗时" 的输出就跳过。
set -u
cd "$(dirname "$0")/.."
source "$HOME/.cargo/env"
out=checks/b6-67/mutator-verification.txt
if [[ -f "$out" ]] && grep -q '^# 耗时' "$out"; then echo "skip"; exit 0; fi
mkdir -p checks/b6-67
[[ -f "$out" ]] && mv "$out" "${out%.txt}-interrupted-$(date +%s).txt"
python3 scripts/run2.py "$out" apps/desktop/src-tauri/src/verification.rs 67 'cargo test -q -p durio-desktop verification -- --test-threads=4'
