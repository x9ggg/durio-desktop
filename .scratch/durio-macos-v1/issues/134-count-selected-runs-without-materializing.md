# 134：按日期选中时只数个数，不读出整个集合

ID: 134
Type: task
Status: ready-for-agent
State: open
Assignee: none
Blocked by: none
Parent: 125
Stage: P2
GitHub: none
GitHub last known: not-created
Sync: pending（2026-11-28 本地新建；远端恢复并获授权后创建真实映射并回读）
Updated: 2026-11-28（新建）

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
