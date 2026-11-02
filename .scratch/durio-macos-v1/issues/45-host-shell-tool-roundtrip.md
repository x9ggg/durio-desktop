# 45：Pi 执行宿主命令并根据结果继续回复

ID: 45
Type: task
Status: ready-for-agent
State: closed
Resolution: completed（本票范围内接受交付；历史 TDD 偏差、已披露限制及可选 P3 保留）
Assignee: none
Blocked by: 44
Parent: 42
Stage: P0
GitHub: none
GitHub last known: not-created
Implementation commits: dc22a07d, 73767d45, db644ad1, 221020e8, c600f3c3, ee29ddce, 4d216602, 9c4c4748, eba86ff6, ead9152a；评审修复 26bf9ff1, 14d2adf3, e92a57c2, ff6ff748；第二轮评审修复（R1–R3）a2303745, 3a7bc711, 0ca2da41, e5476967, e6bdd9ad, d0ab9a54, 3c876d08, 2209d4ca, 8e5bc416；独立复审修复（F1／F2）20932834, fc59c606, 5b05e15d, ca39df83；第二次独立复审修复（剩余 F1：中继原生缺口）f96f4321
Sync: pending（实现与收尾均仅本地提交；恢复后发布实施、修复、最终独立复审与 Closeout record，再以 completed 关闭并回读）
Updated: 2026-11-02（最终独立复审通过后，用户要求收尾；本地关闭）

父规格：[42：P0 骨架](42-p0-skeleton.md)。本票沿用其技术栈、领域术语、ADR 与 P0 范围；编号为本地编号。

**本地已关闭。** 用户在收到候选 `a63a33a3ad0b4908cb21fe990c6768749ee86e54`（产品代码 `f96f432198a774bdfd5d1cbf20cd773b82c0f0ef`）的独立复审通过结论后回复「进行收尾」，据此在本票范围内接受交付并本地关闭。`Status` 保留分诊角色，`State` 表达生命周期；GitHub 尚未创建。下方历轮记录中的「待复审／待验收」保留其当时状态，最新结论见 Closeout record。历史偏差、已披露限制和可选 P3 不改写；本票关闭不表示 P0 真实服务门槛通过。

**What to build:** 用户发出执行命令的输入后，Pi 发起 shell ToolCall，由宿主执行链在指定 Workspace 中执行；用户看到真实命令输出，Pi 收到工具结果后继续回复，工具前后的每次模型请求都能在同一 Run 下追溯。

**Blocked by:** [44：发送一句话，收到 Pi 回复并查看 Trace](44-pi-reply-and-trace.md)。票 44 于 2026-11-02 在最终独立复审通过后按用户收尾指示本地关闭，**前置已满足**；保留依赖边用于追溯。本票已由本地会话认领并实施，见下方 Delivery record。依赖真实 Pi SDK 运行、中继、来源记录和持久 Trace 查询；不另加对其传递前置票 43 的重复阻塞边。

## Acceptance criteria

- [x] 扩展已使用的假上游，使首个响应提出 shell 工具调用，并核对后续请求携带正确关联的工具结果后再给出最终回复；通过真实 Pi SDK Agent Loop 跑通这条链，不直接向 UI 注入最终事件。
- [x] Pi 通过 BashOperations 将请求交给宿主，再交给每 Run 的执行监督器，在指定 Workspace 执行无破坏性的测试命令。宿主执行链是唯一执行者，Gateway 不自行运行命令；原生观察或结果事件不会再次派发同一操作。记录 ToolCall 的实际执行者、参数、状态、输出和退出结果。
- [x] 复用原型确认的 sessionManager 上下文和 `exposeSessionEnvironment: false` 接线。执行环境由宿主执行链构造，Pi 传入的 Gateway 环境不能覆盖它；以合成凭证验证工具进程不继承上游凭证、中继 token 或控制 token。只暴露此 shell 工具，不顺带启用默认文件工具与扩展。
- [x] 命令输出和退出结果返回 Pi 并显示在窗口；非零退出保留实际结果，不当成命令成功。完整工具结果按既定存储契约保存，实际交给模型的工具结果视图与 ToolCall 可对应，不能以 SDK 截断后的文本冒充完整工具输出。
- [x] 工具结果引起的新模型调用建立独立 ModelRequest，实际发送对应 Attempt；均关联同一 Run 与来源 ToolCall，用户能逐次打开脱敏请求、响应和 usage。一次 Run 不合并成一条请求，工具输出与模型回复不混淆，Run 结束不宣称 Task Verification 已通过。
- [x] 在包含工具的链上验证记录失败会阻止新的依赖动作：不能在必要记录失败后继续派发工具或发送后续模型请求；保留已知状态和缺口，不自动重执行未知副作用。
- [x] 自动行为检查贯通 UI 所用宿主入口、真实 Gateway／Pi、中继、假上游与执行监督器，验证一次命令执行、工具结果关联、非零退出、环境无秘密和持久 Trace；手动演示“输入→命令输出→Pi 继续回复→逐次请求详情”。完成适用的格式、类型、编译和行为检查，代码遵守 `ub-mode`。

勾选依据见 Delivery record 的逐项证据（2026-11-02，假上游＋合成凭证，代码候选 `ff6ff748`）。**更正（2026-11-02，第二轮独立评审）：** 条目 2（停止覆盖执行生命周期）、4（非零／停止后的实际退出、完整结果的交付方式）、6（记录失败阻止依赖动作）在 `ff6ff748`／`18ded536` 上不完全成立，反例见下方 Review fixes（第二轮）；原日期、提交与证据保留。修复后的依据在代码候选 `8e5bc416`，待独立复审。**再更正（2026-11-02，独立复审 F1／F2）：** 条目 6 与条目 2 的停止部分在 `8e5bc416` 上仍不完全成立（缺口／Run 结束与最终派发有竞态；握手失败时丢失停止请求），见下方 Review fixes（第三轮）；修复后的依据在代码候选 `ca39df83`，待独立复审。**三更正（2026-11-02，第二次独立复审剩余 F1）：** 条目 6 在 `ca39df83` 上对中继自身检测到的缺口仍不完全成立（缺口已落库、宿主尚未处理中继通知时，准备好的命令仍可入队），见下方 Review fixes（第四轮）；修复后的依据在代码候选 `f96f4321`，待独立复审。勾选不表示用户已验收、GitHub 已同步、P0 真实服务门槛通过或票 46 完成；独立评审结论见 Delivery record。

## Scope and handoff

本票使用假上游，不发送真实模型请求。监督器只落实 P0 shell 往返与普通资源收束，不引入 Seatbelt、签名、权限审批、PTY 终端、后台作业、暂停／恢复、进程树崩溃恢复或预算。完成后由票 46 用实际 OpenDesign 服务确认同一条闭环。

## Delivery record（2026-11-02，本地提交、未推送；独立评审已处理，待用户验收）

实施者：Claude Code 本地会话（`implement`＋`ub-mode`），分支 `codex/p0-45-host-shell-roundtrip`，基线 `5706fa78`。只用假上游与合成凭证，未读取真实凭证、未调用真实模型；未推送、合并、发布或写 GitHub。交付材料：[deliveries/45-host-shell-roundtrip](../deliveries/45-host-shell-roundtrip/README.md)。本记录不表示用户已验收，也不把假上游证据写成 P0 真实服务门槛通过（票 46 承接）。

**实际版本与接线：** Pi SDK `@earendil-works/pi-coding-agent` 1.4.0（运行时读取），adapter `@durio/gateway` 0.1.0，钉住的 Node v26.13.0；控制通道协议 v3。接线路径：Pi Agent Loop（Gateway 内）→ 自定义 `bash` 工具（`defineTool(createBashToolDefinition(...))`，`exposeSessionEnvironment: false`）→ `BashOperations.exec`（`hostShell`）→ 控制帧 `toolExecRequested` → 宿主 `RunManager` → `SupervisorHub`（`run/supervisor.sock`）→ 每 Run 的 `durio-supervisor` → `/bin/bash -c` 于 Workspace → 结果写核心库／Blob → `toolExecFinished` → Pi → 中继 → 假上游。原型 33 的 `provider-gate.mjs` 只作接线参考，未运行该实验；`sessionManager` 由 Pi 会话提供（`SessionManager.inMemory`）。

**提交：** `dc22a07d`（假上游工具场景）、`73767d45`（首个可运行切片）、`db644ad1`（反例测试与监督器收束修复）、`221020e8`（UI）、`c600f3c3`（tauri dev 先构建监督器）、`ee29ddce`（去重、测试构建目录）、`4d216602`（CRAP）、`9c4c4748`（变异补测）、`eba86ff6`（移除误提交的覆盖率文件）、`ead9152a`（退出时移除监督器 socket；第一轮评审候选）；评审修复 `26bf9ff1`、`14d2adf3`、`e92a57c2`、`ff6ff748`（最终代码候选）；本记录另行提交。勘误：`e92a57c2` 提交说明中的「176 tests」应为 173。

