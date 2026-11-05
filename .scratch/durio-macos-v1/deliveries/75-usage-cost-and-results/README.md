# 票 75 交付：有来源的用量、参考费用与结果率

责任票：[75](../../issues/75-usage-cost-and-results.md)。分支 `codex/p1-75-usage-cost-and-results`，基线 `056f99be`。价格来源、币种换算与改价重估是设计分歧，**未实现**，见 [design-question.md](design-question.md)。

| 路径 | 内容 |
| --- | --- |
| `plans/*.json` | `pnpm check:evidence` 的计划 |
| `checks/red-*`、`checks/green-*` | 本票新行为的 RED 与 green 原始记录 |
| `checks/manual-*` | 手工变异复核：基线、变异运行与比较结果 |
| `checks/pre-commit-*` | 提交 hook（`pnpm check`）的原始输出，首行注明输入 |
| `checks/crapper-*`、`dryer-*`、`mutator-*` | 质量工具的原始输出，口径写在各文件首行 |
| `native/` | 原生观察：截图、AX 文本与宿主日志（隔离 HOME、假上游） |

## 接口变化

- 协议新增 `TaskOutcome`、`TaskResult`、`TaskResults`（在 `crates/protocol/src/verification.rs`）。它们是 Tauri 视图类型，不是控制帧，所以 `PROTOCOL_VERSION` 保持 11。
- 新增 Tauri 命令 `task_results(workspaceId)`。
- 没有新迁移。
- 前端从 `runView.ts` 导出了 `COUNTS` 与 `Count`。
