# 131：Trace 导出与范围越权

ID: 131
Type: task
Status: ready-for-agent
State: open
Assignee: durio-impl-131（2026-11-27 认领，分支 `impl/131`）
Blocked by: 132
Parent: 125
Stage: P2
GitHub: none
GitHub last known: not-created
Sync: pending（2026-11-27 本地新建；远端恢复并获授权后创建真实映射并回读）
Updated: 2026-11-27（新建）

父规格：[125：数据生命周期](125-data-lifecycle.md)。沿用其已确认范围、领域契约、测试接缝与授权边界；编号为本地编号。

**What to build:** 用户在 Run 列表里选中 Run，或选「某日期之前的全部」，点「导出…」，选一个目录。得到一个应用外可读的导出包：manifest、按实体的 JSONL、附件与映射、`usage.csv`。导出经过脱敏扫描。同时证明 Run 里的 Agent 读不到 durio 存下的 Trace。

**Blocked by:** [132](132-run-list-pages-off-main-thread.md)（Run 列表的选择）。

## Acceptance criteria

- [ ] 导出用一个读事务的一致快照生成：
  - `manifest.json`：格式版本、范围、时间点、应用版本、脱敏说明、缺口清单；
  - 按实体的 JSONL；
  - `attachments/`：按内容标识命名，并附映射；
  - `usage.csv`。

  这些内容与实际记录一致，引用关系保留，不重复算账。

- [ ] `usage.csv`：每次 Attempt 的每个测量版本一行，另附按 Run 和按币种的小计行。缺失值留空，并有一列说明「未上报」「估算」或「真实为 0」，不写成 0；列出覆盖范围。
- [ ] 已清理内容的 Run 只导出骨架，并标「内容已清理」。导出不含凭证、Provider 私有状态与索引。如果 129 尚未合入，用直接写入「已清理」状态的夹具验证这一条。
- [ ] 目标目录由用户每次选择。脱敏扫描命中已知凭证时导出失败并说明原因，不留半成品目录；正常导出的目录里没有已知凭证明文。
- [ ] 经真实 Run 入口，Run 里读应用数据区里的核心库、Blob 与 `ledger/` 被拒。

## Scope and verification

规格第 7、8 节。先核实诊断导出的脱敏扫描（`diagnostics/export.rs`）能否直接用于导出目录，以及 Seatbelt 禁区（`supervisor.rs:479-488`）是否覆盖整个应用数据区。授权只读查询接口不在本票范围。

验证沿用[父规格的 Testing Decisions](125-data-lifecycle.md#testing-decisions)：接缝 ①②③。本票通过只证明本切片。

## Comments