### 实现与规格对应

| 交接要求 | 实际实现 |
| --- | --- |
| Pi 接线、唯一工具 | `packages/gateway/src/piRuns.ts`：`noTools: 'all'`、`tools: ['bash']`、`customTools: [hostBashTool]`。`hostBashTool` 以 `defineTool` 包装 `createBashToolDefinition(cwd, { exposeSessionEnvironment: false })`，每次 `execute(toolCallId, …)` 用该 toolCallId 构造 `BashOperations`（`hostShell`）。同名自定义工具覆盖内建 bash（SDK `agent-session.js` `_refreshToolRegistry`）；资源加载器仍为空，无扩展、技能、上下文文件。系统提示改为「唯一工具 bash，经 durio 宿主在本 Run 的 Workspace 执行」。 |
| Gateway 只委派 | `hostShell.exec` 不读 Pi 传入的 `cwd` 与 `env`（Pi 1.4.0 传 Gateway 自身环境），只发 `toolExecRequested{runId, callId, modelCallId, command}`，等 `toolExecFinished`；中止／超时发 `toolExecCancelled`，按 Pi 约定以 `aborted`／`timeout:<秒>` 拒绝。 |
| 每 Run 执行监督器 | 新 bin crate `crates/supervisor/`（`durio-supervisor`）。宿主 `apps/desktop/src-tauri/src/supervisor.rs`：`SupervisorHub` 在应用数据区 `run/supervisor.sock`（0700 目录）监听；每 Run 首次 ToolCall 时拉起一个（`OnceCell`），一次性 token＋Run 身份在 Hello 中核对（常数时间比较），stdio 写 `logs/supervisor.log`（token 脱敏）。开发模式用同一 Cargo 目标目录下的 debug 构建，`tauri dev` 的 `beforeDevCommand` 先构建它。 |
| 监督器不可用／断开 | 启动失败（含程序不存在）、5 s 内未握手、握手前退出 → ToolCall `notStarted`，回复 Provider 失败；命令已写给监督器而通道在结果前结束 → `unknown`，回复「结果未知；不会自动重新执行」；监督器已断开后同一 Run 的后续命令（未写出、或仍在队列）→ `notStarted`。没有其他执行路径。 |
| 收束 | 命令结束后终止其进程组残留；Kill 终止整个进程组；控制通道结束时监督器终止所有命令后退出；Run 结束（完成、停止、Gateway 断开）时宿主关闭通道，等监督器自行退出（≤3 s）后收束其进程组，再删除本 Run 的 `exec/tmp/<run>`（只在监督器握手成功后创建）。应用退出（⌘Q）时 `Host::shutdown` 收束 Gateway 并移除 `run/supervisor.sock`。 |
| 环境与秘密 | 宿主 `execution_env`：`HOME=<exec>/home`、`XDG_CONFIG_HOME／XDG_CACHE_HOME／XDG_DATA_HOME／XDG_STATE_HOME` 在该 home 下、`TMPDIR=<exec>/tmp/<run>/`、`PATH=/usr/bin:/bin:/usr/sbin:/sbin`；执行侧数据区为 `~/Library/Caches/<identifier>/exec/`（与应用数据区、Workspace 分离）。监督器以 `env_clear` 启动，只拿 socket、token、Run 身份；命令以 `env_clear`＋宿主给出的三项启动，不继承监督器环境。 |
| 身份关联 | Provider 调用标识＝Pi toolCallId（`${call_id}|${item.id}`），控制帧以它关联请求与回复；模型调用标识＝Responses `call_id`（adapter 按 pi-ai `openai-responses-shared.js` 的规则取第一段）。中继保存响应时登记该响应提出的 `function_call` call_id（`tool_call_proposal`）；ToolCall 只能登记已登记的提议（外键），`proposed_by` 即提出它的 ModelRequest。中继登记请求时，`function_call_output` 的每个 call_id 必须对应本 Run 已结束的 ToolCall，首个携带者记为 `result_request_id`（来源 ToolCall）。没有按命令文本或时间顺序推断。 |
| 只执行一次 | `UNIQUE(run_id, provider_call_id)`、`UNIQUE(run_id, model_call_id)`：重复请求被拒绝（「同一 ToolCall 已登记过，不再执行」）。观察事件只用于输出文本，不触发执行。 |
| 记录顺序 | 等中继记下提出该调用的响应（≤10 s）→ 登记 ToolCall（running）→ 拉起／取得监督器并写入 pid → 执行 → 完整输出先存 Blob（`text/plain`，按本 Run 脱敏器）→ 写结束事实 → 回复 Provider。任何一步失败：记 Trace 缺口、关闭中继端点、请 Gateway 中止 Run，不执行命令或不交出结果。结束状态只能以不含 running 的 `ToolEnd` 写入。 |
| 完整结果与模型视图 | 完整输出：`tool_call.output_blob`（schema：exited／cancelled 必有 Blob）。模型视图：`tool_call_records` 从 `result_request_id` 的首个 Attempt 请求原文中取出该 call_id 的 `function_call_output.output`（Pi 截断尾部 2000 行／50 KB 并附状态行）。UI 分别显示两者与来源请求。 |
| 非 0 退出 | 记为 `exited{exitCode, signal}`（被信号终止时另存信号值，退出码为 128＋n），回复 Provider 实际退出码与输出；Pi 的后续回复不改写 ToolCall 状态；Run 完成不表示 Task Verification。 |
| 迁移 | 核心库第 5 条迁移只新增 `tool_call_proposal`、`tool_call` 两张表；第 6 条只给 `tool_call` 加 `signal` 列；旧 Workspace／Run／Attempt／Trace 不变（v4 起升级测试；本机开发数据区实测 v4→v5→v6，迁移前均已复制备份）。 |
| 协议 | `PROTOCOL_VERSION` 2→3；Gateway／宿主帧与 ToolCall 视图在 `crates/protocol` 定义并生成 TS；监督器帧只在 Rust 两端使用（`durio_protocol::supervisor`），不生成 TS。 |

### 验收逐项

| 验收条目 | 结果 | 证据 |
| --- | --- | --- |
| 1 假上游工具往返、真实 Pi Agent Loop | 已实现 | 假上游 `shell-ok／shell-fail／shell-long／shell-slow`：首轮以 SSE 提出 `function_call`（`call_synthetic_<场景>`），后续须同一 call_id 且内容符合预期才回最终回复，否则 400（`fake-model.test.mjs`）。端到端测试经真实 Gateway／Pi，不注入 UI 事件。 |
| 2 BashOperations → 宿主 → 每 Run 监督器；唯一执行者；记录执行事实 | 已实现 | `pi_runs_a_shell_command_once_in_the_workspace…`：`durio-ran.log` 只有一行、只有一个 ToolCall、执行者 `executionSupervisor`＋pid、命令、Workspace、退出码；Gateway 测试：Gateway 自身目录无写入、只发一帧请求；存储测试：同一调用标识二次登记被拒。 |
| 3 sessionManager／`exposeSessionEnvironment:false`；宿主构造环境；无凭证与 token；只有 shell 工具 | 已实现 | 端到端：命令环境键恰为 HOME／PATH／PWD／SHLVL／TMPDIR／四个 XDG／`_`，HOME 与 XDG 在执行侧数据区；Gateway 自身环境中不会被脱敏的值（实例 ID、Gateway HOME、控制 socket 路径）不出现在完整输出中；监督器集成测试：监督器自身环境里的 canary 与 token 不进入命令；Gateway 测试：Pi 传入的 cwd 与 env 不发送；请求只声明 `bash`。 |
| 4 输出与退出回到 Pi 与窗口；非 0 不当成功；完整结果与模型视图 | 已实现 | `a_non_zero_exit_stays_a_failed_command…`、`output_beyond_pis_truncation…`（3000 行完整保存，模型视图为 Pi 截断尾部并附「Showing lines 1001-3000」）；截图 45-03、45-05。 |
| 5 后续 ModelRequest／Attempt 独立且关联 Run 与来源 ToolCall；逐次可查 | 已实现 | `proposed_by`＝#1、`result_request_id`＝#2、#2 的 `source_tool_call_ids`；中继层 `a_proposed_tool_call_is_recorded…`；截图 45-02、45-04。Run 完成不宣称 Task Verification。 |
| 6 记录失败阻止依赖动作 | 已实现 | 真实链上：登记失败 → 命令未运行、上游只收到 1 个请求；结果保存失败 → 命令只运行一次、ToolCall 保持 running、无后续请求；中继层：携带未记录结果的请求不转发并关闭端点。 |
| 7 自动贯通＋手动演示＋检查 | 已实现（待用户验收） | `pnpm check` 174 项（`ff6ff748` 代码）；`tauri dev` 手动演示与评审修复后复验见交付目录。 |

### 关键反例与 RED→GREEN

