# 票 46：本地交付材料

日期：2026-11-02 至 2026-11-03。分支：`codex/p0-46-opendesign-acceptance`（自 `11ceca2c`，票 45 收尾后）。责任票：[46：接通 OpenDesign，完成 P0 真实闭环](../../issues/46-opendesign-p0-acceptance.md)。实现、验收逐项与剩余问题以责任票 Delivery record 为准；本目录归档工具原始输出、真实运行回读与截图。仅本地提交，未推送、未写 GitHub。本目录不含凭证值：真实凭证只经用户指定的 env 文件进入宿主进程环境，会话中未读出、未打印。

## 最终独立复审与本地收尾

用户在独立复审结论后同意修正两处非阻塞 P3 记录并要求收尾，本地接受候选 `47b4ab38de402aa04f60cc4537cc29ad7d339286`（产品代码 `076de9171cdb8e6b2ddc846b248a26f0079d59e5`），票 46 已关闭。Standards 0 项；Spec 无实现缺陷，两项记录问题已更正，见 [reviews.md](reviews.md)。接受范围、证据限制与历史状态以[责任票 Closeout record](../../issues/46-opendesign-p0-acceptance.md#closeout-record2026-11-03本地接受与关闭)为准。

- [reviewed-candidate.json](reviewed-candidate.json)：本次独立复审的基线、完整 SHA 与 134 个文件校验值，描述收尾文档修改前的候选。
- [artifact-receipt.json](artifact-receipt.json)：既有检查、真实回读、截图和本次记录的来源与 SHA-256；不包含自身。
- 复用 `076de917` 的 208 项通过和下方真实 Run；未重跑产品测试、未重新调用真实服务、未读取 env。产品代码及全部原始证据保持不变，P0 结果只更正截图引用。

父票 42 保持开放，P1 未启动，GitHub 仍待同步。P0 五行通过只覆盖本次模型、Pi SDK 与真实闭环。

## 真实运行（2026-11-03，`tauri dev`，HEAD `b6547e28`，产品代码 `076de917`）

- 非秘密配置（来自应用展示与核心库 Provider Binding，非从 env 文件读取）：模型服务 `OpenDesign`、model ID `deepseek-v4.1-flash`、协议 `openai-responses`、上游 `https://amr-link.open-design.ai/v1`、凭证来源「环境变量 `OPENDESIGN_API_KEY`」；env 文件 `~/.config/durio-desktop/opendesign-p0.env`（权限 600，启动命令中 `source`，内容未读取）。
- 版本：Pi SDK `@earendil-works/pi-coding-agent` 1.4.0、adapter `@durio/gateway` 0.1.0、Node v26.13.0、控制协议 v4、OpenAI JS SDK（Pi 内）7.19.0。
- Workspace：会话临时目录 `/private/tmp/claude-501/-Users-nineofour-Durio-desktop/50a7ff46-dd40-4fbf-ae23-94272beeda59/scratchpad/ws46`（本次新登记）。开发数据区启动前复制备份到会话临时目录（`core.db` SHA-256 `b2930e01…48c1d4`，已是 v7，本次无迁移）；既有 9 个 Run 保留。
- 输入：`P0 ticket 46: use the bash tool to run exactly this command, then report its output: pwd; echo DURIO_P0_MARKER_46`。
- Run `01a19d18-cd09-75fd-93a1-5868f2cf0cca`：completed。ModelRequest #1 `01a19d18-cd69-77d3-a183-3d64ab201acb`（Attempt `01a19d18-cd69-77d3-a183-3d65e74dcc0d`）提出 ToolCall #1 `01a19d18-d738-747d-9da1-930b5bac62c1`（`call_00_o9CyV9lWqXqtAHaWGm525269`）；宿主经执行监督器（pid 60607）在 ws46 执行，退出码 0；ModelRequest #2 `01a19d18-dbc3-74cb-ad96-b4fd26b883e2`（Attempt `01a19d18-dbc3-74cb-ad96-b4fe57f4e46e`）带回 `function_call_output`，Pi 据此回复。两次 Attempt 均 HTTP 200，以 `response.completed` 结束，usage 来源 `response.completed`（#1：输入 526／缓存 0／输出 60／推理 10／合计 586；#2：669／512／143／0／812）。
- 上游观察：SSE 不带 `event:` 行（类型在 `data.type`），流末另有非 JSON 的 `data: [DONE]`；终态响应体里的 `model` 为 `deepseek-flash`（请求的 model ID 为 `deepseek-v4.1-flash`），usage 另含 `cached_read_tokens`／`cached_write_tokens`（原值保存在 `usage_raw`）。响应头 `server: cloudflare` 并带上游 `x-request-id`（`8febfe65…7b94`、`024e7c3d…0425`）。
- 凭证隔离：Gateway 进程环境只有 `DURIO_CONTROL_SOCKET`、`DURIO_CONTROL_TOKEN`、`DURIO_GATEWAY_INSTANCE`、`HOME`；宿主进程环境含凭证（正对照，设计如此）。退出后数据区、执行侧数据区、开发日志、交付目录与仓库工作区中凭证值匹配数均为 0（只计数，不输出值）。
- ⌘Q 后宿主、Gateway、监督器均已收束（日志 `OnTerminate`），`run/` 为空，`tauri dev` 退出码 0。

| 文件 | 内容 | SHA-256 |
| --- | --- | --- |
| [real-run/core-store-readback.txt](real-run/core-store-readback.txt) | 核心库只读回读：Run、ModelRequest×Attempt、ToolCall×proposal | `08e9dd29cf17299f9f8cc7408aba4951c3d48be92d3f89f4d14dd2346a47d749` |
| [real-run/credential-leak-counts.txt](real-run/credential-leak-counts.txt) | 退出后凭证值匹配计数（全部 0） | `84c0e6e37ac2d58a615ac810d2da6a5cbd9603efd7a4b0e2183900921f3fb891` |
| [real-run/tauri-dev-46.log](real-run/tauri-dev-46.log) | 本次 `pnpm dev` 输出（去 ANSI；凭证匹配 0） | `a0c16b0d886a86df5210c0a02d353da8a8ebc211f700a9fe3ea72d5419b87293` |

## 截图（本次真实运行中的窗口观察）

截图在操作当时由 cmux-cua `get_window_state` 取得。原先指定的 `screenshot_out_file` 因目标目录尚未建立而未写盘；归档文件取自会话 tool-results 中同一次观察的原始 PNG（文件时间 00:28–00:33，Run 于约 00:30:10 接受），不是事后重拍。

| 文件 | 内容（选中的 Run／ToolCall／Attempt） | SHA-256 |
| --- | --- | --- |
| [46-01-gateway-ready.png](screenshots/46-01-gateway-ready.png) | Gateway 已连接、握手成功（pid 58852），画面下方显示既有 Workspace；「可派发」及模型配置见 46-03 | `131b49d87dd19891baa0cb0e6331db1c460147c18216752079822b0e0fa58b8a` |
| [46-02-workspace-ws46.png](screenshots/46-02-workspace-ws46.png) | 新登记的 ws46 | `1a5a8709c5601d1e049c48c3aa32e9a02cfdc73374ba8c86a2e757f4dbc0b9d2` |
| [46-03-run-completed.png](screenshots/46-03-run-completed.png) | Run 面板「可派发 · OpenDesign · deepseek-v4.1-flash · openai-responses（凭证：环境变量 OPENDESIGN_API_KEY）」；Run `01a19d18-cd09-…` 已完成，Pi 回复含 ws46 路径与 `DURIO_P0_MARKER_46` | `e6eaa2a6bb9c0c857b4908b0a6f79d64c8be3da2cffdfc025eaf6a0f10f87bfd` |
| [46-04-trace-toolcall.png](screenshots/46-04-trace-toolcall.png) | 该 Run 的 Trace：Provider、模型服务、上游、中继端点；ToolCall #1 的命令、Workspace、执行者 pid 60607、调用标识、来源 #1、结果交给 #2 | `9bb4e41b59b6917d36e5bced55d5e41111c6f7cc9c610de9ac8c3cd8233cb9e0` |
| [46-05-model-requests-usage.png](screenshots/46-05-model-requests-usage.png) | 模型调用 #1／#2（#2 来源 ToolCall #1）的 Attempt 状态与 usage | `948d992a022f5022fc2b752cebc50f6497a723b7cb573cc245b5e24ebb44df26` |
| [46-06-tool-output-and-model-view.png](screenshots/46-06-tool-output-and-model-view.png) | ToolCall #1 完整输出与模型调用 #2（Attempt `01a19d18-dbc3-…`）请求原文中的工具结果分开显示 | `e216b00a6b69aab9abf65a33d66d61bd01eb5f4abaf6f462704d8c4c274f74e4` |
| [46-07-request2-function-call-output.png](screenshots/46-07-request2-function-call-output.png) | 模型调用 #2 已保存请求原文：`function_call`／`function_call_output`（同一 call_id）与响应事件开头 | `c58e3d87a090472e111a3e7f6eaf2ff6d2796d05ff774cef6183633923cd2af4` |
| [46-08-response2-stream-end.png](screenshots/46-08-response2-stream-end.png) | 模型调用 #2 响应流末尾：#152 `response.completed`、#153 `[DONE]` | `9d458c2ea37390c370a50efed7bf431672767e93b066c709833bee09e74fcb10` |

## 工具原始输出（`checks/`，候选 `076de917`）

| 文件 | 内容 |
| --- | --- |
| `pnpm-check-076de917.txt` | `pnpm check` 退出码 0，208 项通过（宿主 128） |
| `crapper-relay-tls-076de917.txt` | `relay.rs`、`test_support.rs`；新增函数 CRAP ≤ 2，无 ≥ 10 |
| `dryer-relay-tls-076de917.txt` | 阈值 0.8，无重复候选 |
| `mutator-relay-tls-076de917.txt` | `--lines` 限新增行；工具在两个新函数上 0 个变异点 |
| `manual-mutants-relay-tls-076de917.txt` | 手工变异 M1（去掉测试 CA 信任）、M2（原因链只取一层）均被正确原因杀死，还原后 17 项通过 |

本票已按用户收尾指示在上述范围内本地接受；GitHub 尚未同步。P0 五行通过只覆盖本 Run 的真实服务路径，不延伸到其他模型、Provider 或 P1。
