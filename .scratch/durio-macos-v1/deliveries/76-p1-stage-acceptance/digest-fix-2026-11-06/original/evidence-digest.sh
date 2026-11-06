#!/bin/bash
# 票 76 证据哈希汇总（草稿，起草时未运行）。
# 对证据目录下全部普通文件按相对路径排序计算 SHA-256，写入尚不存在的输出文件。
# 只读输入；不访问网络、钥匙串或应用；不覆盖已有输出。
# 用法：evidence-digest.sh <证据目录> <尚不存在的输出文件（应位于证据目录之外，或由清单自动排除）>
set -eu
evidence_dir=${1:?缺少证据目录}
out_file=${2:?缺少输出文件}
if [ -e "$out_file" ]; then
  echo "输出文件已存在，不覆盖：$out_file" >&2
  exit 2
fi
out_abs="$(cd "$(dirname "$out_file")" && pwd)/$(basename "$out_file")"
tmp="$out_abs.partial"
(
  cd "$evidence_dir"
  echo "# root: $(pwd)"
  echo "# generated_at: $(date -u +%Y-%m-%dT%H:%M:%SZ)"
  find . -type f ! -path "./$(basename "$out_abs")" ! -path "./$(basename "$tmp")" -print0 \
    | sort -z | xargs -0 shasum -a 256
) >"$tmp"
mv "$tmp" "$out_abs"
