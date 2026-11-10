#!/bin/zsh
# 经 scripts/agent-checks/heavy.sh 构建冻结 A（frontend/gateway/stage(含 --verify)/bundle-a，--no-sign --no-binary-patching）。不构建 B（授权范围只含 A），不启动任何 App。
set -eu
umask 022
source "$HOME/.cargo/env"
F=/Users/nineofour/Durio-artifacts/2026-11-10/final-a38eaf6b
S=/Users/nineofour/Durio-desktop/.claude/worktrees/native-a38eaf6b/.scratch/durio-macos-v1/deliveries/p1-native-final-2026-11-09/scripts
cd $S
for x in a; do
  for st in frontend gateway stage bundle-a; do
    echo "$(date -u +%FT%TZ) $x $st start free=$(df -k / | tail -1 | awk '{print $4}')K"
    python3 -B pipeline.py $F/evidence/params-$x.json $st
    echo "$(date -u +%FT%TZ) $x $st done"
  done
done
echo ALL-OK
