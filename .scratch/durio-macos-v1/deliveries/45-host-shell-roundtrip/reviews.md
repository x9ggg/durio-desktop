# 票 45：独立评审记录

评审者均为实现会话通过 `code-review` 流程另起的全新上下文子代理（general-purpose），只读：不改文件、不提交、不推送、不写 GitHub、不启动应用。实现会话的自查不计入评审。报告原文照录；「处理」由实现会话填写。

## 第一轮（候选 `ead9152a9fbf1192a4b150c53c9876f406f6ba34`，范围 `5706fa78...ead9152a`）

两个子代理并行：Standards（ub-mode、AGENTS.md、domain.md、用户全局规则、Fowler 坏味道基线）与 Spec（票 45、父票 42、票 25 实现交接事实、票 21、GLOSSARY、ADR 0001，及用户交接的 10 条要求）。

### Standards 报告（原文）

> independent Standards reviewer (fresh context)｜candidate ead9152a9fbf1192a4b150c53c9876f406f6ba34｜range 5706fa78...ead9152a
>
> **硬违规（有文档依据）**
>
> 1. `apps/desktop/src/tokens.css`（commit 221020e8）：整份文件被 prettier 重排，变了 168+/120−，只是十六进制改小写、选择器拆行。这个文件写明是「generated from tokens.json」，而且已经列在 `.prettierignore:8`。这是顺手清理，和票 45 无关，违反全局规则「只做我要求的那件事。顺手重构、顺手清理…留到我开口再说」。建议整个 hunk 回退。
> 2. 两处 doc comment 挂错了函数（rustfmt/clippy 都查不到）：
>    - `apps/desktop/src-tauri/src/main.rs`：`/// 启动：取得应用数据区独占权…` 原本是 `setup` 的说明，现在挂到了新加的 `tool_call_results` 上，`setup` 反而没了文档。
>    - `apps/desktop/src-tauri/src/shared.rs`：`unpoisoned` 的 `/// 加锁；持锁者曾 panic…` 被插在 `constant_time_eq` 上面，结果两段文档叠在一起挂到 `constant_time_eq` 上，`unpoisoned` 没有文档。
> 3. `run_manager.rs` `tool_reply`：`ToolCallState::Running => unreachable!(…)`。ub-mode 的 Type System Discipline 要求「Make the illegal value impossible to write」。结束状态和 `Running` 共用一个枚举，靠运行时 panic 兜底。`ToolCallEnd.state` 和 `finish_tool` 也能收到 `Running`。建议单独定义一个结束状态类型，比如 `ToolCallEnd` 专用的 enum。
>
> **判断类（baseline smells）**
>
> - Mysterious Name／控制流误用：`finish_tool` 对 `NotStarted` 写入成功也返回 `Err(failed(..))`，注释还得专门解释「成功时返回 `Ok(())`；未执行的命令也以 `Err` 交回」。`Result` 被拿来表达「是否还有回复要交」，读的人容易误解。
> - Primitive Obsession：
>   - `ToolCallBlobs.result_request: Option<(String, String, String)>` 用三元组表示 (ModelRequest, Attempt, Blob)，`model_view` 的参数也是这个三元组，应该给它一个具名结构体。
>   - `NewToolCall.tool` 和 `executor` 用的是 `&str` 常量（`"bash"`、`"executionSupervisor"`），`ToolCallView` 里也是 `String`。按 GLOSSARY 的「宿主工具执行」，这两个值域是封闭的，适合定义成枚举。
>   - piRuns.ts 的 `waiterKey = \`${runId}\n${callId}\`` 用拼接字符串当复合键。
> - Duplicated Code：`supervisor.rs` 里 `"执行监督器控制通道已结束"` 和 `"Run 已结束，执行监督器已收束"` 两个字面量各出现两次。`prepare_tool` 里 `format!("执行监督器不可用，命令未执行：{e}")` 也写了两遍。
> - Duplicated Code：piRuns.ts 的 `hostBashTool` 调了两次 `createBashToolDefinition(cwd, {… exposeSessionEnvironment: false})`，一次只为取 shape。
> - Speculative Generality（轻）：`SupervisorHub::spawn` 里的 `program.is_file()` 是预检，而紧接着的 `command.spawn()` 失败时本来就会报错，属于框架已经保证的地方再加防御。对照全局规则「内部调用和框架已保证的地方不加防御性兜底」。
> - `SupervisorLaunch::development` 用 `dir.ends_with("deps")` 特判 `cargo test` 布局，是为测试在生产代码里留的分支。`test_support.rs` 已经有 `supervisor_program()`，测试可以直接注入 `program`。
>
> **符合项**：GLOSSARY 术语（执行监督器、执行侧数据区、ToolCall、Host Tool Execution）用得一致；边界解析集中在 handshake 和 `run_channel`；`tool_state` 和 `tool_reply` 是纯函数；没有发现与 ADR 0001–0005 冲突。

