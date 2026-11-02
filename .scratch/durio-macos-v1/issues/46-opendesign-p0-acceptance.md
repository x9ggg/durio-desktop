# 46：接通 OpenDesign，完成 P0 真实闭环

ID: 46
Type: task
Status: ready-for-agent
State: closed
Resolution: completed（本票范围内接受交付；已披露限制及最初 RED 原始输出未归档的事实保留）
Assignee: none
Blocked by: 45
Parent: 42
Stage: P0
GitHub: none
GitHub last known: not-created
Sync: pending（实现、验收与收尾均仅本地提交；恢复后发布 Delivery record、P0 结果、独立复审与 Closeout record，再以 completed 关闭并回读）
Updated: 2026-11-03（独立复审通过，两个 P3 记录问题已修正；用户接受并本地关闭）

父规格：[42：P0 骨架](42-p0-skeleton.md)。本票沿用其技术栈、领域术语、ADR 与 P0 范围；编号为本地编号。

**本地已关闭。** 用户在收到候选 `47b4ab38de402aa04f60cc4537cc29ad7d339286`（产品代码 `076de9171cdb8e6b2ddc846b248a26f0079d59e5`）的独立复审结论后，同意修正两处非阻塞 P3 记录并要求「可以，帮我收尾吧」。据此在本票范围内接受交付并本地关闭。`Status` 保留分诊角色，`State` 表达生命周期；下方历轮「待复审／待验收」保留当时状态，最新结论见 Closeout record。父票 42 保持开放，GitHub 尚未创建；本次接受只覆盖所记录模型、Pi SDK 与 P0 真实闭环。

**What to build:** 用户配置实际 OpenDesign Responses 服务、模型和宿主凭证引用后，在 durio 发一句话，看到 Pi 执行一条命令并继续回复，再点开该次运行的真实请求原文。交付实际服务接线和 P0 五行手动验收记录。

**Blocked by:** [45：Pi 执行宿主命令并根据结果继续回复](45-host-shell-tool-roundtrip.md)。票 45 于 2026-11-02 在最终独立复审通过后按用户收尾指示本地关闭，**前置已满足**；保留依赖边用于追溯。本票已实施并完成 2026-11-03 的一次真实 OpenDesign 桌面 Run，独立复审后按用户指示本地接受关闭，负责人已清除；具体实现、验收与接受范围见 Delivery record 和 Closeout record。其传递前置已包含桌面、Pi、中继、持久化和失败处理；无须额外依赖 P2 Git 讨论或 GitHub 恢复。

## Acceptance criteria

- [x] 提供本闭环所需的显式服务端点、协议、model ID 和凭证来源配置；普通配置只保存非秘密值与引用，宿主解析用户指定的受控来源。可采用父票允许的指定环境变量引用，不扫描其他应用凭证或任意项目文件；缺失、无效或不可访问时明确报告，不暗换服务、账号或模型。
- [x] 将票 44／45 的测试上游替换为实际 OpenDesign Responses，沿用同一 Pi SDK、宿主中继、工具执行、存储和 UI 查询路径。真实凭证仅由宿主处理并在上游发送时注入，不传入 UI、Gateway、监督器或工具环境，也不写入普通配置、日志和 Trace；测试配置仍可用于确定性检查。
- [x] 在用户已授权的实际服务、模型和凭证来源下，手动从桌面发出一条要求无破坏性 shell 命令的输入，完成一次“输入→Pi 工具请求→宿主执行→结果回传→Pi 回复”的真实运行。工具往返可包含多次 ModelRequest，不把“真实调用一次”解释为只能发送一次 HTTP 请求。
- [x] 从这次 Run 打开各次已落库 Trace，能核对脱敏实际请求、响应流、usage、ToolCall 与调用来源。明确证明 Pi SDK 改写 base URL 后经过本机中继；若使用父票已定 hooks 备选，记录实际覆盖与差异，不能将未跑通的中继路径记为通过。
- [x] 在既有 P0 阶段清单中逐行记录 Tauri 壳、Pi SDK 控制侧、模型中继、Trace、宿主工具执行五个门槛的手动结果，附日期、构建、实际版本／配置、Run／请求关联和可核查证据。结果只取通过／失败／未验证／不适用，五行全部通过才判 P0 通过；不修改或关闭父规格票。
- [ ] （不适用：实际服务已配置并完成真实运行）实际服务未配置、凭证不可用或真实调用未执行时，保留已完成的代码和确定性检查结果，把相应门槛标为未验证或实际失败并写明继续所需条件；假上游测试不替代真实验收，不据此标记本票交付完成。
- [x] 配置接线变化补足必要的缺失来源／有效引用行为验证，并运行受影响的工程检查。沿用输入、版本和环境仍适用的已通过确定性检查，不为收尾无条件重跑全部原型或反复调用真实模型；记录并修复本票发现的相关失败，代码遵守 `ub-mode`。

