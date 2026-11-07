#!/bin/sh
# Use only in the coordinator-assigned window, after staging just the tested product.
set -eu
delivery="$PWD/.scratch/durio-macos-v1/deliveries/66-current-keep-approval-2026-11-07"
receipt_name="${1:-04-product-hook}"
export CARGO_TARGET_DIR="/Users/nineofour/.codex/worktrees/durio-p1-mutator-sweep/Durio-desktop/target/mutator-target"
export CARGO_INCREMENTAL=0
export CARGO_BUILD_JOBS=4
export RUSTC_WORKSPACE_WRAPPER="/Users/nineofour/.codex/worktrees/durio-p1-review-fix57-dispatch/Durio-desktop/.scratch/durio-macos-v1/deliveries/57-61-review-dispatch-2026-11-07/scripts/hook-rustc.sh"
export DURIO57_AUDIT_ROOT="$PWD"
export DURIO57_RUSTC_LOG="$delivery/checks/$receipt_name-rustc.jsonl"
export PATH="$PWD/apps/desktop/sidecars/node/bin:/opt/homebrew/bin:$PATH"
export NODE_DISABLE_COMPILE_CACHE=1
unset DURIO_TEST_SUPERVISOR
free_bytes=$(python3 -c 'import os,sys; s=os.statvfs(sys.argv[1]); print(s.f_bavail*s.f_frsize)' "$CARGO_TARGET_DIR")
[ "$free_bytes" -ge 4294967296 ] || { echo "fresh available bytes $free_bytes < 4 GiB"; exit 3; }
[ "$(git config --get core.hooksPath)" = ".githooks" ]
[ -x .githooks/pre-commit ]
[ ! -e "$delivery/checks/$receipt_name.stdout.txt" ]
[ ! -e "$DURIO57_RUSTC_LOG" ]
git diff --quiet -- apps crates packages scripts Cargo.toml Cargo.lock pnpm-lock.yaml
TMPDIR=$(mktemp -d /private/tmp/d66h.XXXXXX)
export TMPDIR
trap 'rmdir "$TMPDIR" || :' EXIT
printf 'head=%s\nstagedTree=%s\nfreeBytes=%s\ntarget=%s\nwrapper=%s\ntmp=%s\n' "$(git rev-parse HEAD)" "$(git write-tree)" "$free_bytes" "$CARGO_TARGET_DIR" "$RUSTC_WORKSPACE_WRAPPER" "$TMPDIR" > "$delivery/checks/$receipt_name-env.txt"
code=0
git commit -m 'fix(jobs): bind a keep handoff to its own approval' \
    -m 'A failed job write leaves the service with its Run. A retry must carry the distinct approval it awaited, so revoking the retry collects the handed-over instance.' \
    -m 'Validated through the actual host approval path, all Background Job tests, a stale-approval mutation and the normal pre-commit checks.' \
    > "$delivery/checks/$receipt_name.stdout.txt" \
    2> "$delivery/checks/$receipt_name.stderr.txt" || code=$?
printf '%s\n' "$code" > "$delivery/checks/$receipt_name.exit"
exit "$code"