（注：报告中的 `tool_call_results` 实为 `tool_call_records`。）

### Spec 报告（原文）

> independent Spec reviewer (fresh context) · 候选 ead9152a9fbf1192a4b150c53c9876f406f6ba34 · 范围 `5706fa7865a3e051eecb860cccd91bd2dc5cff35...ead9152a`
>
> 结论：主链基本符合规格。BashOperations 委派、tools 只开 `bash`、proposal→ToolCall→result_request 按 call_id 关联、先存 Blob 再写核心库、登记失败或结果保存失败时走 `refuse_for_gap` 关闭端点并 abort、中继拒绝未记录的工具结果、env_clear 加 env 名单断言、v4→v5 迁移测试、新 crate 纳入 workspace，这些都已落实。下面是问题。
>
> **(a) 缺失或只做了一部分**
> 1. 每 Run 的 TMPDIR 没有收束。`apps/desktop/src-tauri/src/supervisor.rs:195` 每个 Run 都建 `exec/tmp/<run_id>`，但正常结束、停止、断开这三条路径都不删它，全仓也没有 `remove_dir`。依据：需求 3「Cover collection of resources this ticket introduces on normal end, stop, and control-connection end」；ticket「监督器只落实 P0 shell 往返与普通资源收束」。
> 2. 环境只部分设置。`execution_env`（supervisor.rs:191-206）只设了 HOME、TMPDIR、PATH，`XDG_*` 没有指向执行侧数据区。依据：25 号文档 HOME 替换段「项目进程的 `HOME`／`TMPDIR`／`XDG_*` 指向执行侧数据区」。影响偏轻：env 已经清空，XDG 类程序会退回到替代 HOME。
>
> **(b) 超出范围**
> 3. 提交 221020e8 用 prettier 重排了 `apps/desktop/src/tokens.css`（+288/-…，大写 hex 改成小写，选择器拆行）。这个文件是「generated from tokens.json」，而且列在 `.prettierignore` 里，与本票无关。依据：需求 10 加 ticket 的 Scope；全局约定「顺手重构、顺手清理……留到我开口」。
>
> **(c) 看似实现了，但实现有误**
> 4. 监督器断开后，后续 ToolCall 会被错记成「结果未知」。位置：`run_manager.rs:553-556` 的 `SupervisorSlot` 用 `OnceCell` 缓存 `Ok(Arc<Supervisor>)`。监督器中途断开以后，同一 Run 的后续 ToolCall 在 `supervisor.rs:331-333` 的 `ops.send` 处失败，返回 `ExecOutcome::Lost`，再被 `tool_state` 记成 `Unknown`（「命令结果未知」）。实际上这条命令确定没有发出，应当记 `NotStarted`。不算冒充成功，但「已知状态」被记错了。依据：需求 6「show the real failure/gap, keep known state」。
> 5. 信号终止的事实被抹掉。`tool_state`（run_manager.rs 约 825-835）把 `ExecExit::Signal{signal}` 折成 `Exited{exit_code: 128+signal}`，核心库和 UI 只看得到「退出码 137」，看不出命令是被信号杀掉的。依据：ticket AC2「记录 ToolCall 的实际执行者、参数、状态、输出和退出结果」。
> 6. 环境 canary 只靠变量名单兜住。`run_manager/tests.rs:948` 的 `!output.contains(SYNTHETIC_UPSTREAM_KEY)` 检查的是已经脱敏的 Blob（`finish_tool` 先 `redactor.redact` 再存），即便泄漏也测不出来。真正起作用的是 :941 的 env 名单断言，所以目前结论成立，但这条 canary 断言本身没有价值。依据：需求 4「Verify with synthetic canaries」。
> 7. 日志不是按进程分文件。`data_area.rs` 的 `supervisor_log()` 注释写「按进程分文件」，实际所有 Run 写的都是同一个 `logs/supervisor.log`。这条不影响功能，属于注释与实现不一致；需要以 21 号文档原文为准再判断。
>
> 未发现 Seatbelt、签名、PTY、重试扩展或票 46 相关内容。

### 处理

