#!/bin/sh
# 票 69 待授权验收 A：④ 凭证库接缝在真实登录钥匙串上的读写。
# 对象：当前用户登录钥匙串中 service=app.durio.desktop.dev.keychain-probe-69、account=durio-probe 的
#       generic password（合成值，不是任何真实凭证）。不读取、不改动其他项。
# 动作：确认该项不存在 → 新建 → 读回 → 覆盖 → 读回 → 删除 → 确认已不存在。
# 停止条件：未设 DURIO_KEYCHAIN_PROBE=authorized；探测项事先已存在；出现任何系统授权／解锁对话框
#           （由操作者决定是否继续，脚本不代为点击）；任一步失败。
# 清理：测试结束时（含失败）删除探测项；脚本最后用 security 只查询是否存在（不加 -w，不输出值）。
set -eu
if [ "${DURIO_KEYCHAIN_PROBE:-}" != "authorized" ]; then
  echo "未获授权：设置 DURIO_KEYCHAIN_PROBE=authorized 后再运行" >&2
  exit 2
fi
repo_root=$(git rev-parse --show-toplevel)
cd "$repo_root"
. "$HOME/.cargo/env"
out_dir="${1:?用法：run-seam-probe.sh <尚不存在的输出目录>}"
mkdir "$out_dir"
service=app.durio.desktop.dev.keychain-probe-69
account=durio-probe

if /usr/bin/security find-generic-password -s "$service" -a "$account" >/dev/null 2>&1; then
  echo "探测项已存在：停止，先人工核对" | tee "$out_dir/stopped.txt" >&2
  exit 3
fi
status=0
cargo test -p durio-platform --test keychain -- --ignored --test-threads 1 --color never \
  >"$out_dir/cargo-test.stdout.txt" 2>"$out_dir/cargo-test.stderr.txt" || status=$?
if /usr/bin/security find-generic-password -s "$service" -a "$account" >/dev/null 2>&1; then
  echo "清理后探测项仍存在" | tee "$out_dir/cleanup.txt" >&2
  exit 4
fi
echo "探测项已不存在（security find-generic-password 未找到）" >"$out_dir/cleanup.txt"
exit "$status"
