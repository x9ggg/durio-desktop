# 票 75 交付：有来源的用量、参考费用与结果率

责任票：[75](../../issues/75-usage-cost-and-results.md)。分支 `codex/p1-75-usage-cost-and-results`，基线 `056f99be`。价格来源、币种换算与改价重估的设计分歧见 [design-question.md](design-question.md)。2026-11-06 用户裁定三项均采用 A，已实施，见票内「HITL 裁定实施」。

| 路径 | 内容 |
| --- | --- |
| `plans/*.json` | `pnpm check:evidence` 的计划 |
| `checks/red-*`、`checks/green-*` | 本票新行为的 RED 与 green 原始记录 |
| `checks/manual-*` | 手工变异复核：基线、变异运行与比较结果 |
| `checks/pre-commit-*` | 提交 hook（`pnpm check`）的原始输出，首行注明输入 |
| `checks/crapper-*`、`dryer-*`、`mutator-*` | 质量工具的原始输出，口径写在各文件首行 |
| `native/` | 原生观察：截图、AX 文本与宿主日志（隔离 HOME、假上游）。`hitl-*` 为裁定实施后的观察 |

## 接口变化

- 协议新增 `TaskOutcome`、`TaskResult`、`TaskResults`（在 `crates/protocol/src/verification.rs`）。它们是 Tauri 视图类型，不是控制帧，所以 `PROTOCOL_VERSION` 保持 11。
- 新增 Tauri 命令 `task_results(workspaceId)`。
- 首轮没有新迁移。HITL 实施后新增迁移 1 条：价格规则表 `price_rule` 与汇率表 `exchange_rate`。
- HITL 实施后，协议新增 `PriceRule`、`ExchangeRate`、`PriceBook`、`NewPriceRule`、`NewExchangeRate`、`PriceBookAnswer`，也都是 Tauri 视图类型，`PROTOCOL_VERSION` 仍为 11。新增命令 `price_book`、`save_price_rule`、`save_exchange_rate`。
- 前端从 `runView.ts` 导出了 `COUNTS` 与 `Count`。

## 2026-11-06 稳定服务身份纠错

本票因独立预审确认的服务同名串价重开。修复与新证据见 [service-identity-fix](service-identity-fix/README.md)；本文件以上材料保留为历史证据，不代表已覆盖该缺陷。
