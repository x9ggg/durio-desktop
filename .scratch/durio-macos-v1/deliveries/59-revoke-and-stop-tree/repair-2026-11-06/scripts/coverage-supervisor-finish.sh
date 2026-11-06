#!/bin/bash
set -euo pipefail
source "$HOME/.cargo/env"
TASK_ROOT=$(git rev-parse --show-toplevel)
export CARGO_TARGET_DIR="$TASK_ROOT/target"
export CARGO_BUILD_JOBS=1
cargo llvm-cov --offline -p durio-supervisor --test supervisor --no-report -- a_leader_still_exiting_when_its_group_is_empty_reports_its_real_exit
cargo llvm-cov report --workspace --lcov --output-path target/coverage/rust/lcov.info
