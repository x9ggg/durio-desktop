#!/bin/sh
set -eu
export CARGO_TARGET_DIR="${DURIO_MODEL_SHARED_TARGET:?shared target is required}"
test -d "$CARGO_TARGET_DIR"
run=$(mktemp -d "${DURIO_MODEL_MUTATOR_RUNS:?new receipt directory is required}/run.XXXXXX")
pwd -P > "$run/workspace.txt"
shasum -a 256 apps/desktop/src-tauri/src/model_service.rs apps/desktop/src-tauri/src/relay.rs > "$run/sources.sha256"
available=$(df -k . | awk 'NR==2 {print $4}')
printf '%s\n' "$available" > "$run/available-kib.txt"
if [ "$available" -lt 4194304 ]; then
    printf 'Less than 4 GiB free. No build started.\n' | tee "$run/output.txt"
    printf '75\n' > "$run/exit.txt"
    exit 75
fi
set +e
cargo test -p durio-desktop --offline -- --color never --test-threads=1 relay::tests::send_boundary:: > "$run/output.txt" 2>&1
code=$?
set -e
cat "$run/output.txt"
printf '%s\n' "$code" > "$run/exit.txt"
binary=$(sed -nE 's/^ *Running unittests src\/main.rs \((.*)\)$/\1/p' "$run/output.txt")
if [ -x "$binary" ]; then
    shasum -a 256 "$binary" > "$run/binary.sha256"
fi
exit "$code"
