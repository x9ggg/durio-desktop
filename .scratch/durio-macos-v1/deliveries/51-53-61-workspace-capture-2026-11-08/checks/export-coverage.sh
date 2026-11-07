#!/bin/sh
set -eu
out=$(cd "$(dirname "$0")" && pwd -P)
root=$(git rev-parse --show-toplevel)
test "$PWD" = "$root"
test "$(git rev-parse HEAD)" = "$(jq -r .head "$out/normal-hook-binding.json")"
test -z "$(git status --porcelain=v1)"
test ! -e "$out/changed-rust.lcov.info"
binary="$out/normal-hook-test.bin"
printf '%s  %s\n' "$(jq -r .desktopCopy.sha256 "$out/normal-hook-binding.json")" "$binary" | shasum -a 256 -c
llvm_bin="$(rustc --print sysroot)/lib/rustlib/aarch64-apple-darwin/bin"
set -- "$out"/hook-llvm/*.profraw
test -f "$1"
shasum -a 256 "$@" > "$out/llvm-profiles.sha256"
"$llvm_bin/llvm-profdata" merge -sparse "$@" -o "$out/hook-llvm/desktop.profdata"
shasum -a 256 "$out/hook-llvm/desktop.profdata" > "$out/llvm-profdata.sha256"
metrics=$(mktemp -d /private/tmp/durio-53-metrics.XXXXXX)
mkdir "$metrics/coverage"
set -- apps/desktop/src-tauri/src/write_lease.rs apps/desktop/src-tauri/src/workspace.rs \
  apps/desktop/src-tauri/src/editor.rs apps/desktop/src-tauri/src/project_files.rs \
  apps/desktop/src-tauri/src/host.rs apps/desktop/src-tauri/src/run_manager.rs \
  apps/desktop/src-tauri/src/run_manager/files/write.rs
"$llvm_bin/llvm-cov" export --format=lcov --instr-profile="$out/hook-llvm/desktop.profdata" "$binary" \
  --sources "$root/$1" "$root/$2" "$root/$3" "$root/$4" "$root/$5" "$root/$6" "$root/$7" > "$out/changed-rust.lcov.info"
test -s "$out/changed-rust.lcov.info"
shasum -a 256 "$@" > "$out/coverage-sources.sha256"
for source_file in "$@"; do
  mkdir -p "$metrics/$(dirname "$source_file")"
  cp "$source_file" "$metrics/$source_file"
done
cp apps/desktop/src-tauri/Cargo.toml "$metrics/apps/desktop/src-tauri/"
(cd "$metrics" && shasum -a 256 --status -c "$out/coverage-sources.sha256")
cp "$out/changed-rust.lcov.info" "$metrics/coverage/lcov.info"
crapper --root "$metrics" --use-existing-coverage "$@" > "$out/quality-crapper.txt"
cp "$metrics/.metrics/crap.edn" "$out/quality-crap.edn"
dryer --root "$metrics" --threshold 0.8 "$@" > "$out/quality-dryer.txt"
shasum -a 256 --status -c "$out/coverage-sources.sha256"
