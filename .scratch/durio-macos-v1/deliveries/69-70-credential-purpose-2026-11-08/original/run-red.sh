#!/bin/sh
set -eu
evidence=/private/tmp/durio-p1-repair70-purpose-20261108.jwi5Ma
root=/Users/nineofour/.codex/worktrees/durio-p1-repair70-credential-purpose/Durio-desktop
cd "$root"
export PATH="$root/apps/desktop/sidecars/node/bin:$PATH"
export CARGO_TARGET_DIR=/Users/nineofour/.codex/worktrees/durio-p1-mutator-sweep/Durio-desktop/target/mutator-target
export CARGO_BUILD_JOBS=2 CARGO_INCREMENTAL=0 CARGO_NET_OFFLINE=true RUST_TEST_THREADS=1
export TMPDIR="$evidence/tmp"
export RUSTC_WORKSPACE_WRAPPER="$evidence/rustc-audit.py"
export DURIO70_PURPOSE_RUSTC_AUDIT="$evidence/red-rustc.jsonl"
{
  git rev-parse HEAD 'HEAD^{tree}'
  git status --short
  printf 'CARGO_TARGET_DIR=%s\n' "$CARGO_TARGET_DIR"
  df -k "$CARGO_TARGET_DIR" | tail -1
  node --version
  rustc --version
  pnpm --version
} > "$evidence/red-environment.txt"
shasum -a 256 -c "$evidence/red-source-inputs.sha256"
pnpm --silent check:evidence run "$evidence/red-plan.json" "$evidence/01-red"
