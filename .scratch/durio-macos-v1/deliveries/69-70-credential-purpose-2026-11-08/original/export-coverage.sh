#!/bin/sh
set -eu
evidence=/private/tmp/durio-p1-repair70-purpose-20261108.jwi5Ma
root=/Users/nineofour/.codex/worktrees/durio-p1-repair70-credential-purpose/Durio-desktop
cd "$root"
profile_dir="$evidence/llvm"
binary="$evidence/ordinary-hook-test.bin"
jq -e '.argv | index("-Cinstrument-coverage") != null' "$evidence/ordinary-hook-binding.json" >/dev/null
binary_sha=$(jq -r .binary.sha256 "$evidence/ordinary-hook-binding.json")
printf '%s  %s\n' "$binary_sha" "$binary" | shasum -a 256 -c
llvm_bin="$(rustc --print sysroot)/lib/rustlib/aarch64-apple-darwin/bin"
set -- "$profile_dir"/*.profraw
test -f "$1"
shasum -a 256 "$@" > "$evidence/llvm-profiles.sha256"
"$llvm_bin/llvm-profdata" merge -sparse "$@" -o "$profile_dir/desktop.profdata"
shasum -a 256 "$profile_dir/desktop.profdata" > "$evidence/llvm-profdata.sha256"

metrics=$(mktemp -d /private/tmp/durio-70-metrics.XXXXXX)
mkdir "$metrics/coverage"
set -- apps/desktop/src-tauri/src/model_service.rs apps/desktop/src-tauri/src/model_settings.rs \
  apps/desktop/src-tauri/src/relay.rs apps/desktop/src-tauri/src/redact.rs \
  apps/desktop/src-tauri/src/store/model_settings.rs apps/desktop/src-tauri/src/host.rs \
  apps/desktop/src-tauri/src/run_manager.rs
"$llvm_bin/llvm-cov" export --format=lcov --instr-profile="$profile_dir/desktop.profdata" "$binary" \
  --sources "$root/$1" "$root/$2" "$root/$3" "$root/$4" "$root/$5" "$root/$6" "$root/$7" > "$evidence/changed-rust.lcov.info"
test -s "$evidence/changed-rust.lcov.info"
shasum -a 256 "$@" > "$evidence/coverage-sources.sha256"
for source_file in "$@"; do
  mkdir -p "$metrics/$(dirname "$source_file")"
  cp "$source_file" "$metrics/$source_file"
done
cp apps/desktop/src-tauri/Cargo.toml "$metrics/apps/desktop/src-tauri/"
(cd "$metrics" && shasum -a 256 --status -c "$evidence/coverage-sources.sha256")
cp "$evidence/changed-rust.lcov.info" "$metrics/coverage/lcov.info"
crapper --root "$metrics" --use-existing-coverage "$@" > "$evidence/quality-crapper.txt"
cp "$metrics/.metrics/crap.edn" "$evidence/quality-crap.edn"
dryer --root "$metrics" --threshold 0.8 "$@" > "$evidence/quality-dryer.txt"
shasum -a 256 --status -c "$evidence/coverage-sources.sha256"
