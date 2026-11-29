#!/bin/sh
# One heavy command at a time across every worktree of this repository: Rust builds and tests,
# `pnpm check`, product commits, native acceptance, dense mutation runs. Usage: heavy.sh <command...>
set -eu
lock="$(git rev-parse --path-format=absolute --git-common-dir)/durio-heavy.lock"
# A target shared between trees lets one tree's artifacts answer for another's; each tree builds in its own.
unset CARGO_TARGET_DIR
export CARGO_INCREMENTAL=0
if [ "${DURIO_HEAVY_LOCK:-}" = "$lock" ]; then
  exec "$@"
fi
export DURIO_HEAVY_LOCK="$lock"
exec lockf -k "$lock" "$@"
