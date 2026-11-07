#!/bin/sh
set -eu
evidence=/private/tmp/durio-p1-repair70-purpose-20261108.jwi5Ma
root=/Users/nineofour/.codex/worktrees/durio-p1-repair70-credential-purpose/Durio-desktop
cd "$root"
export PATH="$root/apps/desktop/sidecars/node/bin:$PATH"
export CARGO_TARGET_DIR=/Users/nineofour/.codex/worktrees/durio-p1-mutator-sweep/Durio-desktop/target/mutator-target
export CARGO_BUILD_JOBS=2 CARGO_INCREMENTAL=0 CARGO_NET_OFFLINE=true RUST_TEST_THREADS=4
TMPDIR=$(mktemp -d /tmp/d70g.XXXXXX)
export TMPDIR
export RUSTC_WORKSPACE_WRAPPER="$evidence/hook-rustc-audit.py"
export DURIO70_PURPOSE_RUSTC_AUDIT="$evidence/hook-rustc.jsonl"
mkdir "$evidence/llvm" "$evidence/v8"
export NODE_V8_COVERAGE="$evidence/v8"
export LLVM_PROFILE_FILE="$evidence/llvm/%m-%p.profraw"
{
  git rev-parse HEAD 'HEAD^{tree}'
  git status --short
  git write-tree
  printf 'CARGO_TARGET_DIR=%s\nTMPDIR=%s\n' "$CARGO_TARGET_DIR" "$TMPDIR"
  df -k "$CARGO_TARGET_DIR" | tail -1
  node --version
  rustc --version
  pnpm --version
} > "$evidence/ordinary-hook-input.txt"
set +e
git commit -F "$evidence/commit-message.txt" > "$evidence/ordinary-hook.stdout.txt" 2> "$evidence/ordinary-hook.stderr.txt"
code=$?
set -e
printf '%s\n' "$code" > "$evidence/ordinary-hook.exit"
exit "$code"
