# 71：重开后查询历史与完整 Trace

ID: 71
Type: task
Status: ready-for-agent
State: closed
Resolution: completed（2026-11-09 前置 70 关闭后，INT `64397ee0` 逐项核对后本地关闭）
Assignee: none
Blocked by: 60, 70
Parent: 47
Stage: P1
GitHub: none
GitHub last known: not-created
Sync: pending（追加 2026-11-09 前置解除后的关闭记录，保留原关闭、重开、修复、复审与最终记账历史；未同步远端）
Updated: 2026-11-09（前置 70 已关闭，逐项核对后本地关闭）
Implementation commits: e531f4b8, 468c1cfe, a15231df, 682feb94, d82f351a；记录见本票最后一个 docs 提交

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

- Q1、Q2 已裁定并实施，见下节「HITL 裁定实施」。
- 原生观察已按裁定补做，见下节。
- `deliver_output` 已按裁定改为校验读取，见下节。

## HITL 裁定实施（2026-11-06）

用户裁定（经协调者 HITL 转达，原文追加在 [design-question.md](../deliveries/71-history-and-trace/design-question.md) 末尾）：Q1 采用 A、Q2 采用 A、`deliver_output` 一并改用校验读取（超出验收原文，按裁定记入）、补一次原生观察。以下各项均先取得 RED，再写实现。

### 提交

- `a15231df` feat(trace)：Q1、Q2、`deliver_output` 与假上游 `late-usage` 场景，hook `pnpm check` PASS（`checks/pre-commit-4`）。
- `682feb94` fix(trace)：原生观察发现，未记录 Attempt 的 usage 行写着「服务商未返回」，实际应为未知，已改正；同时把 `attempt_row` 的 usage 读取拆出，使其 CRAP 降到 10 以下。hook PASS（`checks/pre-commit-5`），这是最终代码提交上的 `pnpm check`。

### 实现与证据

- **Q1 迟到 usage**：中继以首个终止事件为可信终值，状态也以它为准。之后到的 usage（重复的终止事件、修正过的终止事件、其他带 usage 的事件）按收到顺序另存为迟到报告，保留各自的来源与原值；与终值逐字段相同的重复不计入；迟到报告不并入快照。计数取最后一次报告自身的字段。界面单列「迟到报告（未采用：不改写上面的值，不计入汇总）」。
  - 本票没有任何汇总。「不参与汇总」由「不改写终值字段、不并入快照」以及 UI 用例「有无迟到报告时各字段相同」来保证。
  - 用例：
    - `relay::tests::usage_after_the_first_terminal_event_is_kept_apart_and_never_rewrites_the_final_report`：重复的 completed、修正的 completed、之后的 in_progress、更晚到的 failed 都不改变首个终止事件定下的状态与终值；只有与终值相同的重复时，没有迟到报告。
    - `store::runs::tests::late_reports_are_saved_apart_from_the_final_report_and_read_back`。
    - 端到端 `run_manager::tests::history::usage_arriving_after_the_first_completion_is_kept_as_late_reports_through_pi`：经真实 Pi，Run 照常完成。
    - 假上游用例 `票 71: the late-usage stream …`。
    - UI 用例 `票 71: late reports are listed apart …`。
