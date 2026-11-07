#!/bin/sh
set -eu

# Run from the worktree that produced this ordinary hook.
checks=$(cd "$(dirname "$0")" && pwd -P)
profiles=$1
v8=$2
c8=$3
root=$(pwd -P)
binary=$(jq -r '.testExecutable.path' "$checks/ordinary-hook-3-binding.json")
binary_sha=$(jq -r '.testExecutable.sha256' "$checks/ordinary-hook-3-binding.json")
printf '%s  %s\n' "$binary_sha" "$binary" | shasum -a 256 -c
jq -e '.testExecutable.instrumentationFlags == ["-C", "instrument-coverage"]' "$checks/ordinary-hook-3-binding.json" >/dev/null

llvm_bin="$(rustc --print sysroot)/lib/rustlib/aarch64-apple-darwin/bin"
set -- "$profiles"/*.profraw
test -f "$1"
shasum -a 256 "$@" > "$checks/llvm-profiles.sha256"
"$llvm_bin/llvm-profdata" merge -sparse "$@" -o "$profiles/desktop.profdata"
shasum -a 256 "$profiles/desktop.profdata" > "$checks/llvm-profdata.sha256"

metrics=$(mktemp -d /private/tmp/d75-metrics.XXXXXX)
mkdir "$metrics/coverage"
set -- apps/desktop/src-tauri/src/prices.rs apps/desktop/src-tauri/src/store/prices.rs \
  apps/desktop/src-tauri/src/store/runs.rs
"$llvm_bin/llvm-cov" export --format=lcov --instr-profile="$profiles/desktop.profdata" "$binary" \
  --sources "$root/$1" "$root/$2" "$root/$3" > "$checks/pricing-rust.lcov.info"
test -s "$checks/pricing-rust.lcov.info"

cost=apps/desktop/src/costView.ts
rg -l -0 -F "\"url\":\"file://$root/$cost\"" "$v8" | xargs -0 shasum -a 256 > "$checks/v8-cost-profiles.sha256"
test -s "$checks/v8-cost-profiles.sha256"
apps/desktop/sidecars/node/bin/node "$c8" report --temp-directory "$v8" --reports-dir "$metrics/v8" \
  --reporter lcovonly --extension .ts --include "$cost"
cp "$metrics/v8/lcov.info" "$checks/pricing-cost.lcov.info"
rg -q '^SF:.*costView\.ts$' "$checks/pricing-cost.lcov.info"

set -- "$@" "$cost"
shasum -a 256 "$@" > "$checks/coverage-sources.sha256"
for source_file in "$@"; do
  mkdir -p "$metrics/$(dirname "$source_file")"
  cp "$source_file" "$metrics/$source_file"
done
cp apps/desktop/src-tauri/Cargo.toml "$metrics/apps/desktop/src-tauri/"
(cd "$metrics" && shasum -a 256 --status -c "$checks/coverage-sources.sha256")
cat "$checks/pricing-rust.lcov.info" "$checks/pricing-cost.lcov.info" > "$metrics/coverage/lcov.info"
crapper --root "$metrics" --use-existing-coverage "$@" > "$checks/quality-crapper.txt"
cp "$metrics/.metrics/crap.edn" "$checks/quality-crap.edn"
shasum -a 256 --status -c "$checks/coverage-sources.sha256"
