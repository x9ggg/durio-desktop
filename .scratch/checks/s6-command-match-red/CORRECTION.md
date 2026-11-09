# 更正（2026-11-09，追加；原记录不改）

`plan.json` 与 `run/plan.json` 的 `environment` 写「本树 ./target」，与事实不符。这次 RED 实际用的是共享 target：
`CARGO_TARGET_DIR=/Users/nineofour/.codex/worktrees/durio-p1-mutator-sweep/Durio-desktop/target/mutator-target`
（见 `run/stderr.txt` 最后一行，二进制 `durio_desktop-b959a74dbc7cfee6`）。编译的仍是本树源码（panic 在本树 `tests.rs:424`）。
同名产物可能覆盖了 mutator-sweep 树同一时段的测试二进制。共享 target 已在 BRIEF.md 中弃用。
在本树私有 `./target` 上重跑的 RED 见 `../s6-command-match-red-2/`。
