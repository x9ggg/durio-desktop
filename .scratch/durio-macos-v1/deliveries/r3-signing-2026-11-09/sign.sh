#!/bin/sh
# R3：按 74 APP-BUNDLE 接缝从内到外签名一个 durio.app。不启动 App，不加 hardened runtime，不签 Codex。
# 用法：sign.sh APP ENTITLEMENTS_DIR EVIDENCE_DIR
# 每次 codesign 有 90 s 看门狗：超时视为可能出现钥匙串提示，截图后杀掉 codesign 并以 2 退出。
set -eu
app=$1; ent=$2; out=$3
id=EFC2B5B7F91074669E864535CF3863AA27F75C2A
mkdir -p "$out"

sign() {
  label=$1; shift
  echo "$ codesign --force --timestamp=none -s $id $*" >>"$out/sign.log"
  codesign --force --timestamp=none -s "$id" "$@" >>"$out/sign.log" 2>&1 &
  pid=$!
  i=0
  while kill -0 "$pid" 2>/dev/null; do
    i=$((i + 1))
    if [ "$i" -gt 90 ]; then
      screencapture -x "$out/prompt-$label.png" || true
      kill "$pid" || true
      echo "TIMEOUT $label (possible keychain prompt)" >>"$out/sign.log"
      exit 2
    fi
    sleep 1
  done
  wait "$pid"
}

sign pi "$app/Contents/Frameworks/durio/pi-tui/darwin-platform.node"
sign supervisor "$app/Contents/MacOS/durio-supervisor"
sign node --identifier app.durio.desktop.dev.node --entitlements "$ent/node.plist" "$app/Contents/Helpers/node"
sign app --entitlements "$ent/host.plist" "$app"
echo OK >>"$out/sign.log"