- **Q2 遗留进行中的 Attempt**：启动时，在把待批审批记为过时、结束遗留暂停的同一处，把上次进程留下的 `inFlight` Attempt 记为未记录（协议新状态 `AttemptState::Unrecorded`），不推定上游是否收到请求或是否计费。之后再到的结束写入不生效。第二次启动不重复处理：原生核对中，第二次启动后 `abandoned_at` 不变。Run 级的核对仍归票 72：原生观察里该 Run 重开后仍显示「运行中」。Trace 标题显示「记录缺口：有模型调用在宿主退出时仍在进行，结束事实未记录」，usage 各行显示「未知」。
  - **表达方式选加列 `attempt.abandoned_at`，没有放宽 `state` 的 CHECK。** 理由：放宽 CHECK 要在 SQLite 里重建 `attempt` 表，而它被 `tool_call_proposal`、`tool_call` 等表引用，重建风险大，也容易与并行票的迁移冲突；加列是纯追加，四个回退式升级用例只需在回退串前加两条 `DROP COLUMN`。
  - 用例：
    - `store::runs::tests::attempts_left_in_flight_by_the_last_run_become_unrecorded_once`：覆盖幂等、已结束的 Attempt 不受影响、迟到的结束写入不生效、不补造结束时间与 usage。
    - `host::tests::a_model_call_still_in_flight_when_the_app_last_stopped_reads_as_unrecorded_after_a_restart`：走真实启动路径。
    - UI 用例 `票 71: a model call left in flight …`。
- **`deliver_output`**：交给 Gateway 之前用 `get_verified` 校验内容，不符时拒绝交出，并按缺口停止 Run。
  - 用例：既有的 `run_manager::tests::output_that_does_not_match_its_blob_is_never_given_to_pi` 改为断言缺口来自宿主（「工具输出读取失败」「内容与标识不符」）。改之前缺口来自 Gateway 事后核对哈希（RED 原文：`工具结果没能完整交给 Provider…内容哈希与 Blob 标识不符`）。
- 证据目录：
  - RED：`checks/red-hitl-rust`（6 例全部按预期失败）、`red-hitl-ui`、`red-hitl-fake`、`red-hitl-ui-unrecorded-usage`。
  - green：`checks/green-hitl-rust`、`green-hitl-ui`、`green-hitl-fake`、`green-hitl-ui-unrecorded-usage`。
  - `checks/red-hitl-rust-compile-error` 是第一次 RED 运行，因测试代码借用错误而编译失败，属无效运行。这个目录是事后由 `red-hitl-rust` 改名而来，内容未改。

### 原生观察（`native/`）

隔离 HOME（会话 scratchpad 的 `t71-own/native`），按简报取得并释放了 GUI 锁。用开发接缝 `DURIO_MODEL_*` 指向本机假上游（合成凭证），没有碰钥匙串。工具链经产品「发现工具链」→「确认登记所选」登记在隔离数据区里。宿主以 `desktop-check.sh` 构建的 debug 版运行。

- `1-late-report.png`：发送 `durio-fake:late-usage` 后的 Trace。终值为 5／0／3／0／8，下方单列「迟到报告（未采用…）」及其原值；与终值相同的重复 completed 没有出现在原值里。
- 遗留 Attempt：发送 `durio-fake:model-held`，假上游在流开头停住，核心库里该 Attempt 为 `inFlight`。随后 `kill -9` 宿主并重新启动。
  - `2a-unrecorded-first-look-usage-says-not-returned.png`：首次观察。Attempt 显示为「未记录：宿主退出时仍在进行…」，但 usage 行写着「服务商未返回」，这是缺陷，由 `682feb94` 修正。
  - `2b-unrecorded-after-second-restart.png`：修正后再次启动，usage 行为「未知」。
  - `2c-unrecorded-records.png`：重开后仍能读回该 Attempt 的请求原文。
  - `core-db-attempts-after-second-restart.txt`：第二次启动后 `abandoned_at` 仍为第一次记下的值。
- `3-history-after-reopen-late-usage-run.png`：两次重开后，原 late-usage Run 的 Trace、迟到报告与 Binding 原样回读。
- `app-1.log`、`app-2.log`、`app.log`：三次启动的宿主日志，已核对不含合成凭证值。
- 操作中第一次输入被吞掉首字符，发出的是 `urio-fake:late-usage`，落到默认场景，也留在了列表里。之后在输入前加空格规避。

### 质量检查（HITL 改动）

