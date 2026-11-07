#!/bin/sh
set -eu
out=$(cd "$(dirname "$0")" && pwd -P)
root=$(git rev-parse --show-toplevel)
test "$PWD" = "$root"
test "$(git rev-parse HEAD)" = 6d8f9a1adbe089bcd8b172245ecfce961f8cce38
test "$(git rev-parse 'HEAD^{tree}')" = def438f586324b94b07b4553fc5ec9e2c49128d0
git diff --cached --quiet
test "$(git diff --binary | shasum -a 256 | awk '{print $1}')" = 5d8ec34a156ecf8656557f98752911485fb68333a883d8ef0755b407e6c6a0ee
test ! -e "$out/02-red"
test ! -e "$out/red-02-rustc.jsonl"
export PATH="$root/apps/desktop/sidecars/node/bin:$PATH"
export CARGO_TARGET_DIR=/Users/nineofour/.codex/worktrees/durio-p1-mutator-sweep/Durio-desktop/target/mutator-target
export CARGO_BUILD_JOBS=2 CARGO_INCREMENTAL=0 CARGO_NET_OFFLINE=true RUST_TEST_THREADS=1
export RUSTC_WORKSPACE_WRAPPER="$out/capture-audit.sh" DURIO53_AUDIT_MODE=product
export DURIO53_AUDIT_ROOT="$root" DURIO53_RUSTC_LOG="$out/red-02-rustc.jsonl"
TMPDIR=$(mktemp -d /tmp/d53r.XXXXXX)
export TMPDIR
{
  git rev-parse HEAD 'HEAD^{tree}'
  git status --short
  printf 'CARGO_TARGET_DIR=%s\nTMPDIR=%s\n' "$CARGO_TARGET_DIR" "$TMPDIR"
  df -k "$CARGO_TARGET_DIR" | tail -1
  node --version
  rustc --version
  pnpm --version
  node -e 'import {verifyRuntimes} from "./scripts/tier-a/runtimeAssets.ts"; verifyRuntimes("apps/desktop/sidecars"); console.log("locked runtimes PASS");'
} > "$out/red-02-environment.txt"
exec node scripts/agent-checks/evidence.mjs run "$out/red-plan.json" "$out/02-red"
