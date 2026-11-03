#!/bin/zsh
# 票 50 实机核对的可复用入口：在隔离 HOME／数据区里经产品自身的打开流程预置当前 Workspace，
# 构建以 tauri:// 加载页面的 debug 宿主，并以该 HOME 启动应用（直接进入工作台，不经系统目录面板）。
#
# 用法（在仓库根目录）：
#   scripts/desktop-check.sh seed   <隔离目录> <项目目录>   # 预置：只写 <隔离目录>/home 下的应用数据区
#   scripts/desktop-check.sh build                          # 前端 build＋宿主 debug（custom-protocol）
#   scripts/desktop-check.sh launch <隔离目录>              # 前台运行，⌘Q 退出；日志写 <隔离目录>/app.log
#
# - 预置调用 ignored 测试 editor::tests::seed_a_current_workspace_for_a_desktop_check：它经
#   Workbench::open（与「打开文件夹」同一核对与同一登记事务）登记项目目录并设为当前 Workspace，
#   禁区按账户主目录核对；不写 SQL。项目目录须在主目录、系统目录与数据区之外。
# - 监督器 socket 路径受 SUN_LEN 限制：隔离目录很长（如会话 scratchpad）时脚本用 /tmp/durio-check-<pid>
#   短链接指向它，结束后删除。
# - 不读真实应用数据区、不读凭证、不调用模型。直接运行二进制时 TCC 身份是终端；要测 app 自身的 TCC
#   须用 bundle 与 `open -n --env HOME=…`（见票 49 交付 README）。
# - 原生界面操作前按协调简报取 GUI 锁（scratchpad/locks/gui），完成后释放。
set -eu
source "$HOME/.cargo/env"
repo=$(git rev-parse --show-toplevel)
cd "$repo"
data_dir() { print -r -- "$1/home/Library/Application Support/app.durio.desktop.dev"; }

case "${1:-}" in
  seed)
    base=${2:?隔离目录}; project=${3:?项目目录}
    mkdir -p "$base/home" "$project"
    DURIO_SEED_DATA="$(data_dir "$base")" DURIO_SEED_WORKSPACE="$project" \
      cargo test -q -p durio-desktop seed_a_current_workspace_for_a_desktop_check -- --ignored --nocapture \
      | grep -E '^SEEDED|test result'
    ;;
  build)
    pnpm --filter @durio/desktop build
    cargo build -q -p durio-supervisor
    cargo build -p durio-desktop --features tauri/custom-protocol
    ;;
  launch)
    base=${2:?隔离目录}
    link=/tmp/durio-check-$$
    ln -sfn "$base" "$link"
    trap 'rm -f "$link"' EXIT
    HOME="$link/home" "$repo/target/debug/durio-desktop" > "$base/app.log" 2>&1
    ;;
  *)
    sed -n '2,20p' "$0"; exit 2 ;;
esac
