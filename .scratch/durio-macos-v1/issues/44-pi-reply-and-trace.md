# 44：发送一句话，收到 Pi 回复并查看 Trace

ID: 44
Type: task
Status: ready-for-agent
State: closed
Resolution: completed（本票范围内接受交付；历史 TDD 偏差及已披露限制保留）
Assignee: none
Blocked by: 43
Parent: 42
Stage: P0
GitHub: none
GitHub last known: not-created
Implementation commits: 07ee12d8, f956947f, 8e73a485, 4b55374a, 95fcc019, f427e13a；评审修复 c7126774, caeb94a0, ec8d8102, 6a585f95, 78b8307e；第二轮复审修复 e93ef568, 5683e530, 9725ddf1
Sync: pending（实现与收尾均仅本地提交；恢复后发布实施、修复、最终独立复审与 Closeout record，再以 completed 关闭并回读）
Updated: 2026-11-02（独立复审通过后，用户要求收尾；本地关闭）

父规格：[42：P0 骨架](42-p0-skeleton.md)。本票沿用其技术栈、领域术语、ADR 与 P0 范围；编号为本地编号。

**本地已关闭。** 用户在收到候选 `27e4a3271d5ef06230189bcea97c3fd9bb5b6f28` 的独立复审通过结论后要求「进行收尾」，据此在本票范围内接受交付并本地关闭。`Status` 保留分诊角色，`State` 表达生命周期；GitHub 尚未创建。历史 TDD 偏差与已披露限制不改写，详见 Closeout record；本票关闭不表示 P0 真实服务门槛通过。

**What to build:** 用户在 durio 中发送一句话，由 Gateway 内的真实 Pi SDK 经宿主模型中继访问测试假上游，看到回复，并能点开已保存的请求原文、响应流和 usage。成功、错误和记录缺口都以实际事实显示，尽早验证 Pi SDK 改写 base URL 的核心接缝。

**Blocked by:** [43：桌面启动与 Gateway 连接](43-desktop-gateway-connection.md)。该票于 2026-11-02 经用户明确接受限定 CRAP 缺口后本地关闭，**前置已满足，本票可开始**；保留依赖边用于追溯。依赖已可用的桌面、Workspace 记录、Gateway 控制通道和宿主核心库。票 43 的 CRAP 接受不扩展到本票；若修改其列明函数，结合真实行为补测试或重构。

## Acceptance criteria

- [x] 一次已接受的 UI 输入由宿主登记一个 Run，建立所需 Session／Task／Turn／AgentInstance 与既有 Project／Workspace 的关联，固定 Pi SDK Provider Binding；Run、ModelRequest、Attempt 独立编号，若返回 Accepted 则以宿主事务提交为边界。界面显示真实运行状态和 Pi 输出，不用模拟 Pi 事件替代 SDK 执行。
- [x] 首先验证固定版本 Pi SDK 的 base URL 指向每 Run 的本机中继。宿主内 Tokio 中继校验 Run token、注入合成上游凭证并转发 Responses 请求；假上游证明实际收到该请求，错误 token 不产生上游发送。记录实际 SDK／adapter 版本及接线路径，原型中继实验不能替代该证据。
- [x] 复用原型 33 的假上游及其启动、端口、请求观察和关闭接缝，补足请求正文捕获与可控故障场景；保留原型历史证据。此票只启用文本回复，不加载用户既有 Pi 扩展或未接入宿主的默认工具，不携入执行卷、Seatbelt、受控出口或 Codex 实验。
- [x] 中继记录最终应用协议请求、响应事件顺序与时间、错误及结束状态；核心库保存来源、元数据和 usage，原始请求／响应进入内容寻址 Blob 库，先保存 Blob 再写引用。用户从 Run 打开详情时通过宿主持久查询读取，能够与假上游捕获的请求对应，不用会话气泡或重建 Prompt 替代实际 payload。
- [x] 宿主持久化及日志之前完成脱敏；合成上游凭证不交给 UI／Gateway，已知秘密不出现在数据库、Blob、日志或 UI 返回数据中。服务商 usage 原值与来源保留，最终／累计事件不重复计量，未返回的字段显示缺失而不是 0。
- [x] 假上游的 HTTP 错误、流中断和未返回 usage 分别呈现实际结果；保留已收到的可用事件与错误体，不补造成功 final。通过宿主持久化接缝注入写失败时，显示记录失败／缺口，停止新的依赖动作，不继续无记录运行。
- [ ] （不适用）若所用 SDK 确实无法改写 base URL，保留失败依据并按父票的 provider stream hooks 备选补充票 11 的版本、入口与采集覆盖清单；凭证归属和 Trace 保证继续成立。不能把 hooks 存在或假上游可访问记成中继路径已通过；必需保证不满足时明确未完成及所需决策。
- [x] 自动行为检查贯通真实 Pi SDK、Gateway、Rust 宿主、中继与假上游，覆盖上述成功、认证、脱敏、缺失和故障行为；手动确认窗口输入、回复和持久 Trace 详情。运行本票适用的格式、类型、编译及行为检查，代码遵守 `ub-mode`。

勾选依据见 Delivery record 的逐项证据（2026-11-02，本机 `tauri dev` 与 `pnpm check`，均用假上游与合成凭证）。第 7 条不适用：Pi SDK 1.4.0 的 base URL 改写已经由宿主中继跑通，未启用 provider stream hooks 备选，票 11 覆盖清单无需补充。勾选不表示用户已验收、GitHub 已同步，也不表示 P0 真实服务门槛或票 45／46 完成。

