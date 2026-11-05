# 71：重开后查询历史与完整 Trace

ID: 71
Type: task
Status: ready-for-agent
State: open
Assignee: Claude Code 本地会话（2026-11-05 起由 P1 剩余票协调者派发 implementer 子 agent；分支 codex/p1-71-history-and-trace，自集成分支 codex/p1-remaining 认领提交起）
Blocked by: 60, 70
Parent: 47
Stage: P1
GitHub: none
GitHub last known: not-created
Sync: pending（仅本地发布；恢复后按真实映射同步正文、父子及阻塞关系）
Updated: 2026-11-06（实施交付，待设计裁定与协调者整合核对）
Implementation commits: e531f4b8, 468c1cfe；记录见本票最后一个 docs 提交

父规格：[47：P1 创建并运行](47-p1-create-and-run.md)。沿用其已确认范围、领域契约、验证规则与授权边界；编号为本地编号。

**What to build:** 查询会话、工具、请求原文、附件快照及来源；正确区分 partial、final、缺失和真实零值，迟到 usage 去重。

**Blocked by:** [60：同一任务多轮对话与上下文快照](60-turn-context-snapshots.md)、[70：配置变更、重试与发送边界生效](70-model-send-policy.md)。

## Acceptance criteria

- [ ] 应用重开或离线时可以查询 Session／Task／Turn／Run、工具与逐次 ModelRequest／Attempt，身份链和来源关联不依赖当前活 Run。
- [ ] 用户可打开脱敏请求／响应、完整工具结果及实际发送的附件／说明快照，显示原始版本与采集状态；历史读取不依赖已失效的短期 token。
- [ ] 所有实际启用模型入口经同一中继采集契约；未满足记录条件的压缩／摘要等入口不启用，必要记录失败阻止新的依赖动作。
- [ ] partial、final、未返回字段、真实零值和采集缺口分别显示；迟到 usage 按来源归并去重，不覆盖已有可信终值或重复累加。
- [ ] 验证重开回读、上下文后来变化、Blob 缺失／损坏、迟到 usage 与记录失败；脱敏和缺口分开，不能以内存副本补造缺失历史。

## Scope and verification

只交付 P1 的历史查询和 Trace 完整性，不扩展导出、清理、账单同步或跨项目分析。

