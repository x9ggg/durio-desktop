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


## 第六轮（外部独立复审，候选 `04dafc1f`，产品代码 `8e5bc416`）

报告原文不在本仓库；以下照录用户交接中的结论要点。两路独立评审发现同样两项缺陷：F1＝SP-R01／ST-R01（P1）：缺口停止与最终派发仍有竞态——`dispatch` 持 `tools` 锁，但 `halted` 对 `gaps`／`live` 分别短暂加锁读取，`stop_for_gap` 与 `forget` 不取 `tools`，核对无缺口后、`Supervisor::exec` 入队前可插入一次完整的停止，实际命令仍能入队。F2＝SP-R02／ST-R02（P2）：`supervisor_unavailable` 固定写 `stop_requested=false`，握手失败分支丢失已收到的取消意图。已闭合、本轮不重做：Exec 即登记、未保存响应不登记提议、退出码／信号保留与迁移、R3。处理与证据见责任票 Review fixes（第三轮）。

## 第七轮（implement 流程内的 code-review，候选 `fc59c606`，范围 `04dafc1f...fc59c606`）

两个全新上下文子代理并行、只读；这是实现会话所在流程安排的评审，不替代用户安排的独立复审。规格依据：责任票与交接中的 F1／F2 要求（会话内整理进评审提示）。

### Standards 报告（原文）

> 结论：没有硬违规。下面 7 条都是判断项（基线坏味道或测试写法），都不阻塞合并。
>
> **apps/desktop/src-tauri/src/run_manager.rs**
>
> 1. Duplicated Code / Primitive Obsession（判断项），位置在 prepare_tool 的 `map_err` 闭包，新增了 `let key = (run_id.clone(), request.call_id.clone())`。由请求拼 ToolKey 的同一写法现在共有 5 处：行 497、629、741、837，加上这次新增的一处。`ToolKey = (String, String)` 也让 `key.0` 隐式代表 run_id，本 diff 在 `record_tool_end(&key.0, …)` 又多用了一次。可以考虑让 ToolRequest 自己产出 key，或者给 ToolKey 改成带命名字段的类型。不过这是旧有形状，本轮只是延续。
>
> 2. supervisor_unavailable 的签名从 `run_id` 改成了 `key: &ToolKey`（判断项）。函数拿到 key 只为两件事：取 `stop_requested` 这一个布尔值，以及从 `.0` 拆出 run_id。签名表达的是「我需要 ToolCall 身份」，实际只用到一部分。可以接受，但它跟 run_tool 的写法不对称：run_tool 用 `request.run_id`，这里用 `key.0`。
>
> 3. Mysterious Name（判断项），指 `halt_dispatch`。这个函数并不停止派发，它做的是「持派发锁执行一次转换」。名字读起来像动作，实际是一个锁作用域。`while_dispatch_locked` 一类名字更贴近行为。文档注释把锁序写得很清楚，这一点不错。
>
> 4. `dispatch_checked` 是放进生产结构体的 `#[cfg(test)]` 接缝。仓库已有 `tamper_relay_token` 这个先例，ub-mode 的「If an honest test is impractical, do not write a bad one」也支持为确定性交错开接缝，所以不报。
>
> **apps/desktop/src-tauri/src/run_manager/tests.rs**
>
> 5. Test Behavior, Not Implementation（ub-mode SKILL.md，判断项），指 `a_stop_racing_the_dispatch` 和 `assert_one_side_won`。
>    - 测试直接写私有字段 `fx.manager.dispatch_checked`，并依赖内部类型 `DispatchChecked`、`ToolKey`。
>    - 断言按运行时观测到的 `stopped_first` 分两支走。修复后的代码永远只走 else 分支，而 else 分支只断言 `!refused`。
>    - 每个用例因为 `recv_timeout(1s)` 固定多耗约 1 s。
>    - 断言检查的是用户可见的 ToolCallState，这点符合原则。但条件式断言削弱了它对单一预期结局的约束。建议在 F1 修复成立的前提下直接断言「停止未先完成」（`!stopped_first`），用例会更直白。
>
> 6. Data Clumps（判断项），指 `a_stop_racing_the_dispatch` 返回的四元组 `(Fx, ToolCallView, bool, bool)`。两个裸 bool 只靠位置区分，而且 `stopped_first`、`ran` 总是一起传给 `assert_one_side_won`。
>
> 7. Mysterious Name / 标志参数（判断项）。
>    - `GatedSupervisor::then(after_open)` 中的 `then` 容易和 `Option::then`、`Future::then` 混淆，`with_script_after_open` 之类的名字更清楚。
>    - `supervisor_exits_before_handshake(cancel: bool)` 用布尔标志切换场景，可以接受。
>
> **文档化标准核对**
> - One decision lives in one place：`stop_requested` 抽出来后由两处共用，符合；`halted` 仍是唯一的派发判定。
> - 一次性逻辑不抽 helper：`halt_dispatch` 有 2 个调用点，`stop_requested` 也有 2 个，都不算一次性逻辑。
> - 只放边界校验、不做多余改动：没发现越界改动或防御性兜底。
> - GLOSSARY 术语：「缺口」「Run」「ToolCall」「执行监督器」都和术语表一致；「派发」术语表未收录，但这是既有用词，不报。

