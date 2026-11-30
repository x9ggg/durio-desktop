# 136：快照文件名与 replaced 目录布局只在一处解析

ID: 136
Type: task
Status: ready-for-agent
State: closed
Resolution: completed（2026-11-30 用户接受）
Assignee: none
Blocked by: none
Parent: 125
Stage: P2
GitHub: none
GitHub last known: not-created
Sync: pending（2026-11-30 用户接受、本地 closed／completed 并快进合入 main；远端恢复并获授权后创建真实映射并回读）
Updated: 2026-11-30（用户接受并快进合入 main）

父规格：[125：数据生命周期](125-data-lifecycle.md)。沿用其已确认范围、领域契约、测试接缝与授权边界；编号为本地编号。来源是规格 125 集成分支的代码评审（`~/Durio-artifacts/p2-125-int/review/code-review.md`，评审对象 `int/data-lifecycle-125` `1ec642532`）的 S-5。评审修复轮没有修这一条，由 GPT 6.2 Astra 代用户裁定另开本票。未批准实施。

**现象：** 迁移前快照文件名 `core-v<版本>-<UUIDv7>.db` 的解析、保存时间的提取，以及 `replaced/core-<毫秒>` 的目录布局，在 `trace_cleanup.rs` 和 `snapshot_restore.rs` 各写了一份。票 128 复用了 `snapshot_restore::options()`，票 130 找应用内副本时没有复用。命名规则以后一改，两处会不一致，彻底清除就可能漏掉副本。这违反「一个决定只放一处」。

## Acceptance criteria

- [ ] 快照文件名的解析与 `replaced/` 的布局只在一处定义，快照恢复、快照保留（128）和彻底清除找副本（130）都用它。
- [ ] 行为不变：现有的快照恢复、快照保留、彻底清除用例全部通过，列出的应用内副本与现在一致（含 `.db.partial`）。

## Scope and verification

只做归并，不改命名规则，不改行为。验证沿用[父规格的 Testing Decisions](125-data-lifecycle.md#testing-decisions)：接缝 ①。

## Comments

- 2026-11-28：按 Astra 对评审修复范围的裁定新建。未认领；未推送、未写 GitHub。
- 2026-11-30，实现并入 `int/audit-fixes-20261130`（待用户接受）：来源分支 `swarm/p2-followups` 提交 `4c7aa119b`（合并 `3bedece9b`），经独立核验 `verifier-rust` 通过（board #35）。
  - 改动：将迁移前快照文件名（`core-v<版本>-<UUIDv7>.db[.partial]`）解析与 `replaced/core-<毫秒>` 目录布局统一收口在 `apps/desktop/src-tauri/src/snapshot_restore.rs`，`trace_cleanup.rs` 直接复用同一实现并同步改用 `CoreStore::lock` 保持锁中毒安全，保留原有 `.db.partial` 与副本列举行为。
  - 状态改为「已实现，待用户接受」；未并入 `main`，未推送、未写 GitHub。
- 2026-11-30，用户接受并本地合入 `main`：用户回复「全按推荐推进」，批准接受本票并快进 `main`（`09e824e4a` → `e716914c4`，来源 `int/audit-fixes-20261130`）。本地状态置为 `closed`／`completed`；未推送、未写 GitHub。
