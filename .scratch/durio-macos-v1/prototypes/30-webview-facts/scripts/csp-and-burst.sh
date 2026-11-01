#!/bin/zsh
set -u
DIR=$(cd "$(dirname "$0")/.." && pwd); cd "$DIR"
export PATH="$HOME/.cargo/bin:$PATH"
echo "### build with strict CSP (worker-src/child-src 'self' only)"
pnpm exec tauri build --debug --config out/csp-strict.json 2>&1 | grep -E "^error|error TS|Finished|bundle at"
./scripts/run-seq.sh out/plan-r13.json out/plan-r14.json
echo "### rebuild with the normal CSP"
pnpm exec tauri build --debug 2>&1 | grep -E "^error|error TS|Finished|bundle at"
for d in /private/tmp/dwf-local-watch /Volumes/EXFATTEST/watch /Volumes/APFSTEST/watch; do find "$d" -mindepth 1 -delete; done
BURST=5000 BURST_SETTLE=20 WATCH_DIRS="/private/tmp/dwf-local-watch /Volumes/EXFATTEST/watch /Volumes/APFSTEST/watch" ./scripts/drive.sh r15-burst5000 out/plan-r15.json fs 2>&1 | grep -v "^info \[5\] watch.event"
