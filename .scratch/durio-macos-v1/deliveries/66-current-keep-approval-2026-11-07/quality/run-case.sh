#!/bin/sh
# Use only within this worktree's coordinator-assigned dense verification window.
set -eu
delivery="$PWD/.scratch/durio-macos-v1/deliveries/66-current-keep-approval-2026-11-07"
scenario="$1"
receipt_name="${2:-$scenario}"
export CARGO_TARGET_DIR="/Users/nineofour/.codex/worktrees/durio-p1-mutator-sweep/Durio-desktop/target/mutator-target"
export CARGO_INCREMENTAL=0
export CARGO_BUILD_JOBS=4
export RUSTC_WORKSPACE_WRAPPER="/Users/nineofour/.codex/worktrees/durio-p1-review-fix57-dispatch/Durio-desktop/.scratch/durio-macos-v1/deliveries/57-61-review-dispatch-2026-11-07/scripts/coverage-rustc.sh"
export DURIO57_AUDIT_ROOT="$PWD"
export DURIO57_RUSTC_LOG="$delivery/checks/$receipt_name-rustc.jsonl"
export DURIO_TEST_SUPERVISOR="$CARGO_TARGET_DIR/debug/deps/durio_supervisor-2d47de66d4db7c2b"
export PATH="$PWD/apps/desktop/sidecars/node/bin:/opt/homebrew/bin:$PATH"
export NODE_DISABLE_COMPILE_CACHE=1
free_bytes=$(python3 -c 'import os,sys; s=os.statvfs(sys.argv[1]); print(s.f_bavail*s.f_frsize)' "$CARGO_TARGET_DIR")
[ "$free_bytes" -ge 4294967296 ] || { echo "fresh available bytes $free_bytes < 4 GiB"; exit 3; }
[ ! -e "$delivery/checks/$receipt_name" ]
[ ! -e "$DURIO57_RUSTC_LOG" ]
[ -x "$DURIO_TEST_SUPERVISOR" ]
printf '%s  %s\n' d46fa1b9571ef0d30100e0b9d2242f8888e6e429d57a8208c4af414d29502174 "$DURIO_TEST_SUPERVISOR" | shasum -a 256 -c
TMPDIR=$(mktemp -d /private/tmp/d66.XXXXXX)
export TMPDIR
trap 'rmdir "$TMPDIR" || :' EXIT
profile="$PWD/target/coverage/$receipt_name"
mkdir -p "$PWD/target/coverage"
mkdir "$profile"
export LLVM_PROFILE_FILE="$profile/%m-%p.profraw"
printf 'head=%s\nfreeBytes=%s\ntarget=%s\nwrapper=%s\nprofile=%s\ntmp=%s\nsupervisor=%s\n' "$(git rev-parse HEAD)" "$free_bytes" "$CARGO_TARGET_DIR" "$RUSTC_WORKSPACE_WRAPPER" "$profile" "$TMPDIR" "$DURIO_TEST_SUPERVISOR" > "$delivery/checks/$receipt_name-env.txt"
if [ "$scenario" = '01-retry-revoke-red' ]; then
  git diff --binary -- apps/desktop/src-tauri/src/run_manager/tests/jobs.rs | cmp - "$delivery/checks/red-test-only.patch"
  touch apps/desktop/src-tauri/src/run_manager/tests/jobs.rs
fi
pnpm --silent check:evidence run "$delivery/plans/$scenario.json" "$delivery/checks/$receipt_name"
