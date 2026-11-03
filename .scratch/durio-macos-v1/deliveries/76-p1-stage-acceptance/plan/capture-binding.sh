#!/bin/bash
# 票 76 绑定位只读记录（草稿，起草时未运行）。
# 记录：仓库 HEAD（B1）、bundle 身份与清单（B2–B4）、Workspace 状态（B11）、数据区文件事实（B12）、
#       项目工具链文件身份（B9）。
# 不做：不运行任何项目工具（尤其不运行 pnpm：corepack shim 可能触发下载）、不访问钥匙串或网络、
#       不改写 bundle／数据区／Workspace、不复制备份（备份属 R7，由执行者另行完成）。
# 用法：capture-binding.sh <尚不存在的输出目录> <bundle 路径> <Workspace 路径> <数据区路径> [工具路径 ...]
# 前提：Tier A 应用未运行（核心库读取时无写入）。
set -eu
out_dir=${1:?缺少输出目录}
bundle=${2:?缺少 bundle 路径}
workspace=${3:?缺少 Workspace 路径}
data_area=${4:?缺少数据区路径}
shift 4
mkdir "$out_dir"

{
  echo "captured_at: $(date -u +%Y-%m-%dT%H:%M:%SZ)"
  echo "repo_head: $(git rev-parse HEAD)"
  echo "repo_status_lines: $(git status --porcelain | wc -l | tr -d ' ')"
} >"$out_dir/repo.txt"

plist="$bundle/Contents/Info.plist"
exe_name=$(/usr/libexec/PlistBuddy -c 'Print :CFBundleExecutable' "$plist")
{
  echo "bundle: $bundle"
  echo "identifier: $(/usr/libexec/PlistBuddy -c 'Print :CFBundleIdentifier' "$plist")"
  echo "version: $(/usr/libexec/PlistBuddy -c 'Print :CFBundleShortVersionString' "$plist")"
  echo "executable_sha256: $(shasum -a 256 "$bundle/Contents/MacOS/$exe_name" | cut -d ' ' -f 1)"
} >"$out_dir/bundle.txt"

# bundle 全部普通文件的 SHA-256 与符号链接目标，按路径排序；清单自身再取一次 SHA-256。
(
  cd "$bundle"
  find . -type f -print0 | sort -z | xargs -0 shasum -a 256
  find . -type l -print0 | sort -z | while IFS= read -r -d '' link; do
    printf 'symlink  %s -> %s\n' "$link" "$(readlink "$link")"
  done
) >"$out_dir/bundle-manifest.txt"
echo "manifest_sha256: $(shasum -a 256 "$out_dir/bundle-manifest.txt" | cut -d ' ' -f 1)" >>"$out_dir/bundle.txt"

# 只读签名信息：Authority、Identifier、TeamIdentifier、CDHash。
codesign -dvvv "$bundle" >"$out_dir/codesign.txt" 2>&1 || echo "codesign exit $?" >>"$out_dir/codesign.txt"

{
  echo "workspace: $workspace"
  echo "entries:"
  ls -A "$workspace"
  if git -C "$workspace" rev-parse --show-toplevel >/dev/null 2>&1; then
    echo "git: INSIDE $(git -C "$workspace" rev-parse --show-toplevel)  # 不满足非 Git 条件"
  else
    echo "git: none"
  fi
} >"$out_dir/workspace.txt" 2>&1

{
  echo "data_area: $data_area"
  ls -la "$data_area"
  if [ -f "$data_area/core.db" ]; then
    echo "core_db_sha256: $(shasum -a 256 "$data_area/core.db" | cut -d ' ' -f 1)"
  fi
} >"$out_dir/data-area.txt" 2>&1

: >"$out_dir/toolchain.txt"
for tool in "$@"; do
  {
    echo "path: $tool"
    echo "resolved: $(realpath "$tool")"
    stat -L -f 'device=%d inode=%i size=%z mtime=%Fm mode=%Sp' "$tool"
    echo
  } >>"$out_dir/toolchain.txt" 2>&1
done
echo "版本号不在此记录：node／npm 由执行者显式运行 --version；pnpm 版本在 R6 授权下由产品路径取得。" >>"$out_dir/toolchain.txt"
