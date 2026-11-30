# 134：按日期选中时只数个数，不读出整个集合

ID: 134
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
Sync: pending（2026-11-30 用户接受、本地 closed／completed 并快进合入 main；da-E 夹具计时待按需补做；远端恢复并获授权后创建真实映射并回读）
Updated: 2026-11-30（用户接受并快进合入 main）

父规格：[125：数据生命周期](125-data-lifecycle.md)。沿用其已确认范围、领域契约、测试接缝与授权边界；编号为本地编号。来源是规格 125 集成分支的代码评审（`~/Durio-artifacts/p2-125-int/review/code-review.md`，评审对象 `int/data-lifecycle-125` `1ec642532`）的 P-7。评审修复轮没有修这一条，由 GPT 6.2 Astra 代用户裁定另开本票。未批准实施。

**现象（读代码得出，耗时未实测）：** Run 列表选了「某日期之前的全部」后，前端每次收到 Run 状态变化都重新调用 `count_selected_runs`（`RunsPanel.tsx` 里的 effect 依赖 `revision`）。宿主为了数个数，在核心库锁内把整个选中集合的 Run 身份读出来再取长度（`main.rs` 的 `count_selected_runs`、`store/runs.rs` 的 `selected_runs`）。

在 100 万条 Run 的库上，选了日期又有 Run 在跑时，每个 RunChanged 事件都要读出约 100 万个身份，主线程上的同步命令随之等锁。

## Acceptance criteria

- [ ] 计数由数据库直接数出（`SELECT count(*)`），不读出身份集合；结果与原来一致。
- [ ] 前端只在选择条件变化时重新计数，不随每次 Run 状态变化重算。翻页期间有新 Run 写入时，显示的数字如何更新要写明并有用例。
- [ ] 在 da-E 夹具上实测改动前后一次计数的耗时，写进 Comments。

## Scope and verification

只改计数这一条路径。清除与导出在执行时仍按日期求出集合，不在本票范围。验证沿用[父规格的 Testing Decisions](125-data-lifecycle.md#testing-decisions)：接缝 ① 与 ③。与[票 133](133-cleanup-preview-lock-time.md)共用夹具。

## Comments

- 2026-11-28：按 Astra 对评审修复范围的裁定新建。未认领；未推送、未写 GitHub。
- 2026-11-30，实现并入 `int/audit-fixes-20261130`（待用户接受）：宿主侧来自 `swarm/p2-followups` 提交 `4c7aa119b`（合并 `3bedece9b`，`verifier-rust` #35 通过），前端侧来自 `swarm/frontend-cleanup` 提交 `c19ee27a8`（合并 `3ddf5c682`，`verifier-ts` #23 通过）。
  - 改动：宿主 `store/runs.rs`、`run_manager.rs`、`main.rs` 改为直接执行共享 `selection_where` 的 SQL `SELECT count(*)`（`count_selected_runs`），不再读出整个 Run 身份集合；前端 `RunsPanel.tsx` 与 `runsPanelView.ts`（`followSelectedRunCount`）只在 `workspaceId` 与 `before` 日期选择条件真正变化时计数，不随每次 `EVENT_RUN_CHANGED`／翻页重算，并在注释与单测中明确翻页期间有新 Run 写入时的显示语义（过去日期不受影响；未来日期保留选择时的快照，更改或重选时重算；实际预演与执行仍按当时数据库现算）。
  - 未验证项：da-E 100 万条 Run 夹具上的改动前后一次计数耗时尚未实测，若用户要求可与票 133 一并补跑。
  - 状态改为「已实现，待用户接受」；未并入 `main`，未推送、未写 GitHub。
- 2026-11-30，用户接受并本地合入 `main`：用户回复「全按推荐推进」，批准接受本票并快进 `main`（`09e824e4a` → `e716914c4`，来源 `int/audit-fixes-20261130`）。本地状态置为 `closed`／`completed`；未推送、未写 GitHub。
