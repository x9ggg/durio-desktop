# 56：重复提交与重连不重复执行

ID: 56
Type: task
Status: ready-for-agent
State: closed
Resolution: completed（协调者在集成分支核对通过后本地关闭；属本轮授权的技术交付，不代表 P1 用户验收）
Assignee: none
Blocked by: 55
Parent: 47
Stage: P1
GitHub: none
GitHub last known: not-created
Sync: pending（仅本地发布；恢复后按真实映射同步正文、父子及阻塞关系）
Updated: 2026-11-04（整合与原生补证核对通过，本地 closed／completed，认领已清除）

父规格：[47：P1 创建并运行](47-p1-create-and-run.md)。沿用其已确认范围、领域契约、验证规则与授权边界；编号为本地编号。

**What to build:** 持久登记操作、幂等键及事件序号；重复、乱序和重放保持原操作身份，缺口明确可见。

**Blocked by:** [55：在授权范围内隔离执行命令](55-authorized-seatbelt-command.md)。

## Acceptance criteria

- [ ] UI 发起命令后，宿主在可靠登记事务提交后才返回 Accepted；相同幂等键与相同内容返回原操作，异内容复用键明确冲突。
- [ ] 命令、身份链与关键事件有持久序号／确认／重放依据；重复或乱序消息不重复执行命令、不重复生效，重连后的界面能恢复已记录事实。
- [ ] 外部副作用前后记录意图与结果；中间缺段保留待核对／未知，不把当前快照补造成缺失事件或自动重放未知副作用。
- [ ] 必要写入失败阻止依赖的新派发和模型发送，同时允许收束已有活动；Accepted 后强杀进程，已提交记录仍可查询。
- [ ] 以一次受限命令验证重复提交、异内容冲突、断线／重连、事件重放和存储失败，核对 Workspace 实际副作用只发生一次。

## Scope and verification

当前 UI revision 不充当持久事件日志；本票提供可靠命令／事件路径，完整进程恢复由 72 承接。

