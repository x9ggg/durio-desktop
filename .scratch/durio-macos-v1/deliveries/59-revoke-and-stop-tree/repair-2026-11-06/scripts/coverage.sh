#!/bin/bash
set -euo pipefail
source "$HOME/.cargo/env"
TASK_ROOT=$(git rev-parse --show-toplevel)
export CARGO_TARGET_DIR="$TASK_ROOT/target"
export CARGO_BUILD_JOBS=1
cargo llvm-cov clean --workspace
cargo llvm-cov --offline -p durio-platform --lib --no-report
cargo llvm-cov --offline -p durio-platform --test process_group --no-report -- unreaped
cargo llvm-cov --offline -p durio-platform --test process_group --no-report -- waiting_for_a_child_to_exit_does_not_reap_it
mkdir -p target/coverage/rust
cargo llvm-cov report -p durio-platform --lcov --output-path target/coverage/rust/lcov.info
