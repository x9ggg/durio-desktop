#!/bin/sh
# 票 69 待授权验收 B 的辅助：只查询或删除验收专用的产品钥匙串项，不输出值。
# 对象：service=app.durio.desktop.dev.model-service、account=durio-acceptance-69（合成值）。
# 用法：product-item.sh check | delete
set -eu
service=app.durio.desktop.dev.model-service
account=durio-acceptance-69
case "${1:-}" in
  check)
    if /usr/bin/security find-generic-password -s "$service" -a "$account" >/dev/null 2>&1; then
      echo "存在：$service / $account"
    else
      echo "不存在：$service / $account"
    fi
    ;;
  delete)
    [ "${DURIO_KEYCHAIN_PROBE:-}" = "authorized" ] || { echo "未获授权" >&2; exit 2; }
    /usr/bin/security delete-generic-password -s "$service" -a "$account" >/dev/null
    echo "已删除：$service / $account"
    ;;
  *)
    echo "用法：product-item.sh check | delete" >&2
    exit 64
    ;;
esac