### Spec 报告（原文）

> 结论：F1、F2 主体已落实，没有阻塞项。有 1 个 P2 和 2 个 P3。新增 5 个测试我都跑过，全部通过。
>
> (a) 缺失或部分实现
> - P2，Run 结束的生效点在核心库之后。规格要求「停止先生效时新命令不得入队」。但 `end_run` 先写 `finish_run`，`on_gateway_status` 先写 `fail_unfinished_runs`，之后才进 `forget→halt_dispatch` 移出 live。在这段窗口里 dispatch 仍能入队，结果是库里 Run 已结束，命令却还在派发，要等 `supervisor.close` 才收掉。gap 路径没有这个问题：缺口在锁内先插入。
>
> (b) 范围蔓延
> - 没有。fc59c606 测的是「保住……记录失败路径」，在本轮范围内。
>
> (c) 可能有误
> - 锁序：已核对，没有死锁。dispatch 和 halt_dispatch 都是 `tools→gaps/live`；`on_tool_read` 是 `live→gaps→store`，不取 tools。`stop_requested`、`cancel_tool` 只单独持 tools，`exec`/`kill` 只是非阻塞的通道 send，store guard 都在 `record_gap` 之前释放。锁内没有 await，也不读 Blob，R3 没有回归。
> - P3，测试只真正覆盖了一个分支。规格要求「确认停止先完成时没有命令副作用」。修复后停止线程必定被 tools 锁挡住、等满 1s 超时，所以 `stopped_first` 恒为 false，跑到的只有「派发在先」分支，而且只断言「不是拒绝、运行过的不记成未启动」，没有断言真实结局。对旧代码它能确定性暴露竞态，这点成立。但如果停止线程因为别的原因卡住（比如需要 runtime），测试同样会走这条分支、空过。
> - P3，钩子在 current_thread 上阻塞运行时线程最多 1s。停止路径（`stop_for_gap`、`end_run`）我核对过，不调用 `tokio::spawn`，不需要运行时，所以不影响结论。但这个依赖是隐式的。

### 处理（实现会话填写）