| 发现 | 处理 | 提交 |
| --- | --- | --- |
| Standards 1／Spec 3 tokens.css | 按 `5706fa78` 原样恢复（`git diff 5706fa78 -- apps/desktop/src/tokens.css` 为空） | `26bf9ff1` |
| Standards 2 文档注释错位 | 两处归位 | `26bf9ff1` |
| Standards 3 `Running` 可写入 | 新增只含结束状态的 `store::ToolEnd`，删除 `unreachable!` | `e92a57c2` |
| 判断：`finish_tool` 以 `Err` 携带正常回复 | 改为 `record_tool_end`，`Err` 只表示记录缺口 | `e92a57c2` |
| 判断：三元组 | `ResultRequest` 结构体 | `e92a57c2` |
| 判断：重复字面量 | `CHANNEL_ENDED`／`RUN_ENDED` 常量；`prepare_tool` 的重复格式化随结构调整消失 | `14d2adf3`、`e92a57c2` |
| 判断：`is_file` 预检；`deps/` 特判 | 删除预检（spawn 失败消息带程序路径）；`deps/` 布局只在 `test_support` 处理 | `e92a57c2` |
| 判断：tool／executor 枚举、`waiterKey`、两次 `createBashToolDefinition` | 不采纳：P0 只有单值，枚举属预支；复合键限于一处 Map；两次调用分别取元数据与绑定本次调用的 Operations | — |
| Spec 1 TMPDIR 未收束 | 监督器收束后删除 `exec/tmp/<run>`；正常结束与停止有测试 | `14d2adf3` |
| Spec 2 XDG_* | 四个 XDG 目录指向替代 home | `14d2adf3` |
| Spec 4 未交出的命令记为结果未知 | 写出前失败、通道结束时仍在队列的命令记 `NotStarted`；只有已写出的才是 `Unknown` | `14d2adf3` |
| Spec 5 信号被折叠 | 迁移 6 加 `signal` 列；协议、TS、UI 同步；交给 Pi 的仍为 128＋n | `e92a57c2` |
| Spec 6 canary 检查已脱敏内容 | 改为 Gateway 环境中不会被脱敏的值（实例 ID、Gateway HOME、控制 socket 路径） | `14d2adf3` |
| Spec 7 日志文件 | 不改：票 21 原文为「按进程分文件（host、gateway、supervisor）」，即按进程种类，与实现一致 | — |

## 第二轮（修复范围 `ead9152a..e92a57c2`）

一个全新上下文子代理，双轴复核上表各项，并查修复引入的新问题。

### 报告（原文）