- 假上游三个工具场景测试先 RED（场景不存在）后 GREEN。
- 端到端示踪：先 RED 为假上游 400（Pi 无 bash，回送工具不存在的错误），宿主侧完成后 RED 为中继 503（工具结果无已记录的 ToolCall——门控生效），Gateway 接线后 GREEN。
- 监督器集成测试 5 项先 RED（stub 不连接）后 GREEN。
- Gateway 进程被杀的收束测试首跑 RED：宿主关闭通道后立即 SIGTERM，监督器来不及终止命令，shell 成为孤儿；修复为先等监督器自行退出（≤3 s）。
- UI 视图测试先 RED（缺导出）后 GREEN。
- 退出收束：`Host::shutdown` 测试先 RED（socket 残留）后 GREEN；该缺陷由手动演示发现。
- 评审修复：XDG 键集合与本 Run 临时目录删除的断言先 RED（键集合不含 XDG；停止后临时目录仍在）；监督器已断开后命令的测试先 RED（`Lost("执行监督器控制通道已结束")`）；UI 信号文案先 RED；监督器启动失败不留目录的测试先 RED。信号回读的存储测试与类型改动同时写，只有编译期 RED，以手工变异补证。
- 以下测试在实现之后补写、首跑即通过，属于钉住行为而非先红后绿：非 0 退出、长输出、两类记录失败、监督器不可用、监督器断开、宿主停止、v4→v5 升级、存储唯一性、`hostShell` 停止路径、`toolExecFinished` 帧校验、信号退出、并发命令；其有效性以变异复核（见下）。示踪测试的扩展断言（身份、环境、模型视图）也是实现后补写。

### ub-mode 工具结果

- crapper：本票新增或修改的非测试函数均 < 10（Rust 最高 9.0：`wait_for_proposal`、`begin_attempt`、`attempt_row`；TS 最高 9.0：`usageRows`）。改动过程中把 `tool_calls`（CC 21）、`model_requests`、`tool_call_records`、监督器 `serve`、`createPiRuns`、`hostShell`、`ToolCallCard`／`ToolRecordsView` 拆到 10 以下；`setup` 因本票加 `?` 升到 CC 3，已把执行侧数据区推导移入有测试的 `Host::launch`；`on_run_event`（票 43 已接受缺口）本票修改后 CC 2。票 43 已接受、本票未改的 `forward_status`（12）维持原状。监督器集成测试原先清空环境导致其覆盖率显示 0%，现传入 `LLVM_PROFILE_FILE`。
- dryer（0.8）：控制帧 NDJSON 编码重复（0.87）移入 `durio_protocol::frame_line`；中继与监督器 hub 的常数时间比较合并到 `shared.rs`。剩余 `record_trace_gap` 与 `set_tool_call_supervisor`（0.92）是不同表上的单条 UPDATE，判为形状相似、不抽取。
- mutator：Rust `supervisor` crate 1/1、宿主 `supervisor.rs` 7/7、`run_manager.rs` 11/12、`store/tools.rs` 18/18、`relay.rs` 29/29、`store/runs.rs` 27/28；TS `runView.ts` 58/58、`hostFrame.ts` 17/17、`piRuns.ts` 33/34、假上游首轮 43/51。处理：
  - `run_manager.rs:827` `128 + signal` 存活 → 补信号退出测试，手工变异 RED。
  - 宿主 `supervisor.rs:292`（计数器起点）与 `:304`（`fetch_add(0)`）工具报告 KILLED，手工复核两次均存活（误报）；`:292` 等价，`:304` 为真实存活（同一 Run 的并发命令共用 exec id）→ 补并发命令测试，手工变异 RED。该文件首轮变异与 TS 变异同时进行（Rust 端到端测试运行 Gateway 源码），因此另做无干扰重跑。
  - `hostFrame.ts` 的 `toolExecFinished` 校验位于对象字面量箭头函数中，工具找不到变异点，且没有 TS 测试经过它 → 补帧校验测试；8 个手工变异全部杀死（另一条替换写出语法错误，不计）。
  - `piRuns.ts:256` 中止分支未覆盖 → 补真实 Pi 中止测试；工具仍报未覆盖（快照覆盖率未更新），手工变异 RED。
  - 假上游：`output_index`／`item_id` 未钉住 → 收紧事件断言；删除不可达的 `i?.type`；`?? → ||`（2 处）与 `created_at 0→1` 判为等价。
  - 未覆盖且非本票：`host.rs:39`（第二实例退出码）、`store/runs.rs:555`（`parse_enum` 损坏分支），沿用票 43／44 记录。
  - `ead9152a` 退出修复与评审修复的新增行未再跑 mutator 工具：退出修复与 N1 由先红后绿的测试覆盖；信号读写路径以 2 个手工变异验证（各两次 FAILED）；评审修复后改动函数 CRAP 仍 < 10（`checks/crapper-review-fix.txt`、`crapper-rereview-fix.txt`）。

### 手动验证（`tauri dev`：演示于 `eba86ff6`，评审修复后复验于 `e92a57c2`）

见[交付目录](../deliveries/45-host-shell-roundtrip/README.md)：Run `01a19bca-da2e-7584-8de9-570a04feea09`（ToolCall `01a19bca-da9a-7096-98d8-10afa85f0876`，Attempt #1 `01a19bca-da8b-7305-9c27-7c9a984494de`、#2 `01a19bca-e1eb-74ab-bf79-b03d52c584d5`）与 Run `01a19bcc-8326-7241-8e94-51ac5648865d`（ToolCall `01a19bcc-8347-716c-8109-8af8bb6a403d`，退出码 3）。迁移前已复制备份开发数据区；票 44 的记录保留。首次 ⌘Q 后发现 `run/supervisor.sock` 残留，修复为 `ead9152a` 后复验无残留（未重新截图）。评审修复后在 `e92a57c2` 复验：开发数据区 v5→v6（迁移前备份），Run `01a19bdb-197f-7403-8013-64f90258d197`（ToolCall `01a19bdb-1a01-742c-846f-7f7e15fc8406`）命令环境含 XDG、Run 结束后临时目录已删除、退出后无残留（截图 45-06）。`ff6ff748` 未再实机复验。

### 独立评审（2026-11-02）

三轮全新上下文子代理评审，原文与逐项处理见[交付目录 reviews.md](../deliveries/45-host-shell-roundtrip/reviews.md)：
- 第一轮（候选 `ead9152a`，范围 `5706fa78...ead9152a`）：Standards 3 项硬违规（`tokens.css` 被 prettier 顺手重排、两处文档注释错位、结束状态可写入 running）与若干判断项；Spec 6 项（每 Run 临时目录未收束、XDG 未设、tokens.css 越界、监督器断开后未交出的命令误记为结果未知、信号被折叠、canary 断言检查已脱敏内容）及 1 项非缺陷（日志按进程种类分文件）。
- 第二轮（修复范围 `ead9152a..e92a57c2`）：上述均关闭；新发现 N1（监督器启动失败留下临时目录）与两个判断项。
- 第三轮（`ff6ff748`）：N1、迁移注释关闭，无新的硬缺陷。
- 不采纳并说明理由：tool／executor 枚举、`waiterKey` 复合键、两次 `createBashToolDefinition`、为 CRAP 拆出的 `exitStatus`／`forward`；票 44 迁移注释属其历史，不改。

评审结论不等于用户验收。

### 剩余限制与未运行项

- 只用假上游；P0 五行真实服务验收、真实 OpenDesign 路径由票 46 承接。P0 不带 Seatbelt 与签名：命令以用户身份运行，只受 Workspace、HOME／TMPDIR／PATH 约束，能读写用户可访问的任何位置。
- PATH 只有系统路径；工具链资源登记未实现（P1／P2）。命令以 `/bin/bash -c` 非登录、非交互启动。
- 输出在命令结束后一次回报，不流式显示；输出整体保存在内存，无大小上限（不引入数值预算）。输出按 UTF-8 有损解码。
- 交给 Gateway 的输出只替换宿主已知的上游凭证（与中继流向 Gateway 的响应一致）；落盘记录另按本 Run token 脱敏。
- Pi 截断时在 Gateway 的 TMPDIR 写完整输出临时文件，并把该路径写进模型视图；该文件不是宿主记录。
- 监督器被强杀（SIGKILL）时，它启动的命令会成为孤儿（进程树崩溃恢复不在 P0）；记录为结果未知，不重新执行。
- 宿主主动收束 Gateway（应用退出）时不发布 Disconnected，未结束的 Run 不在该次退出中改记失败（票 43／44 既有行为，未改）。
- 宿主停止 Run 时，Pi 把中止报告为错误，Run 记为「失败 · 模型调用」而非「已中止」（票 44 的结果映射，未改）。
- `timeout` 由 Gateway 计时后请宿主停止命令；监督器本身不计时。
- `mutator` 在负载下会误报 KILLED，本票的可疑项均手工复核。
- 监督器启动失败不留临时目录的测试只覆盖程序缺失；握手被拒、超时、握手前退出共用同一失败分支，未单独构造。
- 共享替代 home（`exec/home`）不随 Run 删除（全 durio 共享缓存，票 25）。