- 修复（`5b05e15d`）：Spec P2——边界改为先于记录：`end_run` 先在派发锁内移出 `live` 再写结束状态，Gateway 断开先在锁内取出全部执行中的 Run 再写失败，宿主自身 `record_gap` 先停止再写缺口（报告称 gap 路径没有此问题，但宿主自身的 `record_gap` 原先也是先写核心库，一并改）。竞态测试的「停止在先」改为「停止已完成，或用户可见的 Run 已显示缺口／结束」，并新增 `record_gap` 与 Gateway 断开两个变体；在 `fc59c606` 代码上三项 RED，修复后 GREEN；手工变异 MP1–MP3 杀死。
- Spec P3（只走一个分支）：补断言「停止本身最终完成」（排除停止线程因其他原因卡住而空过），中继缺口变体另断言派发在先时记真实的 `Exited{0}`；「停止先生效 → 不入队」分支的证据是旧代码 RED、手工变异与既有门控测试，已在责任票写明。不按 Standards 5 改为直接断言 `!stopped_first`：那样会把「停止被锁挡住」这一实现方式写进测试，而「停止先完成、派发点拒绝」同样是正确结局。
- Spec P3（钩子阻塞运行时）：停止路径全是同步调用，不需要运行时，已在责任票写明，不改。
- 采纳的 Standards 判断项：3（改名 `with_dispatch_locked`）、6（返回 `Race` 结构）、7（改名 `with_script_after_open`）。不改：1、2（`ToolKey` 元组是既有形状，第五轮已记为判断项；`supervisor_unavailable` 只用 key 取停止请求与 Run 标识，接受不对称）、4（报告本身不报）、5 的其余部分（钩子是为确定性交错开的接缝，测试断言的是用户可见的 ToolCall 状态与 Workspace 标记；固定约 1 s 等待是确定性的代价）。
- 另外补测：`on_gateway_status` 的写入失败分支（`ca39df83`），见责任票。
- 评审之外由实施者发现、未修：中继自身检测到的缺口先写核心库、再通知宿主移动边界（责任票剩余限制，交独立复审／用户裁定）。

## 第八轮（外部独立复审，候选 `7f23fa7e`，产品代码 `ca39df83`，范围 `04dafc1f...7f23fa7e`）

报告原文不在本仓库；以下照录用户交接中的结论要点。两路独立评审报告同一个剩余缺陷 F1＝SP-R01／ST-R01（P1）：中继原生 Trace Gap 尚未与最终工具派发共享同步停止边界。旧顺序为 `Relay::trace_gap` 关闭端点 → 尝试写缺口入核心库 → 经 channel 异步发 `TraceGap` → `RunManager` 消费后才 `stop_for_gap`（在 `tools` 锁内设内存 `gaps`）→ `dispatch` 只核对宿主的 `gaps`／`live`。反例：同一 Run 已有已记录的工具提议、命令已准备好，中继另一必要记录失败；缺口已落库、`TraceGap` 尚未被宿主消费的窗口里，`dispatch` 仍可能放行命令。违反票 45:30、票 11:149、票 19:44。结论来自静态核对，没有端到端复现；跨模块成本与此前已披露（第七轮「评审之外由实施者发现、未修」）均不构成豁免。F2 与此前已闭合项未重新成为待实现目标。处理与证据见责任票 Review fixes（第四轮）。

## 第九轮（implement 流程内的 code-review，候选 `f96f4321`，范围 `7f23fa7e...f96f4321`）

两个全新上下文子代理并行、只读；这是实现会话所在流程安排的评审，不替代用户安排的独立复审。规格依据：责任票、票 11:149、票 19:44 与交接中的 F1 要求（会话内整理进评审提示）。

### Standards 报告（原文）

