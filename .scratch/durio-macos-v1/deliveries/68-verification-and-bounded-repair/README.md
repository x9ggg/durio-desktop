# 票 68 交付：判断完成、复用证据与有限修复

责任票：[68](../../issues/68-verification-and-bounded-repair.md)。分支 `codex/p1-68-verification-and-bounded-repair`，基线 `ffed8c55`。

## 目录

| 路径 | 内容 |
| --- | --- |
| `plans/*.json` | `pnpm check:evidence` 的检查计划（RED／green） |
| `checks/red-*`、`checks/green-*` | `check:evidence` 原始记录 |
| `checks/pre-commit-*.txt` | 提交时 pre-commit hook（`pnpm check`）的原始输出 |
| `checks/crapper-*.txt`、`dryer-*.txt`、`mutator-*.txt` | 质量工具原始输出（首行写明口径） |
| `native/` | 原生 WebView 观察（见其 README） |

## 接口摘要（供协调者与并行票）

- **控制协议未变**：`PROTOCOL_VERSION` 仍为 7；Gateway、`crates/protocol/src/control.rs`、`app.rs` 未改。
- **协议新增类型**（`crates/protocol/src/verification.rs`，`lib.rs` 注册，`pnpm protocol:gen` 生成）：`ItemJudgment`、`VerifyReport`、`GapAcceptance`、`EndWithGaps`、`ConfirmRequirement`、`ExtendRepair`、`DecisionOutcome`、`RepairBudget`、`RepairGrant`、`RepairStopKind`、`RepairStop`、`RepairState`。**修改**：`VerificationView` 增加 `report: Option<VerifyReport>`、`repair: RepairState`、`acceptances: Vec<GapAcceptance>`。
- **Tauri 命令（新增）**：`end_with_gaps(request: EndWithGaps)`、`confirm_requirement(request: ConfirmRequirement)`、`extend_repair(request: ExtendRepair)`，均返回 `DecisionOutcome`（`main.rs`）。
- **核心库迁移 1 条**（`-- 票 68：`，追加在票 67 之后）：`verification_confirmation`（需求条目的用户确认：当时的条目 JSON、说明、磁盘清单 Blob）、`verification_gap_acceptance`（带缺口结束：计划、理由、当时结论——CHECK 只允许 failed／unverified——与缺口 JSON）、`repair_grant`（预算延长，只追加）。batches／pauses／turns 与票 67 的升级夹具已撤掉这三张表。
- **宿主**：`verification::judge`（`stale`、`confirmation_stale`、`report`）、`verification::repair`（`DEFAULT`／`GRANT`＝3 轮／30 分钟／20 次 ModelRequest、`STALL_LIMIT`＝2、`started`、`state`、`held`）、`verification::start` 改为 `Result<Option<Started>, String>`（Err＝这次复验不运行的原因与下一步）、`verification::tool_line`、`Verification::{end_with_gaps, confirm_requirement, extend_repair}`；`store::verification::decisions`（`record_confirmation`、`confirmations`、`record_gap_acceptance`、`gap_acceptances`、`record_repair_grant`、`repair_grants`、`model_requests_since`、`restored_paths`、`task_scope`）；`verification::plan::{is_document, normalized}` 改为 `pub(super)`。
- **`run_manager.rs` 的改动（与票 65 可能冲突）**：`run_tool` 改用新增的 `dispatch_check`（先 `check_started`，不运行时按派发前停止同样记为 NotStarted，再 `dispatch`）；`check_started` 返回 `Result`；检查环境的工具写法改用 `verification::tool_line`。没有新增 Pi 工具或协议帧。
- **假上游**：新增场景 `repair-*`（检查→同输入复检→三次改写再复验、下一 Turn 再试、延长后修好）与排在最前的 `reply-only`（后续 Turn 覆盖历史输入里的场景标记）。
- **界面**：`VerificationPanel.tsx` 增加 VerifyReport 区（与 Run 结束、改动接受分开）与三个决定表单；`verificationView.ts` 增加 `reportView`、`repairView`、`decisionForms`、`decisionRequest`、`submitDecision`、`REPORT_NOTE`。
