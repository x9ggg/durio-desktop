#!/bin/zsh
# 票 66 修正口径 mutator：共享 CARGO_TARGET_DIR、--timeout-factor 60、--max-workers 1、--no-coverage --mutate-all；
# 变异行＝裁定实施提交 b8f3f206 相对 a25fa476 的新增／修改行；测试命令外包 600 s 超时（t-run.pl）。
set -u
source "$HOME/.cargo/env"
repo=$(git rev-parse --show-toplevel); cd "$repo"
D=$repo/.scratch/durio-macos-v1/deliveries/66-background-job-handoff
export CARGO_TARGET_DIR=$repo/target/mutator-target T66_LOG=$D/checks/mutator-66-hitl/runs.log
test_cmd="$D/scripts/t-run.pl cargo test -p durio-desktop --bin durio-desktop -- --color never run_manager::tests::jobs:: run_manager::tests::services:: terminal:: store::terminals:: store::approvals:: approvals::"
for f in apps/desktop/src-tauri/src/run_manager/services.rs apps/desktop/src-tauri/src/terminal.rs apps/desktop/src-tauri/src/run_manager.rs apps/desktop/src-tauri/src/approvals.rs apps/desktop/src-tauri/src/store/approvals.rs; do
  lines=$(git diff -U0 a25fa476 b8f3f206 -- $f | grep '^@@' | sed -E 's/.*\+([0-9]+)(,([0-9]+))?.*/\1 \3/' | awk '{n=($2=="")?1:$2; for(i=0;i<n;i++) printf "%s%d", (c++?",":""), $1+i}')
  out=$D/checks/mutator-66-hitl/${f//\//_}.txt
  { echo "# 口径：CARGO_TARGET_DIR=$CARGO_TARGET_DIR（共享），--timeout-factor 60，--max-workers 1，--no-coverage，--mutate-all；测试命令外包 600 s"
    echo "# 输入：提交 $(git rev-parse HEAD)；文件 $f；行 $lines"
    echo "# 测试命令：$test_cmd"
    echo "# 开始：$(date '+%F %T')"
    mutator --timeout-factor 60 --max-workers 1 --no-coverage --mutate-all --lines "$lines" --test-command "$test_cmd" $f 2>&1 | sed $'s/\x1b\\[[0-9;]*m//g'
    echo "# 结束：$(date '+%F %T')"; } > $out
done
