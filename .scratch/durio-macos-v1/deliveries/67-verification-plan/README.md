# 票 67 交付：生成并执行 Verification Plan

责任票：[67](../../issues/67-verification-plan.md)。分支 `codex/p1-67-verification-plan`，基线 `37ea5944`。

## 目录

| 路径 | 内容 |
| --- | --- |
| `plans/*.json` | `pnpm check:evidence` 的检查计划（RED／green） |
| `checks/red-*`、`checks/green-*` | `check:evidence` 原始记录；`green-final-*` 为最终代码（`3ad220b9` 的工作区）的重跑 |
| `checks/pre-commit-*.txt` | 提交时 pre-commit hook（`pnpm check`）的原始输出 |
| `checks/crapper-*.txt`、`dryer-*.txt`、`mutator-*.txt` | 质量工具原始输出（首行写明口径） |
| `native/` | 原生 WebView 观察（见其 README） |

## 接口摘要（供协调者、票 68 与并行票）

- **控制协议未变**：`PROTOCOL_VERSION` 仍为 7；计划摘要接在 `RunContext.project_facts` 之后交给模型（同一 ProjectFacts 上下文记录的快照，交出的即记下的）。
- **新协议模块** `crates/protocol/src/verification.rs`（`lib.rs` 注册、`pnpm protocol:gen` 生成）：`CheckKind`、`Necessity`、`PlanSource`、`PlanAdjustment`、`PlanItem`、`PlanOrigin`、`VerificationPlan`、`AdjustPlan`、`AdjustOutcome`、`ItemSelection`、`CheckEnvironment`、`InputManifest`、`TestCounts`、`ReportFormat`、`CheckOutcome`、`Conclusion`、`CheckResult`、`LocatedProblem`、`CheckExecution`、`CheckEvidence`、`ProblemState`、`VerificationProblem`、`VerificationView`。`app.rs`、`terminal.rs`、`control.rs` 未改。
- **Tauri 命令**：`verification_view(workspaceId) -> VerificationView | null`、`adjust_verification(request: AdjustPlan) -> AdjustOutcome`。
- **核心库迁移 1 条**（`-- 票 67：`，当前第 26 条）：`verification_plan`（Task 的计划版本；`origin` discovered＋`turn_id`／adjusted＋`item_key`＋`reason`；`items` 为 PlanItem JSON）与 `verification_check`（每个 ToolCall 至多一份检查证据：`plan_id`、`item_key`、检查时 `necessity`、`cwd`、`environment` JSON、`inputs_blob`＋`inputs`、`unsaved`、`started_at`／`ended_at`、`result` JSON）。batches／pauses／turns 三个升级夹具已撤掉这两张表。
- **宿主**：`verification` 模块（`discover`／`brief`／`adjust`／`select`／`matching`、`classify`／`conclusion`／`located`、`inputs::{manifest, drift, Manifest}`、`draft`／`save`／`start`／`finish`、`Verification::{view, adjust}`）；`RunManager::prepare_turn`、`check_started`、`check_finished`；`turn_context::prepare` 多一个 `plan: Option<&str>` 参数，`turn_context::{Found, read_in, Manager, manager, AGENTS, CLAUDE, PACKAGE_JSON, LOCKFILES}` 改为 `pub(crate)`；`project_files::files` 改为 `pub(crate)`；`store::terminals::{json, parsed}` 改为 `pub(super)`；`test_support::put_file`。
- **界面**：`VerificationPanel.tsx`（挂在 `App.tsx` 的 ReviewPanel 之后）、`verificationView.ts`。假上游新增场景 `verify-npm`、`verify-pnpm`、`verify-held`。

### 给票 68 的数据形状

- 证据是否仍适用：`verification_check.inputs_blob` 是检查开始时的被测输入清单（`verification::Manifest` JSON：相对路径 → `FileVersion{sha256,size}`，另有 `unreadable`；范围与快速打开相同）。用 `verification::manifest(root)` 取此刻清单、按相关路径比较即可判断失效，不是整仓库单一 hash。`result.changed_during` 非空的证据本身就是覆盖版本不确定。
- 方法与配置：证据关联 `plan_id`（版本）与 `item_key`；同一 key 在新版本中的 `command`／`necessity`／`adjustment` 可与证据时的比较（命令以 ToolCall.command 为准）。环境：`environment.variables`（宿主构造、已脱敏）与 `environment.tools`（登记工具的命令与实际文件）；执行授权在 ToolCall 的 executor 记录上。
- 需求：计划条目 `requirement` 的 `sources` 是各 Turn 输入；Turn 受理时内容有变才成新版本。恢复（票 63）产生的新磁盘版本会直接反映在此刻清单与旧清单的差异上。
- 本票没有做：证据复用与失效判断、整体完成结论、需求条目的通过（本切片中始终未验证）、用户带缺口结束、修复循环与停点。

## 更正与补充（2026-11-04，协调者核对之后；上文原句保留）

- 核对退回「检查输出脱敏」后新增 `checks/red-redaction*`、`checks/green-redaction*`、`checks/pre-commit-6.txt`（说明见责任票）。修复 `76b1eefc`：`verification::plan` 解析 `package.json` 时对键与字符串值统一脱敏。接口与协议未变。
