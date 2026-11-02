# 45：Pi 执行宿主命令并根据结果继续回复

ID: 45
Type: task
Status: ready-for-agent
State: open（实现、独立评审修复与验证已本地提交，待用户验收；未关闭）
Assignee: Claude Code 本地会话（2026-11-02 起实施，分支 codex/p0-45-host-shell-roundtrip，基线 5706fa78）
Blocked by: 44
Parent: 42
Stage: P0
GitHub: none
GitHub last known: not-created
Implementation commits: dc22a07d, 73767d45, db644ad1, 221020e8, c600f3c3, ee29ddce, 4d216602, 9c4c4748, eba86ff6, ead9152a；评审修复 26bf9ff1, 14d2adf3, e92a57c2, ff6ff748
Sync: pending（实现与记录仅本地提交；恢复后创建远端票、发布 Delivery record 与评审记录，保持 OPEN 待用户验收）
Updated: 2026-11-02（实现完成，三轮独立评审处理完毕，待用户验收）

父规格：[42：P0 骨架](42-p0-skeleton.md)。本票沿用其技术栈、领域术语、ADR 与 P0 范围；编号为本地编号。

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

勾选依据见 Delivery record 的逐项证据（2026-11-02，假上游＋合成凭证，代码候选 `ff6ff748`）。勾选不表示用户已验收、GitHub 已同步、P0 真实服务门槛通过或票 46 完成；独立评审结论见 Delivery record。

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

## Comments

- 2026-11-01：用户确认四票拆分后通过 `to-tickets` 发布。规格就绪，须先完成票 44；未认领、未实施，GitHub 待同步。
- 2026-11-02：票 44 已完成最终独立复审并按用户指示本地收尾关闭，前置已满足；本票保持 `ready-for-agent`、`Assignee: none`，未实施，`Blocked by: 44` 依赖边保留。
- 2026-11-02：Claude Code 本地会话按用户交接认领并开始实施（分支 `codex/p0-45-host-shell-roundtrip`，基线 `5706fa78`）；票保持开放，完成后待独立复审与用户验收。
- 2026-11-02：实现完成并本地提交（代码候选 `ff6ff748`），`pnpm check` 174 项通过，`tauri dev` 手动演示与复验完成；三轮全新上下文独立评审的发现已处理。票保持开放，待用户验收；未推送、未写 GitHub，未开始票 46。
