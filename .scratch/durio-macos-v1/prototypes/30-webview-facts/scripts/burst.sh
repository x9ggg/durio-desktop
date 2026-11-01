#!/bin/zsh
set -u
DIR=$(cd "$(dirname "$0")/.." && pwd); cd "$DIR"
export PATH="$HOME/.cargo/bin:$PATH"
pnpm exec tauri build --debug 2>&1 | grep -E "^error|error TS|Finished|bundle at"
for d in /private/tmp/dwf-local-watch /Volumes/EXFATTEST/watch /Volumes/APFSTEST/watch; do rm -rf "$d"/*(DN); echo "$d cleaned: $(ls -A "$d" | wc -l | tr -d ' ')"; done
BURST=${BURST:-5000} WATCH_DIRS="/private/tmp/dwf-local-watch /Volumes/EXFATTEST/watch /Volumes/APFSTEST/watch" ./scripts/drive.sh "${RUN:-r15-burst5000}" "${PLAN:-out/plan-r15.json}" fs 2>&1 | grep -v "^info \[5\] watch.event\|^ok   \[2\]\|^ok   \[1\]\|^info \[0\] env\|^ok   \[3\]"
