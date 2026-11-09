#!/bin/bash
# 由用户本人运行：按凭证值统计各位置的命中文件数，只输出计数，不输出值。
# 读取钥匙串会弹出授权框（终端不在条目 ACL 中），请选「允许」（不要选「始终允许」）。
set -u
v=$(security find-generic-password -s app.durio.desktop.dev.model-service -a opendesign-p1 -w) || { echo "读取失败"; exit 1; }
for t in "$HOME/Library/Application Support/app.durio.desktop.dev" "$HOME/Library/Caches/app.durio.desktop.dev" \
         "$HOME/Durio-artifacts/2026-11-09/76-ws-final" "$HOME/Durio-artifacts/2026-11-09/76-final-data-before" \
         "/Users/nineofour/.codex/worktrees/durio-p1-r3-signing/Durio-desktop/.scratch/durio-macos-v1/deliveries/76-final-2026-11-09"; do
  n=$(grep -r -a -l -F -- "$v" "$t" 2>/dev/null | wc -l | tr -d ' ')
  echo "$t : $n"
done
unset v