验证沿用[父规格的 Testing Decisions](47-p1-create-and-run.md#testing-decisions)与[18 行验收映射](47-p1-create-and-run.md#18-行验收映射)；本票通过只证明本切片，不自动宣告整个 P1 通过。领域依据：[票 7](07-agent-gateway.md)、[票 19](19-storage.md)、[票 10](10-execution-lifecycle.md)。以现行决议为准，原型与旧记录不覆盖父规格的收口顺序。

## Delivery record（2026-11-03，本地提交、未推送；待协调者整合核对）

实施者：Claude Code implementer 子 agent，worktree `/Users/nineofour/.codex/worktrees/durio-p1-t56/Durio-desktop`，分支 `codex/p1-56-durable-command-replay`，基线 `0faae82f`。测试只用临时数据区、合成 Workspace、合成工具链脚本、合成凭证、假上游与假 Gateway；未调用真实模型，未读写 Keychain／凭证，未改 TCC、证书或签名；未推送、未写 GitHub；父票 47 未改。交付材料：[deliveries/56-durable-command-replay](../deliveries/56-durable-command-replay/README.md)。

Implementation commits: `5d02b49b`（协议、迁移、宿主、Gateway、界面）、`88b563b1`（CRAP 拆分、补杀变异、两处测试夹具修正、断开时先记缺口）；记录与证据为其后的 docs 提交。

### 实现

| 部分                                              | 内容                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                 |
| ------------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------ |
| 协议（`crates/protocol`，`PROTOCOL_VERSION` 4→5） | **新增** `control::RunEvent`（`started`／`output`／`finished`／`toolExecRequested`／`toolExecCancelled`／`toolOutputUnreadable`）与 `RunEvent::kind()`；`GatewayFrame` 原来的 6 个 Run 帧**合并为** `RunEvent { runId, seq, event }`（每个 Run 一条流，从 1 连续编号）；**新增** `HostFrame::RunEventsAcked { runId, seq }`（已提交的连续累计序号）；**新增** `app::RunAcceptance`（`accepted { run, replayed }`／`conflict { runId }`）；`RunSummary.output` 的含义扩展为「执行中为已记录的流式输出」。经 `pnpm protocol:gen` 生成                                                  |
| 核心库                                            | 新增 **1 条迁移**（`MIGRATIONS` 末尾，首行 `-- 票 56：`）：`command_receipt`（作用范围＋幂等键唯一，内容只存脱敏后摘要，指向操作身份）、`run_event`（`(run_id, seq)` 唯一，只存类型与脱敏线上形式的 SHA-256）、`run_event_gap`（等不到的序号段与原因）。旧库升级后为空，不补造。`accept_run_once` 在同一事务里写回执与 Run 身份链：二者同在或同不在；键被占用时什么都不写。`store::batches::tests::upgrading_the_previous_core_store_keeps_its_runs_and_makes_up_no_baseline` 一并撤掉这三张表                                                                                       |
| 宿主受理（`run_manager.rs`）                      | `start_run(workspace, input, idempotency_key)`：边界校验键（非空、≤128）；已有回执时同内容返回原 Run 及其**当前**状态（`replayed: true`，不再开端点、不再派发），异内容返回冲突；否则准入、一个事务提交（Accepted）后才派发。并发同键提交走 `KeyTaken`→按回执答复                                                                                                                                                                                                                                                                                                                    |
| 宿主事件流                                        | `ingest`：先 `record_run_event`，再按序生效，生效后发 `RunEventsAcked`。重复（含重放）只再确认、不生效；同序号异内容是冲突：不生效、按缺口停止 Run；先到的后续事件等缺失序号（`REORDER_WAIT`，产品 5 s／测试 0.5 s），到期写 `run_event_gap` 并按缺口停止 Run，再让已到的事件按序生效（Run 的结束仍能收束）；Gateway 断开时仍缺的段先记缺口、再把 Run 记为失败。事件**写不进核心库**时按缺口停止 Run（撤销派发资格、关中继端点、请 Gateway 停止），事件本身仍按序生效以收束已有活动；记录失败、冲突或缺口之后该流不再确认。流式输出每次写入 `run.output`（已脱敏），界面重开后可读回 |
| Gateway（`packages/gateway`）                     | 新增 `runEvents.ts`：每 Run 编号、记未确认事件；未确认超过 1,000 条或最早一条超过 5 s 即判定滞后：告知本 Run 停止（abort），`hostShell` 不再交出新命令（拒绝原因「宿主没有及时确认已记录的事件」）。`hostFrame.ts` 校验 `runEventsAcked`；对已结束 Run 的确认忽略                                                                                                                                                                                                                                                                                                                    |
| 界面                                              | `runView.ts`：`submission`（未收到受理答复的同一输入沿用原键，输入改变铸造新键）、`acceptanceOutcome`（重复返回原 Run；冲突给出原 Run 与原因）、`runOutput` 在没有新的实时文本时显示宿主已记录的输出。`RunsPanel.tsx` 只接线（`crypto.randomUUID()` 铸造键，受理后清除）                                                                                                                                                                                                                                                                                                             |

### 验收逐项

| 验收条目                                                                                                       | 结论                                                                                   | 证据                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                            |
| -------------------------------------------------------------------------------------------------------------- | -------------------------------------------------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| 1 Accepted 在可靠登记事务提交后；同键同内容返回原操作，异内容明确冲突                                          | 已证明（自动）；原生 WebView 中经真实 `invoke` 的提交未观察，见缺口                    | `run_manager::tests::replay::a_repeated_submission_gets_its_original_run_back_and_its_command_runs_once`（同键重试返回原 Run、`replayed`；同键异内容 `Conflict`；结束后重试返回 Completed；无效键被拒；只有 1 个 Run、命令副作用 1 次、上游请求 2 次）；`store::events::tests::a_repeated_command_finds_the_run_it_was_received_as_and_a_changed_one_conflicts`、`a_receipt_is_committed_with_its_run_or_not_at_all`（回执写失败则无 Run，Run 写失败则无回执）；前端 `a submission keeps its idempotency key…`、`the host’s reply to a submission…`。RED `red-store`、`red-host-scripted`、`red-ui-ts` → GREEN `green-store`、`green-host-2`、`green-ui-ts`                                                                                                                                                                     |
| 2 命令、身份链与关键事件有持久序号／确认／重放依据；重复或乱序不重复执行、不重复生效；重连后界面恢复已记录事实 | 已证明（自动），Gateway 进程级重连见缺口                                               | `events_out_of_order_take_effect_in_order_repeats_take_effect_once_and_acks_follow_what_is_committed`（3 先于 2 到达、2 重复：输出 `AB`，记录 1–4，确认依次 `1,1,3,3,4`）；`gateway_events_replayed_mid_run_and_after_it_take_effect_once_and_never_run_a_command_again`（真实 Pi 命令执行中与结束后把已发事件正序＋倒序重放：事件不再记录、Run／ToolCall 不变、Workspace 副作用 1 次、上游 2 次；结束后的异内容迟到事件不补记缺口）；`a_changed_repeat_of_an_event_is_a_conflict_and_never_takes_effect`；`a_reopened_view_reads_the_output_recorded_so_far`＋前端 `a reopened view shows the output the host recorded so far…`；Gateway：`each run numbers its events from 1…`、`a run numbers its events 1, 2, 3…`；`EventStream` 单元用例 `an_event_stream_acks_only_its_contiguous_prefix_and_lists_what_is_still_missing` |
| 3 外部副作用前后记录意图与结果；缺段保留待核对／未知，不按快照补造，不自动重放未知副作用                       | 已证明（自动）：事件流缺段；ToolCall／Attempt 两段式沿用票 44／45                      | `a_missing_event_stays_a_recorded_gap_and_nothing_is_made_up_for_it_from_the_final_snapshot`（缺 3：记录 1、2、4、5 与缺口 3–3，Run 显示缺口，最终输出按 Provider 报告保留、不补造事件 3，缺口之后不再确认）；`events_still_missing_when_the_gateway_goes_away_stay_recorded_gaps`（断开时缺 2 与 4–5 写成缺口，先到的 3、6 不生效）；重放不重复执行见上一行；ToolCall 结果写不进时保持登记、不补造结果沿用 `when_the_tool_result_cannot_be_saved_it_is_not_released_to_pi_or_the_model`                                                                                                                                                                                                                                                                                                                                        |
| 4 必要写入失败阻止依赖的新派发和模型发送、允许收束；Accepted 后强杀进程记录仍可查询                            | 已证明（自动）                                                                         | `when_an_event_cannot_be_recorded_no_command_or_model_request_depends_on_it`（`toolExecRequested` 事件写失败：命令未执行、无后续模型请求、Run 带缺口未完成）；`after_an_event_cannot_be_recorded_the_running_command_still_ends_and_the_run_winds_down`（命令执行中所有事件写入失败：命令照常以 0 结束并记录、Run 收束且带缺口、副作用 1 次）；Gateway 侧 `while the host has not confirmed recorded events…`、`a run the host stops acknowledging is aborted…`、`a run whose adapter fails while the host lags still reports its failure`；`an_accepted_submission_survives_a_forced_exit_of_the_host`（子进程受理后立即 SIGKILL，重开核心库 Run 与回执都在，同键再查得到原 Run）                                                                                                                                              |
| 5 以一次受限命令验证重复提交、异内容冲突、断线／重连、事件重放和存储失败，核对 Workspace 实际副作用只发生一次  | 已证明（自动，真实 Pi＋中继＋Seatbelt 监督器，探针 `durio-probe.sh` 每次执行追加一行） | 第 1、2、4 行所列端到端用例都核对 `durio-side-effect.log` 恰为一行；「断线／重连」以宿主收到 Gateway 重放（正序、倒序、执行中与结束后）和 Gateway 断开时的缺口来证明                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                            |

### 偏差、无效运行与首次失败

- **TDD 偏差：** ① 协议帧形状、`hostFrame.ts` 对 `runEventsAcked` 的校验与 `control.test.ts` 的对应用例和结构改动一起写成，未单独取 RED（不校验即会被 Gateway 当作协议错误断开）。② `events_still_missing_when_the_gateway_goes_away_stay_recorded_gaps`、键长边界断言、`EventStream` 单元用例、确认在冲突／缺口后停止的断言、迟到异内容事件、Gateway 两例（已结束 Run 的确认、滞后时适配层失败）写在实现之后，用于补覆盖与杀变异，未取 RED。
- **无效运行（保留）：** `red-gateway-ts`（桩下被交出的命令一直等宿主，整次超时）；`red-host` 中 4 项（假 Gateway 脚本把换行写进 JS 字符串，未能握手）；`pre-commit-feature-invalid-no-cargo.txt`（shell 未载入 cargo，检查没跑起来）；`mutator-rust-*-invalid-baseline.txt`（基线即失败，见下）。
- **首次失败与修正：** 全量并行测试下强杀用例偶发失败——子进程 `kill(SIGKILL)` 返回时信号尚未生效，测试函数返回、`Fx` 的临时目录开始删除，`core.db` 已被删而 `-wal` 还在；是测试夹具问题，修正为 `forget(fx)` 后不再返回。断开用例偶发缺缺口：宿主的事件循环在 `select!` 里可能先处理断开、后处理同一连接上已收到的帧，测试改为由测试线程依次交给宿主；宿主同时改为断开时**先**写缺口、再把 Run 记为失败。

### 检查与指标

- `pnpm check`：`checks/pre-commit-feature.txt`（`5d02b49b`）、`checks/pre-commit-quality.txt`（`88b563b1`，最终代码提交）均 PASS。修正后在本 worktree 连续 4 次全量 `cargo test` 均通过（偶发失败的两例未再出现）。
- crapper：Rust `crapper-rust.txt`（`5d02b49b`）中本票函数 `accept_new` 10.2、测试专用 `run_events` 12.0、协议 `RunEvent::kind` 56（协议 crate 没有用例）→ 拆出 `accept_once`、`rows`，为 `kind` 补协议单元用例；拆分后见 `crapper-rust-2.txt`。`main.rs` 中 `on_run_event`／`setup`／`forward_status` 为本票之前既有（本票只改了 `start_run` 的参数），未处理。TS `crapper-ts.txt`（含组件 `RunsPanel.tsx`）：本票函数全部 < 10（`createPiRuns` 9、`runPi` 7、`submitRun` 6、`Composer` 6）。
- dryer ≥ 0.8（`dryer-1.txt`、`dryer-2.txt`）：唯一一组是 `record_streamed_output` 与既有 `record_trace_gap`——各是一条不同条件的 `UPDATE run`，结构相同、逻辑不同，未合并，交协调者判断。
- mutator：TS `runView.ts` 5/5 KILLED；`runEvents.ts` 10/10；`piRuns.ts` 首轮 3 存活（`?.`→`.` 两处、`??`→`||`）→ 补两例并把 `ackLimits` 改为参数默认值后 `mutator-ts-gateway-piRuns-2.txt` 全部 KILLED；`hostFrame.ts` 的校验在 `satisfies` 对象字面量箭头函数里，mutator 找不到变异点（工具已知局限），由 `control.test.ts` 的四个缺字段／负数／小数用例覆盖。Rust `events.rs` 11/11、`runs.rs` 本票行 1/1；`run_manager.rs` 首轮 19 KILLED／8 存活／2 未覆盖（`mutator-rust-run_manager.txt`）→ 删去 `EventStream.waiting`（重复计时无害，属多余状态）、补单元用例与断言后第二轮 `mutator-rust-run_manager-2.txt`：覆盖到的 26 个全部 KILLED；报告为未覆盖的 2 处（`replayed` 字面量所在行，llvm-cov 的行映射问题）逐一手工施加后由对应用例杀死（`mutator-rust-run_manager-manual.txt`；`-manual-invalid-script.txt` 是脚本分词出错、变异没施加上的那次）。首轮三个文件的 `*-invalid-baseline.txt`：基线测试因强杀用例的夹具缺陷偶发失败，变异未运行。

### 未覆盖、人工／待授权缺口

- **原生 WebView：** 提交经真实 Tauri `invoke('start_run', { idempotencyKey })` 受理、重复提交选中原 Run、界面重载后显示已记录输出，未在原生窗口观察（需要可派发的模型服务与已登记工具链；可用 `deliveries/50-edit-and-save/scripts/desktop-check.sh` 的 seed／build／launch，在隔离 HOME 下以开发环境变量指向假上游，并经界面登记合成或本机工具链后观察）。继续条件：协调者安排 GUI 锁与原生核对。
- **Gateway 进程级断线重连：** 现有拓扑一个 Gateway 只有一条控制连接、宿主不重连；Gateway 保留未确认事件只用于滞后判定，没有重发通道。本票以宿主侧对重放／乱序／缺口的处理证明契约；受约束的 Gateway 重启与可核实活执行的重连由票 72 承接。
- **事件循环顺序：** 断开状态与已收到的帧在 `select!` 里没有先后保证，断开前刚收到的事件可能按「Run 已结束的迟到事件」只记录、不生效（缺口与 Run 失败如实记下，不会补造）。建议票 72 处理 Gateway 断开时一并改为先排空帧通道。
- **崩溃后的显示：** 进程被强杀后，未结束的 Run／ToolCall 在核心库里保持 `running`（记录不补造）；重启核对与显示为未决由票 72 承接。
- 无待授权项（未涉及真实模型、Keychain、证书或 TCC）。

### 给后续票的接口

- 操作身份：Run 身份由宿主铸造；回执 `command_receipt(scope, idempotency_key) → operation_id`，`scope` 目前只有 `startRun`。57（审批）若加新命令，沿用 `CommandReceipt`＋同事务写回执的做法，另起 `scope`。
- 事件序号：`GatewayFrame::RunEvent { runId, seq, event }`，每 Run 一条流；宿主 `RunManager::ingest` 记录→按序生效→确认。新增 Gateway 事件只需给 `RunEvent` 加变体（并在 `RunEvent::kind` 与 `apply` 里处理）；宿主到 Gateway 的命令（审批答复等）目前没有序号。
- 并行冲突提示：`crates/protocol/src/{control,app,lib}.rs`、`packages/protocol/src/index.ts`、`store.rs`（迁移末尾）、`store/batches/tests.rs`（升级用例撤表列表）、`run_manager.rs`、`run_manager/tests.rs`（假 Gateway 的 `ev` 助手、帧转发改存原帧）、`packages/gateway/src/piRuns.ts`、`apps/desktop/src/RunsPanel.tsx`／`runView.ts`。

### 补证（2026-11-03）：原生 WebView 观察

补证者：Claude Code implementer 子 agent，worktree `/Users/nineofour/.codex/worktrees/durio-p1-native-56/Durio-desktop`，分支 `codex/p1-native-56`。证据与逐步说明：[deliveries/56-durable-command-replay/native-2](../deliveries/56-durable-command-replay/native-2/README.md)（截图均附 SHA-256）。

- **构建身份：** 提交 `43cbbeb1f7d881989cf6551f64243ed19f1b7417`（集成分支 tip，含本票合并 `71ffd28f`），未改产品代码；`desktop-check.sh build`（`custom-protocol` debug）。`target/debug/durio-desktop` SHA-256 `e36b2e27939f1041c4d54016da1b236125cfc19ff7d692c99945b1cc1387fefa`，`target/debug/durio-supervisor` SHA-256 `5ad53f3f7e3c06578283e2cb6e5362d06b7fb70a71fb2bf504c60c5378d10102`（观察后复核未变）。
- **环境：** 隔离 HOME，`desktop-check.sh seed` 经产品打开流程预置 Workspace；隔离自检 Passed；界面登记 Homebrew node／npm；模型走 `DURIO_MODEL_*`＋`scripts/fake-upstream`＋合成凭证。未调用真实模型，未读写 Keychain，未改 TCC／证书／签名。IPC 经 debug 构建的 Web Inspector Network 面板观察（`ipc://localhost/start_run` 的请求与答复原文）。
- **第 1 项（真实 `invoke` 提交）：已证明。** 界面发送 `run durio-fake:shell-ok`：答复 `accepted`、`replayed: false`，Run 状态为 `accepted`（登记事务已提交、尚未开始）；界面列出并选中该 Run，随后完成、ToolCall 退出码 0（`56-n01`、`56-n02`）。
- **第 2 项（重复提交选中原 Run／异内容冲突）：已证明，构造方式见下。** 界面不会在受理后复用同一键（受理即清除待定键与输入），重复提交只出现在答复丢失后的重试；为走通该路径，只在 Inspector 控制台把 `crypto.randomUUID` 固定为第 1 步的键（`56-n04` 记录替换与恢复），提交仍经 `Composer` 与真实 `invoke`。同键异内容（`say hi`）：界面显示「这次提交的幂等键已用于另一内容（Run 01a1a1ee-…），未受理」，答复 `conflict`，无新 Run、无新回执（`56-n03`、`56-n08`）。先以新键受理第二个 Run 并选中，再以原键提交相同内容：答复 `accepted`、`replayed: true`，带原 Run 当前状态 `completed` 与输出；界面选中跳回原 Run，列表仍两条（`56-n05`、`56-n06`、`56-n07`、`56-n09`）。
- **第 3 项（界面重载后恢复已记录事实）：已证明；缺口显示未在原生界面构造。** 命令执行中（`shell-gated`）以 `location.reload()` 重载 WebView：Run 列表、运行中 Run 的 Trace、Change Batch 与「执行中」的 ToolCall 均从宿主读回，放行后重载页面继续收到 Run 结束（`56-n10`–`56-n12`）。⌘Q 后以同一 HOME 重启：三条 Run 的已记录输出与 `shell-ok` 的完整 Trace／ToolCall 显示与退出前一致（`56-n13`、`56-n14`）。本次事件序号全部连续、无缺口，界面没有出现「记录缺口」；缺口只在 Gateway 乱序／重复异内容／断开缺段／事件写失败时产生，界面无法触发，由自动测试覆盖（见上文验收第 2、3 行）。
- **第 4 项（副作用一次与核心库回读）：已证明。** `durio-ran.log` 始终 1 行（重放未再执行命令）；`command_receipt` 3 行（冲突与重放都未写入）；`run_event` 三个 Run 分别为 1–4、1–3、1–3 连续序号；`run_event_gap` 0 行；`tool_call` 2 行（exited 0／exited 5）（`core-db-readback.txt`）。
- **结论：** 协调者列出的第 2、5 项界面恢复缺口（真实 `invoke` 提交、重复提交选中原 Run、界面重载后显示已记录输出）已有原生 WebView 证据；未发现缺陷，未改代码。仍未覆盖：原生界面中的缺口显示（无注入手段，自动测试覆盖）；Gateway 进程级断线重连仍归票 72。State 保持 open，待协调者核对。

## Closeout record（2026-11-04，本地关闭）

- 整合：合并 `71ffd28f`（迁移最终第 18 条，协议 v5），记录 `92214eb1`／`79747451`；原生补证 `5e0557a9` 并入集成分支（`1bcb9c64`），合并树 pre-commit `pnpm check` PASS（`deliveries/p1-coordinator/native-56-merge/`）。
- 协调者核对：五项验收均有自动测试（`run_manager::tests::replay::*`、`store::events::tests`、Gateway／前端测试，真实 Pi、中继与 Seatbelt，Workspace 副作用仅一次，Accepted 后 SIGKILL 记录仍在）；第 2、5 项的界面恢复已在原生 WebView 观察：真实 `invoke` 受理、同键异内容冲突、同键同内容重放选中原 Run、执行中 WebView 重载与重启后恢复，标记文件始终 1 行，核心库回执与事件序号回读一致（`deliveries/56-durable-command-replay/native-2/`）。
- 证据构造说明：界面受理后不复用幂等键，「答复丢失后重试」以 Web Inspector 控制台固定 `crypto.randomUUID` 构造（替换与恢复见 `56-n04`），提交仍经 Composer 与真实 `invoke`，属客户端侧故障注入。
- 交接：Gateway 进程级断线重连与退避重启、断开时先排空已收帧、强杀后 `running` 记录核对 → [票 72](72-crash-reconciliation.md)（已登记）。
- 保留：原生界面中的缺口显示无法不改代码触发，仅自动测试覆盖；dryer 1.00 一组判为不同决定的误报；`runEventsAcked` 帧校验与若干补杀用例未取 RED 的 TDD 偏差；无效运行原样保留。原生观察为 ad-hoc debug 构建，不代表 Tier A。
- 本次关闭不改父票 47，不代表 P1 阶段或 18 行验收通过；未推送、未写 GitHub。

## Comments

- 2026-11-03：用户确认 29 张纵向切片后，本票作为 47 的子票在本地发布；标题、范围与直接依赖沿用已确认方案。未认领、未实施、未提交、未推送或写 GitHub，父票 47 保持不变。
- 2026-11-03：前置 55 已关闭，认领实施；本票分支 `codex/p1-56-durable-command-replay`。未推送、未写 GitHub。
- 2026-11-03：实施完成，代码提交 `5d02b49b`、`88b563b1`，记录与证据见上 Delivery record；State 保持 open，待协调者整合核对。未推送、未写 GitHub。
- 2026-11-03：合入集成分支 `codex/p1-remaining`（`b6e23d09`，含面板 CRAP 修复、票 52、票 62 与文档），合并提交 `71ffd28f`。`store.rs` 迁移冲突：集成分支票 52 的 `file_operation`（第 16 条）、票 62 的 `change_batch_result`／`change_acceptance`（第 17 条）保持原位原文，本票 `command_receipt`／`run_event`／`run_event_gap` 迁移移到其后，为 `MIGRATIONS` 第 18 条（升级后 `user_version` 为 18）；模块、导出与文件头说明取并集。`store::batches::tests` 升级用例两边多撤的表（`file_operation`；`run_event_gap`、`run_event`、`command_receipt`）都撤，第 12–18 条依次重做。`main.rs` 协议导入取并集。`run_manager/tests.rs` 保留票 62 的审阅用例与本票 `mod replay`，票 62 的嵌套 Workspace 用例改为带幂等键提交并取出 `RunAcceptance::Accepted`（与本票已有的嵌套用例写法相同）。集成分支一侧没有发出或消费旧 Run 帧的代码，`run_manager.rs`、协议、Gateway、`RunsPanel.tsx`、`runView.ts` 自动合并；`pnpm protocol:gen` 无变化、`protocol:check` 通过。合并 pre-commit 第一次因 shell 未载入 cargo 未跑起来（`checks/merge-1/pre-commit-invalid-no-cargo.txt`），第二次 `pnpm check` PASS（cargo desktop 392 通过／10 忽略，desktop 219、gateway 32、fixtures 36），见 [checks/merge-1](../deliveries/56-durable-command-replay/checks/merge-1/pre-commit.txt)。
- 2026-11-03（协调者）：已整合（合并 `71ffd28f`，迁移第 18 条）。核对结论：Gateway 进程级断线重连与退避重启属[票 72](72-crash-reconciliation.md)第 1 项，断开时先排空已收帧的建议一并交 72；dryer 1.00 一组（`record_streamed_output` 与 `record_trace_gap` 两条条件不同的 `UPDATE run`）为不同决定，协调者判定为误报保留。第 2、5 项的界面恢复（界面重载后显示已记录输出、重复提交选中原 Run、真实 `invoke` 提交）须原生 WebView 证据，本票保持 open 待补证。
- 2026-11-04：协调者整合与补证核对通过，本地 closed／completed，清除认领；见 Closeout record。
