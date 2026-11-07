#!/bin/sh
# Run only with the coordinated shared target window. Restore the one measured source byte-for-byte.
set -eu
root51=$1
src51=apps/desktop/src-tauri/src/store/buffers.rs
py51=/Users/nineofour/.local/share/uv/tools/mutator/bin/python
sh "$root51/run-window.sh" "$root51/rust-mutation-base.plan.json" "$root51/checks/rust-mutation-baseline-1"
backup51="$(mktemp -d /private/tmp/d51-mut.XXXXXX)/buffers.rs"
cp "$src51" "$backup51"
trap 'cp "$backup51" "$src51"' 0
"$py51" "$root51/apply-site.py" "$src51" discard_current_draft '!=' '==' "$root51/checks/rust-mutation-cas-site.json"
sh "$root51/run-window.sh" "$root51/rust-mutation-cas.plan.json" "$root51/checks/rust-mutation-cas-1"
cp "$backup51" "$src51"
cmp "$backup51" "$src51"
trap - 0
pnpm check:evidence compare "$root51/rust-mutation-comparison.json" "$root51/checks/rust-mutation-cas-result.json"