## Review fixes（第二轮，2026-11-02，独立评审 R1–R3；本地提交、未推送，待独立复审）

实施者：Claude Code 本地会话（`implement`＋`ub-mode`），接手已评审候选 `18ded536`（工作区干净、HEAD 与交接一致、无漂移）。只用假上游与合成凭证，未读取真实凭证、未调用真实模型；未推送、合并、发布或写 GitHub；未开始票 46。代码候选 `8e5bc416`（`2209d4ca` 为流程内 code-review 的冻结候选），本记录另行提交。

**对原验收结论的更正：** Delivery record 中「已实现」与三轮评审「无硬缺陷」只适用于当时的覆盖范围，不能覆盖本轮反例；原日期、提交与证据不改写。

### 映射

| 修复组 | 评审编号 | 层 | 提交 |
| --- | --- | --- | --- |
| R1 停止／取消覆盖完整执行生命周期 | ST-01 | 监督器 | `a2303745` |
| | SP-01／ST-05 | 核心库（提议依据） | `3a7bc711` |
| | SP-01／ST-05 | 宿主（生命周期与派发） | `0ca2da41`、`3c876d08`（重复请求、补测） |
| R2 取消意图与实际退出分开 | SP-02／ST-02 | 核心库迁移 7、协议、宿主、Gateway、UI | `e5476967` |
| R3 完整输出按 Blob 引用交付 | ST-03 | 协议 v4、宿主读取接缝、Gateway 读取客户端 | `e6bdd9ad`、`3c876d08`（单次核对）、`2209d4ca`（核对简化） |
| ub-mode 收尾 | — | CRAP 拆分 | `d0ab9a54` |
| 流程内 code-review 处理 | — | 交付移出事件循环、迟到上报、迁移注释 | `8e5bc416` |
| ST-04 历史 TDD 偏差 | ST-04 | 流程 | 不返工；见下文披露 |

### 逐项：触发、实际／期望、修复、RED→GREEN

**ST-01（监督器丢失紧邻 Exec 的 Kill）。** 触发：同一次写入 Exec＋Kill。实际：Kill 时 PID 未登记，命令照常执行（评审探针写出 EXECUTED、退出码 0）。期望：Kill 生效。修复：收到 Exec 即登记执行身份（`Slot::Accepted`）；启动前已收到 Kill 则不启动（StartFailed「启动前已收到终止请求」），判定与登记组长在同一临界区；已启动的照旧终止整个进程组。RED（`18ded536`）：`a_kill_that_arrives_with_its_exec_stops_the_command_before_it_starts` 收到 Finished 而非 StartFailed；GREEN：监督器 6/6。属于单独定向的协议级验证，不冒充产品端到端。

**SP-01／ST-05（记录失败或取消后准备中的工具仍可执行）。**
- 入口 1：响应 Blob 保存失败时 `finish_attempt` 仍登记提议。修复：只在响应 Blob 已保存时登记提议（唯一写提议处）。RED：中继测试 `a_tool_call_proposed_by_a_response_that_could_not_be_saved_is_not_registered`（提议仍存在）；GREEN。端到端补测 `when_the_proposing_response_cannot_be_saved_the_call_is_neither_registered_nor_run`（不登记、不执行、Run 立即结束不等 10 s 提议时限，缺口显示真实原因），在实现后写、首跑通过，其有效性见手工变异 M2。
- 入口 2：宿主准备阶段。修复：`toolExecRequested` 到达即同步登记 ToolCall 生命周期条目（任何阶段的取消都记下）；唯一判定 `halted`（已取消／Run 有缺口／Run 已结束）用于提议等待循环与唯一派发点；派发在同一把锁内核对并把 Exec 排入监督器通道，之后的 Kill 必排在其后；缺口、Run 结束与取消都会唤醒等待者。被拒的调用记为 notStarted 并写明原因。RED（`18ded536`）：`a_cancel_while_the_supervisor_is_starting_is_kept_and_the_command_never_runs`、`after_a_record_failure_a_call_still_preparing_is_never_dispatched`（门控监督器程序控制握手时机；后者扣留 Gateway 的取消帧，证明宿主不靠 abort 回应）均为 `Exited{0}`、命令已执行；GREEN。
- 同批另修：进行中重复的 `toolExecRequested` 原来回复 `failed`，Gateway 按调用标识等待，会把它当成原调用的结果；改为忽略重复请求（`3c876d08`）。测试 `a_repeated_request_for_a_call_still_in_progress_neither_runs_nor_answers_for_it` 在实现后写，以手工变异 M11、M14（恢复原回复行为）验证。

**SP-02／ST-02（取消抹掉实际退出）。** 触发：Provider 请求停止后，命令以 0、非零或信号结束。实际：记为无退出码的 cancelled。期望：停止请求与实际结局分开。修复：ToolCall 结局只有 exited／notStarted／unknown（及 running），另设正交的 `stop_requested`；第 7 条迁移重建 `tool_call`，旧 cancelled 行改为 unknown（说明「退出码与信号当时未保存」）、保留输出 Blob 与 `stop_requested=1`，不补造退出码；`ToolExecResult` 去掉 cancelled，宿主交回真实退出，Gateway 在 Pi 已请求停止时仍按 Pi 自己的约定抛出 `aborted`／`timeout:<秒>`；UI 在实际结局旁标注「已请求停止」。RED（`0ca2da41`）：`a_cancel_that_loses_the_race_with_a_natural_exit_keeps_the_real_exit`（新假上游场景 `shell-gated`；暂停监督器进程让命令以 5 退出成为僵尸后再取消、恢复，结果确定）与 `when_the_host_stops_a_run_mid_command…`（期望改为 `Exited{137, 信号 9}`）均得 Cancelled；迁移测试 `upgrading_keeps_old_cancelled_tool_calls_without_making_up_their_exit` 得 Cancelled；Gateway 停止后收到 exited 未拒绝；UI 无标注。GREEN。结果确实未知的情况沿用既有测试（监督器被杀、Gateway 被杀），并补断言 `stop_requested=false`。

**ST-03（完整输出内联进控制帧）。** 按用户裁定的方案 1（细则写入票 21「帧与载荷」补充，凭证与通道边界写入票 25）：协议 v4，`Exited` 只带 `ToolOutputRef{blobId, byteLen}`；`startRun` 下发每 Run 读取 token；同一 socket 地址上的读取短连接首帧 `readToolOutput`，回复一行 `ToolOutputHeader`（ok 后跟原始字节，或 refused）。宿主只在 token 属于仍有效且无缺口的该 Run、ToolCall 属于该 Run 且结果已记录、Blob 正是其登记输出时交出字节；核对与在途读取登记在同一把锁内；Run 结束、停止、缺口、Gateway 断开即撤销并收束在途读取；已核对但 Blob 读不出时按缺口停止 Run。Gateway 核对长度与 SHA-256（回复头只需是 ok），任何失败都上报 `toolOutputUnreadable`、中止本 Run 的 Pi 会话、不给 Pi 任何内容；宿主据此按缺口停止（Run 已因缺口停止时只是后果，不另记，以免盖掉真实原因——该问题由既有停止测试在实现中发现）。
- RED（`e5476967`）：`when_the_host_cannot_read_back_the_saved_output_nothing_follows_the_command`、`output_that_does_not_match_its_blob_is_never_given_to_pi`（BlobStore 读取故障接缝）上游各收到 2 个请求；Gateway 读取客户端测试（模块不存在）。GREEN。
- 实现后写、首跑通过（钉住，以变异验证）：宿主读取接缝综合测试（错误 token、他 Run、未记录／不存在的 ToolCall、他人 Blob、Blob 缺失→缺口、停止后撤销、token 不落盘、取消照常送达）、在途读取在缺口／Run 结束时被切断、socket 测试（第二次握手被拒、他实例被拒、本实例读取请求交给宿主、控制连接不受影响）。

### ST-04（历史 TDD 偏差，保留披露）

Delivery record「关键反例与 RED→GREEN」所列：多项测试在实现后补写、首跑即通过；信号回读只有编译期 RED；mutator 在负载下误报 KILLED。这些历史不因本轮新测试而追认合规，也不表示用户已豁免。本轮同样存在的偏差如实列出：R3 的新接口测试多为编译期 RED（新 API 不存在），上述「实现后写」的测试首跑即绿，有效性由手工变异核验；`a_command_killed_by_a_signal_is_a_failed_exit_with_its_signal_kept` 只随签名改写。

### ub-mode 工具结果（`checks/`）

