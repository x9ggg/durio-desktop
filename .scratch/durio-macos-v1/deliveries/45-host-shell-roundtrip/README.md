# 票 45：本地交付材料

日期：2026-11-02。分支：`codex/p0-45-host-shell-roundtrip`（自 `5706fa78`，票 44 本地关闭后）。责任票：[45：Pi 执行宿主命令并根据结果继续回复](../../issues/45-host-shell-tool-roundtrip.md)。实现、证据与剩余问题以责任票 Delivery record 为准；本目录归档实机截图与工具原始输出。仅本地提交，未推送、未写 GitHub。只用假上游与合成凭证，没有调用真实模型；不构成 P0 真实服务验收。

## 截图（本机 `tauri dev`，候选 `eba86ff6` 的产品代码，假上游＋合成凭证）

开发数据区在启动时由 v4 迁移到 v5（迁移前已复制备份到会话临时目录，`core.db` SHA-256 `b2930e01…48c1d4`）；票 44 的 5 个 Run 保留。Workspace 为会话临时目录 `…/scratchpad/ws45`，内含合成标记文件 `durio-marker.txt`。

| 文件 | 内容（选中的 Run／ToolCall／Attempt） | SHA-256 |
| --- | --- | --- |
| [45-01-run-completed.png](screenshots/45-01-run-completed.png) | 输入 `manual 45: run the workspace check durio-fake:shell-ok` → 已完成 → `SYNTHETIC_TOOL_REPLY`（Run `01a19bca-da2e-7584-8de9-570a04feea09`） | `280600dd1bf6473f85f2c855d8297b9e874800078d96bc8f7558c36e5edebe1b` |
| [45-02-tool-call-and-requests.png](screenshots/45-02-tool-call-and-requests.png) | ToolCall #1（`01a19bca-da9a-7096-98d8-10afa85f0876`）· bash · 退出码 0：命令、Workspace、`executionSupervisor（pid 75487）`、调用标识 `call_synthetic_shell-ok|fc_synthetic_1`／`call_synthetic_shell-ok`、来源模型调用 #1、结果交给模型调用 #2、完整输出 478 字节；模型调用 #2 标「来源 ToolCall #1」 | `ab3d5152f4f5016663050ffef9332955886bb1ca6cfbc2c78b138b5a0e3ffa64` |
| [45-03-tool-output-and-model-view.png](screenshots/45-03-tool-output-and-model-view.png) | 同一 ToolCall 的完整输出与模型实际收到的结果（取自模型调用 #2 Attempt `01a19bca-e1eb-74ab-bf79-b03d52c584d5` 请求原文）分开显示；环境只有 TMPDIR／PATH／PWD／SHLVL／HOME／`_`，HOME 与 TMPDIR 在执行侧数据区 | `807683e40c031770988457ef7123d9e003a820c2cec5aa1f06c4e8b4699ff997` |
| [45-04-followup-request-record.png](screenshots/45-04-followup-request-record.png) | 模型调用 #2 的已保存请求原文：`function_call_output`（`call_id: call_synthetic_shell-ok`），只声明一个工具 `bash` | `6c07b16d8610a157477c53df91b6722f5c0c62ad41e46c29b7b58775c9edf0eb` |
| [45-05-nonzero-exit.png](screenshots/45-05-nonzero-exit.png) | 输入 `…durio-fake:shell-fail`（Run `01a19bcc-8326-7241-8e94-51ac5648865d`，ToolCall `01a19bcc-8347-716c-8109-8af8bb6a403d`，pid 77091）：命令失败 · 退出码 3；完整输出 `SYNTHETIC_STDERR`，模型视图附 Pi 的「Command exited with code 3」；Run 完成为 Pi 的解释，ToolCall 仍记为失败 | `331749df27e53163019b3a8ef71060f10de63c331948dbf454a94c3ef35a3c35` |

核心库只读回读（同一数据区）：两个 Run 各有 ModelRequest #1／#2（Attempt `01a19bca-da8b-7305-9c27-7c9a984494de`、`01a19bca-e1eb-74ab-bf79-b03d52c584d5`；`01a19bcc-833e-73cf-8ec5-bfc1e93fd6d8`、`01a19bcc-835f-760c-9ec2-893c6229fabd`），均 completed；ToolCall 的 `proposed_by` 为 #1、`result_request_id` 为 #2；Workspace 中 `durio-ran.log` 只有一行 `ran`；运行结束后两个监督器进程均已不在；数据区与执行侧数据区 `grep` 合成上游凭证无匹配。⌘Q 后宿主、Gateway、监督器均已收束（日志 `OnTerminate`），但首次退出后 `run/supervisor.sock` 残留——据此修复（`ead9152a`），复验退出后 `run/` 为空、无子进程。复验未重新截图。

截图不证明环境无秘密、只执行一次或记录失败停止，这些证据见责任票与自动测试。

### 评审修复后的复验（候选 `e92a57c2`）

