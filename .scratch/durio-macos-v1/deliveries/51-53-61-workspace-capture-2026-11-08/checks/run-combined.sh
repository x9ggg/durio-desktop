#!/bin/sh
set -eu
out=$(cd "$(dirname "$0")" && pwd -P)
root=$(git rev-parse --show-toplevel)
test "$PWD" = "$root"
test "$(git rev-parse HEAD)" = "$(sed -n 's/^base=//p' "$out/combined-freeze.txt")"
test "$(git rev-parse 'HEAD^{tree}')" = "$(sed -n 's/^baseTree=//p' "$out/combined-freeze.txt")"
test "$(git write-tree)" = "$(sed -n 's/^stagedTree=//p' "$out/combined-freeze.txt")"
test "$(git config --get core.hooksPath)" = .githooks
git diff --quiet
git diff --cached --check
export PATH="$root/apps/desktop/sidecars/node/bin:$PATH"
export CARGO_TARGET_DIR=/Users/nineofour/.codex/worktrees/durio-p1-mutator-sweep/Durio-desktop/target/mutator-target
export CARGO_BUILD_JOBS=2 CARGO_INCREMENTAL=0 CARGO_NET_OFFLINE=true
export DURIO53_AUDIT_ROOT="$root"
TMPDIR=$(mktemp -d /tmp/d53g.XXXXXX)
export TMPDIR
case "$1" in
    green)
        test ! -e "$out/03-green"
        test ! -e "$out/green-rustc.jsonl"
        export RUSTC_WORKSPACE_WRAPPER="$out/capture-audit.sh" DURIO53_AUDIT_MODE=product
        export DURIO53_RUSTC_LOG="$out/green-rustc.jsonl" RUST_TEST_THREADS=1
        ;;
    hook)
        test ! -e "$out/normal-hook.exit"
        test ! -e "$out/normal-hook-rustc.jsonl"
        test -s "$out/green-binding.json"
        mkdir "$out/hook-llvm"
        export LLVM_PROFILE_FILE="$out/hook-llvm/%m-%p.profraw"
        export RUSTC_WORKSPACE_WRAPPER="$out/hook-audit.sh" DURIO53_AUDIT_MODE=coverage
        export DURIO53_RUSTC_LOG="$out/normal-hook-rustc.jsonl" RUST_TEST_THREADS=4
        ;;
    *)
        exit 2
        ;;
esac
{
  git rev-parse HEAD 'HEAD^{tree}'
  git status --short
  git write-tree
  printf 'CARGO_TARGET_DIR=%s\nTMPDIR=%s\n' "$CARGO_TARGET_DIR" "$TMPDIR"
  df -k "$CARGO_TARGET_DIR" | tail -1
  node --version
  rustc --version
  pnpm --version
  node -e 'import {verifyRuntimes} from "./scripts/tier-a/runtimeAssets.ts"; verifyRuntimes("apps/desktop/sidecars"); console.log("locked runtimes PASS");'
} > "$out/$1-environment.txt"
if test "$1" = green; then
    exec node scripts/agent-checks/evidence.mjs run "$out/green-plan.json" "$out/03-green"
fi
set +e
git -c commit.gpgSign=false commit -F "$out/commit-message.txt" > "$out/normal-hook.stdout.txt" 2> "$out/normal-hook.stderr.txt"
commit_rc=$?
set -e
printf '%s\n' "$commit_rc" > "$out/normal-hook.exit"
tail -10 "$out/normal-hook.stdout.txt"
tail -15 "$out/normal-hook.stderr.txt"
exit "$commit_rc"
