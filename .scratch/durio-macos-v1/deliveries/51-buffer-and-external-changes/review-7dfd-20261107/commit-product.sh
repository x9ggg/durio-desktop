#!/bin/sh
# 普通 git commit；完整 pnpm check 由仓库 hook 执行，不包 evidence runner。
set -eu
out51=$1
mkdir "$out51"
target51=/Users/nineofour/.codex/worktrees/durio-p1-mutator-sweep/Durio-desktop/target/mutator-target
tmp51="$(mktemp -d /private/tmp/d51hook.XXXXXX)"
check_idle() {
    /usr/sbin/lsof -nP -Fpcfn 2> "$out51/lsof-$1.stderr.txt" |
        awk -v shared="$target51" -v tmp="$tmp51" 'index($0,"n" shared)==1 || index($0,"n" tmp)==1 { print }' > "$out51/lsof-$1.txt"
    ps -axo pid,ppid,lstart,comm | awk '$NF ~ "(^|/)(cargo|rustc|clippy-driver|durio-desktop[^/]*|durio-supervisor)$" {print}' > "$out51/process-$1.txt"
    test ! -s "$out51/lsof-$1.txt"
    test ! -s "$out51/lsof-$1.stderr.txt"
    test ! -s "$out51/process-$1.txt"
}
df -k "$target51" > "$out51/free-before.txt"
awk 'NR==2{ exit !($4>=4194304) }' "$out51/free-before.txt"
check_idle before
test "$(git config --get core.hooksPath)" = .githooks
git diff --cached --check
git diff --quiet
git write-tree > "$out51/index-tree.txt"
git rev-parse HEAD > "$out51/parent.txt"
git diff --cached --name-status > "$out51/index-paths.txt"
cat > "$out51/message.txt" <<'MESSAGE'
fix(buffers): gate live edits and commit quit discards safely

Ask the editor about current dirty buffers before coordinated writes,
including edits that have not reached the recovery store yet.

Keep existing drafts while quit can be canceled. Bind final discards to
persisted revisions and commit them with proof of the orderly exit.

Validated with real Pi writes, Restore, CoreStore recovery, Host quit
orders, targeted mutation checks, and the normal repository hook.
MESSAGE
cat > "$out51/environment.txt" <<ENV
CARGO_TARGET_DIR=$target51
TMPDIR=$tmp51
CARGO_BUILD_JOBS=2
CARGO_INCREMENTAL=0
CARGO_NET_OFFLINE=true
NODE_DISABLE_COMPILE_CACHE=1
RUST_TEST_THREADS=4
ENV
commit51=0
env TMPDIR="$tmp51" CARGO_TARGET_DIR="$target51" CARGO_BUILD_JOBS=2 CARGO_INCREMENTAL=0 \
    CARGO_NET_OFFLINE=true NODE_DISABLE_COMPILE_CACHE=1 RUST_TEST_THREADS=4 \
    git commit -F "$out51/message.txt" > "$out51/stdout.txt" 2> "$out51/stderr.txt" || commit51=$?
printf '%s\n' "$commit51" > "$out51/exit.txt"
git rev-parse HEAD 'HEAD^{tree}' > "$out51/identity-after.txt"
git status --short --branch > "$out51/status-after.txt"
df -k "$target51" > "$out51/free-after.txt"
check_idle after
exit "$commit51"