## Scope and handoff

仅接通 OpenDesign Responses 单一路径，不建设完整模型目录、路由、fallback、多协议、费用统计、Keychain 稳定授权或签名流水线。P0 不包含 Seatbelt、持久化耐久、崩溃恢复、审阅、检查点或预算。阶段结果如实留在既有验收清单，不将阶段骨架通过扩大为 P1 或完整 macOS V1 通过。


## Delivery record（2026-11-03，本地提交、未推送；待独立复审与用户验收）

实施者：Claude Code 本地会话（`implement`＋`ub-mode`），分支 `codex/p0-46-opendesign-acceptance`，基线 `11ceca2c`。交付材料：[deliveries/46-opendesign-p0-acceptance](../deliveries/46-opendesign-p0-acceptance/README.md)。未推送、合并、发布或写 GitHub；父票 42 未改。本记录不表示用户已验收。

**提交：** `076de917`（中继 https 上游与传输错误原因链；产品代码候选）、`b6547e28`（认领）、本记录与验收登记另行提交。

### 现有接缝核对与补的缺口

- 配置接缝沿用 `model_service.rs` 的四个环境变量（`DURIO_MODEL_BASE_URL`／`_ID`／`_CREDENTIAL_ENV`／`_SERVICE`），协议固定 `openai-responses`；未设置、不完整、凭证变量缺失、模型 ID 含凭证的处理与测试已有，本票未改。宿主只在中继转发时注入凭证；Gateway 与执行监督器以 `env_clear` 启动，工具环境由宿主构造（票 45 已测）。
- **缺口 1（真实服务必经）：** 中继的 `reqwest` 客户端关闭了默认特性且只开 `stream`，没有任何 TLS 后端；假上游只走 http，所以票 44／45 未暴露。真实 https 上游会以 `invalid URL, scheme is not http` 失败。修复：启用 `native-tls`（macOS Security.framework、系统信任库，无需 C 构建）；测试构建另外信任运行时用 `rcgen` 生成的测试 CA，假上游在同一进程按需另开 https 监听（共用处理与捕获状态）。
- **缺口 2（失败表达）：** 传输错误只记录 reqwest 顶层描述（`error sending request for url (…)`），DNS／TLS／连接被拒的原因在 Trace 与界面不可见。修复：记录完整原因链（`with_causes`），仍经本 Attempt 的脱敏器。
- OpenDesign 官方接入说明（https://open-design.ai/zh/help/cloud-api/ ，2026-11-02 回读）只写明在控制台按协议格式复制 Base URL、请求体上限 50 MiB，未写认证头、路径或 usage 字段；兼容性以真实运行为准。实测 Bearer 认证、`/v1/responses`、SSE 与 usage 均与中继现有处理兼容，未改认证、路由或分类逻辑。

### RED→GREEN

| 行为 | RED（原因） | GREEN |
| --- | --- | --- |
| `relay::tests::a_relayed_request_reaches_an_https_upstream_and_streams_back_completed` | 502「无法连接上游」；临时探针打印原因链为 `client error (Connect)：invalid URL, scheme is not http`，探针已还原 | 启用 `native-tls`＋测试 CA 后通过 |
| `an_unreachable_upstream_is_recorded_as_such_without_leaking_the_address_credential` 新增断言：记录的错误含 `Connection refused` | 只有 `error sending request for url (http://127.0.0.1:…/k/[REDACTED]/v1/responses)` | 记录原因链后通过，凭证仍脱敏 |

### ub-mode 工具结果（`checks/`）

- crapper：`relay.rs`、`test_support.rs` 新增函数 CRAP ≤ 2，无 ≥ 10。dryer（0.8）：无重复候选。
- mutator：`--lines` 限新增行，工具在 `upstream_client`／`with_causes` 上 0 个变异点（不是 100% 杀死）。手工变异：M1 删除测试 CA 信任 → https 测试失败；M2 原因链只取一层（`while`→`if`）→ 不可达测试失败；还原并 `touch` 后 relay 17 项通过。
- `pnpm check`（`076de917`）：退出码 0，208 项通过（宿主 128＝基线 127＋新增 https 测试）；protocol、格式、类型、clippy 均通过。之后只改文档，未重跑。

### 真实桌面验收（2026-11-03，`tauri dev`，HEAD `b6547e28`，产品代码 `076de917`）