> 结论：没有硬违规。下面 5 处是判断题，供参考，都不阻塞合并。
>
> **run_manager.rs**
> 1. **Feature Envy 与 Message Chains（判断题）**：`DispatchGate` 只是个数据袋，自己只有 `locked`、`revoke_for_gap` 两个方法。RunManager 里大约 10 处直接取它的内部字段，例如 `unpoisoned(&self.gate.tools)`、`unpoisoned(&self.gate.gaps).get(&key.0)`，分布在 `receive_tool`、`halted`、`dispatch`、`cancel_tool`、`answer_tool`、`with_gap`、token 校验等函数里。真正的判定 `halted(&self, tools, key)` 仍在 RunManager 上，读的却全是 gate 的数据，只多读了 `is_live`。ub-mode 要求“One decision lives in one place”，这次已经满足：唯一判定点和锁序说明都没散开。所以不算违规，只是 gate 的封装偏浅。按“smallest edit”原则，这次不搬也说得通。
> 2. **Mysterious Name（判断题）**：`with_dispatch_locked` 改名成了 `DispatchGate::locked`。在调用处，`self.gate.locked(|| ...)` 看不出拿的是派发锁，靠的是类型名和文档注释补上。
> 3. **同一缺口生效两次（判断题，不是重复代码）**：中继检测到缺口时，先经 `halt` 调一次 `revoke_for_gap`，事件循环处理 `TraceGap` 时又在 `stop_for_gap` 里再调一次。两次都走同一个入口，插入是幂等的，`detail` 也相同。这符合 ub-mode 的“Make Operations Idempotent”，不算 Duplicated Code。注释（"中继检测到时已撤销派发资格…这里完成其余停止"）已经说明了这层关系。
> 4. **cfg(test) 接缝**：`relay_events_held` 在生产事件循环里插了一段 `#[cfg(test)] wait_for`。这和之前已认可的 `dispatch_checked`、`tamper_relay_token` 同类，按先例接受。
>
> **relay.rs**
> - `pub type Halt = Box<dyn Fn(&str, &str) + Send + Sync>`：两个 `&str` 分别表示 Run 和缺口详情，靠位置区分，算 Primitive Obsession（判断题）。不过这与现有 `ToolKey`、`RelayEvent::TraceGap { run_id, detail }` 的形状一致，属于既有写法，不建议这次改。
> - `token_for_test` 是 cfg(test) 接缝，有先例，没问题。
> - `trace_gap` 只在开头加了一行，模块文档和函数注释也同步改了，符合“只做要求的那件事”。
>
> **run_manager/tests.rs**
> 5. **手写 HTTP（判断题）**：`a_relay_record_failure` 用 `std::net::TcpStream` 自己拼 HTTP/1.1 请求，再拆状态行，而 relay/tests.rs 已经在用 `reqwest`。CLAUDE.md 要求“优先复用已有抽象”。但这个函数要在 `spawn_blocking` 和同步的竞态钩子里调用，用不了异步的 reqwest，所以手写有合理理由。若 dev-dep 能开 `reqwest` 的 blocking 特性，可以换掉。
> - `block_in_place` 按运行时类型分支，改的是已有测试设施，注释写明了原因，可以接受。
> - 新测试检查的是可观察结局：`NotStarted` 的拒绝文案、命令文件不存在、上游请求数、显示出的缺口，没有断言内部状态，符合 ub-mode 的“Test Behavior Not Implementation”。
>
> **relay/tests.rs**
> - `halt: Box::new(|_, _| {})` 是最小的空实现，没问题。
>
> **术语**：“Trace 缺口”和 GLOSSARY.md 的“采集缺口”说法一致。“派发资格”不在词汇表里，但这是实现层的叫法，不是领域术语，不算违规。

### Spec 报告（原文）