- crapper：
  - TS：`usageRows` 9、`lateLine` 2、`traceState` 5、`attemptLabel` 2、`AttemptCard` 6（`checks/crapper-ts-2.txt`）。
  - Rust：首测 `attempt_row` 为 10（`checks/crapper-rust-4.txt`），拆分后为 7（`attempt_usage` 5，`checks/crapper-rust-5.txt`）。其余 `classify_stream` 6、`late` 3、`raw_reports` 1、`abandon_attempts_left_by_last_run` 7、`finish_attempt` 7、`attempt_state` 4、`deliver_output` 3。
- dryer：HITL 改动文件之间没有相似度 ≥ 0.8 的重复（`checks/dryer-2.txt`）。快照与迟到报告的原值序列化已合并为 `raw_reports`。
- mutator TS：改动行 2 个变异点，均 KILLED（`checks/mutator-ts-3.txt`）。
- mutator Rust：口径同首轮，共享本 worktree 的 `target`，`--timeout-factor 60 --max-workers 1`（`checks/mutator-rust-2/`）。
  - relay：`952 < -> <=` 与 `1105 != -> ==` 均 KILLED。`953 > -> >=` 存活，是等价变异：把首个终止事件本身纳入迟到报告的候选，它的 usage 恰好等于终值，会被去重规则滤掉；终值为空时它本身就不带 usage。
  - store：`320 0 -> 1` KILLED。SQL 字符串里的条件不是 mutator 的变异点，由上列 store 用例覆盖。
  - run_manager：两行没有可变异的位置。
  - 手工施加 `952 < -> <=`，`check:evidence compare` 判 KILLED（`checks/manual-mutant-hitl/report.json`）。

### 协议、迁移与冲突

- 协议 v10 → v11（`pnpm protocol:gen`）：新增 `AttemptState::Unrecorded`，`AttemptUsage` 新增 `late: Option<ReportedUsage>`（TS 为 `late: ReportedUsage | null`）。
- 迁移 1 条，追加在第 31 条（票 70）之后，首行 `-- 票 71：…`：`attempt.late_usage`（迟到报告 JSON）、`attempt.abandoned_at`。测试里没有写死序号。四个回退式升级用例（batches／pauses／turns／verification tests）的回退串前加了这两列的 `DROP COLUMN`，合入其他票的迁移时需要同样处理。
- 可能冲突的文件：`crates/protocol/src/{app,lib}.rs`、`packages/protocol/src/index.ts`、`store.rs`、`store/runs.rs`、`relay.rs`、`run_manager.rs`（启动与 `deliver_output`）、`host.rs`（测试）、`scripts/fake-upstream/fake-model.mjs`、`apps/desktop/src/{runView.ts,RunsPanel.tsx}`。

### 事故记录（手工变异）

首轮手工变异时，脚本在 scratchpad 根目录用 `run_manager.rs.orig` 作备份名，而那里已有他人会话 11-04 留下的同名旧文件。命令链里 `cp` 因前一步失败没有执行，随后的还原步骤用这份旧文件覆盖了工作区的 `run_manager.rs`。发现后已用 `git show HEAD:` 还原并 `touch`，当时该文件的改动已经提交，没有内容损失。

此后手工变异的备份一律放在本 agent 自己的唯一目录（scratchpad 下的 `t71-own/`），还原一律用 `git show HEAD:<path>`。本轮手工变异按此执行。另外，几条等待循环用 `pgrep -f <模式>` 等待进程结束时会匹配到自身，导致永不退出；已按 PID 或 TaskStop 停掉，改为等待标志文件。

## Closeout record（2026-11-06，本地关闭）

