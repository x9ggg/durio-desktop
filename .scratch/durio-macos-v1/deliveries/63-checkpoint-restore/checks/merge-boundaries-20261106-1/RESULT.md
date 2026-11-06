# 63 独立边界整合核对（2026-11-06）

票树 `codex/p1-fix-63-sweep`，`/Users/nineofour/.codex/worktrees/durio-p1-fix-63-sweep/Durio-desktop`。输入票 tip `07414f612696400e2de56d7e529c9144fa6d4a7f`（代码 `48e1057205b9b83117a9d289d071e380ea7064c8`），集成 tip `d49a88b35402f8fe55654873a58efb5885a90157`，两树开工时干净。按 `git merge --no-ff --no-commit codex/p1-remaining` 吸收集成，只有 restore.rs 自动合并，无文本冲突。

合并提交 `57bd8c4fdab25e1225eaf5bb96e0d4a768a20905`，两父为上述票 tip 与集成 tip。检查前暂存树与合并提交 tree 均为 `038df4e96a972c459f7ca292a6e3a2e2b490631f`；没有虚假 coauthor。之后只追加本票记录和本目录证据。

## 当前候选检查

- [contracts-green/receipt.json](contracts-green/receipt.json)：46／46 PASS，149 个输入前后相同；命令与环境在 [contracts.plan.json](contracts.plan.json)，逐项投影在 [targeted-summary.json](targeted-summary.json)。38 项 Review／Restore 使用实际捕获、Editor 保存、Restore 和 Review 入口，覆盖五个同毫秒边界、旧接受失效、父目录预先只读时整批暂缓、重命名实际 put/remove 后两侧各自外改导致 Unknown／持久 NothingRestored 与归属不确定。
- 另 8 项 Host／重启检查覆盖历史 result 存在时 Pending Job／Run／ToolCall 的 Review 展示、Diff、文件／整批接受拒绝；Restore 的 StopPending／WriterActive 顺序、无内存 lease 时安全 NotSettled；跨第二次／连续重启保留占用与真实 exit；实际空组核实 Collected 后重新允许展示、接受、恢复。不以直接改空 Pending 代替正例。
- 正常 `git commit` hook 完整 `pnpm check` 首次 PASS，desktop Rust **759 PASS／18 ignored**，其余 Workspace 零失败。包括协议、格式、受维护文档、类型、Clippy、前端、Gateway、脚本与 Rust workspace。原始完整输出 [pre-commit.txt](pre-commit.txt)，暂存树／源码与运行环境 [pre-commit-input.json](pre-commit-input.json)，提交绑定 [hook-result.json](hook-result.json)。`RUST_TEST_THREADS=4`、`CARGO_BUILD_JOBS=4`、`CARGO_INCREMENTAL=0`，使用本树绝对热 target。hook 前后产品哈希稳定，提交 tree 与检查前暂存树一致；当前候选不引用旧 723／752 项通过冒充本轮全量。

## 整合与复用

相对集成 tip，产品差异只有 restore.rs 的 `cfg(test)` 写后接缝与 restore/tests.rs；生产构建的恢复行为不因本轮测试接缝改变。72 的 Review 共享 `batch_has_unsettled_writers` 读取守卫、Restore None→NotSettled、Gateway 非回收观察／最终 collect 均保留。README／SYNC、review.rs、gateway.rs、store.rs、重启测试与输入集成逐字节相同。迁移全部 34 条原文原位，75=v33、72=v34；无新迁移／协议。

[initial-audit.json](initial-audit.json) 固定输入与旧材料清单，[reuse-audit.json](reuse-audit.json) 记录逐点映射与原始产物核对，可用 [audit-reuse.py](audit-reuse.py) 只读复核：

- 71 个旧变异行在当前候选逐字节不变，相关版本测试与 store/restore.rs、host.rs 不变。原总分类仍为 67 个有实际失败覆盖、4 个 compile INVALID，无未解释存活；这是适用复用，不是本轮重新变异。
- 七个边界 canonical 及额外比较共 9 份唯一报告，baseline／mutant receipt hash、各自原始产物 hash 和 killedBy 的实际用例状态吻合。五个 review 同毫秒原存活、两个 restore 初版存活、四个编译无效、首次 LLVM 导出失败及历史失败全保留。
- 原 98 份旧证据、全部 344 份既有 63 交付、742 份 72 交付原字节不变。既有非原子恢复／外部写入窗口、原生证据范围与 TDD 偏差保持原声明。
- 63 的 LLVM 指标 write 8.4、最高 placement 9.2 和 dryer 无重复，以及 72 当前守卫的既有指标仍适用；本轮没有声称重新运行这些指标或全量历史变异。当前受影响入口已独立重跑。

## 剩余条件与边界

本轮仅完成独立版本／恢复记录准备与 72 守卫相容性的本地整合，不关闭 63，不宣称 59 进程收束前置或整个 P1 通过。59 仍 open，正在独立处理 supervisor refusal 相关问题；后续产品变化需要重新判断受影响证据。72 的身份不明解除入口 A/B 仍未答，73 不启动。

此前 72 原生实验曾误启动默认开发数据区并把真实 v7 迁移到旧票 72/v33，完整影响未知，未读取／枚举／恢复真实默认库；本轮未触及该区或 GUI。没有真实模型、真实 Keychain、签名、TCC、推送、主线或 GitHub 操作。没有进程组／KILL 清理，没有删除任何 worktree／target。