**更正（2026-11-02，评审修复会话追加；原勾选与上段原文保留）**：独立评审确认，在候选 `a45891f2`（及之前的 `f427e13a`）上第 5 条与第 6 条不成立——上游响应原样进入 Gateway、SSE 事件名／请求路径／配置元数据未脱敏（SP1、SP4、ST1、ST2），SSE 空流记为完成（SP2），中断后已报告的部分 usage 丢失并被称为未返回（SP3）。上述勾选的依据只适用于该候选上已覆盖的场景，不能证明第 5、6 条整体成立。修复及新证据见下方 Review fixes，适用于 `78b8307e`；在独立复审之前，第 5、6 条的勾选只表示已提交修复，不表示复审通过或用户已验收。

## Scope and handoff

本票不发起真实 OpenDesign 调用、不实现 shell 工具或完整模型设置界面；假上游只作为测试配置。票 45 在该链上加入工具往返，票 46 接入用户的实际服务配置并完成五行手动验收。普通存取和当前写失败处理不扩大为耐久性、断电、磁盘损坏、迁移或崩溃恢复验收。

## Delivery record（2026-11-02，本地提交、未推送）

分支 `codex/p0-44-pi-reply-trace`，自 `7d64299e`（含票 43 实现 `19266db1`、P0 规格 `fbe3a2c5`）创建；初始工作区干净。环境：macOS 27.2 arm64、Rust 1.99.1、pnpm 12.16.1、钉住 Node v26.13.0。截图与校验值见[交付材料](../deliveries/44-pi-reply-trace/README.md)。

**提交**：`07ee12d8` 原样复制原型 33 假上游（原型文件不改，保留历史证据）→ `f956947f` 补请求正文捕获、`/__fake/requests` 回读与故障场景（`durio-fake:http-error`／`no-usage`／`stream-cut`／`echo-key`）、`serve.mjs` → `8e73a485` 后端链路 → `4b55374a` 界面 → `95fcc019` ub-mode 质量处理 → `f427e13a` 代码评审修复。

**关键接缝结论**：固定版本 `@earendil-works/pi-coding-agent@1.4.0`（与 `@earendil-works/pi-ai@1.4.0` 同为精确钉住；运行时 `VERSION` 读自其 package.json）可以改写 base URL。接线：Gateway 每 Run 新建 `ModelRuntime`（`InMemoryCredentialStore`、`modelsPath: null`、不刷新目录），`registerProvider('durio-relay', { baseUrl: <每 Run 中继端点>, apiKey: <本 Run 中继 token>, api: 'openai-responses', models: [...] })`；Pi 的 `openai-responses` provider 以 `new OpenAI({ baseURL: model.baseUrl })` 发送。宿主中继端点为 `http://127.0.0.1:<port>/runs/<run-id>/v1`。没有其他 provider 或凭证，Gateway 进程不继承宿主环境，因此不会回落到真实端点。未启用 provider stream hooks 备选。

**实现要点**
- 协议 v2：能力声明为 `AgentProvider { id, sdkPackage, sdkVersion, adapterVersion }`；握手后宿主发 `startRun`／`abortRun`，Gateway 报 `runStarted`／`runOutput`／`runFinished`；Gateway 收帧按阶段校验，宿主收到不合协议的帧即断开且不回显内容。
- Pi adapter：自定义 `ResourceLoader` 不加载扩展、技能、提示模板或 AGENTS.md；`noTools: 'all'`；关闭重试、压缩、缓存预热、安装遥测，transport 固定 SSE。Gateway 子进程 `env_clear`，只给控制变量与 `providers/gateway-home` 作 HOME。
- 核心库迁移 2 新增 session／task／turn／agent_instance／run（固定 Provider Binding）／blob／model_request／attempt；迁移 3 重建 attempt 表加入 `upstreamFailed` 状态与 usage 成对约束。真实数据区实测 v1→v2→v3，票 43 登记的 Workspace 与已有记录保留。一次输入在一个事务内登记五个独立身份，提交后才 Accepted。
- Blob 库按 SHA-256 内容寻址，临时文件＋fsync＋rename；`BlobRef` 只能由成功写入产生，Attempt 只能引用已落盘 Blob。
- 中继（宿主内 Tokio／hyper）：校验每 Run token（错误、跨 Run、未知、已结束一律 401，不发上游、不记 ModelRequest）；先存脱敏请求记录再登记 ModelRequest／Attempt；以宿主持有的上游凭证替换认证头转发；边转发边按序记录 SSE 事件与接收时间；结束后先存响应记录再写结束事实。usage 只取终止事件的一份（中间累计快照不计），未返回为空而非 0；`response.failed`／`incomplete` 记为 `upstreamFailed`。任一记录失败即关闭该 Run 端点，宿主向 Gateway 发 `abortRun`。
- 宿主 Run 状态写入失败、Gateway 断开后的写入失败也走同一缺口路径；界面显示缺口，Run 状态不被补写。
- 脱敏：已知秘密（上游凭证、本 Run token）在写入核心库、Blob、日志与交给 UI 前替换；认证类请求头只留名字；流式输出暂扣可能是秘密前缀的结尾字符。
- 模型服务配置（P0 最小接缝，票 15 环境变量引用）：`DURIO_MODEL_BASE_URL`、`DURIO_MODEL_ID`、`DURIO_MODEL_CREDENTIAL_ENV`（存凭证的变量名）、可选 `DURIO_MODEL_SERVICE`。缺少或不完整时界面显示「不可派发」及原因。
- 界面：发送一句话、Run 列表（运行中显示实时输出，结束后显示核心库输出）、Trace 详情（Binding、逐次模型调用、usage、按需从 Blob 读请求原文与响应事件）。

**逐项验收**（自动＝`pnpm check` 内测试；实机＝本机 `tauri dev`）