> 结论：F1 的核心要求已实现，锁序也没有问题，没发现阻断问题。有两处偏差，另有一处测试依赖计时。我跑了 6 个相关用例（4 个新加的中继变体，加上 `a_gap_landing…`、`a_gateway_loss…`），全部通过。
>
> **(a) 缺失或部分完成**
> 1. 票 45 文档没有同步更新。`45-host-shell-tool-roundtrip.md:250` 仍写着「中继自身检测到的缺口仍先写入核心库……本轮未做」，但 f96f4321 正是在修这一条。原文要求「剩余限制与偏差」要如实，现在这一条与代码相反。
>
> **(b) 超出范围的改动**
> - 只有测试接缝：`relay_events_held`、`token_for_test`，以及钩子在多线程运行时下改用 `block_in_place`，都属 `cfg(test)`。产品侧没有多出行为，`with_dispatch_locked` 改名为 `DispatchGate::locked` 是收编，不算扩张。
>
> **(c) 看似完成、实际可疑之处**
> 1. 锁序成立。`trace_gap` 先调 `halt`，此时不持有 grants 或 store：`finish`/`begin` 里 store 守卫都在闭包里释放了。`revoke_for_gap` 的锁序是 `tools`→`gaps`，与 `dispatch` 的 `tools`→`gaps`/`live` 一致，而 `close_run`（取 grants）是在 `stop_for_gap` 拿完锁之后调用的。没有形成逆序锁。
> 2. 缺口会短暂误报。要求是「缺口对外呈现之前派发资格应已撤销」，这一点做到了。但从 `halt` 到 `record_trace_gap` 写入之间，`with_gap` 会把内存里的缺口显示成「（缺口本身未能写入核心库）」，这是错误标注；另外 `halt` 不调 `changed`，所以 UI 要等事件到来才刷新。影响轻微，建议在报告里注明。
> 3. 竞态测试依赖计时。要求是「同步门控安排交错，避免仅靠 sleep」。`a_relay_gap_racing_the_dispatch` 靠 `recv_timeout(1s)` 判断停止没能完成。在旧代码上，如果中继回复超过 1 s，就会出现 `completed=false` 且 `shown_stopped=false`，测试误判为「派发在先」而照样通过。实现者首轮的假通过正是这个原因（回复用了 1.019 s）。修复后的代码不受影响，但 RED 的效力取决于机器快慢。
> 4. 两种顺序都覆盖到了。「停止在先」由 `a_relay_gap_while_the_call_prepares` 覆盖：扣留事件消费和 Gateway 取消，走真实的中继 HTTP 入口，断言 `NotStarted`、没有副作用、`stop_requested=false`、上游请求只有 1 次。「派发在先」由竞态用例固定断言 `Exited{0}`，没有被倒写成 `NotStarted`。缺口写不进核心库的路径两边都有。断言不会空过：手工变异 MR1–MR4 全部杀死，旧代码上 4 个用例都观察到了 RED。
> 5. 反例的排除符合 handoff。`finish` 中 Blob 保存失败但 `finish_attempt` 成功时，会先发 `Recorded` 再调 `halt`，工具可能在这个窗口内派发。这属于 handoff 明确排除的「提出该工具调用的同一次响应未保存」，不算缺陷。

### 处理（实现会话填写）

- 不改代码，最终代码候选仍为 `f96f4321`。
- Spec (a)1：记录项。票 45 第三轮「剩余限制与偏差」第一条原文保留，加更正标注指向第四轮；本轮记录随后提交。
- Spec (c)2：如实披露为剩余限制，不改。宿主自身 `record_gap` 自 `5b05e15d` 起也是「先撤销、再写库」，同样有这一瞬间的「未能写入」标注；要区分「尚未写入」与「写入失败」，需要给内存缺口另加状态，超出本缺陷范围。`halt` 不通知 UI：随后的 `TraceGap` 事件会通知，正确性不依赖 UI 刷新。
- Spec (c)3：如实披露为测试局限。竞态两例只在旧代码上依赖计时（中继需在 1 s 内完成才判为「停止已完成」）；修复后中继必被派发锁挡住，不论快慢都只能走「派发在先」，因此 GREEN 不依赖计时。不依赖计时的 RED 来自「停止在先」两例：事件循环扣留中继事件、监督器握手由闸门控制，没有任何 sleep 判定先后；MR1、MR4 也由它们杀死。首轮假通过的原因是钩子卡住了负责 I/O 轮询的工作线程（中继根本没收到请求），不是机器慢；改用 `block_in_place` 后旧代码上 1.22 s 内四例均 RED。
- Standards 1、2、5 与 relay.rs 的 Primitive Obsession：判断项，不改。`halted` 还读 `live`（RunManager 自有），整体搬进 `DispatchGate` 会把 `live` 一起卷入、改变锁序说明，不是最小改动；`locked` 的派发锁含义由类型名与文档注释说明；手写 HTTP 是因为调用点在同步上下文。
- Standards 3、4：报告本身不视为问题。

## 第十轮（外部独立复审，候选 `a63a33a3`，产品代码 `f96f4321`）