- **整合**：
  - 首次交付为 `e531f4b8`、`468c1cfe`、`c09836c8`：历史读取改为 `get_verified`，Trace 分开显示记录缺失、未结束、采集缺口与读不到。
  - 用户 2026-11-06 对 HITL 作出裁定：Q1 采用 A，迟到 usage 单列；Q2 采用 A，启动时把遗留 inFlight 记为未记录；`deliver_output` 一并改为校验读取（超出验收原文）；补一次原生观察。
  - 裁定的实施提交为 `a15231df`、`682feb94`、`ce845980`。
  - 票分支基于集成分支当时的 tip `80123e33`，之后集成分支没有新提交，因此由协调者直接快进集成分支到 `ce845980`。最终代码提交 `682feb94` 的 pre-commit `pnpm check` PASS（`checks/pre-commit-5`）。
  - 本票新增迁移 1 条，为第 32 条（`attempt.late_usage`、`attempt.abandoned_at`）；`PROTOCOL_VERSION` 为 11。
- **协调者核对**：
  - 验收 ①–⑤ 都有自动用例。HITL 三项都先取得真实 RED（`red-hitl-*`），再到 GREEN。
  - 原生观察在隔离 HOME 下进行，开发接缝指向本机假上游，没有碰钥匙串（`native/`）：
    - 迟到报告的显示；
    - 强杀后重开，遗留 Attempt 显示为未记录，请求原文仍可回读；
    - 重开后历史回读。
  - 原生观察中查出并修正一处缺陷：未记录调用的 usage 原先显示为「服务商未返回」，现显示为「未知」（`682feb94`）。
  - Rust 变异按修正口径复核，使用本 worktree 已建好的共享 target：3 个 KILLED；1 个等价（`relay.rs:953`），理由写在票内；另有 1 个手工变异 KILLED。TS 变异 2/2 KILLED。
  - CRAP：所有改动函数都低于 10。
- **保留，交最终评审**：
  - 重开后 Run 仍显示「运行中」，属票 72 的 Run 级核对。
  - 手工变异时，曾用 scratchpad 里的旧备份文件覆盖工作区文件，已从 HEAD 还原，没有内容损失，事故记录在票内。
  - AC1 的刻画用例首次运行即通过，没有 RED。
  - 原生观察为 debug 构建，不代表 Tier A。
- **交接**：
  - 给[票 72](72-crash-reconciliation.md)：启动时已有遗留 Attempt 的处理（`abandoned_at`），Run、进程与授权的崩溃核对由 72 接入。
  - 给[票 75](75-usage-cost-and-results.md)：迟到报告不参与汇总，可信终值只取首个终止事件；usage 未知与 0 分开显示。
- 本次关闭不改父票 47，不代表 P1 阶段或 18 行验收通过；未推送、未写 GitHub。

## Comments

- 2026-11-03：用户确认 29 张纵向切片后，本票作为 47 的子票在本地发布；标题、范围与直接依赖沿用已确认方案。未认领、未实施、未提交、未推送或写 GitHub，父票 47 保持不变。
- 2026-11-04：票 60 交接（协调者登记）：Turn 上下文由宿主 `turn_context.rs` 准备，`HostFrame::StartRun.context`（`RunContext`、`InstructionText`、`PriorTurn`）交给 Pi；历史只含此前各 Turn 交出的用户消息与 Run 回复，此前工具调用不进入后续 Run 上下文；快照读回缺失为 `null`、损坏报错。接口摘要见 `deliveries/60-turn-context-snapshots/README.md`。 Trace「Turn 上下文」卡已展示说明来源、附件版本与门控决定。
- 2026-11-05：票 70 交接（协调者登记）：逻辑 ModelRequest 与每次 Attempt 已关联（中继 `Shared::decide` 为首发与重试共用的最终发送边界；只重试连接从未建立的失败）；Binding 记录选用来源（设置修订，受理时冻结）、参数与限制（`ProviderBinding.modelSource`／`parameters`、`RunModel.limits`）；服务状态变更表 `model_service_change`（迁移第 31 条）。Trace 已显示选用来源、凭证来源与参数行。原生观察到停用／撤权后 Run 面板 readiness 不刷新（交最终评审，不属本票）。
- 2026-11-05：前置 60、70 已关闭，认领实施；本票分支 `codex/p1-71-history-and-trace`。未推送、未写 GitHub。
- 2026-11-06：协调者快进集成分支至 `ce845980`（迁移第 32 条，协议 v11），整合核对通过，本地 closed／completed，清除认领；见 Closeout record。

