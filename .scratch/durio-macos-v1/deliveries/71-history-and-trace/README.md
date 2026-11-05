# 票 71 交付：重开后查询历史与完整 Trace

责任票：[71](../../issues/71-history-and-trace.md)。分支 `codex/p1-71-history-and-trace`，基线 `80123e33`。设计分歧见 [design-question.md](design-question.md)（Q1 迟到 usage、Q2 遗留 inFlight Attempt）；2026-11-06 用户裁定均采用 A 并已实施，见票内「HITL 裁定实施」。

| 路径 | 内容 |
| --- | --- |
| `plans/*.json` | `pnpm check:evidence` 计划 |
| `checks/red-*`、`checks/green-*` | 本票新行为的 RED／green 原始记录 |
| `checks/green-existing-*` | 既有用例在本分支上的复跑（AC3／AC4／AC5 现状证据，非本票新行为） |
| `checks/pre-commit-*` | 提交 hook（`pnpm check`）原始输出与对应输入 |
| `checks/crapper-*`、`dryer-*`、`mutator-*` | 质量工具原始输出，口径写在各文件首行 |
| `native/` | 原生观察截图、宿主日志与核心库回读（隔离 HOME、假上游） |

## 接口变化

HITL 实施后：协议 v11（`AttemptState::Unrecorded`、`AttemptUsage.late`），迁移 1 条（`attempt.late_usage`、`attempt.abandoned_at`），假上游新增 `late-usage` 场景。首轮（裁定前）无协议、无迁移。`toolRecordsText(records, tool, requests)` 与 `recordsText(records, attempt)` 的前端签名改为带上 ToolCall／Attempt，以区分「内容缺失」「尚未结束」「未保存（采集缺口）」。宿主历史读取（`attempt_records`、`tool_call_records`）改为校验 Blob 内容与标识。
