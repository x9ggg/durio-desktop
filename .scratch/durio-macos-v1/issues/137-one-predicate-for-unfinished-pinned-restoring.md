# 137：「未结束」「固定」「恢复中」各只有一种判定

ID: 137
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

父规格：[125：数据生命周期](125-data-lifecycle.md)。沿用其已确认范围、领域契约、测试接缝与授权边界；编号为本地编号。来源是规格 125 集成分支的代码评审（`~/Durio-artifacts/p2-125-int/review/code-review.md`，评审对象 `int/data-lifecycle-125` `1ec642532`）的 S-6。评审修复轮没有修这一条，由 GPT 6.2 Astra 代用户裁定另开本票。未批准实施。

**现象：** 评审时这几个判定各写了不止一遍：

- 「Run 未结束」有两种写法：`status IN ('accepted','running')` 与 `ended_at IS NULL`（`store/checkpoints.rs`、`store/cleanup.rs`）。
- 「固定」「恢复中」既在 `checkpoint_retention::judge` 里判断，又以 SQL 写在 `store/erasure.rs` 与 `store/checkpoints.rs` 两处。

事务内再核对一次是有意的设计，要保留；问题只是同一个谓词各写一遍，改一处容易漏另一处。这违反「一个决定只放一处」。

评审修复轮已经让内容清理与彻底清除共用「仍有进程在写」的谓词（P-3），并让恢复的了结与保护共用同一事实（D-1）。本票处理剩下的重复。

## Acceptance criteria

- [ ] 先列出评审修复合入后还剩哪些重复，写进 Comments。
- [ ] 「Run 未结束」只有一种判定；两种写法如果在某些状态下结果不同，先说明差在哪里、哪个对，再归并。
- [ ] 「固定」「恢复中」的判定只定义一次，保留规则与事务内最后核对都用它。
- [ ] 行为不变：检查点保留、内容清理、彻底清除的现有用例全部通过；删除事务内的最后核对仍在。

## Scope and verification

只做归并。两种「未结束」写法若结果不同，按哪个为准属于产品行为，先在 Comments 里提出，不自行决定。验证沿用[父规格的 Testing Decisions](125-data-lifecycle.md#testing-decisions)：接缝 ①。

## Comments

- 2026-11-28：按 Astra 对评审修复范围的裁定新建。未认领；未推送、未写 GitHub。
- 2026-11-30，实现并入 `int/audit-fixes-20261130`（待用户接受）：来源分支 `swarm/p2-followups` 提交 `4c7aa119b`（合并 `3bedece9b`），经独立核验 `verifier-rust` 通过（board #35）。
  - 剩余重复盘点（125 评审修复合入后）：①「Run 未结束」同时存在 `status IN ('accepted','running')` 与 `ended_at IS NULL`（`store/checkpoints.rs`、`store/cleanup.rs` 等）；②「批次已固定」与「批次恢复中」在 `checkpoint_retention::judge`（Rust 侧）以及 `store/checkpoints.rs`、`store/erasure.rs`（SQL 侧）重复定义。
  - SQLite CHECK 等价证明：`apps/desktop/src-tauri/src/store.rs:140,149` 在 `run` 表建表约束上强制要求 `status TEXT NOT NULL CHECK (status IN ('accepted', 'running', 'completed', 'failed', 'aborted'))` 与 `CHECK ((status IN ('completed', 'failed', 'aborted')) = (ended_at IS NOT NULL))`；因此在任意合法数据库状态下，`status IN ('accepted', 'running')` 与 `ended_at IS NULL` 严格等价、不可能分叉，归并无产品语义变化。
  - 改动：收口为唯一 SQL 谓词 `run_unfinished`（`store/runs.rs`）、`batch_pinned` 与 `batch_restoring`（`store/checkpoints.rs`，复用 `store::restore::restoring`），并将 `RetentionCandidate.restoring` 传入 `checkpoint_retention::judge` 替换 Rust 侧重复判断；保留删除／清理事务内的全部最后核对。
  - 状态改为「已实现，待用户接受」；未并入 `main`，未推送、未写 GitHub。
- 2026-11-30，用户接受并本地合入 `main`：用户回复「全按推荐推进」，批准接受本票并快进 `main`（`09e824e4a` → `e716914c4`，来源 `int/audit-fixes-20261130`）。本地状态置为 `closed`／`completed`；未推送、未写 GitHub。
