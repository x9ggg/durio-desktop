set -e
source "$HOME/.cargo/env"
cd /Users/nineofour/.codex/worktrees/durio-p1-sweep/Durio-desktop
for d in apps/desktop/src-tauri crates/platform crates/protocol crates/supervisor; do
  out=/Users/nineofour/.codex/worktrees/durio-p1-sweep/Durio-desktop/target/coverage/rust/$(echo $d | sed 's#/#__#g')
  mkdir -p $out
  echo "+ ($d) cargo llvm-cov --lcov --output-path $out/lcov.info"
  (cd /Users/nineofour/.codex/worktrees/durio-p1-sweep/Durio-desktop/$d && cargo llvm-cov --lcov --output-path $out/lcov.info)
done
