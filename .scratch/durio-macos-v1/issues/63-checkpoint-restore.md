# 63：按检查点拒绝与恢复改动

ID: 63
Type: task
Status: ready-for-agent
State: open
Assignee: Claude Code 本地会话（2026-11-04 起由 P1 剩余票协调者派发 implementer 子 agent；分支 codex/p1-63-checkpoint-restore，自集成分支 codex/p1-remaining 认领提交起）
Blocked by: 59, 62
Parent: 47
Stage: P1
GitHub: none
GitHub last known: not-created
Sync: pending（仅本地发布；恢复后按真实映射同步正文、父子及阻塞关系）
Updated: 2026-11-04（认领实施）

父规格：[47：P1 创建并运行](47-p1-create-and-run.md)。沿用其已确认范围、领域契约、验证规则与授权边界；编号为本地编号。

**What to build:** 先核对写入者、版本和恢复材料；冲突默认整批暂缓，部分恢复逐项报告实际结果。

**Blocked by:** [59：撤销授权与停止进程树](59-revoke-and-stop-tree.md)、[62：按实际版本审阅与接受改动](62-version-bound-review.md)。

## Acceptance criteria

- [ ] 逐文件拒绝或整批恢复前，先核实写入者已收束，并预检当前对象、版本、权限和完整恢复材料；停止未决时不开始恢复。
- [ ] 同一批任一文件有后续改动或冲突时默认整批暂缓，用户可明确选择合并或只恢复无冲突项，不静默覆盖自己的修改。
- [ ] 恢复保留恢复前依据，逐项报告成功、未动、冲突和未知；不做全目录盲回滚，不误删后来同名对象，不清除历史。
- [ ] 恢复生成的新版本使相关接受、Verification 和 Provider 上下文重新判断，不继承旧已通过状态。
- [ ] 验证非 Git 基线准确恢复、删除／重命名、后续同名文件、材料缺失及部分失败；部分恢复不冒充整批成功。

## Scope and verification

使用已有受保护检查点，不引入 Git 工作流或完整备份管理。

验证沿用[父规格的 Testing Decisions](47-p1-create-and-run.md#testing-decisions)与[18 行验收映射](47-p1-create-and-run.md#18-行验收映射)；本票通过只证明本切片，不自动宣告整个 P1 通过。领域依据：[票 9](09-file-git-recovery.md)、[票 20](20-workbench-prototype.md)、[票 22](22-project-workbench.md)、[票 10](10-execution-lifecycle.md)。以现行决议为准，原型与旧记录不覆盖父规格的收口顺序。

## Comments

- 2026-11-03：用户确认 29 张纵向切片后，本票作为 47 的子票在本地发布；标题、范围与直接依赖沿用已确认方案。未认领、未实施、未提交、未推送或写 GitHub，父票 47 保持不变。
- 2026-11-03：票 51 交接（协调者登记）：恢复写入前须调用 `Buffers::before_overwrite(workspace, run, targets)`（`None` 无未保存缓冲；`Save`／`Discard` 用户已决定；`WriteFirst` 缓冲保留、写后由监听标出；错误时不写），并在原生 WebView 中观察该门控对话框——这是票 51 第 3 项在真实写入者上的落地证据。
- 2026-11-03：票 62 交接（协调者登记）：批次结果是与基线同构的检查点，经 `CoreStore::review_batch`、`checkpoint_objects` 读取；`Review::batches` 给出每项改动的 baseline／result／current，`current ≠ result` 即有后续改动，可作整批暂缓依据；恢复写入走 `WriteCoordinator`，不删改 `change_acceptance` 记录，并记录恢复来源供 `review::sources` 标示（否则显示为「归属不确定」）。
- 2026-11-04：票 59 交接（协调者登记）：恢复前须看 `RunSummary.unsettled_processes` 或 ToolCall 的 `collection` 是否为 Pending——收束未确认的命令仍持有写入归属（`hold_until_settled`），不得在其上恢复。
- 2026-11-04：前置已关闭，认领实施；本票分支 `codex/p1-63-checkpoint-restore`。未推送、未写 GitHub。
