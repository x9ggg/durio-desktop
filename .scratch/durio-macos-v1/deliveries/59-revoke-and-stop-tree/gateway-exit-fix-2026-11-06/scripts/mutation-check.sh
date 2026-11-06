#!/bin/sh
set -eu
# mutator 的 worker 不链接 target；仅建本 worker 的夹具目录，构建产物由外部绝对 CARGO_TARGET_DIR 共享。
mkdir -p target
cargo test -p durio-desktop -- \
  gateway::tests::terminate_ \
  gateway::tests::a_group_that_cannot_be_probed_is_not_reported_as_collected \
  gateway::tests::owned_exit_observation_waits_without_reaping_and_can_be_cancelled \
  gateway::tests::an_exited_gateway_keeps_its_group_owned_until_its_finite_descendant_is_collected \
  gateway::tests::an_unconfirmed_collection_still_drains_a_log_that_finishes_within_its_bound \
  --color never
