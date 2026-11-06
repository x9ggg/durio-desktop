#!/bin/bash
set -uo pipefail
status=0
cargo test --offline -p durio-platform --lib || status=1
cargo test --offline -p durio-supervisor --bin durio-supervisor collection_tests:: || status=1
exit "$status"
