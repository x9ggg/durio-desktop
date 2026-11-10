#!/bin/bash
# SecurityAgent watch: pgrep -x SecurityAgent every 0.5 s; logs only hits. Stops when $STOPF exists.
OUT=${1:?log}; STOPF=${2:?stopfile}
echo "watch start $(date -u +%FT%TZ) (pgrep -x SecurityAgent every 0.5s; only hits are logged)" >> "$OUT"
while [ ! -e "$STOPF" ]; do
  p=$(pgrep -x SecurityAgent) && echo "$(date -u +%FT%TZ) SecurityAgent $p" >> "$OUT"
  sleep 0.5
done
echo "$(date -u +%FT%TZ) watch stopped by executor" >> "$OUT"