- crapper：首轮 `on_frame` 12.1、`wait_for_proposal` 11.7、`prepare_tool` 10.1、`verified` 11.0，拆分后改动函数全部 < 10（Rust 最高 8.1 `start_run`，新函数 `on_tool_read` 4.0；TS 最高 `checkHeader` 8.1）。TS 报告中 `outcomeOf`／`createPiRuns` 显示 0% 覆盖，与 lcov（调用 13／8 次）矛盾，判为工具误读。
- dryer（0.8）：三项均判形状相似、不抽取——测试中两个薄包装已共用同一辅助函数（1.00）；`record_trace_gap`／`set_tool_call_supervisor`（0.92，沿用此前判断）；`proposal`／`recorded_tool_output`（0.91，不同表的单行查询）。
- mutator（Rust 宿主，since-last-run，`--timeout-factor 3`）：零存活；唯一未覆盖 `store/runs.rs:558`（票 43／44 已记录）。工具对 `dispatch`、`on_tool_read`、`run_tool`、`proposal_or_halt`、`forget`、`end_reads` 等找不到变异点，另做 14 个手工变异（code-review 处理后再加 M15、M16）（`checks/r-fix-manual-mutants.txt`），全部被指定测试杀死；其中对工具报告的可疑 KILLED（`supervisor_unavailable` 的 `stop_requested`）复核时发现原先并无断言，补断言后才真正杀死。监督器 crate 4/4。TS：`toolOutput.ts` 9/9（存活项促成回复头核对的减法与空头行用例）；`hostFrame.ts` 校验表 4 个手工变异全部杀死；`piRuns.ts:265`（新回调的 `?.abort()`）在可达状态下等价；`piRuns.ts`／`runView.ts` 其余存活与「UNCOVERED」均在本轮未改动的旧行（且与 lcov 实测覆盖矛盾），未扩修。
- 过程失误（如实记录）：做手工变异时一次用 `git checkout` 恢复 `run_manager.rs`，误还原了未提交改动；已从变异前备份恢复并全量复测（114/114）。另：变异脚本还原源文件时保留了较早的修改时间，导致之后一次 `pnpm check` 使用陈旧的变异体构建而失败，`touch` 后重跑通过；各变异体本身的结果不受影响（每个变异体都写入新内容、触发重编）。

### 检查与实机

- `pnpm check`（代码候选 `2209d4ca`）：退出码 0，共 194 项（宿主 114、Gateway 24、UI 26、假上游 14、监督器 6、其他 crate 10），含协议生成、格式、类型、clippy。原始输出 `checks/pnpm-check-2209d4ca.txt`。
- `pnpm check`（最终代码候选 `8e5bc416`）：退出码 0，共 195 项（宿主 115）。原始输出 `checks/pnpm-check-8e5bc416.txt`。此前一次运行因陈旧的变异体构建失败（见下方「流程内 code-review」），输出改名保留。
- `tauri dev`（`2209d4ca`）：开发数据区由 v6 迁移到 v7（迁移前已复制备份），旧 3 条 ToolCall 保留、`stop_requested=0`；Gateway 显示协议 v4。Run `01a19c84-2650-766b-b3fa-01280b052098`（`durio-fake:shell-long`）：ToolCall `01a19c84-26bc-7422-8713-414671f94af8`，退出码 0，完整输出 13893 字节经读取短连接取回，Pi 的后续请求被假上游接受；模型视图取自模型调用 #2 Attempt `01a19c84-281e-7207-9857-9d422a82cf76`（自 1001 行起的截断视图），#1 Attempt `01a19c84-26ad-7232-9053-863985fbdd20`。截图 45-07、45-08。Run 结束后本 Run 临时目录已删、无监督器进程；数据区与执行侧数据区无合成凭证；⌘Q 后 `run/` 为空、无残留进程。
- 未实机：停止请求标注（UI 没有停止入口，由自动测试覆盖）、读取失败路径、监督器层 Exec／Kill 竞态（协议级测试）。

### 流程内 code-review（候选 `2209d4ca`）

implement 流程安排的两个全新上下文子代理（Standards、Spec）并行评审，报告原文与逐项处理见 [reviews.md](../deliveries/45-host-shell-roundtrip/reviews.md) 第五轮；这不替代用户安排的独立复审。Standards：无硬违规。Spec：R1–R3 主干已实现，1 项缺失（票 21／25 未提交，已随本记录提交）与 5 项低风险偏差。修复于 `8e5bc416`：Blob 读取移出持锁的事件循环（锁内只核对并登记交付）；迟到的 `toolOutputUnreadable` 对已结束的 Run 不再写缺口（先 RED 后 GREEN）；迁移注释改写；手工变异 M15、M16 杀死。其余（准备阶段不再增加核对点、回复头只判 ok、忽略重复请求、若干判断类坏味道）说明理由不改。没有新增「慢读取期间取消照常生效」的专门回归。

### 剩余限制

- 沿用 Delivery record 的已披露限制（批量展示、无 Seatbelt、监督器被强杀后的进程树崩溃恢复、既有 Run 停止映射）。
- 读取的完整内容在宿主与 Gateway 内存中整体持有（无容量策略，按交接不新增预算）。
- 宿主自身不校验读出 Blob 的哈希，由 Gateway 校验（票 19 的读时校验未在本票落实）。
- 撤销与在途读取的并发由「同一把锁内核对并登记」保证，没有能确定性构造该竞态的测试；Blob 读取已移出事件循环，但没有「慢读取期间取消照常生效」的专门回归。
- 准备阶段若 Run 恰在提议核对之后被并发停止，仍可能登记一条 ToolCall 并拉起监督器，命令由派发点拒绝（notStarted），监督器随准备任务结束收束。
- 仅忽略「仍在处理中」的重复请求；已结束调用的重复请求仍由核心库唯一约束拒绝并回复 failed（与原行为一致）。

## Review fixes（第三轮，2026-11-02，独立复审 F1／F2；本地提交、未推送，待独立复审）

实施者：Claude Code 本地会话（`implement`＋`ub-mode`），接手已评审候选 `04dafc1f`（产品代码 `8e5bc416`）。起点核对：HEAD＝`04dafc1f`、分支一致、工作区干净，无漂移。只用假上游与合成凭证，未读取真实凭证、未调用真实模型；未推送、合并、发布或写 GitHub；未开始票 46。代码候选 `ca39df83`（`fc59c606` 为流程内 code-review 的冻结候选），本记录另行提交。

**对旧「R1／R2 已闭合」结论的更正：** 第二轮 Review fixes 入口 2 写的「派发在同一把锁内核对并把 Exec 排入监督器通道，之后的 Kill 必排在其后；缺口、Run 结束与取消都会唤醒等待者」只对「ToolCall 取消 vs 派发」成立：`tools` 锁只覆盖取消，`stop_for_gap`（缺口）与 `forget`（Run 结束）不取它，`halted` 对 `gaps`／`live` 分别短暂加锁读取，核对与入队之间仍可插入一次完整的停止（F1）。R2「取消意图与实际退出分开」对监督器握手失败分支不成立（F2）。原日期、提交与证据（`a2303745`…`8e5bc416` 及其 RED→GREEN）保留不改。其余已闭合项——监督器收到 Exec 即登记、响应未保存不登记提议、退出码／信号保留与旧 cancelled 迁移、R3 全部——本轮未改、未重做。

### 映射

| 修复 | 评审编号 | 提交 |
| --- | --- | --- |
| F1 Run 停止／结束与最终派发串行化 | SP-R01／ST-R01（P1） | `20932834`；流程内 code-review 处理 `5b05e15d`（边界先于记录）、`ca39df83`（补测） |
| F2 握手失败仍保留已收到的停止请求 | SP-R02／ST-R02（P2） | `20932834` |
| mutator 误报复核后的补测 | — | `fc59c606` |

### F1：触发、实际／期望、同步边界、修复

