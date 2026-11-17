# 100：提交历史的 durio 标记与操作记录

实现分支 `ticket/100-durio-commit-marks-and-operation-log`，起点 INT `0c3accb688570636978a00422878446ccfc9e2f9`。提交见文末「提交」。原始证据根：`/Users/nineofour/Durio-artifacts/p2-git-86/100/`（下文记作 `EVIDENCE/`）。每个 evidence 目录保存计划、Git 身份、输入前后哈希、原始 stdout／stderr 与回执。行动与理由见 [ACTIONS.md](ACTIONS.md)，自主裁定 A1–A5 写在[票 100 的 Comments](../../../issues/100-durio-commit-marks-and-operation-log.md#comments)。

## 实现

- 协议（`crates/protocol/src/git_effects.rs`）：`GitOperationLog { entries, marks }`、`GitLogEntry::{Panel { record }, Effect { at, runId, toolCallId, tool, observation }}`、`GitCommitMark { sha, runId, toolCallId, attributionUncertain }`。TS 由生成入口产生。
- 宿主：`GitPanel::operation_log(workspace_id)` 读取既有的面板两段式记录（`git_panel_operation`，经 BlobStore 校验取回结果）与 `tool_call.git_effects`（`CoreStore::workspace_git_effects`），由纯函数 `git_panel/log.rs::operation_log` 按时间合并，并由提交 SHA 对照「新提交」效果得出 durio 标记。没有新表、新列或迁移。Tauri `git_operation_log` 是它的薄封装。
- 归属：`store/git_effects.rs::user_overlap` 把 92 的终端交叠和面板操作交叠放在同一条 SQL 里。面板操作结束时刻不早于观察开始，或结果没能记下，都会把该 Git 效果标为「归属不确定」。
- 前端：`gitOperationLogView.ts` 是纯视图，负责行文案、HEAD 前后、结果、范围说明、标记、跳转目标、读取流程与聚焦。薄组件 `GitRecords` 让提交历史与「操作记录」共用一次读取，Git 状态或 Run 有变化时重新读取。`GitHistoryPanel` 的 `DurioMark` 与 `ToolCallLink` 发出跳转事件；RunsPanel 收到后选中该 Run 与 Task，ToolCallCard 高亮并滚动到该卡片。

## 逐项验收

| 票 100 条目 | 自动证据（`EVIDENCE/`） |
| --- | --- |
| Run 期间的提交带 durio 标记，点击跳到对应 Run 与 ToolCall（场景 13 跳转） | 宿主 `run_commits_carry_durio_marks_back_to_their_tool_calls_and_the_log_merges_panel_operations`（red-log → green-log；最终版见 mutation-rust 基线 receipt）：真实脚本化 Run 提交、切分支、改写历史，标记的 SHA 等于实际 git SHA，并指向对应 Run 与 ToolCall。视图 `history commits seen during a Run carry a durio mark…`、`jumping to a ToolCall selects its Run and Task…`、`a jump request reaches the Run list…`、`only the focused ToolCall card is scrolled into view`（red-log-view／red-log-flow → green-views） |
| 标记由 SHA 对照 Git 效果得出；面板或终端提交不带标记 | 同一宿主用例：面板提交 SHA 与 Run 之外的外部 git 提交都不在 marks 里；失败的面板提交不会排除 Agent 的 SHA；并发用例中面板提交 SHA 不带标记 |
| 「操作记录」按时间合并面板操作（含成功与失败）与 Run 期间的 Git 效果 | 同一宿主用例：3 条 Git 效果之后依次是面板暂存、被 hook 拒绝的提交、成功提交；「无变化」的 ToolCall 与非 Git 时的 ToolCall 不列出 |
| 面板条目显示操作、目标、结果与前后 HEAD；Git 效果条目可跳到 ToolCall | 视图 `panel entries show the operation…`、`every panel operation is named with its target`、`HEAD positions say…`、`a pending process collection is not presented as a settled panel operation`、`Git effects observed during a Run jump to their ToolCall…` |
| Run 期间面板提交，重叠时段的 Git 效果标「归属不确定」（场景 14 归属） | `a_panel_commit_during_a_tool_call_makes_its_git_effects_uncertain_and_leaves_the_commit_unmarked`（red-uncertain → green-uncertain）：真实 Run 的 ToolCall 进行中由面板真实提交，该 ToolCall 的效果为不确定，之后的 ToolCall 恢复确定，Agent 自己的提交带「归属不确定」标记。`a_panel_operation_whose_result_was_never_recorded_keeps_later_git_effects_uncertain`（red-unrecorded → green-unrecorded）：结果没能记下的面板操作之后的 Git 效果仍不确定；另一 Workspace 的同类操作不影响本仓库 |
| Run 之外的终端或外部程序变化不出现，列表对此有说明 | 宿主用例中外部 git 提交不在 entries 中；视图 `the log explains that changes made outside any Run are not recorded` |
| 不另建存储，重开应用后读回同样内容 | 宿主用例 `reopened_log`：另开核心库连接与新面板，得到完全相同的 `GitOperationLog`；代码无迁移、无新表或列 |

覆盖的 P2 场景：13 的 durio 标记与跳转部分（ToolCall 记录部分已由 92 完成），14 的面板并发归属部分（「未采集」部分已由 92 完成）。本票只证明这两个切片，不宣告 P2「Git 操作面」整行通过。

## 检查与度量

- 有效 RED（均为 TEST_FAILED，并命中预期断言，不是编译失败或超时）：`red-log`（effect 列表为空，面板提交已真实成功）、`red-uncertain`（归属仍为 false）、`red-unrecorded`（未记下结果之后仍为 false）、`red-log-view`（8 例）、`red-log-flow`（3 例，其中读取流程一例因桩没有发起读取而失败）。
- GREEN：green-log、green-uncertain、green-unrecorded、green-views（73 例）。为杀死变异，之后补强了三个宿主用例（未变 ToolCall、面板暂存与 hook 拒绝、Agent 并发提交、另一 Workspace）；补强后的最终 GREEN 是 `mutation-rust-runs/1794949958409316000-12561`（`run_manager::tests::git_` 15 例 PASS）。覆盖率运行 `coverage-rust-2`（`git_` 109 例 PASS）、`coverage-protocol`（5 例）、`coverage-ts`（73 例）。
- CRAP：`EVIDENCE/changed-functions-final.json` 绑定 40 个变更函数的源码字节，均低于 10，`atOrAboveTen` 和 `metricRowsMissing` 都为空。最高为 `workspace_git_effects` 9.01（rusqlite 映射中的 `?` 计入圈复杂度）和 `actionText` 9.0（8 分支 switch，100% 覆盖）。薄 TSX 组件没有覆盖，CC≤2，CRAP≤6。
- dryer 0.8（`dryer.txt`）：唯一候选是 `main.rs` 中原有且未改动的 `toolchain_status`／`model_settings`（1.00），与 93／94 记录一致；本票没有引入重复。
- 变异（[mutation-summary.json](mutation-summary.json)）：共 41 个候选，**41 KILLED、0 存活、0 等价、0 无效**。每个候选都在私有 APFS 克隆中运行，都有 `phase: mutant` receipt 和 `check:evidence compare` 判为 KILLED 的比较结果，并给出实际失败的用例（`killedBy`）。
  - mutator 工具点 24 个：Rust 6 个（`log.rs` 25／59／101，`store/git_effects.rs` 48／76／77），TS 18 个（`gitOperationLogView.ts` 16 个，以及 `gitPanelView.ts` 中变更函数 `gitPanelResultText` 的 2 个）。工具扫描见 `EVIDENCE/mutator-scan-final.txt`。
  - 语义候选 17 个：Rust 11 个（不滤掉无变化、不排序、时间取常量、标记不带不确定、任意面板动作或失败提交都排除 SHA、SQL 的 OR→AND、去掉 Workspace 关联、去掉未记下结果分支、结束比较取反、去掉 `git_effects IS NOT NULL`），TS 6 个（跳转不判空、不退订、结局文案、读取失败原因、效果不带跳转、HEAD 前值）。
  - 为杀死这些候选，补强过三个宿主用例；补强前的 RED／GREEN 原件保留。变异过程中删除了两处死条件：`marks` 的 SHA 去重（界面 `find` 已取第一条）和面板交叠里的「意图早于观察结束」（理由见 A3）。
  - 适用性：变异运行之后，Prettier 只把 `logTime` 的链式调用拆成多行，`gitOperationLogView.test.ts` 同样只有格式变化。行号随之偏移，但 token 没有变化，原 receipt 的源码绑定仍然有效。最终行为由提交 hook 的完整 `pnpm check` 复核。

## 已披露限制

- A4：面板命令收束 pending 时，归属交叠不会延长到 `ended_at` 之后（三处接缝都造不出 pending，没有诚实测试）。界面会明确显示「进程收束未确认」。
- 未运行原生 UI、真实模型／Provider、默认应用数据区、真实 Keychain／签名／TCC。未推送，未写 INT／main，未写 GitHub。

## 提交

| 提交 | 说明 |
| --- | --- |
| `414ece7d7`（tree `a0bac506413b78a1e7e99d6a06fafea6e2b9d752`） | 产品提交，经 heavy.sh 走正常 pre-commit hook，完整 `pnpm check` exit 0：Rust 1246 passed／0 failed／26 既有 ignored，desktop 529、Gateway 48、fixtures 145。hook 前冻结的暂存 tree 等于提交 tree。日志 `EVIDENCE/product-commit.log`（sha256 `b9a3e347…329f`） |
| `f6afbe281`（tree `e376f1c69d65822d14e6680c69a8f8a3f00da517`） | 合入当时的 INT tip `42fa0f33e`（97 收尾，含新的 `git_panel::commit_tests` 用例），无冲突，无产品改动。`git merge` 不触发 pre-commit，因此在合并后的树上另经 heavy.sh 跑完整 `pnpm check`，exit 0：Rust 1247／0／26，desktop 529、Gateway 48、fixtures 145。日志 `EVIDENCE/merged-pnpm-check.log`（sha256 `12bc0199…85fa`） |

此后只有本目录的文档提交。
