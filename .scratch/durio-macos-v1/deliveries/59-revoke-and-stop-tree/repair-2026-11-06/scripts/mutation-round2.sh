#!/bin/bash
set -euo pipefail
source "$HOME/.cargo/env"
TASK_ROOT=$(git rev-parse --show-toplevel)
export CARGO_TARGET_DIR="$TASK_ROOT/target/mutator-target"
export CARGO_BUILD_JOBS=1
DELIVERY=.scratch/durio-macos-v1/deliveries/59-revoke-and-stop-tree/repair-2026-11-06
mutator --use-existing-coverage --mutate-all --lines 133,149,244 --timeout-factor 60 --max-workers 1 --test-command "bash $DELIVERY/scripts/safe-platform-tests.sh" --verbose crates/platform/src/group.rs > "$DELIVERY/checks/mutator-group-2.txt" 2>&1
cp -R .metrics/mutate "$DELIVERY/checks/mutator-group-2-metrics"
mutator --use-existing-coverage --mutate-all --lines 124,128,129,191,361,364,371,381,391 --timeout-factor 60 --max-workers 1 --test-command "bash $DELIVERY/scripts/safe-platform-tests.sh" --verbose crates/platform/src/macos.rs > "$DELIVERY/checks/mutator-macos.txt" 2>&1
cp -R .metrics/mutate "$DELIVERY/checks/mutator-macos-metrics"