- 2026-11-06：协调者定向核对后重开，原 Closeout 保留。最终 usageRows CRAP 达 10，超出已约定门槛。候选 `c7ec88d0` 的具体证据和修复边界见 `deliveries/p1-coordinator/review-preflight-2026-11-06/README.md`。待 fresh implementer 修复、独立 merger 整合核对后再关闭。

- 2026-11-06：fresh implementer 在从 `ed7f19e0` 创建的独立树 `codex/p1-fix-71-usage-metrics` 认领 usageRows 指标修复。先钉住已有未知／真实零／部分值／首终值／迟到行为，再做最小行为保持改进并重新测量，不改写原 9.0 报告。

- 2026-11-06：串行整合仅合并元数据及追加记录。集成分支认领值 `Assignee: Codex fix71_usage_metrics（codex/p1-fix-71-usage-metrics）` 与来源分支值 `Assignee: Codex implementer（71 CRAP 修复）` 均保留于此；当前认领沿用集成分支的精确 agent／branch，质量修复的 Sync、Updated、提交与全部首失败记录沿用来源分支。State 继续 open，关闭交协调者核对。

## Quality repair（2026-11-06，保持 open，待独立整合核对）

Codex implementer 在 `codex/p1-fix-71-usage-metrics`、基线 `ed7f19e0789afbabb4770754b488230e1cd8f9ec` 上修复 CRAP 门槛。只将 `usageRows` 中 final／snapshot／未返回的来源文案判定提取为私有 `usageSource`；状态优先分支、逐字段值、真实 0、部分 snapshot、终值与迟到报告逻辑未改。不涉及迁移、协议、价格或其他票。

这是行为保持重构，没有新 RED；原 Closeout 的“所有改动函数低于 10”不适用于 `682feb94` 的最终 `usageRows`，旧 9.0 文件与旧记录保留作为历史，不改写。此次先保存既有 `runView` 入口通过基线，再修改结构；修改后和手工变异还原后，同一入口都通过。

完整前端 c8 324 项通过；本轮 `usageRows` 为 CC 8／100%／CRAP 8.0，`usageSource` 为 CC 3／100%／CRAP 3.0；包含 `RunsPanel.tsx` 的测量范围全部 < 10。dryer 相似度 ≥ 0.8 无重复。选定行的自动变异 10/10 KILLED，来源 helper 工具 0 点另以“snapshot 抢先于 final”和“snapshot 被说成未返回”两项精确手工变异补足，均由既有入口的目标断言杀死；没有存活、超时或无效运行。

证据与语义逐项映射见 [quality-fix-2026-11-06](../deliveries/71-history-and-trace/quality-fix-2026-11-06/README.md)。除项目正常 hook 必需检查外，本次没有另起无关历史 Rust 变异／原生验收，也不将纯视图通过当作 GUI 验收。代码提交为 `d82f351a025c5dcdf669475b533b984f83dba382`，正常 hook 的第四轮完整 `pnpm check` 已通过，绑定见下文；State 保持 `open`、Assignee 保留，等待独立 merger。

正常 hook 的前两轮在同一暂存树上分别遇到未改动的停止用例（`Collected { forced: false }` 与期望 `true` 不符）和终端临时端口占用，均为 758 通过、1 失败、18 ignored。两条集中复跑均通过，但不能因此宣称相关问题已修复；原始失败、输入与集中复跑证据全部保留在本次交付目录。没有修改 Rust 或端口夹具。协调者串行安排后续完整 hook，并已允许下一轮显式 `RUST_TEST_THREADS=1`；测试范围和测试内部并发不删减。

