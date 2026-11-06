#!/bin/bash
# 票 76 证据哈希汇总（草稿，起草时未运行）。
# 对证据目录下全部普通文件按相对路径排序计算 SHA-256，写入尚不存在的输出文件。
# 只读输入；不访问网络、钥匙串或应用；不覆盖已有输出。
# 任一枚举、排序或哈希失败均不发布清单；退出时清理本次独占临时文件。
# 用法：evidence-digest.sh <证据目录> <尚不存在的输出文件（应位于证据目录之外，或由清单自动排除）>
set -euo pipefail
evidence_dir=${1:?缺少证据目录}
out_file=${2:?缺少输出文件}
if [ -e "$out_file" ] || [ -L "$out_file" ]; then
  echo "输出文件已存在，不覆盖：$out_file" >&2
  exit 2
fi
out_dir="$(cd "$(dirname "$out_file")" && pwd -P)"
out_abs="$out_dir/$(basename "$out_file")"
tmp="$(mktemp "$out_dir/.durio-evidence-digest.XXXXXX")"
trap 'rm -f "$tmp"' EXIT
(
  cd "$evidence_dir"
  evidence_abs="$(pwd -P)"
  echo "# root: $(pwd)"
  echo "# generated_at: $(date -u +%Y-%m-%dT%H:%M:%SZ)"
  find . -type f -print0 | sort -z | while IFS= read -r -d '' file; do
    file_abs="$evidence_abs/${file#./}"
    if [ "$file_abs" != "$out_abs" ] && [ "$file_abs" != "$tmp" ]; then
      shasum -a 256 "$file"
    fi
  done
) >"$tmp"
# 精确创建目标路径；已有或并发出现的目录／链接也必须拒绝，不能当作容器。
# 输出文件系统须支持硬链接；不支持时安全失败，EXIT 仍会清理临时文件。
/bin/link "$tmp" "$out_abs"
