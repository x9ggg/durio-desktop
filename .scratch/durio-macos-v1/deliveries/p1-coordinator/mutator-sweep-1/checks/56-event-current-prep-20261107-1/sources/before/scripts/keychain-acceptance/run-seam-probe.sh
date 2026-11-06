#!/bin/sh
# 票 69 待授权验收 A：④ 凭证库接缝在真实登录钥匙串文件上的读写（计划：交付目录 keychain-acceptance/README.md）。
# 对象：当前用户登录钥匙串文件中 service=app.durio.desktop.dev.keychain-probe-69、account=durio-probe 的
#       generic password（合成值）。不读取、不改动其他项；security 只查询存在与否（不加 -g／-w，不输出值）。
# 用法：DURIO_KEYCHAIN_PROBE=authorized run-seam-probe.sh <尚不存在的输出目录> <固定的测试二进制> <其 SHA-256>
# 流程：核对二进制哈希与登录钥匙串文件 → 确认探测项「明确不存在」→ 运行测试二进制（新建→读回→覆盖→读回→
#       删除→Missing；只删除自己确认新建的项）→ 再确认「明确不存在」→ 输出里找不到合成值。
# 只有退出码 44 且 stderr 为 "The specified item could not be found in the keychain." 算明确不存在；
# 拒绝、不可用、解锁失败与未知错误都停止，security 的 stdout／stderr／退出码原样存入输出目录。
# 系统授权／解锁对话框由操作者处理，脚本不代点、不重试。
# 退出码：2 未授权；3 探测项事先已存在；4 结束后探测项仍存在；5 前置条件不符（输出目录已存在、
#         二进制哈希不符、登录钥匙串文件不存在）；6 security 给出明确不存在以外的失败；8 输出含合成值；
#         其余为测试二进制自己的退出码（清理已确认时）。
# 测试用：DURIO_SECURITY 替换 security 可执行文件，DURIO_LOGIN_KEYCHAIN 替换登录钥匙串路径。
set -eu
if [ "${DURIO_KEYCHAIN_PROBE:-}" != "authorized" ]; then
  echo "未获授权：设置 DURIO_KEYCHAIN_PROBE=authorized 后再运行" >&2
  exit 2
fi
out_dir=${1:?用法：run-seam-probe.sh <尚不存在的输出目录> <测试二进制> <SHA-256>}
binary=${2:?测试二进制}
expected=${3:?测试二进制的 SHA-256}
security=${DURIO_SECURITY:-/usr/bin/security}
keychain=${DURIO_LOGIN_KEYCHAIN:-$(dscl . -read "/Users/$(id -un)" NFSHomeDirectory | sed 's/^NFSHomeDirectory: //')/Library/Keychains/login.keychain-db}
service=app.durio.desktop.dev.keychain-probe-69
account=durio-probe
not_found='security: SecKeychainSearchCopyNext: The specified item could not be found in the keychain.'

mkdir "$out_dir" || exit 5
stop() { # 退出码 说明
  echo "$2" | tee -a "$out_dir/stopped.txt" >&2
  exit "$1"
}
actual=$(shasum -a 256 "$binary" | cut -d' ' -f1)
printf 'binary: %s\nsha256: %s\nexpected: %s\nsecurity: %s\nlogin keychain: %s\n' \
  "$binary" "$actual" "$expected" "$security" "$keychain" >"$out_dir/identity.txt"
[ "$actual" = "$expected" ] || stop 5 "测试二进制与固定的不一致：停止"
[ -f "$keychain" ] || stop 5 "登录钥匙串文件不存在：$keychain"

# 查询探测项，结果存为 $1.{stdout,stderr,exit}.txt；输出 present／missing／failed。
lookup() {
  rc=0
  "$security" find-generic-password -s "$service" -a "$account" "$keychain" \
    >"$out_dir/$1.stdout.txt" 2>"$out_dir/$1.stderr.txt" || rc=$?
  echo "$rc" >"$out_dir/$1.exit.txt"
  if [ "$rc" -eq 0 ]; then
    echo present
  elif [ "$rc" -eq 44 ] && [ "$(cat "$out_dir/$1.stderr.txt")" = "$not_found" ]; then
    echo missing
  else
    echo failed
  fi
}

case $(lookup precheck) in
  present) stop 3 "探测项已存在：停止，先人工核对来源" ;;
  failed) stop 6 "前置查询不是明确的不存在（见 precheck.*）：停止" ;;
esac
status=0
"$binary" --ignored --exact the_login_keychain_keeps_what_the_seam_writes_and_reports_a_missing_item \
  --test-threads 1 --nocapture >"$out_dir/probe.stdout.txt" 2>"$out_dir/probe.stderr.txt" || status=$?
echo "$status" >"$out_dir/probe.exit.txt"
case $(lookup postcheck) in
  present)
    echo "present：探测项仍存在" >"$out_dir/cleanup.txt"
    stop 4 "清理后探测项仍存在：保留现场，按计划核对是否为本轮所建"
    ;;
  failed)
    echo "unconfirmed：结束后的查询不是明确的不存在（见 postcheck.*）" >"$out_dir/cleanup.txt"
    stop 6 "清理未确认：保留现场并报告"
    ;;
esac
echo "confirmed-missing：结束后查询为明确的不存在" >"$out_dir/cleanup.txt"
if grep -rlF durio-synthetic-probe-value "$out_dir" >"$out_dir/redaction.txt"; then
  stop 8 "输出中出现合成值（见 redaction.txt）"
fi
echo "输出中没有合成值" >"$out_dir/redaction.txt"
exit "$status"
