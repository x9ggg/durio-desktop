# 票 45：本地交付材料

日期：2026-11-02。分支：`codex/p0-45-host-shell-roundtrip`（自 `5706fa78`，票 44 本地关闭后）。责任票：[45：Pi 执行宿主命令并根据结果继续回复](../../issues/45-host-shell-tool-roundtrip.md)。实现、证据与剩余问题以责任票 Delivery record 为准；本目录归档实机截图与工具原始输出。仅本地提交，未推送、未写 GitHub。只用假上游与合成凭证，没有调用真实模型；不构成 P0 真实服务验收。

## 最终独立复审与本地收尾

用户在最终独立复审通过后要求「进行收尾」，本地接受候选 `a63a33a3ad0b4908cb21fe990c6768749ee86e54`（产品代码 `f96f432198a774bdfd5d1cbf20cd773b82c0f0ef`）并关闭票 45。剩余 F1 闭合；Standards 0 硬违规／1 可选命名 P3，Spec 0 项，没有阻塞问题，见 [reviews.md 第十轮](reviews.md#第十轮外部独立复审候选-a63a33a3产品代码-f96f4321)。可选 P3、历史偏差和已披露限制保留，接受范围以[责任票 Closeout record](../../issues/45-host-shell-tool-roundtrip.md#closeout-record2026-11-02本地接受与关闭)为准。

- [reviewed-candidate.json](reviewed-candidate.json)：最终外部独立复审的固定范围、完整 SHA 与 123 个文件的校验值，描述收尾修改前的已接受候选。
- [artifact-receipt.json](artifact-receipt.json)：本目录原始输出、截图和本次收尾记录的来源与 SHA-256；不包含自身。
- 复用 [pnpm-check-f96f4321.txt](checks/pnpm-check-f96f4321.txt)：退出码 0，207 项通过（宿主 127）。本次只改本地记录与归档，产品代码、测试、已有原始输出和截图保持原字节；未重跑产品测试或实机，旧截图仍对应下方注明的历史候选。

票 46 前置已满足、未认领、未实施；父票 42 与 P0 阶段验收表不变。本地关闭不表示 GitHub 已同步或 P0 真实服务验收通过。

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

## 第二轮独立评审修复（R1–R3，代码候选 `8e5bc416`；实机复验与流程内 code-review 在 `2209d4ca`）

修复、映射与 RED→GREEN 见责任票 Review fixes（第二轮）。只用假上游与合成凭证，未调用真实模型；仅本地提交。

### 实机复验（`tauri dev`，`2209d4ca`，假上游＋合成凭证）

开发数据区由 v6 迁移到 v7（迁移前把 `core.db*` 复制到会话临时目录）；Gateway 协议 v4。

| 文件 | 内容 | SHA-256 |
| --- | --- | --- |
| [45-07-rfix-long-output-blob-read.png](screenshots/45-07-rfix-long-output-blob-read.png) | Run `01a19c84-2650-766b-b3fa-01280b052098`（`durio-fake:shell-long`）：Trace、ToolCall #1（`01a19c84-26bc-7422-8713-414671f94af8`）· 退出码 0 · `seq 1 3000` · pid 23920 · 来源模型调用 #1 · 结果交给模型调用 #2 · 完整输出 13893 字节 | `b93c9ed9fd884625091a7ecdb9d09afd69c350f5959434f8ea6ceb510e4247bd` |
| [45-08-rfix-full-output-and-model-view.png](screenshots/45-08-rfix-full-output-and-model-view.png) | 同一 ToolCall：完整输出（宿主记录，自 1 起）与模型实际收到的结果（模型调用 #2 Attempt `01a19c84-281e-7207-9857-9d422a82cf76` 请求原文，Pi 截断后的 1001 起）分开显示 | `05ac86114f71edf43c8bee7af76ad497580783da60adc639fd6686d3c78230cd` |

同时确认：该 Run 结束后本 Run 临时目录已删除、无执行监督器进程；数据区与执行侧数据区无合成上游凭证；⌘Q 后 `run/` 为空、无宿主／Gateway／监督器进程。UI 没有停止入口，停止请求标注与读取失败路径由自动测试覆盖。

### 工具原始输出

| 文件 | 内容 | SHA-256 |
| --- | --- | --- |
| `pnpm-check-2209d4ca.txt` | 代码候选 `2209d4ca`；`pnpm check` 退出码 0，194 项 | `ceaf3522437ac5a787b83f4f5c1d1dad70ec8e3c87ec72a1c12a52971bb706e4` |
| `crapper-r-fix-rust.txt` | 第二轮修复改动的 Rust 文件（拆分前，`on_frame`／`wait_for_proposal`／`prepare_tool` > 10） | `f2950d40eece40fa11d6960846cc00324efd9bd353f9f4564e1548bee1d23632` |
| `crapper-r-fix-rust-split.txt` | 拆分后 `run_manager.rs` | `c6ada4636f391c1f966c09ee50b427c307d8452fc4eff1264d961f4efecc6742` |
| `crapper-r-fix-rust-final.txt` | `3c876d08` 改写 `on_tool_read`／`receive_tool` 后复跑 | `d9224d9ffa5e313821b36add267585122961868f2b1ec795f141a26814fe3ce6` |
| `crapper-r-fix-ts.txt` | 第二轮改动的 TS 文件（`verified` 11.0；`outcomeOf`／`createPiRuns` 的 0% 为工具误读，见责任票） | `baee69f641b1ac06967580fc369b71fa2bd6770cc0266d14abe0f266615c103a` |
| `crapper-r-fix-ts-split.txt` | 拆分后 `toolOutput.ts` | `7f52823dc284d075fbc6fd4b1433c90f58e5c19b0014fe390c5d34a0a19259d5` |
| `dryer-r-fix.txt` | 阈值 0.8；三项判为形状相似 | `9e54c990de47dd072997baf5dcc25315680820065a9051f7951cfc0a7e30d15a` |
| `mutator-r-fix-rust-host.txt` | 宿主 crate 改动文件（since-last-run）：零存活 | `d5510af624e3639db22ee1da70c46f83ade8032c443ce4e5f20d02725aefd4ae` |
| `mutator-r-fix-supervisor.txt` | 监督器 crate（--mutate-all）4/4 | `406585cfc1a8e8059815619e2cc441473a78ab943bfa7c5d5a36852cf368a84d` |
| `mutator-r-fix-ts.txt` | `toolOutput.ts`（--mutate-all）、`piRuns.ts`、`runView.ts` | `3f6a7bc8b3662b2699d7e6c2b19a810e64a2c8f88021cd954b7847f73bc45262` |
| `mutator-r-fix-ts-tooloutput-rerun.txt` | 简化回复头核对、补空头行用例后 `toolOutput.ts` 9/9 | `f224d5b39d0d74fbabb989bac5473b924108c4fe35ec0e53164ab3cc8c066657` |
| `r-fix-manual-mutants.txt` | 16 个 Rust 手工变异（含 code-review 处理的 M15、M16）与 4 个 `hostFrame.ts` 手工变异，全部杀死 | `a6a542e8100fcae2ac050181d2212298bba6669081286571bdc5d83431df8f44` |
| `pnpm-check-8e5bc416.txt` | 最终代码候选 `8e5bc416`；`pnpm check` 退出码 0，195 项 | `7f48d277addd0ac127a5d85e6cb5b13e828ba0a94ff0972cfbfa886ef779ee13` |
| `pnpm-check-8e5bc416-stale-mutant-build.txt` | 作废：陈旧的变异体构建导致的失败运行（文件首行有说明），保留为过程记录 | `bc5242142f5bf40849206b41826461e90b1cb5021bfdbc956e1dbe1c57b3dfb3` |
| `crapper-r-fix-rust-review.txt` | code-review 处理后复跑 `run_manager.rs`（`on_tool_read` 4.1、`deliver_output` 3.0） | `667b3e454ab67ef35d6fba8a6d739d9ad425d344debb0c29c204710427e8a88a` |

## 独立复审修复（F1／F2，代码候选 `ca39df83`；流程内 code-review 在 `fc59c606`）

修复、映射与 RED→GREEN 见责任票 Review fixes（第三轮）。只用假上游与合成凭证，未调用真实模型；仅本地提交。本轮没有 `tauri dev` 复验、没有新截图：改动只在宿主内部的停止与派发顺序，UI、协议与核心库结构不变，交错只能靠测试接缝构造（理由见责任票）。

| 文件 | 内容 | SHA-256 |
| --- | --- | --- |
| `f-fix-red-04dafc1f.txt` | F1／F2 的 RED：`04dafc1f` 产品代码＋先写的测试与钩子（中继缺口、`RunFinished`、握手前退出＋取消 FAILED；未取消的对照通过） | `11f3f4a6a672e74397bffd8915e1e4f9ef276cb3c83597e55d23b98d97fbcc90` |
| `f-fix-red-p2-fc59c606.txt` | 流程内 code-review Spec P2 的 RED：`fc59c606` 产品代码＋扩展后的竞态测试（`RunFinished`、Gateway 断开、`record_gap` FAILED） | `23b5d6c83a74072c699ba8e2ca620243ddbcb9397c8e7154fcd21b6277c87fab` |
| `pnpm-check-fc59c606.txt` | 流程内 code-review 的冻结候选；`pnpm check` 退出码 0，200 项 | `d6841237f65fab5513cc4bb770966a700fef899c789221dba866471a24cfa3a0` |
| `pnpm-check-ca39df83.txt` | 最终代码候选；`pnpm check` 退出码 0，203 项（宿主 123） | `4d908eb04a8cb5b6ad2b854f0af8d96571dfe0a72661711272bb472f40d59087` |
| `crapper-f-fix-rust.txt` | `20932834` 前（未提交改动）的 `run_manager.rs` | `73875c78e7344329f29f3c30eefcb213ac4ea7abd4d6622bc34a3f647ec40ecb` |
| `crapper-f-fix-rust-review.txt` | `5b05e15d` 的 `run_manager.rs`（`on_gateway_status` 6.7 为当时最高的改动函数，其写入失败分支随后由 `ca39df83` 补测） | `f871da352779b88a45d4faacc9e1fff0f89ec36e642dc58e7bf2626a70a7727c` |
| `dryer-f-fix.txt` | 阈值 0.8，`--changed`（`20932834` 前） | `de8adfa27832cee72d8797f7168a56e8ee644d33a47b2a4eb5678f8f5dfe07ee` |
| `dryer-f-fix-final.txt` | 阈值 0.8，`ca39df83` 的两个改动文件；只有此前已判的一项 | `b9aea5d5314838184b0b3b6c56f22e14b27e1dc7c2b217edd160fdc15aa4ea05` |
| `mutator-f-fix-rust-host.txt` | `20932834`，since-last-run：20/20 KILLED（`supervisor_unavailable` 一项经复核为误报，见手工变异 MF7） | `f4d88d26b539b0c4e81bf71f5e5d9c9610afdcf9c040ebec475fc9c4299bd028` |
| `mutator-f-fix-rust-host-review.txt` | `5b05e15d`，since-last-run：20/20 KILLED | `f04918b8eccf93f060580b23ef7b519543f41f36da4f659e6b97b0874a573247` |
| `f-fix-manual-mutants.txt` | 手工变异 MF1–MF7、MF1'、MF3'、MP1–MP5'，全部杀死；保留首轮 MF1–MF3 未运行任何测试的无效记录及 MP5 首次存活的记录 | `51a209d85e2feb94d8be0056ed0130550f0ff9cfb222187285ee6cae0e8a6b30` |

## 第二次独立复审修复（剩余 F1：中继原生缺口，代码候选 `f96f4321`；流程内 code-review 同一候选）

修复、共享停止边界、锁序与 RED→GREEN 见责任票 Review fixes（第四轮）。只修中继原生缺口与最终派发之间的窗口；F2 与此前已闭合项未重做。只用假上游与合成凭证，未调用真实模型；仅本地提交。本轮没有 `tauri dev` 复验、没有新截图（理由见责任票）。

| 文件 | 内容 | SHA-256 |
| --- | --- | --- |
| `relay-gap-red-ca39df83.txt` | RED：`ca39df83` 产品代码＋先写的四个测试与 `cfg(test)` 接缝，四例 FAILED；首部注明竞态两例首次假通过的无效运行（错误夹具） | `be20d08f0035a6685215c0056295cae6b1cbb314bac52f6b45393b9cc96c9f53` |
| `pnpm-check-f96f4321.txt` | 最终代码候选；`pnpm check` 退出码 0，207 项（宿主 127） | `a297330b2c63cfb2c67266a99988156918ea0e20a28e9f8b8f52e89b6ddb86bf` |
| `crapper-relay-gap-f96f4321.txt` | `run_manager.rs` 与 `relay.rs`；改动函数均 < 10 | `b7927d66ea43bc95c398f8fccf5295b2754c3e780def353fc53614e8b478bb82` |
| `dryer-relay-gap-f96f4321.txt` | 阈值 0.8，本轮四个改动文件；只有此前已判的一项 | `92eda19d3cd6054c31c01db744383338572c2c2595033f85525f67331ba08e29` |
| `mutator-relay-gap-f96f4321.txt` | since-last-run，`--timeout-factor 3`：51/51 KILLED（`progress` 初值一项经复核为误报、等价变异） | `12b3ded12d6cff7e1cc124caad131c9eb5cae608dc000c3206c150227d5fcef5` |
| `relay-gap-manual-mutants.txt` | 手工变异 MR1–MR5 全部杀死；MV1 复核记录 | `485d9849ebda4e4703f623fd018833595a668129088582e4931c4e348fd49a2a` |

## 独立评审

[reviews.md](reviews.md)（含第四、六、八、十轮外部评审结论与第五、七、九轮流程内 code-review；SHA-256 见 [artifact-receipt.json](artifact-receipt.json)）：保留前三轮全新上下文子代理评审（候选 `ead9152a`、修复范围 `ead9152a..e92a57c2`、`ff6ff748`）及后续报告和逐项处理；第十轮为本次接受候选的最终外部独立复审。
