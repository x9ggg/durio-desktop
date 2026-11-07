#!/bin/sh
set -eu
out=$(cd "$(dirname "$0")" && pwd -P)
root=$(pwd -P)
binary=$1
profiles="$out/hook-final-llvm"
v8="$out/hook-final-v8"
llvm_bin="$(rustc --print sysroot)/lib/rustlib/aarch64-apple-darwin/bin"
set -- "$profiles"/*.profraw
test -f "$1"
shasum -a 256 "$@" > "$out/llvm-profiles.sha256"
"$llvm_bin/llvm-profdata" merge -sparse "$@" -o "$profiles/desktop.profdata"
shasum -a 256 "$profiles/desktop.profdata" > "$out/llvm-profdata.sha256"
set -- apps/desktop/src-tauri/src/buffers.rs apps/desktop/src-tauri/src/buffers/live.rs \
  apps/desktop/src-tauri/src/editor.rs apps/desktop/src-tauri/src/run_manager/files/write.rs \
  apps/desktop/src-tauri/src/main.rs
"$llvm_bin/llvm-cov" export --format=lcov --instr-profile="$profiles/desktop.profdata" "$binary" \
  --sources "$root/$1" "$root/$2" "$root/$3" "$root/$4" "$root/$5" > "$out/editor-rust.lcov.info"
test -s "$out/editor-rust.lcov.info"
metrics=$(mktemp -d "$out/coverage-view.XXXXXX")
mkdir "$metrics/coverage"
editor=apps/desktop/src/editorView.ts
rg -l -0 -F "\"url\":\"file://$root/$editor\"" "$v8" | xargs -0 shasum -a 256 > "$out/v8-editor-profiles.sha256"
test -s "$out/v8-editor-profiles.sha256"
apps/desktop/sidecars/node/bin/node /Users/nineofour/.npm/_npx/ce601f5be3f19082/node_modules/c8/bin/c8.js \
  report --temp-directory "$v8" --reports-dir "$metrics/v8" --reporter lcovonly --extension .ts --include "$editor"
cp "$metrics/v8/lcov.info" "$out/editor-ts.lcov.info"
rg -q '^SF:.*editorView\.ts$' "$out/editor-ts.lcov.info"
set -- "$@" "$editor"
shasum -a 256 "$@" > "$out/coverage-sources.sha256"
for source_file in "$@"; do
  mkdir -p "$metrics/$(dirname "$source_file")"
  cp "$source_file" "$metrics/$source_file"
done
cp apps/desktop/src-tauri/Cargo.toml "$metrics/apps/desktop/src-tauri/"
(cd "$metrics" && shasum -a 256 --status -c "$out/coverage-sources.sha256")
cat "$out/editor-rust.lcov.info" "$out/editor-ts.lcov.info" > "$metrics/coverage/lcov.info"
crapper --root "$metrics" --use-existing-coverage "$@" > "$out/quality-crapper.txt"
cp "$metrics/.metrics/crap.edn" "$out/quality-crap.edn"
shasum -a 256 --status -c "$out/coverage-sources.sha256"
