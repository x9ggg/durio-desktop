#!/bin/bash
set -euo pipefail
cargo test --offline -p durio-platform --lib
cargo test --offline -p durio-platform --test process_group an_owned_unreaped_zombie_group_is_collected_without_waiting_for_reaping -- --exact
cargo test --offline -p durio-platform --test process_group waiting_for_a_child_to_exit_does_not_reap_it -- --exact