| # | 结果 | 证据 |
| --- | --- | --- |
| 1 Run 登记与领域关联 | 通过 | 自动：`an_accepted_input_is_one_run_linked_to_its_own_session_task_turn_and_agent_instance`、未知 Workspace 不受理且不留记录、`an_input_runs_real_pi_through_the_relay…`（返回时 Run 已在核心库）、`model_requests_are_numbered_per_run…`。实机：输入后状态由宿主记录驱动，显示 Pi 真实输出 |
| 2 base URL 指向中继、token 校验、凭证注入 | 通过（假上游） | 自动：真实 Pi→中继→假上游，上游只收到 1 次请求且 Authorization 为合成凭证；`a_relay_token_that_does_not_match_never_reaches_the_upstream`（真实 Pi 拿错 token：401、上游 0 请求、无 ModelRequest）；中继层错误／跨 Run／未知／已结束 token 均 401。版本与接线见上 |
| 3 复用原型 33 假上游 | 通过 | 原型文件未改动（`07ee12d8` 逐字复制后再扩展）；夹具 8 项测试；只启用文本回复，未携入执行卷、Seatbelt、受控出口或 Codex |
| 4 请求／响应／usage 记录与持久查询 | 通过 | 自动：存储的请求正文与假上游捕获逐字节相同；事件按序、序号连续、时间单调，可还原 Provider 收到的字节流；详情经 `run_detail`／`attempt_records` 读核心库与 Blob。实机：两次核对持久请求正文＝假上游捕获正文 |
| 5 脱敏与 usage 语义 | 通过 | 自动：上游错误体回显凭证、输入含凭证与 token 时，核心库（含 WAL）、Blob、错误摘要、UI 数据均无明文；Gateway 日志无凭证；输出与失败说明脱敏；usage 取最终值 5/3/8 而非与中间快照相加；未返回为 None。实机：数据区 `grep` 无合成凭证 |
| 6 故障与记录失败 | 通过 | 自动（真实 Pi）：HTTP 500→`httpError`＋错误体可查；断流→`streamInterrupted`、保留已收事件与部分输出；无 usage→完成但 usage 为空；Blob 库不可写→请求不发上游、显示缺口；核心库拒写 Attempt 结束事实→显示缺口、端点关闭；拒写 Run 状态→显示缺口并发 `abortRun`；Gateway 中途消失→Run 失败于 Gateway 阶段。实机：断流场景显示与持久记录一致 |
| 7 hooks 备选 | 不适用 | base URL 路径已跑通 |
| 8 自动贯通与手动确认 | 通过 | `pnpm check` 退出码 0：宿主 74、平台 7、协议 3、UI 19、Gateway 11、夹具 8，共 122 项；宿主套件连跑 3 次稳定。实机两轮：窗口输入、回复、持久 Trace 详情；⌘Q 后 Gateway 以 SIGTERM 收束、无残留进程与 socket |

**ub-mode 质量工具**
- crapper：本票新增或修改的非测试函数均 < 10。本票修改了票 43 已接受缺口中的 `setup`，已重构为 6（取得数据区与启动移入有测试的 `Host::launch`）。票 43 已接受且本票未改动的 `forward_status`、`on_run_event`（12）、`WorkspacePanel`（20）、`GatewayPanel`（12）维持原状，仍未达标。测试函数自身覆盖率显示 0%，不计入。工具对 Rust 把每个 `?` 计为分支，行映射因此按列分组拆分。
- dryer：无 ≥0.8 重复候选。
- mutator：Rust 首轮 53/54、评审修复后改动文件 40/40；Gateway TS 55/55；UI 首轮 42/42、修复后 45/45；夹具 24/25。未杀死 2 个：`host.rs` 第二实例退出码 `1→0`（该分支结束进程，进程内测试无法执行，未杀死；票 43 实机曾验证退出码 1，本票未重测）；夹具 `?? → ||` 判为等价（`SCENARIOS.find` 只返回非空名称或 undefined）。
- 测试先行偏差：Blob 库、脱敏器、中继与 RunManager 的实现先于其测试写成；随后用 10 处定向变异（去 token 校验、记录失败仍转发、取中间 usage、去正文脱敏、写失败不记缺口、不发 abortRun、端点不关、忽略断开、输出与失败说明不脱敏等）确认测试能拦截，发现并补上了输出脱敏测试。其余单元按先红后绿进行。

**代码评审（Standards／Spec 两路独立子代理，基线 `7d64299e`）与处理**
- 已修复：派发前提在两处重复判断（改为唯一 `route`）；`now_millis` 与加锁包装重复；`Usage` 可表示非法组合（改为 `Option<ReportedUsage>`＋schema 约束）；宿主侧状态写失败只打日志（改为缺口＋停止）；`response.failed` 记为完成；usage 来源文案写死；缺发送时间时时间轴从 0 算起；损坏记录被当作缺失；`run_identity` 名不副实；「Pi 会话」措辞。
- 保留并如实披露：① `RunManager` 内 `#[cfg(test)]` 的错误 token 测试接缝（用于让真实 Pi 拿到错误 token；生产构建不含）；② 协议名与错误类型仍为字符串；③ 每个 HTTP 请求记为一条 ModelRequest＋第 1 个 Attempt——Pi 重试已关闭，SDK 内部重试与逻辑调用的对应关系尚未实现，启用重试前须补；④ 缺口仅在内存（缺口本身也写不进核心库）时，应用重启后丢失。

**需要用户确认的事项**
1. 环境变量模型服务配置（`DURIO_MODEL_*`）是否接受为 P0 最小接缝。它可以指向任意上游，凭证不限定为合成凭证；评审认为接近票 46 的范围。本票只用它连接假上游。
2. 上述披露项 ①–④ 是否接受，或留给后续票处理。

**与上游决议的差异**
- 一次输入新建 Session／Task／Turn／AgentInstance，没有会话续接；Pi 的 SessionManager 为内存态，不写 Provider 私有区。
- 应用退出时仍处于运行中的 Run，下次启动不会被核对（崩溃恢复不在范围）。
- 宿主 HTTP 客户端未启用 TLS（`reqwest` 无 TLS 特性）；票 46 连接 HTTPS 的 OpenDesign 前需补。
- P0 阶段清单的结果表未写入：模型中继等门槛要求真实 OpenDesign 调用与 shell 工具，由票 45／46 完成后统一记录。假上游通过不代表 P0 门槛通过。