按协调者放行执行的第三轮 `RUST_TEST_THREADS=1` 完整正常 hook 仍为 758 通过、1 失败、18 ignored；前两项通过，新唯一失败为 `editor::tests::a_write_cut_short_is_reported_with_what_the_disk_holds_afterwards` 的子输出标记未找到（`editor/tests.rs:1288`）。原始输出与同一暂存树记录保留于 `checks/pre-commit-code-serial/`；代码提交未产生，结果已立即回报协调者释放窗口，没有自行再起全量检查。

经协调者批准，以第三轮实际测试二进制和相同 child 参数，顺序对照 `RUST_TEST_THREADS=1`／`4`：两次 child 均 exit 0、真实 1 passed／0 failed／0 ignored；1 时 `test ... ... ` 前缀与 OUTCOME 同行，4 时 OUTCOME 在行首。既有父用例对照也分别为 TEST_FAILED／PASS（1 项命中），确认第三项来自测试解析与新串行环境的交互。原始 child stdout 经 pipe 捕获后 gzip 归档，并核验解压字节 SHA；没有修改产品或测试。最小换行建议交协调者安排 fresh 实现者，不将此当作本票新 RED，也不推定前两项已修复。

协调者明确放行后，第四轮正常提交 hook 使用 `RUST_TEST_THREADS=4`，完整 `pnpm check` PASS，随后生成 `d82f351a025c5dcdf669475b533b984f83dba382`。所有四轮暂存产品均只有 `runView.ts`，暂存树／代码提交树均为 `7d8be9d707f0ad0e0395c3e18d22f550115f144b`；源 Blob 为 `3108d9e28c248a28b056c859ebd93befc8df37a2`。`checks/pre-commit-code-threads-4/{input,result}.json` 与 `output.txt` 绑定完整提交、输入与原始输出，并核对先前 TS／指标／变异专项的源 SHA 全部相同，未重跑这些专项。主体结束已立即向协调者释放窗口。

本次只新增 1 个私有来源文案 helper；产品 diff 为 `runView.ts` 11 增／4 删，测试、价格、协议及迁移未改（新增迁移 0）。第四轮通过不替代前三轮首失败或其单独修复；本工作树没有夹具修复。完整 hook 后自有 PPID=1／cwd 范围孤儿审计为 0，未发送信号（`checks/orphans-after-fullhook.json`）。未推送、未合并主线、未写 GitHub。

## Closeout record（2026-11-06，质量补修后再次本地关闭）

来源48a5fe95、代码d82f351a的usageSource提取通过真实视图行为、覆盖指标及变异核对；usageRows／usageSource CRAP为8／3。fresh merger以正常合并aa4fad01整合，完整hook通过，提交tree与检查输入绑定，当前归档候选676479febb2c741e254f22417c06ad1bcbb8ab00。复用仍适用的324项前端、10个工具变异与2个手工变异证据，原真实Trace／迟到usage／未知值及原生观察仍按原范围成立。60、70前置均已关闭，整票验收与指标要求已核对。详见 [独立串行整合](../deliveries/p1-coordinator/merge-quality-20261106/README.md)。

本地closed／completed并清除认领。原writer、端口、嵌套libtest首失败，TDD偏差及所有旧记录保留。后续68门禁的继承supervisor EPERM单独归59调查，71本轮产品与检查没有被该未提交分支覆盖。47／76继续由用户接受与关闭，GitHub待同步。

## 独立评审后续（2026-11-07，候选 7dfd0a07）

本票保持或重新设为 open；原验收、关闭记录及检查证据按历史保留。当前待修：Spec 7–8；Standards 4：凭证轮换与最终发送顺序、HTTP redirect 重发/采集。来源为[双轴原始评审与修复索引](../deliveries/p1-coordinator/review-7dfd-20261107/README.md)。本轮评审只读、未执行新测试；后续须真实复现、修复、相关检查和受影响复审后再判断关闭，不以既有 full PASS 覆盖这些失效条件。

