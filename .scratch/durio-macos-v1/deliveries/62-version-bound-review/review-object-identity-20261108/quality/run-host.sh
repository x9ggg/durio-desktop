#!/bin/sh
# Run only in the coordinator-assigned Rust window.
set -eu
set -C
case "$1" in ''|*[!a-zA-Z0-9-]*) exit 2;; esac
scenario=$1
run_name=${2:-$scenario}
case "$run_name" in ''|*[!a-zA-Z0-9-]*) exit 2;; esac
root=$(git rev-parse --show-toplevel)
cd "$root"
checks=$(cd "$(dirname "$0")/../checks" && pwd -P)
target=/Users/nineofour/.codex/worktrees/durio-p1-mutator-sweep/Durio-desktop/target/mutator-target
wrapper="/Users/nineofour/.codex/worktrees/durio-p1-review-fix57-dispatch/Durio-desktop/.scratch/durio-macos-v1/deliveries/57-61-review-dispatch-2026-11-07/scripts/coverage-rustc.sh"
free_bytes=$(/opt/homebrew/bin/python3 -c 'import os,sys; s=os.statvfs(sys.argv[1]); print(s.f_bavail*s.f_frsize)' "$target")
[ "$free_bytes" -ge 4294967296 ] || { echo "available bytes $free_bytes < 4 GiB" >&2; exit 3; }
[ -x "$root/apps/desktop/sidecars/node/bin/node" ]
[ ! -e "$checks/$run_name" ]
[ ! -e "$checks/$run_name-rustc.jsonl" ]
export CARGO_TARGET_DIR="$target" CARGO_INCREMENTAL=0 CARGO_BUILD_JOBS=4 CARGO_NET_OFFLINE=true
export RUSTC_WORKSPACE_WRAPPER="$wrapper" DURIO57_AUDIT_ROOT="$root"
export DURIO57_RUSTC_LOG="$checks/$run_name-rustc.jsonl"
export PATH="$root/apps/desktop/sidecars/node/bin:/opt/homebrew/bin:$PATH" NODE_DISABLE_COMPILE_CACHE=1
unset DURIO_TEST_SUPERVISOR
TMPDIR=$(mktemp -d /private/tmp/d62.XXXXXX)
export TMPDIR
trap 'rmdir "$TMPDIR"' EXIT
profile="$root/target/coverage/$run_name"
mkdir -p "$root/target/coverage"
mkdir "$profile"
export LLVM_PROFILE_FILE="$profile/%m-%p.profraw"
case "$scenario" in
host-red*)
    [ "$(git diff HEAD --name-only -- apps/desktop/src-tauri crates)" = apps/desktop/src-tauri/src/review/tests.rs ]
    git diff --binary HEAD -- apps/desktop/src-tauri/src/review/tests.rs | cmp - "$checks/host-red-tests.patch"
    ;;
esac
printf 'head=%s\nfreeBytes=%s\ntarget=%s\nwrapper=%s\nprofile=%s\ntmp=%s\n' \
    "$(git rev-parse HEAD)" "$free_bytes" "$target" "$wrapper" "$profile" "$TMPDIR" > "$checks/$run_name-env.txt"
"$root/apps/desktop/sidecars/node/bin/node" scripts/agent-checks/evidence.mjs run \
    "$checks/plans/$scenario.json" "$checks/$run_name"
