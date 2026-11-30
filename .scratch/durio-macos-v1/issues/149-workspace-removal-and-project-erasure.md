# 149：Workspace 移除与项目彻底清除（ProjectErasure 账本重放）

ID: 149
Type: task
Status: ready-for-agent
State: closed
Resolution: completed（2026-11-30 用户接受）
Assignee: none
Blocked by: 144, 148
Parent: 141
Stage: P2
GitHub: none
GitHub last known: not-created
Sync: pending（2026-11-30 用户接受、本地 closed／completed 并快进合入 main；远端恢复并获授权后创建真实映射并回读）
Updated: 2026-11-30（用户接受并快进合入 main）

父规格：[141：多项目与多 Workspace 底座](141-multi-project-and-multi-workspace.md)。沿用其已确认范围、领域契约、测试接缝与授权边界；编号为本地编号。

**What to build:** 完成持久化 P2 在本规格内的两项核心收尾（Q4／Q6 裁定）：交付 `remove_workspace`（活跃执行拒绝、软移除保留历史并标「Workspace 已移除」、删除草稿与 `providers.noindex/` 等派生目录、不动磁盘文件），以及 `storage_usage`、`preview_project_erasure`、`erase_project`（全表叶到根原子删除、`ledger::Entry::ProjectErasure` 与幂等重放、共享 Blob 自动保留），并在 `ProjectPage.tsx` 整合完整的「工作目录」管理与「危险区」界面。

**Blocked by:** [144](144-project-identification-and-project-page.md)（`ProjectPage.tsx` 骨架）、[148](148-cross-workspace-task-target-selector-and-instructions.md)（含传递依赖 [145](145-multi-workspace-host-and-provider-private-dirs.md)–[147](147-per-workspace-terminals-git-read-and-review-scopes.md) 的全部多 Workspace 运行时与表关系）。

## Acceptance criteria

- [x] **Workspace 移除（`remove_workspace(workspace_id)`）**：
  - 活跃执行拦截（**Q6 裁定**）：复用票 130／137 同源谓词（`store::erasure::standing()`／`UNSETTLED_WRITERS`），若该 Workspace 存在未结束／暂停 Run、运行中终端或后台作业、在途 Git 面板操作或未确认收束进程，拒绝移除并逐项列出阻塞资源；
  - 核心库事务：写入 `workspace.removed_at = now`、删除该 Workspace 的 `buffer_draft`、若为项目 `active_workspace_id` 则切至项目内下一个可用未移除 Workspace（无则置 `NULL`），同时完整保留 `workspace` 行及全部历史 Run／Session／Task／Change Batch／Code Checkpoint／Verification 记录（读回带 `removed: true` 并展示「Workspace 已移除」）；
  - 提交后卸载该根的 `FileWatch`（共享 `.git` 不误伤同仓另一 worktree），删除 `providers.noindex/*/<workspace-id>/`、`index.noindex/<workspace-id>/`（若存在）与 `copies/<workspace-id>/`（若存在）；**绝不触碰磁盘上的 Workspace 文件**；后续重新添加同一目录不撞 `UNIQUE`。
- [x] **存储占用统计（`storage_usage(project_id)`）**：返回项目与全局数据区占用（核心库估算／行数、独占 vs 共享 Blob 字节、`providers.noindex/`、`backups/`、`replaced/`），供项目页危险区展示。
- [x] **项目彻底清除（`preview_project_erasure(project_id)` 与 `erase_project(project_id, copy_choice)`，Q4／Q6 裁定）**：
  - 若该项目下任意 Workspace 存在未结束／暂停 Run、运行中终端或后台作业、在途 Git 操作或未确认收束进程，拒绝清除并逐项列出阻塞资源，绝不产生部分删除；
  - 扩展 `ledger::Entry::ProjectErasure { at, project_id }` 与幂等 `ledger::replay()`（覆盖快照恢复及后续完整备份恢复）；提交前先写账本落盘（沿用票 129／130 两段耐久语义）；
  - 单 SQLite 事务按严格外键叶到根顺序删除该项目及旗下全部 Workspace 在核心库中的全部记录（含 `project_tab_layout`、`file_save` 按 `workspace_id`、`history_gap` 按 `project_id` 等全表）；测试经 `CoreStore::rows_holding_for_test` 核实目标 `project_id` 及全部 `workspace_id` 残余行数为 **0**；
  - 共享 Blob 由既有 `CoreStore::release_blob` 自动保留；全局设置、模型服务配置、价格簿、工具链登记、其他 Project 及磁盘上的项目文件 **100% 完好**；
  - 提交后卸载监听，删除全部子 Workspace 的 `providers.noindex/*/<ws-id>/`、`index.noindex/<ws-id>/`、`copies/<ws-id>/`，以及用户显式勾选的应用内副本（晚于该项目最早记录的迁移前快照、`.db.partial`、`replaced/`）；
  - 对清除前的迁移前快照执行 `snapshot_restore` 并重启，`ledger::replay()` 重放 `ProjectErasure` 后该项目**绝不复活**。
