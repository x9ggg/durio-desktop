#!/bin/bash
set -euo pipefail
export CARGO_TARGET_DIR="$DURIO59_MUTATOR_TARGET"
export CARGO_BUILD_JOBS=4
export CARGO_INCREMENTAL=0
export CARGO_PROFILE_DEV_DEBUG=2
export CARGO_PROFILE_TEST_DEBUG=2
cargo test -p durio-platform --lib -- \
  group::tests::a_denied_observation_after_a_kill_waits_for_the_actual_group_exit \
  group::tests::an_unconfirmed_stop_keeps_only_a_kill_that_was_actually_attempted \
  group::tests::a_recorded_leader_replaced_during_a_denied_observation_is_not_signalled_again \
  group::tests::a_non_permission_error_after_a_kill_remains_immediate \
  group::tests::visibility_gap_with_a_denied_probe_does_not_confirm_collection \
  group::tests::an_unverified_recorded_leader_never_receives_a_signal \
  --exact --color never --test-threads=2
