#!/bin/sh
# 票 69 待授权验收 B 的辅助：核对并清理验收专用的产品钥匙串项（计划：交付目录 keychain-acceptance/README.md）。
# 对象：当前用户登录钥匙串文件中 service=app.durio.desktop.dev.model-service、account=durio-acceptance-69
#       （合成值）；票 70 的原生验收以 DURIO_ACCEPTANCE_ACCOUNT=durio-acceptance-70 指向它自己的条目
#       （计划：deliveries/70-model-send-policy/native-acceptance/README.md），其他值一律退出 64。
#       不读取值（不加 -g／-w），不碰其他项。
# 用法：DURIO_KEYCHAIN_PROBE=authorized product-item.sh <子命令> <本轮目录>
#   precheck       本轮目录须尚不存在；确认该项「明确不存在」，记下时间（precheck-missing）
#   verify-created 须有 precheck-missing；确认该项在登录钥匙串文件里且创建时间不早于前置检查（created-confirmed）
#   delete         须有 created-confirmed 且尚未清理；删除一次（不重试），再确认「明确不存在」（cleanup-confirmed）
# 只有退出码 44 且 stderr 为 "The specified item could not be found in the keychain." 算明确不存在；
# 拒绝、不可用、解锁失败与未知错误都停止，security 的 stdout／stderr／退出码原样存入本轮目录。
# 系统授权／解锁对话框由操作者处理，脚本不代点、不重试。
# 退出码：2 未授权；3 前置检查发现该项已存在；4 删除后该项仍存在；5 本轮目录已存在或登录钥匙串文件不存在；
#         6 security 给出明确不存在以外的失败；7 不能确认为本轮新建；9 缺少本轮标记或已清理；64 用法错误。
# 测试用：DURIO_SECURITY 替换 security 可执行文件，DURIO_LOGIN_KEYCHAIN 替换登录钥匙串路径。
set -eu
[ "${DURIO_KEYCHAIN_PROBE:-}" = "authorized" ] || { echo "未获授权" >&2; exit 2; }
command=${1:-}
round=${2:?用法：product-item.sh precheck|verify-created|delete <本轮目录>}
security=${DURIO_SECURITY:-/usr/bin/security}
keychain=${DURIO_LOGIN_KEYCHAIN:-$(dscl . -read "/Users/$(id -un)" NFSHomeDirectory | sed 's/^NFSHomeDirectory: //')/Library/Keychains/login.keychain-db}
service=app.durio.desktop.dev.model-service
account=${DURIO_ACCEPTANCE_ACCOUNT-durio-acceptance-69}
case $account in
  durio-acceptance-69 | durio-acceptance-70) ;;
  *) echo "只接受 durio-acceptance-69 或 durio-acceptance-70：${account}" >&2; exit 64 ;;
esac
not_found='security: SecKeychainSearchCopyNext: The specified item could not be found in the keychain.'

stop() { # 退出码 说明
  echo "$2" >&2
  [ -d "$round" ] && echo "$2" >>"$round/stopped.txt"
  exit "$1"
}
need() { [ -f "$round/$1" ] || stop 9 "缺少本轮标记 $1：不操作"; }
# 对该项运行 security 的一个子命令，结果存为 $1.{stdout,stderr,exit}.txt；输出 present／missing／failed。
run() {
  rc=0
  "$security" "$2" -s "$service" -a "$account" "$keychain" \
    >"$round/$1.stdout.txt" 2>"$round/$1.stderr.txt" || rc=$?
  echo "$rc" >"$round/$1.exit.txt"
  if [ "$rc" -eq 0 ]; then
    echo present
  elif [ "$rc" -eq 44 ] && [ "$(cat "$round/$1.stderr.txt")" = "$not_found" ]; then
    echo missing
  else
    echo failed
  fi
}

case $command in
  precheck)
    mkdir "$round" || exit 5
    [ -f "$keychain" ] || stop 5 "登录钥匙串文件不存在：$keychain"
    since=$(date -u +%Y%m%d%H%M%S)
    case $(run precheck find-generic-password) in
      present) stop 3 "该项已存在：停止，先人工核对来源" ;;
      failed) stop 6 "前置查询不是明确的不存在（见 precheck.*）：停止" ;;
    esac
    echo "$since" >"$round/precheck-missing"
    echo "明确不存在：$service / ${account}（${keychain}）"
    ;;
  verify-created)
    need precheck-missing
    case $(run created find-generic-password) in
      missing) stop 7 "该项不存在：未确认新建" ;;
      failed) stop 6 "查询不是明确的结果（见 created.*）：停止" ;;
    esac
    head -n 1 "$round/created.stdout.txt" | grep -qxF "keychain: \"$keychain\"" ||
      stop 7 "该项不在登录钥匙串文件里：不当作本轮新建"
    created=$(sed -n 's/^.*"cdat"<timedate>=[^"]*"\([0-9]\{14\}\)Z.*$/\1/p' "$round/created.stdout.txt")
    [ -n "$created" ] && [ "$created" -ge "$(cat "$round/precheck-missing")" ] ||
      stop 7 "创建时间（${created:-无}）早于前置检查或无法读出：不当作本轮新建"
    echo "$created" >"$round/created-confirmed"
    echo "已确认本轮新建：$service / ${account}（创建于 ${created}Z）"
    ;;
  delete)
    need created-confirmed
    [ ! -f "$round/cleanup-confirmed" ] || stop 9 "本轮已清理：不重复删除"
    [ "$(run delete delete-generic-password)" = present ] || stop 6 "删除失败（见 delete.*）：保留现场，不重试"
    case $(run postcheck find-generic-password) in
      present) stop 4 "删除后该项仍存在：保留现场并报告" ;;
      failed) stop 6 "清理未确认（见 postcheck.*）：保留现场并报告" ;;
    esac
    : >"$round/cleanup-confirmed"
    echo "已删除并确认不存在：$service / $account"
    ;;
  *)
    echo "用法：product-item.sh precheck|verify-created|delete <本轮目录>" >&2
    exit 64
    ;;
esac
