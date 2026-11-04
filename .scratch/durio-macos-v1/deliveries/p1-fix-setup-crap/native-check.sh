#!/bin/zsh
# 重构前后同一真实入口核对：以隔离 HOME 启动 debug 宿主（custom-protocol），覆盖 setup 的两条分支。
#   native-check.sh prepare <隔离目录> ready|blocked   # blocked：预置 user_version=99 的 core.db（较新版本的核心库）
#   native-check.sh launch  <隔离目录>                  # 后台启动；退出（⌘Q）由 cmux-cua 发送
#   native-check.sh collect <隔离目录> <证据目录>       # 复制 host.log 与 app.log
# 不读真实应用数据区、不读凭证、不调用模型。
set -eu
repo=$(git rev-parse --show-toplevel)
data_dir() { print -r -- "$1/home/Library/Application Support/app.durio.desktop.dev"; }
case "${1:-}" in
  prepare)
    base=${2:?}; mode=${3:?}
    mkdir -p "$(data_dir "$base")"
    [[ $mode == blocked ]] && sqlite3 "$(data_dir "$base")/core.db" 'PRAGMA user_version = 99;'
    true ;;
  launch)
    exec zsh "$repo/.scratch/durio-macos-v1/deliveries/50-edit-and-save/scripts/desktop-check.sh" launch "${2:?}" ;;
  collect)
    base=${2:?}; out=${3:?}
    mkdir -p "$out"
    cp "$(data_dir "$base")/logs/host.log" "$out/host.log"
    cp "$base/app.log" "$out/app.log"
    ls "$(data_dir "$base")" "$(data_dir "$base")/logs" > "$out/data-area.txt" ;;
  run-bin) ;;
  *) sed -n "2,6p" "$0"; exit 2 ;;
esac
# 追加（第二轮）：run-bin <隔离目录> <二进制> <看门狗秒数>：直接以隔离 HOME 运行指定二进制（如保存的基线副本），
# 按 $! 记 PID，超时仍未退出就按该 PID 结束并在 <隔离目录>/watchdog.txt 记下（看门狗结束的运行不算正常退出证据）。
if [[ ${1:-} == run-bin ]]; then
  base=${2:?}; bin=${3:?}; secs=${4:?}
  link=/tmp/durio-check-$$
  ln -sfn "$base" "$link"
  HOME="$link/home" "$bin" > "$base/app.log" 2>&1 &
  pid=$!
  print -r -- "$pid" > "$base/app.pid"
  for _ in $(seq "$secs"); do kill -0 "$pid" 2>/dev/null || break; sleep 1; done
  if kill -0 "$pid" 2>/dev/null; then print -r -- "WATCHDOG killed $pid" >> "$base/watchdog.txt"; kill "$pid"; fi
  wait "$pid" || true
  rm -f "$link"
fi