## Review fixes（2026-11-02，独立评审 SP1–SP4、ST1–ST2；本地提交、未推送）

提交：`c7126774`（R1）→ `caeb94a0`（R2）→ `ec8d8102`（R3）→ `6a585f95`（补测试、修夹具竞态）→ `78b8307e`（代码评审处理）。最终候选 `78b8307e`。

**交接与起点**：原执行 agent 因上下文窗口占满退出，由新的 Claude Code 本地会话按 `implement`＋`ub-mode` 接手。开始时核对：分支 `codex/p0-44-pi-reply-trace`，HEAD＝已评审候选 `a45891f2cded7e5a358cf97a5d2d9362c38a5849`，工作区干净、无 stash，没有未知工作；票 44 实现起点仍为 `7d64299e`。旧候选的结论没有直接套用到新代码，下文证据均在本轮提交上取得。

**用户已接受的五项取舍**（2026-11-02 明确接受；不豁免下列缺陷，也不等于用户接受票 44 的最终交付）
1. `DURIO_MODEL_*` 环境变量配置接受为 P0 最小接缝；配置元数据仍须脱敏。真实服务配置与验收属于票 46。
2. `RunManager` 内 `#[cfg(test)]` 的错 token 接缝保留，用于真实 Pi 认证验收；生产构建不含。
3. 协议名与错误类型字符串暂时保留，本轮不全面枚举化。
4. 重试关闭时，一个 HTTP 请求对应一条 ModelRequest 与 Attempt 1 可以接受；启用重试前必须补逻辑调用关联。本轮不启用重试。
5. 核心库连缺口也无法写入时，接受在当前进程内显示缺口并停止 Run；重启恢复留后续。

Delivery record「需要用户确认的事项」1、2 由上述取舍答复；该节原文保留为当时的事实。

**修复组与评审编号映射**

| 修复组 | 评审编号 | 缺陷（触发条件） |
| --- | --- | --- |
| R1 已知秘密的完整边界 | SP1、SP4、ST1、ST2 | SP1：上游响应原样流给 Gateway，`echo-key` 把 Authorization 放进错误体时 Pi 先收到明文，宿主事后只脱敏失败说明。SP4：SSE 事件名原样保存，只有 data 脱敏。ST1：模型服务名称、模型 ID、base URL 原样进入 UI、ProviderBinding 与核心库。ST2：请求路径与查询串原样进入 Trace，SSE 事件名同样遗漏（与 SP4 部分重叠） |
| R2 SSE 中断判定 | SP2 | 「无事件且无传输错误」被当作完整的非流式响应：HTTP 200 SSE 空流、只有注释或半帧后正常 EOF 都记为 Completed；任何 200 非 SSE 正文也算成功 |
| R3 部分 usage | SP3 | 只取终止事件的 usage；`stream-cut` 已报告 `response.in_progress` 5/1/6，中断后 Attempt 无 usage，界面称「服务商未返回 usage」 |

**勘误（2026-11-02，第二轮复审修复会话）**：本表 R1 行原把 SP4 与 ST1 的缺陷说明对调（原写「ST1：SSE 事件名…」「SP4：模型服务名称…」）。按原始评审编号，SP4 是 SSE event 字段绕过脱敏，ST1 是模型配置元数据绕过脱敏，ST2 是 Trace path／query 与 SSE event 遗漏（与 SP4 部分重叠），上表已按此更正。评审编号本身、修复内容与各提交证据不变；R1 修复覆盖这四项的结论不受影响。

**R1 已知秘密的边界（SP1、SP4、ST1、ST2）**
- 修复（`c7126774`，`78b8307e` 补头名与媒体类型）：脱敏器新增字节级替换与 `StreamRedactor`——末尾可能是秘密前缀的字节暂扣到下一块，跨传输块的凭证就地替换，其余字节（含被切开的 UTF-8 字符）不变；`redact`／`redact_streaming` 复用同一替换。中继把上游响应头值与正文先经「仅上游凭证」脱敏器再交给 Gateway（Gateway 仍持有本 Run token，认证不变）；名字含凭证的响应头不转发（头名放不下替换标记）。记录器收到的就是 Gateway 收到的字节，并按「凭证＋本 Run token」整块脱敏 SSE 块（事件名、data 及其他字段）；请求路径与查询串在请求记录和 Attempt 行中脱敏、转发时原样；记录的头名脱敏；拒绝请求的日志行里 run id 脱敏。模型服务把实际发送用的 base URL、模型 ID 与脱敏后的 `ModelServiceView`（就绪状态、ProviderBinding、核心库）分开；含凭证的模型 ID 在配置边界拒绝，因为模型 ID 会交给 Gateway（见「待用户裁定」）。
- RED→GREEN：夹具新增 `echo-key-stream`（头值、头名、事件名、在凭证中间分两次写出的回复）先红后绿；脱敏器先用「逐块独立脱敏」探针跑出 RED（切开的字符被损坏、前缀外泄）；中继层 Provider 接收侧测试 RED 于响应头与错误体回显凭证、事件名明文落盘、（复审后）头名含凭证；真实 Pi 端到端测试截取 **Gateway 发来的原始帧（宿主脱敏之前）**，RED 于帧中含凭证；模型服务视图与模型 ID 拒绝 RED。修复后全部 GREEN，并核对：上游仍收到宿主凭证（`authOk`）、按配置的原始地址发送、正常 Pi 回复与请求记录逐字节对应不变。
- 覆盖面：数据目录全文件扫描（核心库、WAL、Blob、`gateway.log`）、`run_detail`／`attempt_records`／`runs`／就绪状态的序列化结果、Gateway 原始帧均无合成凭证；上游不可达时 reqwest 错误带出的含凭证地址也已脱敏（`6a585f95` 补测试）。

