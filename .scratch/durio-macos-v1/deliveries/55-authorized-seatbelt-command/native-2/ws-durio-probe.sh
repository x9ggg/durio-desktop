# 票 55 第 5 项：在产品路径的 Seatbelt 边界内执行一次真实依赖安装（合成 Workspace，1 个固定版本依赖）。
echo "HOME=$HOME"
echo "TMPDIR=$TMPDIR"
echo "PATH=$PATH"
echo "node $(node --version) npm $(npm --version)"
echo "registry=$(npm config get registry)"
echo "cache=$(npm config get cache)"
start=$(date +%s)
npm install --no-audit --no-fund --loglevel=http 2>&1
code=$?
end=$(date +%s)
echo "npm install exit=$code seconds=$((end - start))"
ls node_modules
node -e "console.log('is-number', require('is-number/package.json').version, require('is-number')(42))"
ls "$(npm config get cache)" 2>&1 | head
echo DURIO_PROBE_DONE
