#!/bin/bash
# 释放共享 mutator-target 中旧构建遗留的调试信息目标文件：macOS 调试构建为 split-debuginfo=unpacked，
# 每次（变异体）链接都在 deps/ 留下一组 *.rcgu.o，只供旧二进制的符号化使用，不参与 cargo 指纹与增量复用。
# 只删「单链接（不与 incremental/ 共享）且 60 分钟前写入」的；记录到 checks/disk.log。
D=/Users/nineofour/.codex/worktrees/durio-p1-mutator-sweep/Durio-desktop/target/mutator-target/debug/deps
log="$(dirname "$0")/../checks/disk.log"
before=$(df -k / | awk 'NR==2 {print $4}')
n=$(find "$D" -name '*.rcgu.o' -links 1 -mmin +60 -print -delete | wc -l | tr -d ' ')
after=$(df -k / | awk 'NR==2 {print $4}')
echo "$(date '+%F %T') prune-objs：删除 $n 个单链接、60 分钟前的 *.rcgu.o；可用 $((before/1048576)) → $((after/1048576)) GiB" >> "$log"
tail -1 "$log"