**R2 SSE 中断判定（SP2）**
- 修复（`caeb94a0`，`78b8307e` 补大小写）：按实际响应类型分流——`text/event-stream`（大小写不敏感、忽略参数）只认终止事件；没有终止事件即为中断，保留已收事件与未成帧残余，不补造 final。非流式正文必须是完整的 Responses 结果：`status` 为 `completed` 才算完成，`failed`／`incomplete` 为上游失败，空、非 JSON、无 status 或截断为中断，正文中途的传输错误为「响应正文中断」。completed／failed／incomplete 的判定只在 `ending()` 一处。未新增 Attempt 状态，无需迁移。
- RED→GREEN：`sse-empty`（仅注释后正常 EOF）RED 为 Completed；200 非流式空正文 RED 为 Completed。GREEN 覆盖首帧前 EOF、部分事件＋半帧后正常 EOF（事件与残余保留）、合法非流式完成、`incomplete`、截断／非 JSON／无 status 正文、`response.failed`、上游不可达。

**R3 部分 usage（SP3）**
- 修复（`ec8d8102`）：`AttemptView.usage` 改为 `AttemptUsage { finalReport, snapshot }`。最终报告（终止事件或完整正文）与累计快照是同一测量的不同版本，不相加；快照按收到顺序逐字段合并（后到覆盖先到，缺字段保留先前值），`raw` 保留每次报告的 `{source, usage}`。中断时快照保留为部分值、最终为空，状态不因 usage 改变。迁移 4 只 `ADD COLUMN` 快照列（原值／来源与计数成对 CHECK），已有行的 usage 列仍是最终报告、快照为空（不从 Blob 回填）。界面：字段优先显示最终值；最终报告缺该字段时显示快照值并标「（部分）」；都没有为「未返回」；零值显示 0；无最终报告时标题为「最终用量未知 · 已知部分值来自累计快照 …」。
- RED→GREEN：先做保持行为不变的形状改动（快照恒为 None，80/80），再写回归：中继 ok／stream-cut 快照、逐字段合并单元、真实 Pi stream-cut、UI 三项与 `tsc` 均 RED，修复后 GREEN。存储往返与 v3→v4 升级是形状改动后补写的固定测试，首次即通过，如实标注。

**质量工具与检查（本轮修改范围）**
- `pnpm check`：在 `78b8307e` 上退出码 0——宿主 83、平台 7、协议 3、UI 21、Gateway 11、夹具 11，共 136 项（旧候选为 122 项）。`6a585f95` 上也跑过一次，同样通过。
- crapper：本轮改动文件内非测试函数均 < 10（最高 `usageRows` 9、`attempt_row`／`model_requests` 9）；复审后改动的函数 ≤ 6。dryer（阈值 0.8）：无候选。
- mutator（只针对本轮改动行）：`runView.ts` 8/8；夹具首轮 10/16，补严格事件序列断言后 16/16；Rust `relay` 4/4、`redact` 10/10、`store/runs` 15/15、`run_manager` 4/4、复审改动行 6/6；`model_service` 改动行无可变异点。`relay.rs:280` 的 `sse false→true` 实为等价变异（无状态码时先返回不可达），mutator 报「杀死」是负载下的偶发失败；据此查出并修复两个早已存在的测试夹具竞态（`6a585f95`）：假 Gateway 的 `s.once('data')` 会把与握手确认同块到达的 `startRun` 丢掉，以及中止早于探针写入。修复后 4 进程并发 × 3 轮全部通过。`store/runs.rs:512`（`parse_enum` 损坏枚举分支，本轮未改，CHECK 约束下不可达）仍未覆盖。
- 未达标或未处理：票 43 的 `gateway::the_log_writer_finishes_once_both_streams_close` 在 4 进程并发负载下超出其 2 秒等待（单独运行与 `pnpm check` 中通过），本轮未改票 43 代码，压测时跳过该项。票 43 已接受的 CRAP 缺口本轮未触及。

**实机（`tauri dev`，假上游＋合成凭证 `sk-synthetic-tauri-dev-key-44r`，服务名称里也放了该值）**：在 `6a585f95` 上运行；`78b8307e` 只改了媒体类型大小写、头名与判定合并，由自动测试（含真实 Pi）覆盖，未重新实机观察。
- 启动时本机数据区由 v3 迁移到 v4（迁移前已备份到会话临时目录），票 44 早先的 2 个 Run 与 Attempt 保留。就绪行与 Trace 的模型服务显示 `fake-upstream (test) [REDACTED]`。
- Run `01a198e5-cef5-72c8-8dda-eda87e3d4b01`（`stream-cut`）：失败 · 模型调用；Attempt 1 响应流中断、HTTP 200；usage「最终用量未知 · 已知部分值来自累计快照 response.in_progress」，输入 5（部分）、输出 1（部分）、合计 6（部分），缓存与推理「未返回」。截图 44-05。
- Run `01a198e6-b0b4-739d-bdcd-b58835c07d4a`（`echo-key-stream`）：已完成，回复 `echo Bearer [REDACTED]`；最终 usage 5/0/3/0/8（零值显示 0）；持久记录中事件 #2 名为 `synthetic.echo Bearer [REDACTED]`，增量事件跨块于 +33ms 到达。截图 44-06。
- Run `01a198e7-af93-71d0-9f79-d449cb25c784`（`sse-empty`）：失败 · 模型调用，Pi 报 stream ended before a terminal response event；Attempt 1 响应流中断、HTTP 200，「响应流在终止事件之前结束」，usage 未返回。截图 44-07。
- 核心库查询与界面一致（stream-cut 快照 5/1/6、最终为空；echo 最终 5/3/8）；对整个数据区（核心库、WAL、Blob、日志）`grep` 合成凭证无匹配。⌘Q 后 Gateway 以 SIGTERM 收束，无残留进程与 socket。