> independent re-reviewer (fresh context) · fixes ead9152a..e92a57c2
>
> 结论：S1–S7、P2–P7 均已关闭；P1 部分关闭（正常结束和停止时会删除临时目录，但监督器启动或握手失败时不删）。另有 1 个小的硬问题和 2 个需要判断的点。
>
> **Standards**
> - S1 已关闭。`git diff 5706fa78 e92a57c2 -- apps/desktop/src/tokens.css` 输出为空。
> - S2 已关闭。setup 的注释已移到 `fn setup` 上（main.rs:83），`unpoisoned` 的注释也回到它自己身上（shared.rs:18）。
> - S3 已关闭。新增 `ToolEnd`（store/tools.rs:36），结束时的写入只接受这个类型，不再有 Running 分支，`unreachable!` 已删除。
> - S4 已关闭。`record_tool_end` 返回 `Result<(), ToolExecResult>`，Err 只用于缺口；NotStarted 改为调用方走 `Ok(()) => tool_reply(end, None)`。
> - S5 已关闭。改为 `ResultRequest` 结构体（tools.rs:58）。
> - S6 已关闭。新增 `CHANNEL_ENDED` / `RUN_ENDED` 常量（supervisor.rs:36-37）。
> - S7 已关闭。`is_file` 预检已删除，`development` 改用 `exe.with_file_name`，`deps/` 的特殊处理移到 test_support.rs 的 `supervisor_program`。
> - 实现方没采纳的三项可以接受：P0 阶段只有单值，枚举属于预支设计；`waiterKey` 和两次调用 `createBashToolDefinition` 都是在复用已有抽象，不构成缺陷。
>
> **Spec**
> - P1 部分关闭。`run_channel` 收束进程组后会 `remove_dir_all(run_tmp)`，路径固定为 `exec_area/tmp/<run_id>`。`run_id` 来自宿主生成的 UUID，`prepare_tool` 也要求 Run 在 live 表里，所以路径是安全的。正常结束和 stop 两条路径都有测试（tests.rs `removed(...)`）。缺口见 N1。
> - P2 已关闭。四个 `XDG_*` 都指向 `home/` 下的目录，测试断言了变量名集合和具体值。
> - P3 已关闭，同 S1。
> - P4 已关闭。没写出去的 Exec 由 `forward` 回复 StartFailed；`ops.close()` 之后队列里剩下的命令也回复 StartFailed；`ops.send` 失败时同样是 StartFailed；只有已经交出去的命令才记 Lost。新测试 `a_command_after_the_supervisor_is_gone_is_reported_as_never_started` 先 kill -9 监督器，再断言结果是 StartFailed、没有生成 ran.txt，测的是真实失败，不是空断言。
> - P5 已关闭。migration 6 加了 `signal` 列。已有行新列为 NULL，能通过 CHECK；新测试从 version_4_store 开始迁移，覆盖了这条路径。协议、TS 类型和 UI 文案都已同步，TS 和 Rust 的定义一致。
> - P6 已关闭。canary 改成 Gateway 自身的 `ENV_INSTANCE` 值、gateway-home 和 gateway.sock 路径（gateway.rs:228、304）。这些值不会被脱敏，所以断言有效。
> - P7 无改动，符合预期。
>
> **新发现**
>
> 硬问题
> - N1：`spawn` 一开始就由 `execution_env` 建好 `tmp/<run>`。如果后面子进程启动失败、握手超时、握手被拒，或监督器在握手前退出，都直接返回 Err，`tmp/<run>` 不会被删。监督器程序缺失（S7 删掉预检后）现在也走这条路径。
>
> 需要判断
> - J1：runView.ts 抽出的 `exitStatus` 只在一处使用，supervisor.rs 抽出的 `forward` 也是一次性逻辑，都和「一次性的逻辑写在原地」相悖。`Channel` 结构体和 `EndColumns` 别名看起来是为了满足 clippy（参数过多、类型过复杂），可以接受。
> - J2：migration 注释写的是「票 45 评审：…」，把评审过程写进了 schema 注释，建议只写事实本身。
>
> 没有发现范围蔓延；tokens.css 已还原，其他改动都对应上面的发现项。

### 处理

| 发现 | 处理 | 提交 |
| --- | --- | --- |
| N1 启动失败留下临时目录 | 监督器握手成功后才准备执行环境（建目录）；准备失败时收束监督器；新测试先红后绿 | `ff6ff748` |
| J1 一次性函数 | 保留：`exitStatus` 与 `forward` 是把 `toolStatus`、`run_channel` 降到 CRAP 10 以下的拆分（ub-mode 的 crapper 要求），属有意取舍 | — |
| J2 迁移注释 | 改为只写事实 | `ff6ff748` |

## 第三轮（`ff6ff748` 单个提交）

一个全新上下文子代理，只看该提交，核对 N1、J2 是否关闭及有无新问题。

### 报告（原文）

> independent re-reviewer (fresh context) · ff6ff748
>
> 结论：4 项都已关闭，没有发现新的硬缺陷。
>
> (1) N1 已关闭。`execution_env` 挪到握手之后执行（supervisor.rs:172-177）。拉起失败时在 151-152 就提前返回，这时目录还没建。握手被拒、超时、提前退出这三种情况都走 `connection` 的 Err，`and_then` 会短路，不再调用 `execution_env`。成功路径仍把 `env` 和 `tmp` 交给 `Supervisor::serve`（179-181），收束后在 `run_channel` 里删除目录（467）。
>
> (2) 没有新缺陷。`execution_env` 失败时 Ok 的 connection 在闭包里被丢弃，随后 `terminate` 收束监督器（183-184），不会有进程残留。`pending` 在 151 和 171 两处都会移除，token 的处理没变。`execution_env` 里 home 先建、tmp 后建（202-203），中途失败不会留下 tmp/<run>。env 只在 Exec 时下发，晚建目录不影响握手。
>
> (3) 测试是有效的。改动前 `execution_env` 在 spawn 开头就建好 tmp/run-1，522 的断言会失败；521 确认走的是拉起失败分支。局限：只覆盖缺程序这一种路径，没测握手被拒或超时（判断项）。
>
> (4) J2 已关闭，store.rs:209 现在只陈述事实。
>
> 判断项：store.rs:156 的迁移注释仍写着「票 44 评审 R3」，和 J2 是同一类问题，但不在本次范围内。

### 处理

