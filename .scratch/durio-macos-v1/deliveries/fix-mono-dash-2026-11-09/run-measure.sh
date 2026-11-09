#!/bin/zsh
# 用法：run-measure.sh <styles.css> <work-dir>。取 styles.css 里的 @font-face，与打包字体、xterm 一起放进 work-dir，在 WKWebView 里测量。
set -eu
here=${0:A:h}; root=${here:h:h:h:h}; work=$2
mkdir -p $work
cp $root/apps/desktop/public/fonts/GeistMono-Variable.woff2 $root/apps/desktop/node_modules/@xterm/xterm/lib/xterm.js $root/apps/desktop/node_modules/@xterm/xterm/css/xterm.css $here/page.html $work/
awk '/@font-face/,/}/' $1 | sed "s#/fonts/##" > $work/face.css
[[ -x $work/measure ]] || swiftc -O $here/measure.swift -o $work/measure
cat $work/face.css; $work/measure $work
