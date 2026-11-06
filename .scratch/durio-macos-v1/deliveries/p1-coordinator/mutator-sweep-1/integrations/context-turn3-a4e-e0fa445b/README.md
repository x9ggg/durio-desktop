# context3 三点测量归档整合

本轮只归档固定来源，没有产品实现、Rust／测试运行、票据状态更新或远端操作。原回执身份保留，不把静态核对写成集成 tip 的新运行结果。

- 目标原 HEAD：`e0fa445bd12d3aaf8b54512d2687606a57f7e8d5`，`codex/p1-remaining`。
- 固定来源：`062ea4c00eab7b55fedb7de1b7aa0282866a8a88`；merge-base：`e54f8687213a86251f6c284d2cdbc76db94e722b`。
- 新增范围：`checks/context-turn3-a4e/`，准备 51 文件＋结果 83 文件，合计 134 个纯新增 blob；没有其他来源差异。
- 实际测量 HEAD：`1ae0f66e5d0594c0627f17a6648b5e70956c8cfb`；固定 worker source pin：`a4e346d4a4062e3635d6c511b0fdb0d4bd70158e`。
- 正常 merge commit：`f31fa8b90eb6637b6dc452e303a8b9e9bc6890cf`。
- merge tree：`c69bef4dcecd7c9d424070ccc26ef72c9cf9ce86`，与独立条目并集、`git merge-tree` 和提交前 index tree 一致。
- 目标全部 18,766 个旧条目的 mode／type／blob 保留，包括用户确认的 74-A 文档；产品树及全部 `.scratch/` 外条目不变。
- 正常 pre-commit：`SKIP`，`no maintained content to check`；没有绕过或修改 hook，没有调用 `pnpm check`。

## 原始测量核对

从固定 Git 原 blob 独立核对 5 份 receipt、15 份 plan／stdout／stderr 的 SHA256 和 3 份 compare 报告，全部通过。baseline／restored 为 PASS；c01–c03 均为唯一指定目标的真实 TEST_FAILED，指定诊断来自该目标默认捕获内的 panic，3 个 KILLED 有效。每份输出的完整 proof 都证明 Fx shutdown 后两次 Run 为 Completed、Attempt 无 InFlight、ToolCall／Terminal 为空、登记 fake 无 live。外层 command_complete 正常，额外 wrapper `signals_sent=0`；这不表示产品自身生命周期没有发信号。

299 份 source pin 文件与 Git 原 blob 逐项一致；worker 为固定 pin 加归档 fixture。171 个实际 receipt inputs 在各自运行前后稳定，每次变异只改变 `run_manager.rs`，变异字节、SHA、applied diff 与逐点原字节恢复记录一致；最终恢复输入与 baseline 相同。runtime／私有短根 manifest 哈希、环境 gate 与原始释放回执均绑定不变。本 merger 只读取归档，没有重新检查当前进程、runtime 或私有短根。

历史 sweep/root 快照与 a4e 在 `verificationView.ts`、`verificationView.test.ts` 两处不同，已验证 root manifest 对应 e54f8687；两处不在本批 171 个 inputs 内。不能把 owning root 全树称为 a4e，也不能把本批固定 worker 测量扩展成新 tip、UI、完整 hook、真实模型、原生或用户验收。

原始入口：[RESULT](../../checks/context-turn3-a4e/RESULT.md)、[context3-results.json](../../checks/context-turn3-a4e/context3-results.json)。本轮复核：[receipt-verification.json](receipt-verification.json)、[source-blobs.json](source-blobs.json)、[preflight.json](preflight.json)；独立静态核对脚本保存在 [audit.py](audit.py)，未执行归档内的测量驱动。

## 合并与保护

复用 clean worktree `/Users/nineofour/.codex/worktrees/durio-p1-fix-68-requirement-view/Durio-desktop`，保留旧分支 `codex/p1-merge-sweep-pilot` 于 `71b52b948c84cbb06d8adf51d2bf6d02aae034fb`，从 e0fa445b 创建 `codex/p1-merge-context-turn-evidence`。正常执行 `git merge --no-commit --no-ff` 固定来源；提交前核实索引只有指定 134 个新增文件，与独立预测树完全一致，然后正常提交。

[merge-index-readback.json](merge-index-readback.json) 与 [merge-readback.json](merge-readback.json) 绑定实际索引树、双亲、提交及 clean 状态；`merge-commit.stdout.txt`／`merge-commit.stderr.txt` 保存正常提交和 hook 原字节。本报告及核对文件另走普通归档文档提交；集成分支只在再次确认仍为 e0fa445b／clean 后 `--ff-only`，完成后回读全部旧条目与新增 134 blob，并核实两树 clean。

既有准备文件、3022 份更早 sweep 归档、旧 INVALID／LEGACY_INVALID、ordinary4、memory10、59／64 等证据全部保留。本轮没有重跑 Rust 或产品测试，没有处理任何进程、真实数据、GUI、模型、凭证、签名或 TCC；没有清理旧证据或二进制，没有改票、push、main 合并或 GitHub 操作。
