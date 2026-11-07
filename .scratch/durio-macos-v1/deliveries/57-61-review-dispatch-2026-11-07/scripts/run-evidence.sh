#!/bin/sh
set -eu

# Use only during this branch's exclusive shared-target lease.
scenario=$1
case "$scenario" in
  red|green|mutant-final-guard|mutant-inherited-object) ;;
  *) exit 2 ;;
esac
receipt_name=${2:-$scenario}
case "$receipt_name" in
  ''|*[!a-zA-Z0-9-]*) exit 2 ;;
esac

delivery=$(cd "$(dirname "$0")/.." && pwd -P)
root=$(git rev-parse --show-toplevel)
cd "$root"
target=/Users/nineofour/.codex/worktrees/durio-p1-mutator-sweep/Durio-desktop/target/mutator-target
export CARGO_TARGET_DIR="$target"
export CARGO_INCREMENTAL=0
export CARGO_BUILD_JOBS=4
export RUSTC_WORKSPACE_WRAPPER="$delivery/scripts/coverage-rustc.sh"
export DURIO57_AUDIT_ROOT="$root"
export DURIO57_RUSTC_LOG="$delivery/raw/$receipt_name-rustc.jsonl"
export PATH="$root/apps/desktop/sidecars/node/bin:/opt/homebrew/bin:$PATH"
unset DURIO_TEST_SUPERVISOR
export NODE_DISABLE_COMPILE_CACHE=1

[ -x "$root/apps/desktop/sidecars/node/bin/node" ]
[ ! -e "$delivery/raw/$receipt_name" ]
[ ! -e "$DURIO57_RUSTC_LOG" ]
free_bytes=$(/opt/homebrew/bin/python3 -c 'import os,sys; s=os.statvfs(sys.argv[1]); print(s.f_bavail*s.f_frsize)' "$target")
[ "$free_bytes" -ge 4294967296 ] || { echo "available bytes $free_bytes < 4 GiB" >&2; exit 3; }
TMPDIR=$(mktemp -d /private/tmp/d57.XXXXXX)
export TMPDIR
trap 'rmdir "$TMPDIR" || :' EXIT
profile="$root/target/coverage/57-61-$receipt_name"
mkdir -p "$root/target/coverage"
mkdir "$profile"
export LLVM_PROFILE_FILE="$profile/%m-%p.profraw"
printf 'head=%s\nfreeBytes=%s\ntarget=%s\nwrapper=%s\nprofile=%s\ntmp=%s\n' \
  "$(git rev-parse HEAD)" "$free_bytes" "$CARGO_TARGET_DIR" "$RUSTC_WORKSPACE_WRAPPER" "$profile" "$TMPDIR" \
  > "$delivery/raw/$receipt_name-env.txt"

run_exit=0
pnpm --silent check:evidence run "$delivery/plans/$scenario.json" "$delivery/raw/$receipt_name" || run_exit=$?
exit "$run_exit"
