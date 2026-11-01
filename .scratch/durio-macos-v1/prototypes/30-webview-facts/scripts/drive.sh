#!/bin/zsh
# drive.sh <run-name> <plan.json> [fs|none] — launches the bundled app through LaunchServices, waits for the
# automatic probes, optionally generates file events on $WATCH_DIRS, quits the app and summarises the run.
set -u
DIR=$(cd "$(dirname "$0")/.." && pwd)
APP="$DIR/src-tauri/target/debug/bundle/macos/DurioWebViewFacts.app"
RUN=$1; PLAN=$2; EVENTS=${3:-none}; KEEP=${KEEP:-0}
mkdir -p "$DIR/out/runs"
cp "$PLAN" "$DIR/out/plan.json"
: > "$DIR/out/report.jsonl"
open -n "$APP" || { echo "open failed"; exit 1; }
for i in {1..150}; do
  grep -q '"probe":"auto.done"\|"probe":"auto.skipped"' "$DIR/out/report.jsonl" 2>/dev/null && break
  sleep 1
done
echo "auto phase finished after ~${i}s"
if [ "$EVENTS" = "fs" ]; then
  for d in ${=WATCH_DIRS}; do
    echo "events in $d"
    echo a > "$d/f1.txt"; sleep 0.5
    echo b >> "$d/f1.txt"; sleep 0.5
    mkdir -p "$d/sub"; echo c > "$d/sub/f2.txt"; sleep 0.5
    mv "$d/f1.txt" "$d/f1-renamed.txt"; sleep 0.5
    rm "$d/f1-renamed.txt"; sleep 0.5
    touch "$d/sub/f2.txt"; sleep 0.5
  done
  sleep 3
  for d in ${=WATCH_DIRS}; do
    mkdir -p "$d/burst"
    for i in {1..${BURST:-500}}; do echo $i > "$d/burst/$i.txt"; done
    echo "burst of ${BURST:-500} written in $d"
  done
  for i in {1..${SUMMARY_WAIT:-240}}; do
    grep -q '"probe":"watch.summary.done"' "$DIR/out/report.jsonl" 2>/dev/null && break
    sleep 1
  done
  echo "summary wait ended after ~${i}s"
  sleep ${BURST_SETTLE:-2}
fi
if [ "$KEEP" != 1 ]; then
  osascript -e 'tell application id "com.durio.webviewfacts.throwaway" to quit' >/dev/null 2>&1
  sleep 2
  pgrep -f "DurioWebViewFacts.app/Contents/MacOS" >/dev/null && pkill -f "DurioWebViewFacts.app/Contents/MacOS"
  sleep 1
fi
cp "$DIR/out/report.jsonl" "$DIR/out/runs/$RUN.jsonl"
echo "=== summary $RUN ==="
node "$DIR/scripts/summarize.mjs" "$DIR/out/runs/$RUN.jsonl"
