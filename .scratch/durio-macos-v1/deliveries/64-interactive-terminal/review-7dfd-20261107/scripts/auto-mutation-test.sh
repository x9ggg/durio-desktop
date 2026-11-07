#!/bin/sh
set -eu
export CARGO_TARGET_DIR="${DURIO_REVIEW_TARGET:?shared target is required}"
test -d "$CARGO_TARGET_DIR"
run=$(mktemp -d "${DURIO_REVIEW_MUTATOR_RUNS:?receipt directory is required}/run.XXXXXX")
pwd -P > "$run/workspace.txt"
shasum -a 256 apps/desktop/src-tauri/src/terminal.rs apps/desktop/src-tauri/src/store/terminals.rs > "$run/sources.sha256"
if [ "$(df -k . | awk 'NR==2 {print $4}')" -lt 4194304 ]; then
  printf 'Less than 4 GiB free: no build started.\n' | tee "$run/outputs.txt"
  exit 75
fi
set +e
cargo test -p durio-desktop --offline "${DURIO_REVIEW_MUTATOR_FILTER:-::review_boundaries::}" -- --color never --test-threads=1 > "$run/outputs.txt" 2>&1
code=$?
cat "$run/outputs.txt"
printf '%s\n' "$code" > "$run/exit.txt"
binary=$(sed -nE 's/^ *Running unittests src\/main.rs \((.*)\)$/\1/p' "$run/outputs.txt")
if [ -x "$binary" ]; then
  shasum -a 256 "$binary" "$CARGO_TARGET_DIR/debug/durio-supervisor" > "$run/binaries.sha256"
fi
exit "$code"