验证沿用[父规格的 Testing Decisions](47-p1-create-and-run.md#testing-decisions)与[18 行验收映射](47-p1-create-and-run.md#18-行验收映射)；本票通过只证明本切片，不自动宣告整个 P1 通过。领域依据：[票 11](11-trace-and-usage.md)、[票 19](19-storage.md)、[票 7](07-agent-gateway.md)。以现行决议为准，原型与旧记录不覆盖父规格的收口顺序。

## Delivery record（2026-11-06，本地提交、未推送；待设计裁定与协调者整合核对）

实施者：Claude Code implementer 子 agent，worktree `/Users/nineofour/.codex/worktrees/durio-p1-t71/Durio-desktop`，分支 `codex/p1-71-history-and-trace`，基线 `80123e33`。只用了合成数据、真实 Gateway／Pi SDK 与假上游；没有真实模型调用、钥匙串、签名或 TCC 操作。交付材料：[deliveries/71-history-and-trace](../deliveries/71-history-and-trace/README.md)。设计分歧见 [design-question.md](../deliveries/71-history-and-trace/design-question.md)：Q1 迟到 usage 的归并规则，Q2 上次进程遗留的 `inFlight` Attempt。两项均**未实现**，等待裁定。

先读代码核对了既有能力。Turn 上下文与快照（票 60），逻辑请求与 Attempt、Binding 来源（票 70），final 与累计快照分列、未返回不显示为 0（票 44），记录失败阻新（票 45／56），以及 Pi 关闭压缩与重试，这些都已具备，本票没有重做。本票只补了核对中发现的两处缺陷，并为重开与离线场景补了回读用例。

### 提交

- `e531f4b8` fix(trace)：历史读取（`attempt_records`、`tool_call_records` 及其模型视图）改用 `get_verified`，内容被改动但仍能解析时如实报告损坏；Trace 区分「记录内容缺失」「响应尚未结束」「采集缺口：没有保存」，已登记的输出或已交出的结果读不到时，不再说成「未保存」或「尚未交给模型」；新增重开回读用例。hook `pnpm check` PASS（`checks/pre-commit-1`）。
- `468c1cfe` test(trace)：补一条空输出断言，杀死 2 个存活变异。第一次提交因 shell 未加载 cargo env，hook exit 127，实际没有执行任何检查（`checks/pre-commit-2-failed`，无效运行）；重试 PASS（`checks/pre-commit-3`），这是最终代码提交上的 `pnpm check`。

### 验收项

1. **重开或离线时可查询 Session／Task／Turn／Run、工具与逐次 ModelRequest／Attempt：已证明。**
   - `run_manager::tests::history::history_reads_back_after_a_restart_while_offline_and_later_edits_change_none_of_it`：带说明文件与附件的一次 shell Run 结束后，复制数据区，在新宿主中重开（Gateway 运行时不存在，状态为 Failed；没有模型服务）。`runs()` 与 `run_detail` 跟重开前逐字段相等，包括身份链、Binding、请求／Attempt 与 ToolCall 来源关联。
   - 证据：`checks/green-reopen-history`。这是刻画用例，首次运行即通过，没有 RED；所测行为此前已经存在。
2. **打开脱敏请求／响应、完整工具结果、实际发送的附件／说明快照，历史读取不依赖短期 token：已证明。**
   - 同一用例：Run 结束后中继 token 已不存在；重开后请求／响应记录、完整工具输出、模型实际收到的结果，以及交出的说明与附件内容，都与重开前相等，没有随之后工作区里的改动而变化。
   - 版本与采集状态沿用票 60 的 Turn 上下文卡。
   - Trace 文案区分记录内容缺失、尚未结束与未保存：RED `checks/red-ui-records`，green `checks/green-ui-records`。
3. **所有启用模型入口经同一中继；压缩／摘要不启用；必要记录失败阻止依赖动作：已证明（既有行为，本分支复跑）。**
   - Gateway `the host-prepared context reaches Pi…`：一个 Turn 只有一次模型请求（`checks/green-existing-gateway`）。
   - `turns::follow_up_turns_…` 核对假上游收到的请求数。
   - `relay::tests::a_request_record_that_cannot_be_saved_is_never_sent_and_closes_the_run`、`a_response_that_cannot_be_recorded_leaves_a_gap_and_stops_further_requests`、`replay::when_an_event_cannot_be_recorded_no_command_or_model_request_depends_on_it`（`checks/green-existing-trace`）。
4. **partial、final、未返回、真实零值、采集缺口分别显示：已证明。迟到 usage 去重：部分，待 Q1 裁定。**
   - 中继分类、核心库与 UI 的既有用例：`snapshots_merge_field_by_field_and_the_final_report_wins_without_being_added`（快照后到覆盖、真实 0 保持 0、终值不与快照相加）、`a_finished_attempt_keeps_missing_usage_as_missing_and_reported_usage_as_reported`，以及 runView 的 usage 四例（`checks/green-existing-trace`、`checks/green-existing-ui-usage`）。
   - 采集缺口的展示见第 2 项。
   - 同一事件的重复报告不会累加：快照逐字段覆盖，`finish_attempt` 只对 `inFlight` 生效。
   - 但终止事件之后再到的 usage 现状会**覆盖**先前的终值（最后一个终止事件为准），不满足「不覆盖已有可信终值」。规则见 Q1，未实现。
5. **重开回读、上下文后来变化、Blob 缺失／损坏、迟到 usage 与记录失败：部分。**
   - 重开回读与后来变化见第 1、2 项。
   - Blob 缺失与损坏：`a_damaged_record_that_still_reads_as_a_record_is_reported_not_shown`。被改动的工具输出、换成另一份合法请求记录的 Blob，原先会被当作原记录展示（`checks/red-record-integrity`，原样展示了 `TAMPERED OUTPUT`），修复后报告损坏（`checks/green-record-integrity`）。缺失读作缺失沿用 `a_missing_record_…`；上下文快照沿用票 60 用例。
   - 记录失败见第 3 项。
   - 迟到 usage 待 Q1。
   - 遗留 `inFlight` 的 Attempt 在重开后仍显示「进行中／尚未结束」，见 Q2。
   - 「不以内存副本补造」：重开用例的数据来自新进程，读取只经核心库与 Blob 库。

### 质量检查

- crapper：TS 在全部前端测试的 c8 覆盖下测量，改动函数含组件（`recordsText` 3、`noResponse` 3、`toolRecordsText` 7、`RecordsView`／`ToolRecordsView`／`AttemptCard` 6、`ToolCallCard` 2），均 < 10（`checks/crapper-ts-1.txt`）。Rust 在覆盖 `read_blob` 的三个用例的 llvm-cov 下：`read_blob` 4、`tool_call_records` 6、`attempt_records` 8（`checks/crapper-rust-3.txt`）。`-1-invalid` 因 lcov 目录不存在未写出报告，`-2-invalid` 写到了错误目录，两者都保留。
- dryer：改动文件之间没有相似度 ≥ 0.8 的重复（`checks/dryer-1.txt`）。
- mutator TS：改动行 7 个变异。首轮存活 3 个（`checks/mutator-ts-1.txt`），补断言后其中 2 个被杀死（`checks/mutator-ts-2.txt`）。剩下 `runView.ts:287 ?? -> ||` 在本票改动之外（`response.body ?? ''`），且是等价变异：两边都得到 `''`。
- mutator Rust：口径为共享 `CARGO_TARGET_DIR=<worktree>/target`。这是本 worktree 已建好的目标目录；没有另建 `target/mutator-target`，以省冷编译与磁盘，这一点与简报字面不同。其余口径为 `--timeout-factor 60 --max-workers 1`。`read_blob` 只有 1 个变异点（`== -> !=`），记为 KILLED（`checks/mutator-rust-1.txt`）。手工施加后 `check:evidence compare` 判 KILLED（`checks/manual-mutant/report-2.json`）。
  - 首个 baseline 因 Gateway 握手 5 秒超时失败（负载约 60–100，`checks/manual-mutant/baseline`），原样保留，以 `baseline-2` 重跑。
  - 第一次比较的诊断串写错，判为 INVALID（`report.json`），保留。

### 迁移、协议与可能冲突的文件

- 迁移：无。协议：无（`PROTOCOL_VERSION` 仍为 10）。
- 改动文件：`apps/desktop/src-tauri/src/run_manager.rs`（`read_blob`）、`run_manager/tests.rs`（新用例、`mod history`）、新增 `run_manager/tests/history.rs`、`apps/desktop/src/runView.ts`、`runView.test.ts`、`RunsPanel.tsx`（`RecordsView`／`ToolRecordsView` 的参数）。

### 未覆盖与继续条件

- Q1、Q2 待裁定；裁定后按 TDD 实施。两项都可能需要协议升版与迁移。
- 原生界面没有另做验证：本票的界面变化只有文案分支，已由纯函数单测覆盖；没有取 GUI 锁。是否需要 Tier A 截图，由协调者判断。
- 观察：`deliver_output`（Gateway 取工具输出交给模型）仍用不校验的 `blobs.get`，不属于历史读取，本票未改；已列入 design-question。

## Comments

- 2026-11-03：用户确认 29 张纵向切片后，本票作为 47 的子票在本地发布；标题、范围与直接依赖沿用已确认方案。未认领、未实施、未提交、未推送或写 GitHub，父票 47 保持不变。
- 2026-11-04：票 60 交接（协调者登记）：Turn 上下文由宿主 `turn_context.rs` 准备，`HostFrame::StartRun.context`（`RunContext`、`InstructionText`、`PriorTurn`）交给 Pi；历史只含此前各 Turn 交出的用户消息与 Run 回复，此前工具调用不进入后续 Run 上下文；快照读回缺失为 `null`、损坏报错。接口摘要见 `deliveries/60-turn-context-snapshots/README.md`。 Trace「Turn 上下文」卡已展示说明来源、附件版本与门控决定。
- 2026-11-05：票 70 交接（协调者登记）：逻辑 ModelRequest 与每次 Attempt 已关联（中继 `Shared::decide` 为首发与重试共用的最终发送边界；只重试连接从未建立的失败）；Binding 记录选用来源（设置修订，受理时冻结）、参数与限制（`ProviderBinding.modelSource`／`parameters`、`RunModel.limits`）；服务状态变更表 `model_service_change`（迁移第 31 条）。Trace 已显示选用来源、凭证来源与参数行。原生观察到停用／撤权后 Run 面板 readiness 不刷新（交最终评审，不属本票）。
- 2026-11-05：前置 60、70 已关闭，认领实施；本票分支 `codex/p1-71-history-and-trace`。未推送、未写 GitHub。