| 文件 | 内容 | SHA-256 |
| --- | --- | --- |
| [45-06-review-fix-recheck.png](screenshots/45-06-review-fix-recheck.png) | 开发数据区再由 v5 迁移到 v6（迁移前另行复制备份；7 个 Run、2 个 ToolCall 保留）。Run `01a19bdb-197f-7403-8013-64f90258d197`（ToolCall `01a19bdb-1a01-742c-846f-7f7e15fc8406`，pid 92829，Attempt #2 `01a19bdb-1df3-71ff-a882-37b88c6c55b9`）：完整输出与模型视图中命令环境含四个 XDG 目录，均在执行侧数据区 | `341e2184e76fa74c028f3a8abb2ab14d581e2d14bce443566939526a13dea392` |

复验同时确认：该 Run 结束后其执行监督器已不在、`exec/tmp/<run>` 已删除；⌘Q 后 `run/` 为空、无 Gateway／监督器进程；数据区与执行侧数据区无合成上游凭证。首轮演示在修复前留下的两个 `exec/tmp/<run>` 空目录由实现会话手工删除。`ff6ff748`（监督器握手后才建临时目录）未再实机复验，由自动测试覆盖。

## 工具原始输出（`checks/`）

| 文件 | 内容 | SHA-256 |
| --- | --- | --- |
| `pnpm-check-ff6ff748.txt` | 最终候选的代码（`ff6ff748`）；`pnpm check` 退出码 0，174 项 | `3735af28f1de5f5d82f74b93a925328d5e93ab197cd8fca0352ade67a5b778e8` |
| `pnpm-check-final.txt` | 首行为第一轮评审候选 `ead9152a`；`pnpm check` 退出码 0，171 项（历史） | `1d4d0e3abb4dae973fa5cc015cd91a725484e9118d360ac4c4332d7e2ed5a135` |
| `crapper-rust.txt` | 本票 Rust 改动（`4d216602`）；改动函数均 < 10 | `787bee628ad96f5012a21d9d93e48d5137b39bd1e3b808223ce611fbfaf4ffc7` |
| `crapper-rust-exit-fix.txt` | `ead9152a` 退出修复涉及的 4 个文件 | `393822c77d104116c41b739b5d6f3189987f93145adcce39deb5fb2b13dc618c` |
| `crapper-ts.txt` | 本票 TS／JS 改动（`4d216602`） | `c79f1e040fde40274896da415ad0e9963182cc445ee1e2b2fc6117d1444212ab` |
| `dryer.txt` | 阈值 0.8；剩余一项判定为形状相似（见责任票） | `90ff43288178bc270b6782ec42bf262edb2919c65d5c1968d9eac09c92075819` |
| `mutator-rust.txt` | Rust 改动文件（含与 TS 变异重叠期间的 `supervisor.rs`） | `c0c3a768cdcfe56593e8b32e82547acc37c1440891c5485dcf16715b7043eb18` |
| `mutator-rust-supervisor-rerun.txt` | `supervisor.rs` 无干扰重跑（`--mutate-all`） | `50164115c2c064345d2fe46f1c2820ecccee0842ab56ae475f212b3c89333d48` |
| `mutator-ts.txt` | `runView.ts`、`hostFrame.ts` 及 `piRuns.ts`／假上游首轮 | `7f86c5ea99122135f7f3e3a6efbdbc8b2e419e6390d9e6ee661fd51656330cdc` |
| `mutator-ts-manual-hostFrame.txt` | 工具看不到的 `toolExecFinished` 校验：手工变异（含一条语法错误的无效变异，已标注） | `7398809662719e02d5b24ddbad6922f041290e8d4e2acab16891a7cf9727a330` |
| `mutator-ts-rerun.txt` | 补测后 `piRuns.ts`／假上游重跑，及 `piRuns.ts:256` 手工复核 | `2d4775ca11b4d14222108215bceee6cbfe3c44ea25546acb690178d736c856af` |

| `crapper-review-fix.txt` | 评审修复（`e92a57c2`）改动的 4 个文件 | `5c170a5fa1ca37f17d24dd943318c7c3f79ed1f9e35752c38765d3e7bdd110c3` |
| `crapper-rereview-fix.txt` | `ff6ff748` 改动的 `supervisor.rs` | `034ed11440315e16485654326e5186cab7197077041d691c09e449bf059e49b2` |
| `review-fix-manual-mutants.txt` | 信号读写路径的手工变异，及未交出命令测试的 RED | `472ce52efd1607caf42dfb0530b0d995fb91a856b7f189e028549579001cb9e1` |

`mutator` 的 KILLED 不全是真实杀死：负载或超时可能误报，可疑项以手工施加变异复核（结果在责任票）。

## 独立评审

[reviews.md](reviews.md)（SHA-256 `5e6c53f82713c62ed93d15b59563d288570e7286d293b2238aed06e06bc0d3e3`，随后的记录修订会改变此值，以 git 为准）：三轮全新上下文子代理评审（候选 `ead9152a` 的 Standards／Spec、修复范围 `ead9152a..e92a57c2`、`ff6ff748`），报告原文与逐项处理。
