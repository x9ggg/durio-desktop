#!/bin/bash
# 由用户本人运行：按凭证值统计各位置命中的文件数，只输出计数，不输出值。
# 读取钥匙串时会弹授权框（终端不在条目 ACL 中），请选「允许」（不要选「始终允许」）。
# 与执行者原稿相比，唯一改动是用 -f 从进程替换读模式，避免值出现在 grep 的命令行参数（ps 可见）中。
set -u
v=$(security find-generic-password -s app.durio.desktop.dev.model-service -a opendesign-p1 -w) || { echo "读取失败"; exit 1; }
for t in "$HOME/Library/Application Support/app.durio.desktop.dev" "$HOME/Library/Caches/app.durio.desktop.dev" \
         "$HOME/Durio-artifacts/2026-11-09/76-ws" "$HOME/Durio-artifacts/2026-11-09/76-ws-final" "$HOME/Durio-artifacts/2026-11-09/76-data-before" "$HOME/Durio-artifacts/2026-11-09/76-final-data-before" \
         "/Users/nineofour/.codex/worktrees/durio-p1-r3-signing/Durio-desktop/.scratch/durio-macos-v1/deliveries/76-final-2026-11-09" \
         "/Users/nineofour/.codex/worktrees/durio-p1-r3-signing/Durio-desktop/.scratch/durio-macos-v1/deliveries/76-run-2026-11-09"; do
  n=$(grep -r -a -l -F -f <(printf '%s\n' "$v") -- "$t" 2>/dev/null | wc -l | tr -d ' ')
  echo "$t : $n"
done
unset v
