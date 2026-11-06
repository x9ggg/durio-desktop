# ordinary Turn 四点归档整合

本轮只整合来源归档，产品路径无变更；没有运行 Rust、模型、GUI 或凭证操作，没有更新票据或 GitHub。

- 目标：`codex/p1-remaining` 原 HEAD `a4e346d4a4062e3635d6c511b0fdb0d4bd70158e`。
- 来源归档：`e54f8687213a86251f6c284d2cdbc76db94e722b`。
- 实际测量产品与所有原 receipt 的 Git 身份：`65935cf00aea828eb946e307f59759d091f88335`。
- 正常 merge commit：`62bccb7f9a9c230b655969fdf461f9f872e7ff45`。
- merge tree：`193bfec5da1409e27605b110473904ba999a3d60`，与独立预检及提交前 index tree 完全一致。
- 归档范围：`checks/ordinary-turn-pilot-65935/`，只新增 158 个文件；目标原有 18,595 个条目的 mode、type、blob 均保留。
- 本地 pre-commit：`SKIP`，`no maintained content to check`；没有绕过或修改 hook，也没有触发 `pnpm check`。

## 证据核对

7 份原 receipt 的 SHA256、21 个原始 plan/stdout/stderr 产物哈希与 4 个比较报告均逐项通过。有效 shorttmp baseline PASS，o01–o04 均为 KILLED，恢复 PASS；每份原 receipt 的 Git HEAD 保持 65935，没有改写成集成 tip 的运行结果。

四个比较均使用同一有效 baseline、argv、inputs、环境、唯一测试名和冻结 runtime；每点只改变 `run_manager.rs`，指定诊断来自该失败目标的捕获 panic。原始输出均保存 Fx shutdown 后的完整 proof、外层 command_complete 和 wrapper signals_sent=0。恢复后的 input 哈希与有效 baseline 一致。

首个长 TMPDIR baseline 的原始 `TEST_FAILED`、SUN_LEN 诊断和测量 `INVALID` 判定完整保留；没有计作 RED 或 KILLED。集成目标与测量基线的 `run_manager.rs` 全文字节一致，只证明本次归档的静态适用性。

原始结论入口：[RESULT](../../checks/ordinary-turn-pilot-65935/RESULT.md)。独立核对见 [preflight.json](preflight.json)、[receipt-verification.json](receipt-verification.json)；正常合并与 hook 读回见 [merge-readback.json](merge-readback.json) 及同目录原始日志。

## 操作记录

1. 读取适用 AGENTS、testing／issue-tracker 约定及 ub-mode；核对目标和复用 worktree 均 clean，目标仍为 a4e346d4。
2. 对固定提交独立计算 merge tree，核对来源只新增指定 158 个 blob，目标原有所有条目保留。
3. 从 Git 原 blob 核对 7 份 receipt、21 个 raw hash、4 份比较、诊断归属、恢复输入及 65935 身份；复用实际运行，没有重跑测试。
4. 保留旧分支 `codex/p1-merge-68-requirement-view` 于 `ee47848f95a3a4e659c269df0ac9d7031f0c43de`；在原干净 worktree 从 a4e346d4 创建 `codex/p1-merge-sweep-pilot`。
5. 执行正常 `git merge --no-commit --no-ff e54f8687213a86251f6c284d2cdbc76db94e722b`，提交前核对 index tree，然后正常提交并读取 hook SKIP 与 clean 状态。
6. 新增本整合报告与只读核对记录，供正常归档提交和集成分支 `--ff-only` 回读。

归档没有扩大运行结论：其余 42 条 Fx 与 home1 未运行；旧 compile INVALID、m11、十个纯内存点及其他原证据未重跑、未删除。此记录不构成新 tip 的完整检查、真实模型、原生 Tier A 或 P1 接受，也不关票。没有清理旧证据、源码、二进制或进程。
