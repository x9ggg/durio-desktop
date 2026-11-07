#!/bin/sh
# 单一 root Rust 窗口。计划必须在运行前审阅；此脚本不用于 commit hook。
set -eu
if [ "$#" -ne 2 ]; then
    printf 'usage: %s PLAN OUT\n' "$0" >&2
    exit 64
fi
plan51=$1
out51=$2
shared51=/Users/nineofour/.codex/worktrees/durio-p1-mutator-sweep/Durio-desktop/target/mutator-target
guard51="$out51-window"
mkdir "$guard51"
scratch51="$(mktemp -d /private/tmp/d51r.XXXXXX)"
printf '%s\n' "$scratch51" > "$guard51/tmpdir.txt"
snapshot51() {
    df -k "$shared51" > "$guard51/free-$1.txt"
    /usr/sbin/lsof -nP -Fpcfn 2> "$guard51/lsof-$1.stderr.txt" |
        awk -v path="$shared51" -v tmp="$scratch51" 'substr($0,1,1)=="p"{p=$0} substr($0,1,1)=="c"{c=$0} index($0,"n" path)==1 || index($0,"n" tmp)==1{print p,c,$0}' > "$guard51/lsof-$1.txt"
    ps -axo pid,ppid,lstart,comm | awk '$NF ~ "(^|/)(cargo|rustc|clippy-driver|durio-desktop[^/]*|durio-supervisor)$" {print}' > "$guard51/process-$1.txt"
}
snapshot51 before
awk 'NR==2{ exit !($4>=4194304) }' "$guard51/free-before.txt"
test ! -s "$guard51/lsof-before.stderr.txt"
test ! -s "$guard51/lsof-before.txt"
test ! -s "$guard51/process-before.txt"
git status --short --branch > "$guard51/git-before.txt"
run51=0
env TMPDIR="$scratch51" CARGO_TARGET_DIR="$shared51" CARGO_INCREMENTAL=0 CARGO_BUILD_JOBS=2 \
    pnpm check:evidence run "$plan51" "$out51" || run51=$?
snapshot51 after
test ! -s "$guard51/lsof-after.stderr.txt"
test ! -s "$guard51/lsof-after.txt"
test ! -s "$guard51/process-after.txt"
exit "$run51"
