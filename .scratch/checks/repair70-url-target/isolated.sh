#!/bin/zsh
set -u
cd /Users/nineofour/.codex/worktrees/durio-p1-repair70-url-target/Durio-desktop
source ~/.cargo/env
umask 022
export CARGO_TARGET_DIR=$PWD/target CARGO_BUILD_JOBS=2
L=/Users/nineofour/Documents/Durio-handoffs/2026-11-09/heavy.lock
C=.scratch/checks/repair70-url-target
F=apps/desktop/src-tauri/src/model_service.rs
SP=/private/tmp/claude-501/-Users-nineofour-Durio-desktop/1cabc645-66c7-49f5-a862-52882a63680b/scratchpad
ev() { lockf $L pnpm -s check:evidence run $1 $2 2>&1 | tail -1; }
git apply -R $C/impl.patch && ev $C/red-plan.json $C/07-red-isolated
git apply $C/impl.patch && ev $C/green-plan.json $C/08-green-isolated
cp $F $SP/ms.orig
sed -i '' 's|^    url.set_path(&path);$|    let _ = \&path;|' $F && ev $C/mutant-plan.json $C/quality/manual-mutant-1-isolated
cp $SP/ms.orig $F
sed -i '' 's|url.as_str().trim_end_matches(./.))|url.as_str())|' $F && ev $C/mutant-plan.json $C/quality/manual-mutant-2-isolated
cp $SP/ms.orig $F
git diff --quiet && echo worktree-matches-index
df -h / | tail -1
echo ALLDONE
