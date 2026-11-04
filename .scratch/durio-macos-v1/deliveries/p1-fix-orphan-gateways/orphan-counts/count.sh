#!/bin/sh
# 本 worktree 路径下 PPID=1 的 `bin/node -e` 进程（假 Gateway 孤儿）计数与明细。
tmp=$(mktemp)
WT=/Users/nineofour/.codex/worktrees/durio-p1-fix-orphans/Durio-desktop/
echo "time: $(date '+%F %T')  label: $1"
ps -axww -o pid=,ppid=,etime=,rss=,command= | awk '$2==1' | grep 'bin/node -e' | grep -F "$WT" > "$tmp" || true
echo "count: $(wc -l < "$tmp" | tr -d ' ')"
cut -c1-160 "$tmp"
rm -f "$tmp"