- [x] **`ProjectPage.tsx` 完整整合**：
  - 「工作目录」分节整合列出未移除 Workspace（路径、可用性／TCC 状态、Git 分支摘要、监听状态、说明文件加载开关），并提供添加（票 145）、重新定位（票 145）与移除（本票）操作及各自确认／阻塞提示框；
  - 「危险区」分节展示 `storage_usage` 与「彻底清除项目应用内数据」确认框（写明删除范围、不删除范围、共享附件提示、应用内副本逐份勾选框默认不勾选，并如实说明外部导出与 Time Machine 不受控制、文件删除非安全擦除）。

## Scope and verification

对应父规格第 2.5 节与第 3 节前 2 项（Track B5）。主要变更范围：`apps/desktop/src-tauri/src/store/erasure.rs`、`store/projects.rs`、`project_erasure.rs`（或 `trace_cleanup.rs`）、`ledger.rs`、`storage_usage.rs`（新）、`workspace.rs`、`main.rs`、`crates/protocol/src/app.rs`、`apps/desktop/src/ProjectPage.tsx`、`projectErasureView.ts`（新）。

实施前先核实核心库中全部引用 `project(id)` 与 `workspace(id)` 的外键表清单，确保无漏删或外键约束失败。本票不含完整备份／恢复、核心库损坏移旁与 FTS5（归后续紧凑收尾规格）。

验证沿用[父规格的 Testing Decisions](141-multi-project-and-multi-workspace.md#testing-decisions)：接缝 ①（双 Project＋共享 Blob＋全表实体夹具的移除与彻底清除、残余行数为 0、他项目与全局配置及磁盘完好、活跃执行拒绝、快照恢复后 `ProjectErasure` 账本重放不复活）、接缝 ②（双 Workspace 真实 Run 后移除其一，确认仅删除对应 `providers.noindex/pi-sdk/<ws-id>/` 不影响另一 Workspace）与接缝 ③（`projectErasureView.test.ts` 覆盖确认框删／不删范围、共享附件提示、副本默认不勾选与占用格式化）。本票通过只证明 Track B5 切片。

## Comments

- 2026-11-30：从[父规格 141](141-multi-project-and-multi-workspace.md)拆出，`Status: ready-for-agent`，`State: open`，尚未批准实施。
- 2026-11-30，实现与核验（分支 `ticket/149-workspace-removal-project-erasure` @ `ff1168a79`，Wave 5，线性快进集成于 `int/p2-multi-workspace-141`，待用户接受）：完成 `remove_workspace`（复用同源 Q6 阻塞谓词 `UNSETTLED_WRITERS`／`UNSETTLED_TOOL_CALL`、软移除保留历史、删除草稿与 `providers.noindex/` 等派生目录、磁盘不动）、`storage_usage`、`preview_project_erasure`（含去重 `warnings`）与 `erase_project`（46 张项目表严格外键叶到根原子删除 `rows_holding_for_test == 0`、共享 `GRACE_MS` 与按 Blob 引用检查保留共享 Blob、`Entry::ProjectErasure` 两段账本耐久与 `snapshot_restore` 后重放不复活、符号链接安全派生目录与可选副本清理），以及 `ProjectPage.tsx` 完整「工作目录」与「危险区」整合和 `projectErasureView.ts`（含 `WORKSPACE_INSTRUCTIONS_CHANGED` 同步与可关闭清除结果横幅）。双路独立核验通过：`verifier-ts`（#147，复核 `ff1168a79` 全部 #142 修复，Biome `lint:ts` 242 文件 0/0、desktop TS 754/754 与 `build` 通过）与 `verifier-rust`（#148，复核 `ff1168a79` 全部 #143 修复，clippy 0 警告、targeted Rust 32/32 及接缝 ② 双 Workspace Gateway/Pi-SDK E2E＋macOS CSBackup 3/3 通过）。保持 `State: open（已实现于 int/p2-multi-workspace-141，待用户接受）`；未推送、未写 GitHub。
- 2026-11-30，用户接受并本地合入 `main`：`int/p2-multi-workspace-141` 完成双轴 `code-review` 修复（`934e28684`、`d1aa8a4ee`，含软移除工作目录归档历史展示与 `prune_removed_workspace_tabs` 严格 JSON 报错），独立复审获准（`review-spec` 0 findings #166、`review-standards` 0 hard violations #172），完整 `pnpm check` exit 0（986 JS／TS ＋ 1,508 Rust）。按用户授权（「没问题就合入」），`main` 从 `da6290dab` 快进至 `d1aa8a4ee`；本地状态置为 `closed`／`completed`；未推送、未写 GitHub。