授权：用户给出 env 文件 `~/.config/durio-desktop/opendesign-p0.env` 并要求启动时 `source`、无需读取或打印。会话只检查了权限（600）与各变量是否已设置（只输出已设置／未设置），值未读出；非秘密配置取自应用展示与核心库 Binding：OpenDesign · `deepseek-v4.1-flash` · openai-responses · 上游 `https://amr-link.open-design.ai/v1` · 凭证来源环境变量 `OPENDESIGN_API_KEY`。

一次完整 Run `01a19d18-cd09-75fd-93a1-5868f2cf0cca`（Workspace：本次新登记的会话临时目录 `ws46`；开发数据区启动前已备份、无迁移）：ModelRequest #1 提出 `bash`「`pwd; echo DURIO_P0_MARKER_46`」→ ToolCall #1 `01a19d18-d738-747d-9da1-930b5bac62c1` 由执行监督器 pid 60607 在 ws46 执行、退出码 0 → ModelRequest #2 带回同一 call_id 的 `function_call_output` → Pi 回复路径与标记。两次 Attempt 均 HTTP 200、`response.completed`、usage 来源 `response.completed`（#1 526／60／586，推理 10；#2 669（缓存 512）／143／812）。Pi 的 base URL 为本机中继 `http://127.0.0.1:51672/runs/<run>/v1`，请求 `user-agent: pi/1.4.0`，记录的 `authorization` 为 `[REDACTED]`，响应头带上游 `x-request-id`；走 base URL 改写路径，未使用 hooks 备选。未发生失败、重发或换服务。

凭证隔离：Gateway 进程环境只有 `DURIO_CONTROL_SOCKET`／`DURIO_CONTROL_TOKEN`／`DURIO_GATEWAY_INSTANCE`／`HOME`（宿主进程含凭证作正对照）；退出后数据区、执行侧数据区、开发日志、交付目录、仓库工作区的凭证值匹配数均为 0。⌘Q 后全部进程收束、`run/` 为空。