**代码评审（Standards／Spec 两路独立子代理，基线 `a45891f2`）**
- 已处理（`78b8307e`）：SSE 媒体类型区分大小写（R2 之后它决定分类结果）；头名未脱敏；completed／failed／incomplete 判定写了两处；存储参数命名 `f`／`s`。
- 判断项，未改（理由）：usage 五个计数的顺序在存储列、中继、界面各写一份——层次不同，各自对应列序、服务商字段路径与展示标签，合并会引入跨层耦合；`ReportedUsage.raw` 在最终报告里是对象、在快照里是数组——协议注释已写明，改成两种类型会扩大协议改动；`sse` 布尔参数；凭证变量名也过脱敏器——满足「配置元数据仍须脱敏」，代价可忽略；记录器对已去掉凭证的字节再次整块脱敏——为了同时去掉本 Run token。
- 评审确认：上游凭证进入 Gateway 前的替换、记录字段覆盖、发送与展示分开、类型判定、快照不相加、迁移只追加列、测试覆盖面均符合要求。

**待用户裁定（超出原始修复要求，单独列出）**——已裁定：用户决定保留拒绝，见下方 Review fixes round 2「决定」；本条移出待裁定清单，原文保留为当时的事实。
- 含上游凭证值的模型 ID 在配置时拒绝（不可派发并说明原因，不显示值）。理由：模型 ID 必须原样交给 Gateway／Pi 才能发送，又不能把凭证交给 Gateway，二者不能同时满足。**推荐保留**；选择「不做」则恢复接受此类配置，但届时 Gateway 会收到凭证，需另定处理方式。

**剩余限制**
- 已知秘密按原文匹配；经过百分号编码等变换的凭证不承诺识别（票 08／11：未知内嵌秘密扫描不承诺零漏检）。
- 迁移前已有 Attempt 的快照列为空，不从 Blob 回填。非流式的不完整正文在界面上也标为「响应流中断」，具体原因见错误摘要。
- 真实服务配置与验收、TLS、重试、崩溃恢复仍不在本票；假上游通过不代表 P0 真实服务门槛通过。

**TDD 历史偏差（保留）**：Delivery record 披露的 Blob 库、脱敏器、中继与 RunManager「先实现后补测试」仍然成立。本轮的 RED→GREEN 只适用于本轮新增行为，不改写那段历史；本轮补的变异检查也不是对当时测试先行的追认。

**对旧验收结论的更正**：Delivery record 逐项表中第 5 行（脱敏与 usage 语义）与第 6 行（故障与记录失败）的「通过」，以及「七项验收通过」的说法，取自 2026-11-02 在 `f427e13a`／`a45891f2` 上的自动与实机证据，只对当时覆盖的场景成立；评审已证明 SP1–SP4、ST1–ST2 在该候选上存在。原日期、提交、截图 44-01～44-04 与原文保留不改。本节修复后的结论适用于 `78b8307e`，仍待独立复审；票 44 保持开放，不表示用户已验收，也不表示 P0 真实服务门槛或票 45／46 完成。

## Review fixes round 2（2026-11-02，独立复审 SP-R1／ST-R1、SP-R2；本地提交、未推送）

提交：`e93ef568`（F1）→ `5683e530`（F2）→ `9725ddf1`（补足 F2 判定的区分用例）。代码最终候选 `9725ddf1`；随后只有记录提交。

**交接与起点**：新的 Claude Code 本地会话按 `implement`＋`ub-mode` 接手，不恢复原会话上下文。开始时核对：分支 `codex/p0-44-pi-reply-trace`，HEAD＝已评审候选 `2b06373699f9fee22ae0971888cc43e7e8690c49`，工作区干净，没有未知工作。只用假上游与合成凭证，未读取真实凭证，未调用真实模型。

**修复与复审编号映射**

| 修复 | 复审编号 | 优先级 | 来源 |
| --- | --- | --- | --- |
| F1 拒绝配置的原因泄露凭证 | SP-R1／ST-R1（同一缺陷，只修一份） | P2 | R1 的剩余问题 |
| F2 非流式完成判定过宽 | SP-R2 | P2 | R2 的剩余问题 |

**F1：拒绝原因不再带出凭证（`e93ef568`）**
- 触发：合成配置 `DURIO_MODEL_BASE_URL=http://127.0.0.1:9/v1`、`DURIO_MODEL_CREDENTIAL_ENV=KEY_SYNTHETIC_SECRET`、`KEY_SYNTHETIC_SECRET=SYNTHETIC_SECRET`、`DURIO_MODEL_ID=model-SYNTHETIC_SECRET`。
- 实际：配置被拒绝，但拒绝原因先于脱敏器创建就插入了凭证变量名，原文为「模型 ID 含有 KEY_SYNTHETIC_SECRET 的凭证值…」；该原因经 `RunManager::route` 进入 `readiness.blocked` 与 `start_run` 的错误，交给 UI。期望：仍然拒绝，返回 UI 的数据不含已解析凭证。
- 修复：`ModelService::new` 先建脱敏器，拒绝原因与 `credential_source` 一样经它替换（沿用已有惯例：变量名照常显示，只有其中的凭证值换成 `[REDACTED]`）。拒绝策略、模型 ID 原样发送的约束都不变。
- RED→GREEN：先写两条回归并观察 RED——`model_service` 单元（复审合成配置下的拒绝原因）以及 RunManager 端到端（真实 Gateway；`readiness()` 序列化结果与 `start_run` 错误），两者都失败于原因里带有 `SYNTHETIC_SECRET`，序列化结果为 `{"blocked":"模型服务配置无效：模型 ID 含有 KEY_SYNTHETIC_SECRET 的凭证值；…","modelService":null}`。修复后两条都 GREEN，并核对：仍不可派发（有原因，`start_run` 被拒），没有登记任何 Run，假上游收到 0 个请求。

