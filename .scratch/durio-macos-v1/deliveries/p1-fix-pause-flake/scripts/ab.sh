#!/bin/bash
# 前后对比：被测进程按 `cargo test` 的方式运行整个 durio-desktop 测试二进制（CARGO=真实 cargo，子测试进程照常执行
# test_support 的构建）；负载由另一份隔离副本（自己的 target 布局与监督器，CARGO=/usr/bin/true，不触碰被测的监督器二进制）
# 并发运行整包产生。usage: ab.sh OUTDIR RUNS LOADPAR
source "$HOME/.cargo/env"
ROOT=/Users/nineofour/.codex/worktrees/durio-p1-fix-pause-flake/Durio-desktop
OUT=$1; RUNS=$2; LOADPAR=$3; mkdir -p $OUT/subject $OUT/load
BIN=$(find $ROOT/target/debug/deps -maxdepth 1 -name "durio_desktop-*" -type f -perm -u+x -print0 | xargs -0 ls -t | head -1)
ISO=$OUT/load-target/debug; mkdir -p $ISO/deps
cp $BIN $ISO/deps/; cp $ROOT/target/debug/durio-supervisor $ISO/
LBIN=$ISO/deps/$(basename $BIN)
echo "subject=$BIN sha=$(shasum -a 256 $BIN | cut -c1-12) load=$LBIN" > $OUT/setup.txt
cd $ROOT/apps/desktop/src-tauri
for w in $(seq 1 $LOADPAR); do ( i=0; while [ ! -e $OUT/stop ]; do i=$((i+1)); CARGO=/usr/bin/true $LBIN > $OUT/load/w$w-$i.txt 2>&1; echo "exit=$?" >> $OUT/load/w$w-$i.txt; done ) & done
sleep 10
for r in $(seq 1 $RUNS); do
  echo "start r$r $(date +%T) load1=$(sysctl -n vm.loadavg | awk '{print $2}')" >> $OUT/timeline.txt
  CARGO=$(command -v cargo) $BIN > $OUT/subject/r$r.txt 2>&1; echo "exit=$?" >> $OUT/subject/r$r.txt
done
touch $OUT/stop; wait
sup='隔离自检：Failed|执行监督器不可用|5s 内未完成握手|握手前退出|durio-supervisor：No such file'
{
echo "subject runs: $(ls $OUT/subject | wc -l)  failed runs: $(grep -L 'exit=0' $OUT/subject/*.txt | wc -l)"
echo "subject runs with supervisor-start failures: $(grep -lE "$sup" $OUT/subject/*.txt | wc -l)"
echo "subject failing tests:"; grep -h '\.\.\. FAILED' $OUT/subject/*.txt | sort | uniq -c
echo "load runs: $(ls $OUT/load | wc -l)  with supervisor-start failures: $(grep -lE "$sup" $OUT/load/*.txt | wc -l)"
echo "load failing tests:"; grep -h '\.\.\. FAILED' $OUT/load/*.txt | sort | uniq -c
} | tee $OUT/summary.txt
rm -rf $OUT/load-target