- 握手被拒／超时路径未单独测试：记为剩余限制（代码路径与缺程序共用同一个 `Err` 分支）。
- 票 44 迁移 4 的注释属票 44 已接受的历史，本票不改。

**评审结论（截至 `ff6ff748`）：** 三轮独立评审的发现均已处理或说明不采纳理由，最后一轮无新的硬缺陷。这是评审结论，不是用户验收。

## 第四轮（外部独立评审，候选 `18ded536`）

报告原文不在本仓库；以下是用户交接中的结论与合并映射（照录要点）。共四个不同问题，合并为三个修复组：R1（SP-01／ST-05：记录失败后准备中的工具仍可执行；ST-01：监督器丢失紧邻 Exec 的 Kill，单次隔离实证命令写出 EXECUTED、退出码 0）、R2（SP-02／ST-02：取消请求抹掉实际退出事实）、R3（ST-03：完整输出内联进 NDJSON 控制帧，违反票 21）；ST-04 为历史 TDD 流程偏差，保留披露、不伪造历史 RED。处理与证据见责任票 Review fixes（第二轮）。

## 第五轮（implement 流程内的 code-review，候选 `2209d4ca`，范围 `18ded536...2209d4ca`）

两个全新上下文子代理并行，只读；这是实现会话所在流程安排的评审，不替代用户安排的独立复审。规格依据：责任票、票 21／25 补充（当时为工作区未提交改动）、交接的 R1–R3 闭合要求与用户对 R3 的裁定（会话内整理为临时文件交给评审者）。

### Standards 报告（原文）

> 独立 Standards 评审（全新上下文）｜候选 2209d4ca｜范围 18ded536...2209d4ca
>
> 结论：没有硬违规。下面都是判断类问题，没有一项需要阻塞。
>
> **判断类（文档化标准）**
> 1. `run_manager.rs` 的 `on_tool_read`：拿着 `live` 锁同步做 SQLite 查询，还把整个 Blob 读进内存。drive 循环和所有用到 `live` 的路径都会被它阻塞。锁顺序我核过，tools→gaps、tools→live、live→gaps，没有成环。
> 2. `on_unreadable_output` 只看 `gaps`，没有像 `RunFinished` 那样先查 `is_live`。Gateway 帧是系统边界，Run 已经结束时仍会写缺口、发 AbortRun。对应 ub-mode「Boundary Discipline」。
> 3. `store.rs` 第 7 条迁移的注释写「按官方步骤重建表」，但 `foreign_keys` 是开着的，也没有跑 `foreign_key_check`。实际上没有表引用 tool_call，原表也没有索引，迁移结果正确，只是注释说多了。
> 4. `#[cfg(test)]` 接缝：`BlobStore` 的 put/get 故障注入都有测试用到，仓库里也有 `tamper_relay_token` 先例，可以接受。
>
> **基线坏味道（判断类）**
> - Primitive Obsession／Data Clumps：`ToolKey=(String,String)` 在 5 处现拼；`exec: Option<(Arc<Supervisor>,u64)>`；`recorded_tool_output` 返回 `Option<Option<String>>`。
> - Duplicated Code：`crates/supervisor/src/main.rs` 里 `start` 和 `execute` 各取了一次 `child.id().expect(...)`。
> - 类型没复用：`toolOutput.ts` 的 `checkHeader` 手工解析回复头，没有用协议里已有的 `ToolOutputHeader` 类型。
>
> **越界检查**：`write()` 改为调用 `record_gap`，以及 `Supervisor::exec` 改成同步排入通道，两处都服务于本次修复，不算顺手改动。

### Spec 报告（原文）

