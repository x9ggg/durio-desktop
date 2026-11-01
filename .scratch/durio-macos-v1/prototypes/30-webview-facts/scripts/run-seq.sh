#!/bin/zsh
# run-seq.sh plan.json... — drives each plan in order (no fs events), one app instance at a time.
set -u
DIR=$(cd "$(dirname "$0")/.." && pwd)
for p in "$@"; do
  run=$(python3 -c "import json,sys;print(json.load(open(sys.argv[1]))['run'])" "$p")
  echo "##### $run"
  "$DIR/scripts/drive.sh" "$run" "$p" none 2>&1 | grep -v "^info \[5\] watch.event" 
done