- **触发**：线程 A 在 `dispatch` 持 `tools` 锁，`halted` 查 `gaps` 无缺口并释放；线程 B 完成 `stop_for_gap`（写缺口、撤销读取、关中继、发 AbortRun，均不取 `tools`）；A 再查 `live` 仍在，调 `Supervisor::exec` 入队。Run 结束（`forget` 移出 `live`）同理。
- **实际**：停止已完成，命令仍入队并执行。**期望**：停止先生效则命令不入队；派发在先则按已有收束与真实结局记录，不倒写成「未启动」。
- **同步边界**：`tools` 锁即派发锁。让 Run 停止派发的两个转换——写入内存 `gaps`（`stop_for_gap`）与移出 `live`（`end_run`、Gateway 断开）——只在 `with_dispatch_locked` 内生效，与 `dispatch` 的「`halted` 核对＋`exec` 入队」互斥；ToolCall 取消本就在同一把锁内。因此转换返回之后不会再有命令入队；在它之前入队的命令照常收束（缺口 → AbortRun → Pi 取消 → Kill；Run 结束 → 关闭监督器通道），记录真实结局。正确性来自互斥，不靠再查一次、缩短窗口或等 Gateway 的 abort 回应。
- **顺序（流程内 code-review Spec P2 后）**：边界 → 核心库记录 → 收束。`end_run` 先移出 `live` 再写结束状态，最后 `release`（关中继端点、收束在途读取与监督器）；Gateway 断开先在锁内取出全部执行中的 Run，再 `fail_unfinished_runs`（写入失败时为这些 Run 记缺口）；宿主自身的 `record_gap` 先停止、再写缺口并通知 UI。用户看到 Run 已结束或有宿主记下的缺口之后，不会再有命令入队。`forget` 拆为上述移出与 `release`。
- **锁序**：`tools` → `live`／`gaps`；`live` → `gaps`／核心库（读取路径 `on_tool_read`，未改）。持 `live`、`gaps` 或核心库时不取 `tools`：逐一核对 `record_gap`／`stop_for_gap`／`end_run` 的调用点，核心库 guard 都在闭包内释放，`on_tool_read` 先释放 `live` 再记缺口。锁内只有 HashMap 操作与非阻塞的通道 send，不 await、不读写 Blob；R3 的交付（`spawn_blocking` 读 Blob）未改。
- **回归（确定性接缝）**：`cfg(test)` 钩子 `dispatch_checked` 在 `dispatch` 核对之后、入队之前（持派发锁）调用。测试在另一线程执行停止，最多等它完成 1 s，再读用户可见的 Run；Gateway 的取消被扣留，宿主不能靠 abort 回应。断言：停止先生效（已完成，或 Run 已显示缺口／结束）⇒ 命令未交出、ToolCall 为派发点的拒绝、Workspace 无临时标记；否则 ⇒ 不是派发点的拒绝，运行过的命令不记为未启动；停止本身最终完成。四个变体走实际宿主入口：中继 `TraceGap`、宿主 `record_gap`、Gateway 的 `RunFinished`、Gateway 断开；中继缺口变体另断言派发在先的命令运行并记 `Exited{0}`。
- **RED**：`04dafc1f` 代码（测试与钩子先写，`checks/f-fix-red-04dafc1f.txt`）——中继缺口：停止完成后命令执行（`Exited{0}`、`ran=true`）；`RunFinished`：停止完成后 Exec 仍入队（随后被通道收束，NotStarted「命令未交给执行监督器」）。`fc59c606` 代码（Spec P2，`checks/f-fix-red-p2-fc59c606.txt`）——`RunFinished`、Gateway 断开：Run 已显示结束后 Exec 仍交出（Unknown）；`record_gap`：缺口已显示后命令执行。**GREEN**：`20932834`、`5b05e15d`。
- **测试的局限**：修复后，钩子时刻的停止线程必被派发锁挡住，测试实际只走「派发在先」分支；「停止先生效 → 不入队」由旧代码上的 RED、手工变异（MF1–MF3、MF1'、MF3'、MP1–MP3）与既有门控测试（放行前完整设置缺口）覆盖。每个竞态用例固定多等约 1 s。钩子会阻塞 `current_thread` 运行时线程，但停止路径全是同步调用、不需要运行时，不影响结论。

### F2：触发、实际／期望、修复

- **触发**：ToolCall 已登记、等监督器握手时收到 `ToolExecCancelled`，随后监督器握手前退出、超时或握手被拒。**实际**：NotStarted＋`stop_requested=false`。**期望**：NotStarted（不伪造退出）＋`stop_requested=true`。
- **修复**：`supervisor_unavailable` 从该调用的 `ToolLife` 取 `stop_requested`，与 `run_tool` 共用同一判定 `stop_requested`；不看 Run 是否有缺口，也不把所有启动失败一律标为 true。
- **RED**（`04dafc1f`）：`a_cancel_received_while_the_supervisor_fails_its_handshake_stays_on_the_call` 得 false。对照 `a_supervisor_that_fails_its_handshake_without_a_cancel_records_no_stop_request`（同一「握手前退出」门控监督器，`GatedSupervisor::exiting`）为 false，修复前后都通过，属于对照组。**GREEN**：`20932834`。既有的「取消后握手成功但命令不执行」、正常／非零／信号退出与真正未知结果的测试保持通过。三种握手失败共用同一分支，只构造了「握手前退出」一种。

### 流程内补测（实现后写，首跑即通过，以手工变异验证）

- `mutator` 报 `supervisor_unavailable` 的 `key.0 → key.1`（传给 `record_tool_end` 的 Run 标识）为 KILLED；以全部宿主测试复核为存活（119/119），属误报。补 `when_a_refused_start_cannot_be_recorded_its_run_stops_and_nothing_follows`（`fc59c606`）：监督器不可用且结束记录写入失败 → 本 Run 显示缺口、拒绝不交给 Pi；MF7 杀死。
- `on_gateway_status` 的核心库写入失败分支此前即未覆盖（crapper 68.2%），本轮改了它。补 `when_a_gateway_loss_cannot_be_recorded_its_runs_show_the_gap_and_their_commands_are_collected`（`ca39df83`）：MP4 杀死；MP5 首次存活（Pi 的取消代为收束了监督器），改为扣留取消后 MP5' 杀死。

### ub-mode 工具结果（`checks/`）

- crapper：改动函数均 < 10——`with_dispatch_locked` 1.0、`end_run` 1.0、`record_gap` 2.0、`release` 3.0、`stop_for_gap` 3.0、`supervisor_unavailable` 3.0、`stop_requested` 1.0、`dispatch` 3.0、`on_gateway_status` 6.7、`prepare_tool` 8.0；文件最高为未改的 `start_run` 8.1。
- dryer（0.8）：只有既有一项（两个读取故障测试的薄包装，1.00，此前已判为形状相似）。
- mutator（since-last-run，`--timeout-factor 3`）：`20932834` 与 `5b05e15d` 各 20/20 KILLED、0 未覆盖；其中 `supervisor_unavailable` 一项经复核为误报（见上）。工具找不到锁作用域与调用顺序的变异点，另做手工变异 MF1–MF7、MF1'、MF3'、MP1–MP5'，全部被指定测试杀死（`checks/f-fix-manual-mutants.txt`）。
- 过程如实记录：首轮 MF1–MF3 因 zsh 不拆分过滤参数而没有运行任何测试，被误记为 SURVIVED，已在文件中标注并重跑。各变异施加前确认 `run_manager.rs` 没有未提交改动，以 `git checkout` 还原并 `touch`，确认 diff 为空；`pnpm check` 前再 `touch` 以强制重编，没有沿用变异体构建。

### 检查与实机

- `pnpm check`（最终代码候选 `ca39df83`）：退出码 0，203 项（宿主 123、Gateway 24、UI 26、假上游 14、监督器 6、其他 crate 10），含协议生成、格式、类型、clippy。中间候选 `fc59c606`：200 项。新增的竞态与握手测试各额外重复 5 次均通过（只用于观察稳定性，不作为正确性依据）。
- R3 等既有路径的回归：宿主全量测试中的读取接缝、在途读取撤销、读取失败停止、提议依据、重复请求、退出码／信号、迁移、监督器不可用与断开，全部通过；R3 代码未改。
- 未实机：没有做 `tauri dev` 复验。本轮只改宿主内部停止与派发的顺序和一个记录字段，UI、协议、核心库结构不变，也没有停止入口；交错只能靠测试接缝构造。正常往返由真实 Gateway／Pi 端到端测试覆盖。自动验证不冒充实机观察。

### 流程内 code-review（候选 `fc59c606`）

implement 流程安排的两个全新上下文子代理（Standards、Spec）并行、只读评审，原文与处理见 [reviews.md](../deliveries/45-host-shell-roundtrip/reviews.md) 第七轮；这不替代用户安排的独立复审。Standards：无硬违规，7 项判断类。Spec：1 项 P2（Run 结束在写入核心库之后才过边界）、2 项 P3（测试实际只走一个分支、钩子阻塞运行时线程）。P2 修于 `5b05e15d`；测试改为同时看用户可见的停止并断言停止最终完成；采纳 `Race` 结构、`with_dispatch_locked` 与 `with_script_after_open` 命名；其余说明理由不改。

### 剩余限制与偏差

- **〔更正，2026-11-02：此条已不成立，见 Review fixes（第四轮）；第二次独立复审将其判为 F1 剩余缺陷（P1），不是可接受限制。原文保留如下〕中继自身检测到的缺口仍先写入核心库**：中继关闭端点、写缺口后才发 `TraceGap` 事件，宿主收到事件才移动派发边界。在这两步之间，Run 已显示缺口，而准备好的命令仍可能入队（按真实结局记录，之后由 AbortRun → 取消收束；端点已关，结果不会送到模型）。要在写入前移动边界，需要中继与宿主共享派发锁，跨模块改动，本轮未做，作为建议交独立复审／用户裁定（可选「不做」）。宿主自身记录的缺口、Run 结束和 Gateway 断开已是边界在先。
- 第二轮已披露的「准备阶段登记一条 ToolCall 或拉起监督器、命令由派发点拒绝」保持不变。
- 沿用 Delivery record 与第二轮的其余限制（批量展示、无 Seatbelt、监督器被强杀后的进程树崩溃恢复、既有 Run 停止映射、读取内容整体在内存、宿主不校验读出 Blob 的哈希、没有慢读取取消专门回归）。
- **TDD 偏差**：F1 四个竞态变体中的中继缺口与 `RunFinished` 两个、F2 的取消用例为先 RED；`record_gap` 与 Gateway 断开两个变体在 code-review 后才加，于 `fc59c606` 代码上 RED，在 `20932834` 修复之后补写，没有在原始代码上单独观察 RED。两条流程内补测为实现后写、首跑通过，有效性靠手工变异。历史偏差（ST-04 与 Delivery record 所列）保留，本轮不追认为先 RED，也不表示用户已豁免。