日期：2026-11-02。固定范围 `7f23fa7e77914f5507ac277c39a65d767da14f0e → a63a33a3ad0b4908cb21fe990c6768749ee86e54`；代码候选 `f96f432198a774bdfd5d1cbf20cd773b82c0f0ef`。两个全新上下文 reviewer 分别独立读取同一份冻结材料，未继承实施者自评或另一 reviewer 的结论；与第九轮流程内评审区分。以下按报告原结论归档，路径改为仓库相对链接。

### Standards

当前硬违规 0，阻断问题 0。

- [relay.rs:408](../../../../apps/desktop/src-tauri/src/relay.rs)：`halt` 在端点撤销、缺口持久化和事件发送之前同步执行；调用入口已释放核心库锁，缺口保存失败不会恢复派发资格。
- [run_manager.rs:141、818](../../../../apps/desktop/src-tauri/src/run_manager.rs)：`DispatchGate::revoke_for_gap` 与 `dispatch` 共用 `tools` 锁，覆盖最终核对及实际 Exec 入队。未发现新增锁序反转、临界区内 await／Blob I/O、跨 Run 撤销或重复执行问题。
- 新测试通过真实中继请求触发必要记录失败，使用已记录提议，分别验证停止在先、派发在先，以及缺口无法保存；检查 ToolCall 事实与 Workspace 副作用，符合 `ub-mode` 的根因修复和行为测试要求。原始证据显示四例 RED、候选宿主 127 项通过、MR1–MR5 均被杀死；本次未重跑检查。

**可选判断 P3 — Mysterious Name**：[tests.rs:1656、1661](../../../../apps/desktop/src-tauri/src/run_manager/tests.rs) 的名称含 `never_lets_the_command_through`，但共用实现明确断言 `race.ran` 与 `Exited { exit_code: 0 }`，验证的是派发先取得边界后保留真实结果。名称可能误导后续读测试报告的人。闭合条件：改成表达「派发在先、结果保真」的名称；无需改变行为或新增测试。

Standards 合计：硬违规 0；可选 smell 1（P3，命名）。

### Spec

固定候选未发现阻塞缺陷。

- 规格遗漏／部分满足：0。对照[票 45 验收第 6 项](../../issues/45-host-shell-tool-roundtrip.md#acceptance-criteria)及约定 F1，中继同步撤销先于缺口持久化与通知，并与最终核对及 Exec 入队共享 `gate.tools`。缺口写入失败不会恢复派发资格；派发先行时保留真实结果。
- 越界行为：0。改动限于同步撤销接线、状态归属及相关测试。
- 实现错误：0。检查全部新增锁路径及 relay 失败调用点，未发现锁序反转、锁内 await／Blob I/O、跨 Run 撤销或重复执行回归。

新增测试使用已记录的有效 proposal，再经真实 relay 请求触发同 Run 的另一记录失败；覆盖通知延迟、持久化成功／失败及两种获锁次序。[原始检查](checks/pnpm-check-f96f4321.txt)显示 `pnpm check exit=0`、宿主 127 项通过，相关取消、provenance、实际退出、Run／Gateway 终止及 R3 回归仍通过；手工变异能捕获撤销、接线和同步缺失。本次未重跑测试。

### 汇总与后续收尾

剩余 F1（SP-R01／ST-R01）闭合；Standards 0 硬违规／1 可选 P3，Spec 0 项，没有阻塞问题。收尾前回读 HEAD 仍为 `a63a33a3`、工作区干净，123 个冻结文件哈希全部匹配。已披露的短暂缺口文案误判、竞态两例旧代码 RED 的时限依赖与历史偏差保留；本次没有新的产品测试或实机观察。

上述复审结论本身不代表用户验收或票据关闭。用户随后回复「进行收尾」，据此执行本地接受与关闭，范围见[票 45 Closeout record](../../issues/45-host-shell-tool-roundtrip.md#closeout-record2026-11-02本地接受与关闭)。可选 P3 本次保留，不改变已复审代码候选；票 46 未启动，未推送或写 GitHub。