P0 五行结果已登记于 [P0 阶段清单](../../../docs/acceptance/stages/p0.md#结果)：Tauri 壳、Pi SDK 控制侧、模型中继、Trace、宿主工具执行均为**通过**；支持矩阵仅更新「Pi SDK 模型调用经中继」与「OpenAI Responses × OpenDesign × 控制侧 Pi SDK 经中继」两条。

### 上游实测差异（已兼容，记录备查）

- SSE 不带 `event:` 行，类型只在 `data.type`；流末有非 JSON 的 `data: [DONE]`，中继按原文记录为一条事件，终态判定仍取 `response.completed`。
- 终态响应里的 `model` 为 `deepseek-flash`，与请求的 model ID `deepseek-v4.1-flash` 不同；按服务端返回身份如实保存在响应记录中，未改写配置。
- usage 额外含 `cached_read_tokens`／`cached_write_tokens`，原值保存在 `usage_raw`，计数字段按既有映射取 `cached_tokens`。

### 流程内审查

对 `11ceca2c..076de917` 的产品差异做了流程内自审（Standards／Spec 两轴），0 项发现：原因链经脱敏、测试 CA 仅 `cfg(test)`、Provider 收到的 502 正文不变、未启用 `system-proxy`（与原行为一致）。按交接，外部独立复审由协调者负责，本会话未再启动独立评审循环。

### 剩余限制与未运行项

- 只验证了一个模型（`deepseek-v4.1-flash`）、一次 Run 与一条成功路径；真实服务的认证失败、HTTP 错误、流中断与 usage 缺失只由假上游自动测试覆盖，未对真实服务做故障实验。
- 中继上游请求没有连接／总时限（既有行为，P0 范围外）；`system-proxy` 未启用，只认环境变量代理。
- 凭证在宿主进程环境中（环境变量引用方式的固有性质），`tauri dev` 同时把它带给 Vite 与 cargo 等开发进程；Vite 只向页面暴露 `VITE_` 前缀变量，变量名 `OPENDESIGN_API_KEY` 不受影响。Keychain 稳定授权不在本票。
- 截图的 `screenshot_out_file` 因目录未建立未写盘，归档 PNG 取自会话 tool-results 中同一次观察（见交付材料说明）。
- GitHub 同步待远端恢复后按 SYNC 处理；父票 42 不改、不关闭。

## Closeout record（2026-11-03，本地接受与关闭）

**授权与候选**：用户在独立复审通过、确认两处非阻塞记录需要修正后回复「可以，帮我收尾吧」。接受绑定 `47b4ab38de402aa04f60cc4537cc29ad7d339286`；产品代码为 `076de9171cdb8e6b2ddc846b248a26f0079d59e5`，后续提交只涉及本地记录和证据。本次只修正文档、归档复审与接受记录，不修改产品代码、测试、依赖或既有原始输出／截图；沿用本地提交授权，未推送、合并、发布或写 GitHub。

**独立复审与两处修正**：固定范围 `11ceca2c1cc418d057aae98271b30518b94fa7db → 47b4ab38de402aa04f60cc4537cc29ad7d339286`，两名全新上下文 reviewer 分别完成 Standards／Spec 只读复审，主审补充核对当前状态。Standards 0 项违规／0 项可选 smell；Spec 无实现缺陷，独立 reviewer 提出 1 项 P3 截图说明问题，主审补充 1 项 P3 当前状态问题。本次已把截图 46-01 的说明限定到实际可见的握手与既有 Workspace，为「可派发／模型配置」引用 46-03，并同步修正 P0 结果行；前置段落中的「未认领／未实施／未真实调用」已更新。两项 P3 经局部回读闭合，不需要产品代码修复或重新真实调用。报告见[独立复审归档](../deliveries/46-opendesign-p0-acceptance/reviews.md)。

**验证与证据**：收尾前核对 134 个冻结文件与候选清单一致。复用已核对的 `076de917` 上 `pnpm check`：退出码 0，共 208 项通过（宿主 128、平台 7、协议 3、监督器 6、UI 26、Gateway 24、夹具 14）。复审已查看 8 张 PNG，Run、call_id、监督器 pid、两次请求、工具结果和 usage 与核心库回读一致。原始检查、截图和真实回读保持原字节；最初 RED 原始输出没有归档，无法独立核实 TDD 先后，保留此证据缺口，不补造、不由变异结果追认。收尾仅检查文档格式、差异、链接和归档一致性，未重跑产品测试、未启动应用或真实模型、未读取或 source env 文件。[候选清单](../deliveries/46-opendesign-p0-acceptance/reviewed-candidate.json)与[归档回执](../deliveries/46-opendesign-p0-acceptance/artifact-receipt.json)记录身份、来源和校验值。

**真实验收与接受范围**：沿用 2026-11-03、`tauri dev` HEAD `b6547e28`（产品代码 `076de917`）的 Run `01a19d18-cd09-75fd-93a1-5868f2cf0cca`。服务为 OpenDesign Responses，model ID `deepseek-v4.1-flash`，Pi SDK 1.4.0，经本机中继完成一条宿主 shell 命令和两次模型请求；两次请求 HTTP 200／`response.completed`，usage 合计分别为 586／812。P0 五个门槛全部通过，现有证据支持本票接受；此次文档修正不改变结果、被测构建或截图身份。不延伸到其他模型、Provider、P1 或完整 macOS V1。

**保留项与后续**：单模型、单次成功 Run 的覆盖范围、真实故障仅有假上游验证、既有上游无请求时限、开发启动链中 Vite／cargo 继承凭证环境、截图归档来源，以及前置票历史偏差均按原事实保留。本地状态为 `closed／completed`，清除负责人；父票 42 不修改、不关闭，P1 未启动。GitHub 仍为 `not-created`、`Sync: pending`，恢复后按同步清单发布并回读，不把本地关闭写成远端已关闭。

## Comments

- 2026-11-01：用户确认四票拆分后通过 `to-tickets` 发布。规格就绪，须先完成票 45；未认领、未实施、未配置服务或发起真实调用，GitHub 待同步。
- 2026-11-02：票 45 已完成最终独立复审并按用户指示本地接受关闭，本票前置已满足；保留 `Blocked by: 45`，未认领、未实施、未配置服务或调用真实模型，GitHub 待同步。
- 2026-11-02：本地 Claude Code 会话按 `implement`＋`ub-mode` 认领并开始实施。起点 `11ceca2c`（票 45 收尾），自其新建分支 `codex/p0-46-opendesign-acceptance`；工作区干净、无同名分支。`Blocked by: 45` 与父票 42 关系保留；父票 42 不改。授权限本地提交，不推送、不写 GitHub；真实模型调用仍待用户提供实际 Base URL、model ID、凭证来源并授权。
- 2026-11-03：完成实现（`076de917`）与真实桌面验收：一次 OpenDesign Responses 真实 Run 经本机中继完成工具往返，P0 五行登记为通过，详见 Delivery record。待独立复审与用户验收；未推送、未写 GitHub，父票 42 未改。
- 2026-11-03：候选 `47b4ab38`（产品代码 `076de917`）独立复审无产品实现缺陷；Standards 0 项，Spec 两项非阻塞 P3 记录问题已在收尾修正。用户同意修正并要求收尾，本票本地接受并关闭、负责人清空；208 项通过与既有真实 Run 证据复用，最初 RED 未归档的事实及限制保留。父票 42 保持开放；未再次调用模型、未推送或写 GitHub。
