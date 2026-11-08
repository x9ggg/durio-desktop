# repair74 日志保留行动记录（2026-11-09）

- 核对工作树 HEAD `69d4f50b`、分支正确，dirty 仅 `host.rs`／`instance.rs` 测试区。原样以 `wip(74)` 提交 `9d456f76`（tree `1d25f011`）固定；该提交带 `--no-verify`，因为普通产品 hook 会执行预期失败的 RED，此提交不声称通过任何检查。
- 依赖：从 INT 以 APFS clone 取固定 Node，`fetch-sidecars --verify-only --only node` 通过；`pnpm install --offline --frozen-lockfile`；本地空 `target`。Codex sidecar 未复制（本组用例不需要）。开发 supervisor helper 未在测试 exe 旁构建，与 2026-11-08 记录相同。
- `cargo fmt` 仅改 WIP 测试的换行；重型锁内 `--no-run` 预编译（不计 RED）。
- 重型锁内 RED `red-1`（3 TEST_FAILED，原因符合预期）与正控 `control-before`（PASS）。
- 实现：入口清理＋弱引用周期；逐行保留、私有暂存原子替换；移除 `prepare`／`rotate` 内的保留扫描；导出改用共用 `open_read`。改名轮转用例（理由见 RESULT）。GREEN `green-1` 10/10。
- Mutator 在 scratchpad APFS 克隆（去掉 `.git` 文件，避免刷新本树索引）中按变更行运行；存活分析见 RESULT。新增两项单测，在同一克隆中跑基线和 5 个手工变异，恢复原字节并 touch，结束时断言源码一致。
- 定向 `cargo llvm-cov` 后 crapper 显示 `prune_file` CC 16，拆为三函数后重采覆盖，变更函数最高 9.0。Dryer 0.8 无候选。
- 普通 hook 第 1 次（`checks/.../hook-1`）：共享 target 下 `protocol:check` 失败，gen-ts 输出含本树没有的 `outsideAgentReach`／`mixedSource`。本树 `crates`、`packages` 相对 `69d4f50b` 无改动，判定为共享 target 中同名 workspace 产物被其他树（53 修复线）覆盖、按 mtime 未重编。之后改用本树独立 `target`（`CARGO_TARGET_DIR=<worktree>/target`）。此前在共享 target 上的 RED／GREEN／mutator／覆盖可能链接了他树的 `durio-protocol` 等库；它们只涉及日志保留与 Host 启动，业务断言不依赖该协议变体，最终由独立 target 的普通 hook 全量复验。
- 普通 hook 第 2 次（`hook-2`）：Rust 已在独立 target 全量通过前的脚本夹具 14 项失败，原因是本树缺 Codex sidecar（`missing asset .../sidecars/codex/...`），环境缺失、非业务失败。从 `durio-p1-74-host-and-assets` APFS clone Codex，`fetch-sidecars --verify-only` 全部通过，单独复跑夹具 136/136。
- 普通 hook 第 3 次（`hook-3`）：Desktop Rust 957 通过／22 ignored（含本组全部用例），前端 419、Gateway 48、夹具 136 通过；`durio-platform` 的 `the_login_shell_ignores_the_shell_variable` 失败于对照命令 `dscl . -read` 返回 `eDSInvalidReference`（目录服务瞬时错误，随后手动 `dscl` 正常）。本组未改 platform，原样重跑 hook。
- 普通 hook 第 4 次（`hook-4`）PASS，产品提交 `43b1621dcfde40bba19cd43259d0a9098935b6ae`（tree `aff270833d69595097867ba2d198750aa0c01a12`）。独立 target：Rust 合计 1089 通过／0 失败／26 ignored（Desktop 957／22 ignored，含本组 5 项回归、2 项单测与改名轮转用例），前端 419、Gateway 48、夹具 136 通过。hook 原始输出与 SHA-256 见 `hook-4/`；文档在 Prettier 排除范围内，记 SKIP。
