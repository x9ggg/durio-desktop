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
cargo llvm-cov --offline -p durio-supervisor --bin durio-supervisor --no-report -- collection_tests::
cargo llvm-cov --offline -p durio-supervisor --test supervisor --no-report -- a_leader_still_exiting_when_its_group_is_empty_reports_its_real_exit
mkdir -p target/coverage/rust
cargo llvm-cov report --workspace --lcov --output-path target/coverage/rust/lcov.info