**F2：只有 2xx 加上 Responses 结果对象才算完成（`5683e530`、`9725ddf1`）**
- 触发与实际：中继判定 HTTP 只排除了 ≥400，非流式正文只看 `status`。HTTP 200 `{"status":"completed"}`、HTTP 200 `{"object":"batch","status":"completed"}`、HTTP 302 `{"id":"resp_synthetic","object":"response","status":"completed","output":[]}` 都被记为 Completed。期望：成功完成同时要求成功的 HTTP 状态与 Responses 必要结构；其他对象与非成功状态不记为完成，保留收到的正文与实际状态。
- 修复（最小验证，不引入 schema 框架）：非 2xx 一律按 `HttpError` 记录（含 3xx），正文摘录照常进入错误摘要；非流式正文必须是 `object` 为 `response`、带 `output` 数组的对象，才看其 `status`，否则仍是「响应正文不是完整的 Responses 结果」（`StreamInterrupted`）。SSE 分支的判定不变，只是同样先过 2xx 检查。协议注释同步写明 `Completed` 要求 2xx、`HttpError` 指非 2xx；生成的 TS 协议无变化。
- RED→GREEN：在既有分类测试中加入三个反例。第一次运行 RED 于 `{"status":"completed"}` 被判 Completed（batch 反例在同一循环中）；先收紧正文结构，再运行 RED 于 302 被判 Completed（非流式与带 `response.completed` 事件的 SSE 两种）；改为要求 2xx 后 GREEN。同步修正两个把过简伪响应当作成功 Responses 结果的既有夹具（`completed` 与 `incomplete` 正文补上 `id`／`object`／`output`）。
- 变异复核与补测（`9725ddf1`）：mutator 报告 `&& → ||`（`object` 与 `output` 二者择一）已杀死，手工施加该变异后中继 14 项仍全部通过，可见这是负载下的误报，实为存活。补两个完成正文：带 `output` 的其他协议对象、缺 `output` 的 response 对象。手工施加该变异后 RED 于 `{"object":"batch","status":"completed","output":[]}` 被判 Completed，撤销后 GREEN。这是在实现正确之后补的区分用例，不是行为上的先红后绿。
- 保持不变（由中继 14 项与 `pnpm check` 覆盖）：正常非流式完成及其 usage、`failed`／`incomplete`、HTTP 500、不可达、SSE 空流／注释／半帧中断、部分 usage 快照与最终报告（R3）。

**决定（用户已确定，本轮记录）**：含已解析上游凭证的模型 ID 继续在配置边界拒绝。模型 ID 必须原样交给 Gateway，不能为了接受这类配置而泄露凭证或暗中改写模型 ID；本轮只修拒绝原因。该项从 Review fixes「待用户裁定」移出，原文保留。用户已确定的其余取舍（`DURIO_MODEL_*` 接缝、`#[cfg(test)]` 错 token 接缝、协议名与错误类型字符串、关闭重试时一请求一 Attempt、缺口仅存于进程内）沿用，不再询问。

**检查与证据适用范围**
- `pnpm check`：在 `5683e530` 与 `9725ddf1` 上都是退出码 0——宿主 84、平台 7、协议 3、UI 21、Gateway 11、夹具 11，共 137 项（`78b8307e` 上为 136 项，新增的是 F1 的 RunManager 端到端测试）。`rustfmt`、`clippy -D warnings`、协议生成检查都包含在内。
- crapper（`model_service.rs`、`relay.rs`）：改动函数 `classify_whole` 7、`classify` 3、`ModelService::new` 2，覆盖率均 100%，都 < 10。dryer（阈值 0.8，宿主与协议 Rust 源码）：无候选。
- mutator（`relay.rs` 改动行 549、584，用中继测试判定）：3/3 杀死；其中 `&& → ||` 的杀死经手工复核是误报，补测后才真实杀死（见上）。另两个变异（去掉 `!`、`== → !=`）会使正常 200 完成用例失败，属于真实杀死。`model_service.rs` 改动行没有变异点；去掉拒绝原因的脱敏就是修复前的代码，F1 的 RED 已覆盖该情形。
- 代码评审：implement 流程内做了一次本地 Standards／Spec 双轴审查（小改动，单次本地审查，**不是独立复审**）。没有发现缺陷。可选项：测试夹具直接写环境变量名字面量，没用 `ENV_*` 常量——为逐字复现复审配置而保留。
- 复用的旧证据：`78b8307e` 上的 136 项与 `6a585f95` 上的三张实机截图（44-05～44-07）只证明当时的候选，不作为本轮修复的验证结果。
- 未运行：`tauri dev` 实机与截图。本轮没有界面布局改动；F1 只改变拒绝路径的文字，既有截图没有覆盖该路径；F2 的非流式路径不会被真实 Pi 走到（transport 固定 SSE），SSE 2xx 的结论不变。因此既有实机结论不受影响，改由上述自动测试（含真实 Pi 端到端）覆盖。也没做 4 进程并发压测：本轮新增的分类测试是纯函数，RunManager 测试已在 `pnpm check` 中通过，没有新增依赖计时的断言。

**剩余限制**
- reqwest 默认跟随带 `Location` 的 3xx，此时以最终响应的状态为准；只有没被跟随的 3xx 会记为 `HttpError`。重定向策略不在本票。
- 结构校验只到 `object`／`output`／`status` 这一最小层级，不做完整 Responses schema 校验；SSE 终止事件仍按事件类型判定（R2 已闭合的设计，本轮未改）。2xx 但正文不是 Responses 结果时（如 204），界面同样标为「响应流中断」，具体原因见错误摘要。
- 上一节列出的剩余限制、TDD 历史偏差（Blob 库、脱敏器、中继与 RunManager 先实现后补测试）及上一轮「首次即通过」的披露仍然成立，本轮的 RED 只适用于 F1／F2。票 43 未改动的 CRAP 缺口与负载计时测试本轮未触及。

