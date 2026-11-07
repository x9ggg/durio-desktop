#!/bin/sh
set -eu
archive=.scratch/durio-macos-v1/deliveries/74-tier-a-development-build/host-and-assets-20261107
check="$PWD/$archive/blocked-startup-20261108"
coverage="$check/coverage"
hook="$check/normal-hook-2"
profile_dir=$(sed -n 's/^profileDir=//p' "$hook/environment.txt")
product_test=$(jq -r '.desktopTest.path' "$hook/binding.json")
product_sha=$(jq -r '.desktopTest.sha256' "$hook/binding.json")
llvm_bin="$(rustc --print sysroot)/lib/rustlib/aarch64-apple-darwin/bin"
metrics=$(mktemp -d /private/tmp/d74unit.XXXXXX)
printf '%s  %s\n' "$product_sha" "$product_test" | shasum -a 256 -c
jq -s -e --arg test "$product_test" '[.[] | select(.instrumentationFlags == ["-C", "instrument-coverage"]) | select(.crate == "durio_desktop" and (.binaries | has($test)))] | length == 1' "$hook/rustc.jsonl"
jq -s -e '[.[] | select(.crate != "durio_desktop" and .instrumentationFlags != [])] | length == 0' "$hook/rustc.jsonl"
set -- "$profile_dir"/*.profraw
[ -f "$1" ]
shasum -a 256 "$@" > "$coverage/profraw.sha256"
"$llvm_bin/llvm-profdata" merge -sparse "$@" -o "$profile_dir/desktop.profdata" > "$coverage/merge.stdout.txt" 2> "$coverage/merge.stderr.txt"
shasum -a 256 "$profile_dir/desktop.profdata" > "$coverage/profdata.sha256"
set -- apps/desktop/src-tauri/src/main.rs apps/desktop/src-tauri/src/diagnostics.rs apps/desktop/src-tauri/src/diagnostics/export.rs apps/desktop/src-tauri/src/instance.rs
shasum -a 256 "$@" > "$coverage/input.sha256"
for source_file in "$@"; do
  mkdir -p "$metrics/$(dirname "$source_file")"
  cp "$source_file" "$metrics/$source_file"
done
cp apps/desktop/src-tauri/Cargo.toml "$metrics/apps/desktop/src-tauri/"
(cd "$metrics" && shasum -a 256 --status -c "$coverage/input.sha256")
"$llvm_bin/llvm-cov" export --format=lcov --instr-profile="$profile_dir/desktop.profdata" "$product_test" --sources "$PWD/$1" "$PWD/$2" "$PWD/$3" "$PWD/$4" > "$coverage/desktop.lcov.info" 2> "$coverage/export.stderr.txt"
[ -s "$coverage/desktop.lcov.info" ]
mkdir "$metrics/coverage"
cp "$coverage/desktop.lcov.info" "$metrics/coverage/lcov.info"
crapper --root "$metrics" --use-existing-coverage "$@" > "$coverage/crapper.stdout.txt" 2> "$coverage/crapper.stderr.txt"
dryer --root "$metrics" --threshold 0.8 --edn "$@" > "$coverage/dryer.stdout.txt" 2> "$coverage/dryer.stderr.txt"
cp "$metrics/.metrics/crap.edn" "$metrics/.metrics/dry.edn" "$coverage/"
shasum -a 256 --status -c "$coverage/input.sha256"