## Review fixes（第四轮，2026-11-02，第二次独立复审剩余 F1：中继原生缺口；本地提交、未推送，待独立复审）

实施者：Claude Code 本地会话（`implement`＋`ub-mode`），接手已评审候选 `7f23fa7e`（产品代码 `ca39df83`）。起点核对：HEAD＝`7f23fa7e`、分支一致、工作区干净，无漂移。只用假上游与合成凭证，未读取真实凭证、未调用真实模型；未推送、合并、发布或写 GitHub；未开始票 46。代码候选 `f96f4321`（流程内 code-review 无需改代码，冻结候选即最终代码候选），本记录另行提交。

**范围：** 本轮只修中继原生缺口与最终派发之间的窗口（F1＝SP-R01／ST-R01，P1）。F2 与第三轮及更早已闭合的项目（宿主 `record_gap`、Run 结束、Gateway 断开的边界，握手失败保留停止请求，R1–R3）没有重新成为待实现目标，本轮未改其逻辑，只按影响范围回归。第三轮把这一窗口写成「剩余限制、交独立复审／用户裁定」，独立复审判定为缺陷，原文已加更正标注保留。

### 触发、实际／期望

- **原生触发路径**：同一 Run 已有已记录的工具提议，ToolCall 已登记、正等执行监督器握手；Provider（以本 Run 的中继 token）再发一次模型请求，中继 `handle → begin` 时核心库拒绝登记新的 ModelRequest（必要记录失败）→ `Shared::trace_gap`。
- **旧顺序**：关闭端点 → 写缺口入核心库 → 经 channel 发 `TraceGap` → 宿主事件循环消费后 `stop_for_gap` 才在派发锁内写内存缺口。
- **实际**（`ca39df83`）：缺口已落库、Run 已显示缺口，宿主尚未处理通知时，监督器握手完成，`dispatch` 的 `halted` 看不到缺口，命令入队并执行（`Exited{0}`）。**期望**：缺口对外呈现之前派发资格已撤销；准备中的命令不入队；派发在先的命令保留真实结局；缺口写不进核心库时内存停止照样生效。

### 共享停止边界与修复

- 派发锁（`tools`）与缺口表（`gaps`）收进 `DispatchGate`，由宿主与中继共享（`Arc`）。`DispatchGate::locked`（原 `RunManager::with_dispatch_locked`）是唯一的停止转换入口；`revoke_for_gap` 在派发锁内写入缺口，宿主自身的缺口（`stop_for_gap`）与中继检测到的缺口都经它生效。
- `RelayDeps::halt`（类型 `Halt`）由宿主在 `RunManager::start` 里接到 `gate.revoke_for_gap`。`Shared::trace_gap` 的新顺序：**`halt`（撤销派发资格）→ 关闭端点 → 尽量写缺口入核心库 → 发 `TraceGap`**。事件只用于通知及后续处理（收束在途读取、唤醒等待者、`AbortRun`、通知 UI），不是停止生效点；`stop_for_gap` 再次 `revoke_for_gap` 是幂等的。
- 与 `dispatch` 的「`halted` 核对＋`Supervisor::exec` 入队」互斥：`halt` 先取得边界 ⇒ 之后的核对必见缺口，命令不入队（派发点拒绝，NotStarted）；派发先取得边界 ⇒ `halt` 等到入队之后才生效，命令按真实结局记录，之后由 `TraceGap` → `AbortRun` → 取消收束，读取资格因缺口撤销，结果不会送到模型（端点已关）。
- **完整锁序**：`tools`（派发锁）→ `live`／`gaps`；`live` → `gaps`／核心库（读取路径 `on_tool_read`，未改）。中继侧：`trace_gap` 调 `halt` 时不持有任何锁（`begin` 失败返回前核心库 guard 已释放，`finish` 的 guard 在闭包内释放，端点表 `grants` 在 `halt` 之后单独取），`halt` 只取 `tools` → `gaps`；端点表、核心库在 `halt` 返回后各自单独加锁。宿主持有 `live`、`gaps`、核心库或端点表时都不取 `tools`。派发锁内仍只有 HashMap 操作与非阻塞的通道 send，不 await、不读写 Blob。
- 中继端点撤销、工具取消、Run 结束、Gateway 断开与缺口都改写同一组派发资格事实（`tools` 内的取消、`gaps`、`live`），由同一判定 `halted` 在同一把锁内核对。`halt` 只按 Run 标识撤销该 Run，不影响其他 Run。

### RED→GREEN（`checks/relay-gap-red-ca39df83.txt`）

四个用例都走中继的原生必要记录失败入口：测试以 `Relay::token_for_test` 取得本 Run 的 token，以 Provider 身份发 HTTP 请求，核心库触发器拒绝 `INSERT ON model_request`；`gap_saved=false` 时另一触发器拒绝写 `run.trace_gap`。提议由真实 Pi／中继记录，ToolCall 由宿主真实登记。

- **顺序 1：中继停止在先**（`a_gap_the_relay_detects_while_a_call_prepares_stops_it_before_the_host_hears_of_it`、`a_relay_gap_that_cannot_be_saved_still_stops_a_preparing_call`）。门控监督器扣住握手；`cfg(test)` 接缝 `relay_events_held` 让事件循环停在下一个中继事件处（宿主不处理 `TraceGap`），Gateway 的取消也被扣留。中继回复 503（`gap_saved` 时 Run 已显示缺口）之后才打开闸门。断言：ToolCall 为派发点拒绝（NotStarted，原因含中继的真实缺口）、Workspace 无临时标记、`stop_requested=false`；放开事件后 Run 结束，没有后续模型请求，显示的缺口为中继原因（写不进核心库时带「缺口本身未能写入核心库」）。全程没有 sleep 判定先后。RED（`ca39df83` 产品代码）：两例都得 `Exited{0}`，命令已执行。
- **顺序 2：派发在先**（`a_relay_gap_between_the_dispatch_check_and_the_enqueue_never_lets_the_command_through`、`an_unsaved_relay_gap_between_…`）。复用第三轮的派发点钩子（持派发锁时调用）：另一线程触发中继原生失败，最多等它 1 s，再看用户可见的 Run；多线程运行时下钩子以 `block_in_place` 等待。断言：停止先完成 ⇒ 必须是派发点拒绝且未运行；否则不是拒绝、运行过的不记为未启动，并固定断言派发在先时命令运行、记 `Exited{0}`；停止本身最终完成。RED：两例在停止完成之后命令仍运行（`Exited{0}`，`ran=true`）。
- **无效运行（保留披露）**：竞态两例首次在旧代码上通过——钩子阻塞了正负责 I/O 轮询的 tokio 工作线程，钩子等待的 1 s 内中继根本没处理请求（探针：`completed=false shown=false`，回复在 1.019 s），属错误夹具，不算 RED。改为 `block_in_place` 后得到上述 RED。探针输出未单独存档，文件首部注明。
- **GREEN**（`f96f4321`）：四例通过；修复后中继的 `halt` 必被派发锁挡住，竞态两例只走「派发在先」，不论快慢，因此 GREEN 不依赖计时。

### ub-mode 工具结果（`checks/`）

- crapper（`crapper-relay-gap-f96f4321.txt`）：改动函数 `trace_gap` 2.0、`locked` 1.0、`revoke_for_gap` 1.0、`stop_for_gap` 3.0、`end_run` 1.0、`drive` 2.0、`start`（宿主）5.0；最高为未改的 `start_run` 8.1；`wait_for_proposal` 7.0 与上轮相同、未改。
- dryer（0.8，`dryer-relay-gap-f96f4321.txt`）：只有此前已判的一项（两个读取故障测试的薄包装）。
- mutator（since-last-run，`--timeout-factor 3`，`run_manager.rs`＋`relay.rs`，`mutator-relay-gap-f96f4321.txt`）：51/51 KILLED、0 未覆盖。可疑项 `run_manager.rs:255` `progress` 初值 `channel(0) → channel(1)` 以全部宿主测试复核为存活（127/127），属负载下误报，且为等价变异（计数器只用于「有变化」通知），不补测。工具找不到调用顺序与锁作用域的变异点，另做手工变异 MR1（中继不调 `halt`）、MR2（`halt` 移到写缺口之后）、MR3（`revoke_for_gap` 不取派发锁）、MR4（宿主交给中继的 `halt` 为空）、MR5（`locked` 不取锁），全部被新用例杀死（`relay-gap-manual-mutants.txt`）。各变异施加前确认产品文件无未提交改动，以 `git checkout` 还原并 `touch`，确认 diff 为空；`pnpm check` 前再 `touch`。

