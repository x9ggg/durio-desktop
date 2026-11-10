#!/bin/sh
# final-a38eaf6b（集成候选 a38eaf6b，只签 A）：逐字复制自 final-048ea270 sign.sh（源自 r3-final），身份 Apple Development 97D3EFB6…，Team 4WSZ5T33CY；清单、entitlements、顺序不变。不启动 App，不加 hardened runtime，不签 Codex。
# 用法：sign.sh APP ENTITLEMENTS_DIR EVIDENCE_DIR
# 每次 codesign 有 90 s 看门狗：超时视为可能出现钥匙串提示，截图后杀掉 codesign 并以 2 退出。
set -eu
app=$1; ent=$2; out=$3
id=97D3EFB6F2741CE2124928DD9DF16FD00071FA23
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