2026-11-07 本地修复产品 `5b54693f412e68bc4643c8a935c1feb1d80db52b`。每次已登记发送的 Attempt 保存非秘密观察版本。M39 保留旧 Attempt 的未知版本。重试记录按当时已知凭证重新脱敏，首 HTTP 重定向按真实响应记录。 State 保持 open，等串行整合及受影响独立复审。见[交付与原始证据](../deliveries/70-model-send-policy/review-7dfd-20261107/RESULT.md)。

## 评审修复本地整合（2026-11-07）

产品 `5b54693f` 与来源 `0613960b` 已进入 `codex/p1-remaining`。本票保持 open，待受影响独立复审。[整合记录与复用检查](../integrations/70-review-send-2026-11-07/README.md)

## 最终记账（2026-11-09，保持 open）

- 自身验收 1–5 有适用证据：[71 交付](../deliveries/71-history-and-trace/)（含 quality-fix）、`5b54693f`（M39）；relay.rs 之后在 `c1d5e72d`、`9c1996fa`、`8b15659e` 又改过，旧 GREEN 身份过时，由当前 hook 覆盖。review-final-20261108 的 Standards 覆盖 69／70／71，无 71 发现。
- 缺口：前置 **70 仍 open**（依赖 69）；60 已关闭。
- 继续条件：70 关闭后复核并关闭。

## Closeout record（2026-11-09，前置 70 关闭后本地关闭）

候选为 INT `64397ee09cc260c6927bfdd6dbfdf58389a28cba`，产品字节与 `d530c3b2` 一致；「当前 hook」同 [69 本日关闭记录](69-model-settings-keychain.md#closeout-record2026-11-09k1-后本地关闭)。前置 60 已关闭，70 本日关闭，本票卡点解除。

| 验收项                                                                          | 适用证据                                                                                                                           |
| ------------------------------------------------------------------------------- | ---------------------------------------------------------------------------------------------------------------------------------- |
| 1 重开或离线可查询 Session／Task／Turn／Run、工具与逐次 ModelRequest／Attempt   | Delivery record「验收项」1（`checks/green-reopen-history`）；当前 hook                                                             |
| 2 打开脱敏请求／响应、完整工具结果与附件／说明快照，不依赖短期 token            | 验收项 2、HITL 裁定实施与原生观察（`native/`）；`5b54693f` 每次 Attempt 保存非秘密观察版本、M39 保留旧 Attempt 未知版本；当前 hook |
| 3 所有模型入口经同一中继采集契约；记录失败阻止依赖动作                          | 验收项 3；`5b54693f` 重试按当时已知凭证重新脱敏、首重定向按真实响应记录；当前 hook                                                 |
| 4 partial／final／未返回／真实零值／缺口分显；迟到 usage 去重不覆盖可信终值     | HITL 裁定实施（Q1）与 2026-11-06 质量补修关闭记录；当前 hook                                                                       |
| 5 重开回读、上下文变化、Blob 缺失／损坏、迟到 usage、记录失败；不以内存副本补造 | 验收项 5、HITL 实施与质量补修；当前 hook                                                                                           |

- 复审：review-final-20261108 的 Standards 覆盖 69／70／71，无 71 发现；review-a9928e98、review-8b14d6d6 之后无新发现。relay.rs 在 `c1d5e72d`、`9c1996fa`、`8b15659e` 再改，旧 GREEN 身份过时，由当前 hook 覆盖。
- 前置变化：[票 75](75-usage-cost-and-results.md) 的前置 71 已满足，75 仍待 68。

本次关闭是 50–75 授权内的技术交付，不代表 Tier A 或 P1 整体通过；原关闭、重开与失败记录均保留。未推送、未合主线、未写 GitHub。
