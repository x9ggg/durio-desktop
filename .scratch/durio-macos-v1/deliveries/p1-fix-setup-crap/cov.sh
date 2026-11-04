#!/bin/zsh
# 票 p1-fix-setup-crap：durio-desktop 成员的 llvm-cov 覆盖（沿用协调者 metrics-sweep-3/cov.sh 口径，只量本次改动所在的成员）。
set -e
source "$HOME/.cargo/env"
repo=$(git rev-parse --show-toplevel)
out=$repo/target/coverage/rust/apps__desktop__src-tauri
mkdir -p $out
echo "+ (apps/desktop/src-tauri) cargo llvm-cov --lcov --output-path $out/lcov.info"
cd $repo/apps/desktop/src-tauri && cargo llvm-cov --lcov --output-path $out/lcov.info