本节结论适用于 `9725ddf1`，待独立复审。票 44 保持开放，不表示用户已验收，也不表示 P0 真实服务门槛或票 45／46 完成。

## Closeout record（2026-11-02，本地接受与关闭）

**授权与候选**：用户在最终独立复审通过后回复「进行收尾」。接受绑定 `27e4a3271d5ef06230189bcea97c3fd9bb5b6f28`；产品代码最终提交为 `9725ddf1`，`27e4a327` 仅增加交付记录。本次收尾追加文档与证据归档提交，不修改产品代码、测试或既有截图；沿用允许本地提交、禁止推送／合并／发布／写 GitHub 的授权边界。

**最终独立复审**：Standards 与 Spec 分别由两个全新上下文 reviewer 对固定范围 `2b06373699f9fee22ae0971888cc43e7e8690c49 → 27e4a3271d5ef06230189bcea97c3fd9bb5b6f28` 审阅，均为 0 项当前缺陷、0 项可选建议，无剩余阻塞。F1（SP-R1／ST-R1）拒绝原因脱敏、F2（SP-R2）HTTP 与最小 Responses 结构判定，以及 SP4／ST1 编号勘误均闭合。R3 沿用前轮已闭合结论；未受本轮改动影响。详见[最终复审归档](../deliveries/44-pi-reply-trace/review-final.md)。

**验证与证据**：收尾前核对 103 个冻结文件与候选清单一致。复用并核对 `9725ddf1` 上 `pnpm check` 的原始输出：宿主 84、平台 7、协议 3、UI 21、Gateway 11、夹具 11，共 137 项通过；F1／F2 原始 RED 与质量工具输出按原字节归档。实机证据仍绑定原截图候选：44-01／02 为 `4b55374a`，44-03／04 为 `f427e13a`，44-05～07 为 `6a585f95`。本轮不重跑产品检查或实机，不用旧截图冒充最终 SHA 的新实机观察。[候选清单](../deliveries/44-pi-reply-trace/reviewed-candidate.json)与[归档回执](../deliveries/44-pi-reply-trace/artifact-receipt.json)记录身份、来源和校验值。

归档检查：两份原始 `checks/pnpm-check.txt` 与 `checks/pnpm-check-final.txt` 自带末尾空行，完整暂存差异的 `git diff --check` 报告这两处 `new blank line at EOF`。为保持原始输出字节与哈希，不清理日志；只排除这两份原始输出后的暂存空白检查通过，其余文档与元数据没有空白错误。归档哈希、源日志逐字节一致性、新增本地链接和修改范围检查通过。

**接受范围与保留项**：已接受的五项取舍及含凭证模型 ID 的拒绝策略继续适用。旧实现先于测试的 TDD 偏差、后补用例首次即通过、变异工具误报与后续补测，均保留原事实；本次关闭不追认历史过程为完全符合 `ub-mode`，不修改全局规范。自动跟随带 Location 的重定向、最小 Responses 结构校验、已披露的原文秘密匹配范围、旧数据不回填 usage 快照等限制继续保留。未进行真实模型调用；TLS、重试映射、崩溃恢复及 P0 真实服务验收仍按后续范围处理。

**状态与后续**：本地记为 `State: closed`、`Resolution: completed`，清除当前负责人。票 45 的前置已满足，保留 `Blocked by: 44` 依赖边；票 45 未认领、未实施，票 46 仍等待票 45。父票 42 与 P0 阶段验收表不变。GitHub 仍为 `not-created`、`Sync: pending`；恢复后另按同步清单发布并回读，不把本地关闭写成远端已关闭。

## Comments

- 2026-11-01：用户确认四票拆分后通过 `to-tickets` 发布。规格就绪，须先完成票 43；未认领、未实施，GitHub 待同步。
- 2026-11-02：票 43 已按用户明确的限定接受本地关闭，本票前置已满足。保持 `ready-for-agent`、未认领、未实施；未删除依赖边或启动实现。
- 2026-11-02：Claude Code 本地会话按 `implement`＋`ub-mode` 实施，见 Delivery record。从 `7d64299e` 建分支 `codex/p0-44-pi-reply-trace`，本地提交 6 个代码提交与 1 个记录提交；未推送、合并、发布或写 GitHub。七项验收通过（第 7 项不适用），待用户验收；环境变量模型配置与 4 项披露待用户确认。父票 42 与票 43 记录未改。
- 2026-11-02：原执行会话因上下文占满退出，另一 Claude Code 本地会话按 `implement`＋`ub-mode` 接手独立评审（SP1–SP4、ST1–ST2）修复，见 Review fixes。本地提交 `c7126774`、`caeb94a0`、`ec8d8102`、`6a585f95`、`78b8307e` 及记录提交；五项取舍按用户已接受记录。未推送、合并、发布或写 GitHub，未调用真实模型；票 44 保持开放，待独立复审，含凭证模型 ID 的拒绝待用户裁定。
- 2026-11-02：新的 Claude Code 本地会话按 `implement`＋`ub-mode` 接手第二轮独立复审修复（F1＝SP-R1／ST-R1，F2＝SP-R2），见 Review fixes round 2。本地提交 `e93ef568`、`5683e530`、`9725ddf1` 及记录提交；更正了 Review fixes 映射表中 SP4／ST1 的对调；含凭证模型 ID 的拒绝已按用户决定保留，移出待裁定。未推送、合并、发布或写 GitHub，未调用真实模型；票 44 保持开放，待独立复审，票 45／46 未开始。
- 2026-11-02：最终候选 `27e4a327` 的独立 Standards／Spec 复审均为 0 项当前发现，F1／F2 与编号勘误闭合。用户随后要求「进行收尾」，本地接受并关闭票 44，归档复审、候选与原始检查输出；历史偏差和限制保留。票 45 前置已满足但未启动；未推送、合并、发布或写 GitHub。