### 检查与回归

- `pnpm check`（代码候选 `f96f4321`，`checks/pnpm-check-f96f4321.txt`）：退出码 0，207 项（宿主 127、Gateway 24、UI 26、假上游 14、监督器 6、其他 crate 10），含协议生成、格式、类型、clippy。修复前基线 `ca39df83` 为 203 项，只增加本轮四例。
- 按影响范围回归（宿主全量测试内）：宿主 `record_gap`、Run 结束、Gateway 断开的四个竞态用例与「事件消费后互斥」的旧用例；F2 的握手失败＋取消（`stop_requested=true`）与对照（false）；取消后握手成功仍不执行；R3 的读取归属、在途读取撤销、读取失败停止与历史查询；提议依据、响应未保存不登记、重复请求、真实退出码／信号与结果关联——全部通过，逻辑未改。
- 未运行：`tauri dev` 实机复验。本轮只改宿主与中继之间的停止顺序，UI、协议、核心库结构不变，交错只能靠测试接缝构造；正常往返由真实 Gateway／Pi 端到端测试覆盖。自动验证不冒充实机观察。

### 流程内 code-review（候选 `f96f4321`）

implement 流程安排的两个全新上下文子代理（Standards、Spec）并行、只读评审，原文与处理见 [reviews.md](../deliveries/45-host-shell-roundtrip/reviews.md) 第九轮；这不替代交回本聊天的独立复审。Standards：无硬违规，5 项判断类。Spec：无阻断；1 项记录未同步（本记录处理），2 项需披露（下列前两条）。不改代码。

### 剩余限制与偏差

- 从 `halt` 到缺口写入核心库之间的一瞬，查询会把内存缺口标成「缺口本身未能写入核心库」（尚未写入被显示为写入失败）；宿主自身 `record_gap` 自 `5b05e15d` 起也有同样窗口。`halt` 本身不通知 UI，由随后的 `TraceGap` 通知。不影响停止正确性。
- 竞态两例在旧代码上能否 RED 依赖中继在 1 s 内完成（钩子只能用超时判断停止是否被挡住）；不依赖计时的 RED 由「停止在先」两例提供。每个竞态用例固定多等约 1 s。
- 新增的 `cfg(test)` 接缝：`Relay::token_for_test`、事件循环的 `relay_events_held`、竞态钩子在多线程运行时下的 `block_in_place`；沿用 `dispatch_checked`、`tamper_relay_token` 先例。
- 「提出该工具调用的同一次响应未保存」不在本轮反例内：提议登记门禁未改（响应 Blob 未保存不登记提议）。
- 沿用第三轮与更早列出的其余限制。
- **TDD**：本轮四例均在实现前写成并在 `ca39df83` 产品代码上观察到 RED（竞态两例经一次无效运行后修正夹具）；变异验证不追认为先 RED。历史偏差保留。

## Closeout record（2026-11-02，本地接受与关闭）

**授权与候选**：用户在最终独立复审通过后回复「进行收尾」。接受绑定 `a63a33a3ad0b4908cb21fe990c6768749ee86e54`；最终产品代码提交为 `f96f432198a774bdfd5d1cbf20cd773b82c0f0ef`，`a63a33a3` 仅增加记录与证据。本次只追加本地记录和归档，不修改产品代码、测试或既有原始输出／截图；沿用允许本地提交、禁止推送／合并／发布／写 GitHub 的授权边界。

**最终独立复审**：固定范围 `7f23fa7e77914f5507ac277c39a65d767da14f0e → a63a33a3ad0b4908cb21fe990c6768749ee86e54`，两名全新上下文 reviewer 分别进行 Standards／Spec 只读复审，与实施流程内第九轮评审区分。剩余 F1（SP-R01／ST-R01）闭合；Standards 为 0 项硬违规、1 项可选 P3，Spec 为 0 项，无阻塞问题。同步撤销先于端点关闭、缺口持久化和通知，并与最终核对及 Exec 入队共用派发锁；保存缺口失败仍停止，派发在先保留真实结果。报告见[第十轮独立复审](../deliveries/45-host-shell-roundtrip/reviews.md#第十轮外部独立复审候选-a63a33a3产品代码-f96f4321)。

**可选 P3**：两条中继竞态用例名称含 `never_lets_the_command_through`，实际验证派发先取得边界时命令运行并保留 `Exited{0}`；建议日后改名表达真实行为。此为命名判断、不阻塞交付，本次保留已复审代码候选，不为该建议修改测试。

**验证与证据**：收尾前核对 123 个冻结文件与候选清单一致。复用并核对 `f96f4321` 上 `pnpm check` 的原始输出：宿主 127、平台 7、协议 3、监督器 6、UI 26、Gateway 24、夹具 14，共 207 项通过、退出码 0；四例有效 RED、MR1–MR5 手工变异与质量工具输出保留原字节。首轮错误夹具运行只有说明、原始输出未保存，不补造。`progress` 初值变异的 KILLED 仍记录为经复核的等价变异误报。收尾只检查文档差异、格式、链接与归档一致性，不重跑产品测试或实机；旧截图仍绑定原候选，不升级为最终 SHA 的新实机观察。[候选清单](../deliveries/45-host-shell-roundtrip/reviewed-candidate.json)与[归档回执](../deliveries/45-host-shell-roundtrip/artifact-receipt.json)记录身份、来源和校验值。

**接受范围与保留项**：保留历轮 TDD 偏差、无效运行及其更正；本次关闭不追认历史过程完全符合 `ub-mode`，不修改全局规范。缺口撤销后、写库前可能短暂显示「缺口本身未能写入核心库」；竞态两例在旧代码上能否 RED 仍受 1 s 时限影响，而停止在先两例通过闸门提供不依赖时限的 RED。以上限制和历轮仍适用的 P0 限制继续保留。只有假上游与合成凭证证据，真实服务配置与 P0 五行验收仍由票 46 承接。

**状态与后续**：本地记为 `State: closed`、`Resolution: completed`，清除当前负责人。票 46 的前置已满足，保留 `Blocked by: 45` 依赖边，未认领、未实施、未配置服务或发起真实模型请求。父票 42 与 P0 阶段验收表不变。GitHub 仍为 `not-created`、`Sync: pending`；恢复后另按同步清单发布并回读，不把本地关闭写成远端已关闭。

## Comments

- 2026-11-01：用户确认四票拆分后通过 `to-tickets` 发布。规格就绪，须先完成票 44；未认领、未实施，GitHub 待同步。
- 2026-11-02：票 44 已完成最终独立复审并按用户指示本地收尾关闭，前置已满足；本票保持 `ready-for-agent`、`Assignee: none`，未实施，`Blocked by: 44` 依赖边保留。
- 2026-11-02：Claude Code 本地会话按用户交接认领并开始实施（分支 `codex/p0-45-host-shell-roundtrip`，基线 `5706fa78`）；票保持开放，完成后待独立复审与用户验收。
- 2026-11-02：实现完成并本地提交（代码候选 `ff6ff748`），`pnpm check` 174 项通过，`tauri dev` 手动演示与复验完成；三轮全新上下文独立评审的发现已处理。票保持开放，待用户验收；未推送、未写 GitHub，未开始票 46。
- 2026-11-02：第二轮独立评审（候选 `18ded536`）的 R1–R3 由 Claude Code 本地会话修复（代码候选 `2209d4ca`）；R3 读取接缝由用户裁定（方案 1），已写入票 21／25。票保持开放，待独立复审与用户验收；未推送、未写 GitHub，未开始票 46。
- 2026-11-02：独立复审发现 F1（SP-R01／ST-R01）与 F2（SP-R02／ST-R02）由 Claude Code 本地会话修复（代码候选 `ca39df83`，`pnpm check` 203 项）；流程内 code-review 的 P2 已处理。票保持开放，待独立复审与用户验收；未推送、未写 GitHub，未开始票 46。
- 2026-11-02：第二次独立复审（候选 `7f23fa7e`）判定剩余 F1（SP-R01／ST-R01：中继原生缺口与最终派发之间的窗口）由 Claude Code 本地会话修复（代码候选 `f96f4321`，`pnpm check` 207 项）；流程内 code-review 无需改代码。F2 与此前已闭合项未重做。票保持开放，待独立复审与用户验收；未推送、未写 GitHub，未开始票 46。
- 2026-11-02：最终候选 `a63a33a3`（代码 `f96f4321`）的外部独立复审确认剩余 F1 闭合；Standards 0 硬违规／1 可选 P3，Spec 0 项。用户随后要求「进行收尾」，本地接受并关闭票 45，清除负责人；历史偏差和已披露限制保留。票 46 前置已满足但未启动；未推送、合并、发布或写 GitHub。
