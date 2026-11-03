#!/bin/zsh
# 用法：volume-matrix.sh <实验目录> <镜像名>...；只挂载／卸载 <实验目录>/mnt。
E=$1; shift; P=$(dirname $0)/volprobe; M=$E/mnt; L=$E/matrix.log
run(){ echo "\$ $*" >> $L; "$@" >> $L 2>&1; echo "exit=$?" >> $L; }
for img in "$@"; do
  echo "=== $img ===" >> $L
  run hdiutil attach -nobrowse -owners on -mountpoint $M $E/$img
  run diskutil info $M
  [ -d $M/proj ] || run mkdir $M/proj
  echo "# 卷根与 proj：初始" >> $L; run $P $M $M/proj
  echo "# touch -t 202001010000 proj 后（编号与卷不应变）" >> $L; run /usr/bin/touch -t 202001010000 $M/proj; run $P $M/proj
  echo "# 删除 proj 后在同路径新建" >> $L; run rm -rf $M/proj; run mkdir $M/proj; run $P $M/proj
  run hdiutil detach $M
  echo "# 重挂后" >> $L
  run hdiutil attach -nobrowse -owners on -mountpoint $M $E/$img
  run $P $M $M/proj
  run hdiutil detach $M
done