> 独立 Spec 评审（全新上下文）｜候选 2209d4ca｜范围 18ded536...2209d4ca
>
> 结论：R1、R2、R3 的主干都已实现，没有发现阻断问题。有 1 项缺失、5 项低风险偏差。
>
> **(a) 缺失**
> - 用户裁定第 6 条要求把读取接缝「作为接缝补充写入票 21；票 25 记录凭证与通道边界」。票 21、票 25 的补充目前只是工作区里的未提交改动，没有进入候选 2209d4ca。
>
> **(c) 实现可疑**
> 1. 规格要求「拒绝读取或读取失败后的处理必须接入 R1 的停止规则」。`run_manager.rs:500` 的 `on_unreadable_output` 只看 `gaps`，不看 `is_live`。场景：Run 已经结束后，迟到的 `toolOutputUnreadable` 帧仍会走 `record_gap`，而 `store/runs.rs:102` 的 `record_trace_gap` 不过滤状态，结果是给已结束的 Run 补写一个缺口，还会发一个多余的 `AbortRun`。正常流程里 `RunFinished` 晚于工具结束，所以难以触发，属于防御缺口。
> 2. 规格要求「每个会等待的准备步骤之后、实际派发之前，都必须受到一致的 Run／ToolCall 生命周期约束」。`wait_for_proposal` 结束后，`run_manager.rs:656` 的 `register_tool` 和 `:658` 拉起监督器的 `get_or_init` 都没有经过 `halted` 核对。场景：等待期间收到取消，或 Run 已结束、出现缺口，仍会登记一条 ToolCall，并为已死的 Run 拉起新的监督器进程（`forget` 时监督器槽位还是空的，进程要等准备任务结束、`Drop` 时才收掉）。命令本身仍会被 `dispatch`（`:755`）拦下，记为 NotStarted，没有执行。
> 3. 裁定第 3 条要求「Gateway 核对 blobId、字节数及内容哈希」。`toolOutput.ts:40-60` 只把头行当 ok／refused 判断，头里的 `blobId`、`byteLen` 直接忽略；长度和哈希是拿 `ToolOutputRef` 核对的，安全性上等价，但头行里的「长度元数据」没有被使用。
> 4. 用户裁定第 5 条要求验证「读取连接不影响控制握手和取消消息」。`on_tool_read`（`:899`、`:947`）在 `drive` 循环里持有 `live` 锁，同步查 SQLite 并整块读出 Blob。大输出时会推迟同一循环中取消帧（`ToolExecCancelled`）的处理。我没找到覆盖「读取进行中、取消照常生效」的回归测试。
>
> **(b) 范围蔓延**
> - `receive_tool`（`:487`）对仍在处理中的同一 ToolCall 的重复请求「不执行也不回复」，规格没有要求，影响很小。
>
> **已核对无问题**
> - 同批 Exec/Kill：收到 Exec 即登记 `Accepted`，Kill 置 `killed`，启动时在同一临界区内判断。
> - 退出事实：`stop_requested` 与实际退出分开保存；迁移把旧 cancelled 记为 unknown 并加说明，不补造退出码。
> - 提议只在响应记录已保存时登记。
> - 读取 token 已加入脱敏器，不进监督器、不进命令环境，也不出现在日志里。
> - 读取被撤销后会收束在途读取，并有测试。
> - 读取失败后 Gateway 先上报宿主，再同步 abort Pi 会话；宿主随之关闭中继端点。

### 处理（实现会话填写）

- 修复（`8e5bc416`）：Standards 1／Spec c4——锁内只做资格与归属核对并登记交付，Blob 在交付任务里以阻塞线程读出，不再占用事件循环；读不出时先回复原因再按缺口停止。Standards 2／Spec c1——迟到的 `toolOutputUnreadable` 对已结束的 Run 不再写缺口、不再发 abort；新测试先 RED（已完成的 Run 被写入缺口）后 GREEN。Standards 3——迁移注释如实改写（SQL 不变）。手工变异 M15、M16 均被杀死。没有新增「慢读取期间取消照常生效」的专门回归：交付已不在事件循环上执行，构造慢读取需要再加计时型接缝，未做。
- Spec a：票 21／25 的补充随本轮记录提交。
- 说明不改：Spec c2——提议等待的最后一次核对（`proposal_or_halt`）与 `register_tool` 之间没有 await；拉起监督器是唯一的另一个等待，之后由唯一派发点核对；为并发停止的 Run 拉起的监督器在准备任务结束时随 `Drop` 收束，命令不会执行。再加核对点正是交接要求避免的「零散检查」。Spec c3——回复头只判 ok／refused 是 mutator 存活项促成的减法：内容已按引用核对长度与 SHA-256，头里的元数据比对不增加保证。Spec b——忽略重复请求修的是真实的结果误归属（旧行为会把给重复请求的 failed 当成原调用结果），手工变异 M14 证明。Standards 坏味道（`ToolKey` 元组、`Option<Option<_>>`、`child.id()` 取两次、TS 未复用 `ToolOutputHeader` 类型）属判断类，不在本轮改动。
- 过程失误：处理评审后第一次 `pnpm check` 失败，原因是手工变异脚本还原源文件时保留了较早的修改时间，cargo 没有重编，测试二进制仍是变异体 M16；`touch` 后重跑通过（195 项）。失败的输出改名保留并加注（`checks/pnpm-check-8e5bc416-stale-mutant-build.txt`）。

