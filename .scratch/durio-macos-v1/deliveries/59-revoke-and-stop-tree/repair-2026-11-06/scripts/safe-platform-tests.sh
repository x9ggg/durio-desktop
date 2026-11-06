#!/bin/bash
# 无论一项是否失败均跑完预期用例，避免把首个失败后的未运行项目误记为 KILLED。
set -uo pipefail
status=0
cargo test --offline -p durio-platform --lib || status=1
cargo test --offline -p durio-platform --test process_group an_owned_unreaped_zombie_group_is_collected_without_waiting_for_reaping -- --exact || status=1
cargo test --offline -p durio-platform --test process_group waiting_for_a_child_to_exit_does_not_reap_it -- --exact || status=1
exit "$status"
