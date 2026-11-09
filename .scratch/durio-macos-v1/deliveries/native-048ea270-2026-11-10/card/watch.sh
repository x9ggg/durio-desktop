#!/bin/zsh
# Waits for the Agent's hello.txt to appear, then (outside the product) appends to config.txt.
WS=$HOME/Durio-artifacts/2026-11-10/ws-card
L=$1
ms() { python3 -c 'import time;print(int(time.time()*1000))'; }
echo "watch-start $(ms)" >> $L
for i in {1..6000}; do
  if [[ -e $WS/hello.txt ]]; then
    echo "hello-seen $(ms)" >> $L
    printf 'level=2  # external edit during Run\n' >> $WS/config.txt
    echo "config-external-append $(ms) sha=$(shasum -a 256 $WS/config.txt | cut -c1-64)" >> $L
    exit 0
  fi
  sleep 0.05
done
echo "timeout $(ms)" >> $L
