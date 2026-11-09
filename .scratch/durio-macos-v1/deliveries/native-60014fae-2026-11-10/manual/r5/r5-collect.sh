#!/bin/bash
# R5 offline collector: local commands only. Exits after 25 min or when $R5/STOP exists.
R5=/Users/nineofour/.codex/worktrees/durio-p1-native-60014fae/Durio-desktop/.scratch/durio-macos-v1/deliveries/native-60014fae-2026-11-10/manual/r5
OUT=$R5/offline; WIN=${1:?window id}
DA="$HOME/Library/Application Support/app.durio.desktop.dev"
TMP=$(mktemp -d /private/tmp/r5db.XXXXXX)
LOG=$OUT/collect.log
end=$(( $(date +%s) + 1500 )); i=0
echo "$(date -u +%FT%TZ) start pid=$$ win=$WIN" >> $LOG
while [ "$(date +%s)" -lt "$end" ] && [ ! -e "$R5/STOP" ]; do
  ts=$(date -u +%Y%m%dT%H%M%SZ)
  screencapture -x -o -l "$WIN" "$OUT/shot-$ts.png" 2>>$LOG || echo "$ts screencapture failed" >> $LOG
  cp "$DA/core.db" "$DA/core.db-wal" "$DA/core.db-shm" "$TMP/" 2>/dev/null
  q=$(sqlite3 "file:$TMP/core.db" "select (select count(*) from run),(select count(*) from model_request),(select count(*) from attempt); select r.id,r.status,coalesce(r.failure_stage,''),replace(substr(coalesce(r.status_detail,''),1,160),char(10),' '),coalesce(r.stop_requested_at,'') from run r order by accepted_at desc limit 1; select a.attempt_no,a.state,coalesce(a.http_status,''),coalesce(a.sent_at,''),coalesce(a.ended_at,''),replace(substr(coalesce(a.error,''),1,160),char(10),' ') from attempt a join model_request m on a.model_request_id=m.id order by a.recorded_at desc limit 3;" 2>&1 | tr '\n' ' ')
  echo "$ts db $q" >> $LOG
  if [ $((i % 5)) -eq 0 ] || [ $((i % 5)) -eq 3 ]; then :; fi
  if [ $(( (i*3) % 6 )) -eq 0 ]; then
    rt=$(route -n get default 2>&1 | awk '/interface|gateway/{printf "%s ", $0}')
    hc=$(curl -sS -m 3 -o /dev/null -w '%{http_code}' https://amr-link.open-design.ai/v1 2>&1 | tr '\n' ' ')
    echo "$ts net route=[$rt] curl=[$hc]" >> $LOG
  fi
  i=$((i+1)); sleep 3
done
echo "$(date -u +%FT%TZ) exit (stop=$( [ -e $R5/STOP ] && echo yes || echo no ))" >> $LOG
rm -rf "$TMP"
