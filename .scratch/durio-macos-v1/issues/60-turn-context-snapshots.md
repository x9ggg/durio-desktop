# 60：同一任务多轮对话与上下文快照

ID: 60
Type: task
Status: ready-for-agent
State: closed
Resolution: completed（协调者在集成分支核对通过后本地关闭；属本轮授权的技术交付，不代表 P1 用户验收）
Assignee: none
Blocked by: 52, 56
Parent: 47
Stage: P1
GitHub: none
GitHub last known: not-created
Sync: pending（仅本地发布；恢复后按真实映射同步正文、父子及阻塞关系）
Updated: 2026-11-04（协调者整合核对通过，本地关闭）

父规格：[47：P1 创建并运行](47-p1-create-and-run.md)。沿用其已确认范围、领域契约、验证规则与授权边界；编号为本地编号。

**What to build:** 延续 Session／Task，加载根说明文件，向下一 Turn 添加文件或选区并保存版本与来源。

**Blocked by:** [52：文件树操作与项目搜索](52-file-tree-and-search.md)、[56：重复提交与重连不重复执行](56-durable-command-replay.md)。

## Acceptance criteria

- [ ] 用户围绕同一目标连续输入时保留 Session／Task 身份，每次输入建立独立 Turn，Run 与输入来源可追溯；不再把每次输入伪装成全新目标。
- [ ] 按已定优先级加载 Workspace 根说明文件，并为命令发现／包管理器选择读取必要项目清单；读取不执行项目脚本，说明文本不扩大权限。
- [ ] 用户把文件或选区加入下一 Turn 时保存实际内容快照、版本与来源；文件后来变化不会重写已发送上下文。
- [ ] 上下文准备服从脏缓冲门控、资源访问和必要记录规则；失败不显示已发送，附件或说明来源缺失保持明确缺口。
- [ ] 验证多 Turn 身份延续、说明优先级、附件版本冻结与重开后的来源回读；当前不启用的压缩／摘要或扩展入口保持关闭。

## Scope and verification

只做单 Workspace 任务所需的上下文，不建设会话分支、项目记忆、全局规则管理或代码索引。

验证沿用[父规格的 Testing Decisions](47-p1-create-and-run.md#testing-decisions)与[18 行验收映射](47-p1-create-and-run.md#18-行验收映射)；本票通过只证明本切片，不自动宣告整个 P1 通过。领域依据：[票 22](22-project-workbench.md)、[票 7](07-agent-gateway.md)、[票 11](11-trace-and-usage.md)。以现行决议为准，原型与旧记录不覆盖父规格的收口顺序。

## Delivery record（2026-11-04，本地提交、未推送；待协调者整合核对）

实施者：Claude Code implementer 子 agent，worktree `/Users/nineofour/.codex/worktrees/durio-p1-t60/Durio-desktop`，分支 `codex/p1-60-turn-context-snapshots`，基线 `af1e6d7a`。测试与原生观察只用临时数据区、合成 Workspace、合成凭证、假上游；未调用真实模型，未读写 Keychain／凭证，未改 TCC、证书或签名；未推送、未写 GitHub；父票 47 未改。交付材料：[deliveries/60-turn-context-snapshots](../deliveries/60-turn-context-snapshots/README.md)（含接口摘要）。

Implementation commits: **COMMITS**

### 实现

| 部分                                | 内容                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                  |
| ----------------------------------- | --------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| 协议（`PROTOCOL_VERSION` 5→6）      | **新增** `control::RunContext { instructions: InstructionText[], projectFacts, history: PriorTurn[] }`，`HostFrame::StartRun` **新增字段** `context`，`input` 改为宿主组成的用户消息（附件快照块＋输入）。**新增** `app::TurnSubmission`、`AttachmentRequest`（`file`／`selection`）、`TurnView`、`ContextItem`、`ContextRole`、`ContextState`、`LineRange`；`RunSummary` **新增** `taskId`／`sessionId`／`turnId`／`turnSeq`，`RunDetail` **新增** `turn`。`RunAcceptance` 加 `#[expect(clippy::large_enum_variant)]`。经 `pnpm protocol:gen` 生成                                                                                                                   |
| 核心库                              | **1 条迁移**（`MIGRATIONS` 末尾，首行 `-- 票 60：`）：`turn.prompt_blob`（该 Turn 交给 Provider 的用户消息 Blob）、`buffer_decision.turn_id`（门控决定绑定的 Turn）、`turn_context` 表（来源路径／行范围、读取时版本、`sent`／`read`／`notLoaded`／`absent`／`missing`、快照 Blob、截断、原因）。旧 Turn 升级后为空，读作「未记录上下文」。`store/turns.rs`：继续 Task 时沿用 Session／Task／同 Provider 的 AgentInstance，另建 Turn 与 Run；Task 不存在、属于另一 Workspace、有未结束 Run、或准备历史期间有了新 Turn（`last_turn` 不符）都不受理且什么都不写；门控决定只绑定一次（本 Workspace、`sendTask`、`save`／`diskOnly`）。`batches` 升级用例同步撤掉新表与列 |
| 上下文准备（`turn_context.rs`）     | 根 `AGENTS.md`；没有时 `CLAUDE.md`；并存只用前者并记 `CLAUDE.md` 未加载；`AGENTS.md` 存在但读不到（Workspace 外链接、二进制、目录、含已知秘密）记缺口且不改用 `CLAUDE.md`；注入 ≤ 32 KiB，按字符边界截断并标明。读 `package.json` 的 `packageManager`／`scripts` 与根锁文件得出项目事实（只读、不执行），多种锁文件并存不判断。附件只接受 Workspace 内可读文本（单个 ≤ 32 MB、单 Turn ≤ 100 MB，票 11），选区须磁盘仍是其依据版本且该行范围包含选中文本；任一附件不能按原样发送则整次不受理。先核对全部附件再写 Blob，Blob 落盘后才由受理事务引用                                                                                                                     |
| 宿主（`run_manager.rs`、`main.rs`） | `start_run(&TurnSubmission)`（Tauri 命令改为 `off_main`）：幂等摘要覆盖 Workspace、Task、脱敏输入与附件（不含门控决定：重试时门控可能不再出现）；回执命中则不准备也不派发；否则准入→读历史（此前各 Turn 的用户消息 Blob 经 `get_verified`，缺失或损坏则不受理）→准备上下文→一个事务受理→派发带 `context` 的 `StartRun`。新增 `context_content(run, ordinal)` 与 Tauri 命令 `turn_context_content`（Blob 不存在为 `null`，损坏报错）                                                                                                                                                                                                                                   |
| Gateway                             | `hostResources` 把说明文件交给 Pi 的 `getAgentsFiles`、项目事实交给 `getAppendSystemPrompt`；历史以 `SessionManager.inMemory` 追加用户／assistant 消息，不写 Provider 数据目录；压缩、重试、缓存预热仍关闭。`hostFrame.ts` 在入口核对 `context` 形状                                                                                                                                                                                                                                                                                                                                                                                                                  |
| 界面                                | 发送框显示继续的 Task 与「这次是第 N 轮」，「新任务」清除；选中或刚发送的 Run 决定继续的 Task。文件树工具栏「加入下一 Turn」（选中文件）、发送框「加入编辑器选区」（`MonacoBinding.selection()`；未保存缓冲、Workspace 外、空选区给出原因）；附件可移除。发送门控把放行它的决定交给提交。Trace 新增「Turn 上下文」与「查看交给模型的内容」                                                                                                                                                                                                                                                                                                                            |

### 验收逐项

| 验收条目                                                                                               | 结论                                     | 证据                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                 |
| ------------------------------------------------------------------------------------------------------ | ---------------------------------------- | -------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| 1 同一目标连续输入保留 Session／Task，每次输入独立 Turn，Run 与输入来源可追溯                          | 已证明（自动＋原生）                     | `store::turns::tests::a_follow_up_input_continues_the_task_in_its_session_as_a_new_turn_and_run`、`a_task_that_cannot_take_the_next_turn_refuses_it_and_leaves_nothing_behind`、`a_send_gate_decision_is_bound_to_the_one_turn_it_let_through`；`run_manager::tests::turns::follow_up_turns_keep_the_task_and_carry_instructions_history_and_frozen_attachments`（真实 Pi：第 2 轮请求依次带第 1 轮用户消息、回复与本轮消息）；Gateway `the host-prepared context reaches Pi…`；原生 `native/` 第 2、5、6、7 项（两 Run 同 Task／Session／AgentInstance，各自 Turn） |
| 2 按优先级加载根说明文件，为命令发现／包管理器读取清单；不执行脚本，说明不扩权                         | 已证明（自动＋原生）                     | `turn_context::tests` 的说明文件四例与清单两例（含 `postinstall` 未执行）；`instruction_text_reaches_the_model_but_does_not_widen_what_a_command_may_touch`（AGENTS.md 声称扩权：文本到达模型，ToolCall 授权与无说明文件时相同）；原生第 6、7 项（CLAUDE.md 未加载、V2 在下一 Run 重读）                                                                                                                                                                                                                                                                             |
| 3 文件或选区加入下一 Turn 时保存内容快照、版本与来源；之后变化不改写已发送上下文                       | 已证明（自动＋原生，含真实 Monaco 选区） | `attached_files_and_selections_are_snapshotted…`、`the_turn_context_and_its_prompt_read_back_with_versions_after_the_store_is_reopened`；e2e 第 1 轮附件改动后仍读回 V1、第 2 轮历史仍带 V1；前端 `turnContextView.test.ts`；原生第 3、4、9 项（重启后读回 V1，磁盘已是 V2）                                                                                                                                                                                                                                                                                         |
| 4 上下文准备服从脏缓冲门控、资源访问与记录规则；失败不显示已发送；附件或说明来源缺失保持明确缺口       | 已证明（自动）；门控绑定未在原生界面走到 | 附件拒绝十例、快照保存失败、`a_turn_whose_context_cannot_be_prepared_is_not_accepted_and_nothing_is_sent`（无 Run、上游无新请求）；说明文件缺口四例；门控绑定见第 1 行；前端 `the gate decision that let a task through is handed to the send…`、选区来自未保存缓冲不加入；读回缺失 `a snapshot that is gone reads as missing…`                                                                                                                                                                                                                                      |
| 5 验证多 Turn 身份延续、说明优先级、附件版本冻结与重开后来源回读；未启用的压缩／摘要或扩展入口保持关闭 | 已证明（自动＋原生）                     | 上述用例；`upgrading_keeps_earlier_runs_as_tasks_with_unrecorded_context_that_can_still_be_continued`；每轮恰 1 次模型请求（e2e 与原生 `upstream-requests-summary.txt`）；Pi 设置 `compaction`／`retry` 关闭、不加载扩展未变                                                                                                                                                                                                                                                                                                                                         |

### 偏差、无效运行与首次失败

- **TDD：** 各行为先写测试、以桩取 RED（`red-gateway-ts`、`red-gateway-frame`、`red-store-2`、`red-context`、`red-host`、`red-host-2`、`red-ui-ts`／`-2`／`-3`／`-4`）再实现。**偏差：** ① 迁移本身先于其升级用例写成，`upgrading_keeps_earlier_runs…` 与 `batches` 升级用例的同步修改未取 RED；② 补杀变异／补覆盖的用例写在实现之后：`each_refused_acceptance_reads_as_its_own_reason`、`attachments_may_reach_the_limits_exactly_but_not_go_one_byte_over`、单轮任务与有效历史的断言。
- **测试修改：** 两条 Blob 库不可写用例（`when_the_trace_cannot_be_recorded…`、`a_trace_gap_asks_the_gateway…`）先保存本次输入的用户消息：受理前必须落盘的用户消息是本票新增事实，不保存时 Run 不受理，用例原意（中继记录失败）不变。e2e 授权比较按 Run 身份规范化每 Run 的临时目录（初版断言写错）。
- **测试用上限：** `READ_LIMIT`／`TURN_LIMIT` 在 `cfg(test)` 下缩为 64 KiB／200 KiB 以核对边界（产品值 32 MB／100 MB 不变）。
- **无效运行（保留）：** `red-store`（`check:evidence` 找不到 cargo）；`green-gateway-ts`（计划只列一项、两条直接构造 `startRun` 的用例缺 `context`）；`crapper-rust-invalid-no-lcov.txt`（lcov 目录不存在，覆盖为空）；`mutator-rust-*-invalid-cold-worker.txt`（mutator worker 冷构建超过超时，全部误记为 KILLED；手工施加 `turn_context.rs:78` 的 `>`→`>=` 实际存活，据此判定无效）；`pre-commit-quality-failed-eagain.txt`（与并行的 mutator 同时运行，`scripts/` 夹具测试 `spawnSync git EAGAIN`，属环境资源）。

### 检查与指标

**CHECKS**

### 未覆盖与继续条件

- 原生界面未构造：附件读取失败、选区版本过期、门控决定与 Turn 的绑定、说明文件缺口（均有自动测试）。
- 说明文件按 Workspace 关闭加载、全局指令、规则文件、README／子目录说明按需读取、ContextBreakdown 的 token 估算与移除以外的附件管理属于票 22 的后续分期，本票未做。
- 前一轮的工具调用与结果不进入后续 Run 的模型上下文：历史只含各 Turn 交出的用户消息与 Run 记录的回复（Provider 本地上下文每 Run 重建，票 03／10）；需要完整工具历史时由 61／71 另定。
- 协议 v6 与并行的票 57 可能都改 `PROTOCOL_VERSION`、`HostFrame`、`run_manager.rs`，合入时需对齐版本号。
- 待授权项：无。

## 原生补证（合并构建）

2026-11-04，原生补证 implementer 子 agent 在 worktree `/Users/nineofour/.codex/worktrees/durio-p1-native-60/Durio-desktop`（分支 `codex/p1-native-60`，基线 `7767e7fd`，已含 57、58、60 合并）上完成本节，只补原生证据，不改产品代码。上一节「原生」证据（`native/`）用的是 `9e3b5ce7` 之前的构建，之后 `9e3b5ce7`／`cc5a1b06` 与 58 的合并改动了 `turnContextView.ts`、`store/runs.rs`（`SUMMARY_SELECT` 列偏移修正）和 RunsPanel，所以在合并后的构建上重验。证据与逐项观察见 [deliveries/60-turn-context-snapshots/native-2](../deliveries/60-turn-context-snapshots/native-2/README.md)。

- **构建**：`desktop-check.sh build`（debug，`tauri/custom-protocol`），HEAD `7767e7fdbfe1d4bf841cfa22db9079091a98b532`。`durio-desktop` SHA-256 `8270d503dc8b10a772a6d196a7ecc034269d4e76a3736c34032e96663a41a4a6`，`durio-supervisor` SHA-256 `978f5ca9b29a5294b982ede80d5541cbe341c07b14314cdfb28d34288de0d718`。环境为隔离 HOME、假上游（端口 0）与合成凭证；未调用真实模型，未读写 Keychain，未改 TCC、证书或签名。
- **复核原有观察（成立）**：同一 Task 连续 3 个 Turn，Session、Task、AgentInstance 不变，每次输入各有 Turn 与 Run。文件树「加入下一 Turn」和真实 Monaco 选区（`src/a.ts` 第 1–3 行）都保存了快照。退出后把磁盘改为新版本再重开，Trace「Turn 上下文」仍读回发送时的内容。`AGENTS.md` 优先，`CLAUDE.md` 记为未加载并写明原因。`AGENTS.md` 改为 V2 后，下一 Run 重读。
- **合并后的 RunsPanel（成立）**：暂停中和已暂停时，暂停控件（暂停／继续、控制历史）与 Turn 上下文卡出现在同一 Trace 里。Run 列表的轮次、输入与暂停状态，与 `SUMMARY_SELECT` 同构查询的 `task_id`、`session_id`、`turn_id`、`turn_seq` 和未结束暂停逐列一致，没有错位。
- **验收 ④ 门控绑定（原生已走到）**：在 Monaco 修改 `notes.md`（已加入下一 Turn）但不保存，然后提交，出现门控对话框。三种选择的结果：
  - 「全部保存后发送」：快照是保存后的内容，`buffer_decision.turn_id` 绑定第 1 轮。
  - 「只用磁盘版发送」：快照是磁盘版，未保存修改没有出现在任何上游请求里，`turn_id` 绑定第 2 轮；第 3 轮也是这个选择，同样绑定。
  - 「取消」：没有 Run 和请求，输入与附件保留，`turn_id` 为空。

  Turn 上下文卡会说明当次的门控决定。

- **失败不显示已发送（附件缺失这一种）**：先把附件加入下一 Turn，再在磁盘上删除它，然后发送。界面显示「附件 extra.md 不存在」，没有 Run、请求和回执，放行它的门控决定也没有绑定。
- **问题**：未发现产品缺陷。旁注一处视觉问题：没有暂停历史的已完成 Run，Trace 顶部会渲染一个空的暂停卡底色块。
- **未覆盖**：以下路径没有在原生界面构造：门控「另存为…」（需系统保存面板，属人工检查缺口）、选区版本过期、说明文件缺口、记录门控决定失败、Run 受理后上游失败的界面。机器负载很高（load average 41→98），观察中没有出现计时问题。

## Closeout record（2026-11-04，本地关闭）

- 整合：合并 `b07e85f3`（与 57、58 实质冲突，迁移最终第 21 条，协议 v6；合并修正 SUMMARY_SELECT 暂停列偏移与别名重名），集成分支快进至 `7767e7fd`，合并提交 pre-commit `pnpm check` PASS（`checks/merge-1/`）。前置 52、56 已关闭。
- 协调者核对：本票原生观察的构建早于 `9e3b5ce7`，其后重构与合并影响原生结论，故在合并构建上补证（`7eddac4b`，`native-2/`）：原观察全部重现，Run 列表 Turn／暂停字段与核心库逐列一致，验收 ④ 的脏缓冲门控「全部保存」「只用磁盘版」「取消」三种决定绑定 Turn 已原生走通，附件缺失时不显示已发送。门控「另存为…」需系统保存面板，属已关闭票 51 的门控本身，协调者接受为人工检查项，不阻塞本票。选区版本过期、说明文件缺口、记录门控决定失败等只有自动证据。
- 偶发失败：合并时票 58 暂停用例首轮失败一次；诊断（`deliveries/p1-fix-pause-flake/`，修复经 `0b2ea416` 并入，集成 `0ff9ffaf`）确认根因是测试支撑里子测试进程重建监督器、替换父进程正在启动的二进制，不是产品缺陷，与本票 off_main、Turn 上下文准备及列偏移修正无关。
- 交接：[票 61](61-pi-coding-tools.md) 与 [票 71](71-history-and-trace.md) 的接口摘要见交付 README：历史只含此前各 Turn 交出的用户消息与 Run 回复，此前工具调用不进入后续 Run 上下文；快照读回缺失为 `null`、损坏报错。票 22 后续分期（说明文件开关、全局指令、规则文件、按需读取、token 估算）未做。
- 保留：升级用例与若干补杀变异用例写在实现之后等 TDD 偏差；Rust mutator 首轮冷构建超时整轮无效、`end -= 0` 无限循环手工结束记 KILLED、lcov 目录缺失的无效 crapper、mutator 并行导致的 hook `spawnSync git EAGAIN` 失败；两条「Blob 库不可写」旧用例改为先保存用户消息（意图不变）；TS 两个 `??`→`||` 等价存活。原生观察为 ad-hoc debug 构建，不代表 Tier A。
- 本次关闭不改父票 47，不代表 P1 阶段或 18 行验收通过；未推送、未写 GitHub。

## Comments

- 2026-11-03：用户确认 29 张纵向切片后，本票作为 47 的子票在本地发布；标题、范围与直接依赖沿用已确认方案。未认领、未实施、未提交、未推送或写 GitHub，父票 47 保持不变。
- 2026-11-03：票 51 交接（协调者登记）：发送前未保存门控的决定在 Run 受理前登记、不带 Run 身份，与 Turn 的绑定由本票处理。
- 2026-11-03：票 52 交接（协调者登记）：导航用 `editor.navigate(path, {line, column, version?})`；文件树选中项 `TreeState.selected`（相对路径），「添加到上下文」可放在树工具栏；编辑器选区尚未对外提供，需在 `MonacoBinding` 增加。
- 2026-11-04：前置 52、56 已关闭，认领实施；本票分支 `codex/p1-60-turn-context-snapshots`。未推送、未写 GitHub。
- 2026-11-04：implementer 完成实现与证据，本地提交于分支 `codex/p1-60-turn-context-snapshots`，见 Delivery record；State 保持 open。未推送、未写 GitHub。
- 2026-11-04：merger 整合：合并提交 `b07e85f3`（`codex/p1-remaining` `408f7630` 并入本票分支）；本票迁移排在票 57（第 19 条）、票 58（第 20 条）之后，最终为 `MIGRATIONS` 第 21 条；协议版本 `PROTOCOL_VERSION = 6`。冲突处理、调用方式调整与验证见合并提交信息与 `deliveries/60-turn-context-snapshots/checks/merge-1/`；首轮全包 `cargo test` 中 `pause::a_resume_whose_checks_fail_keeps_the_run_paused_until_they_pass` 失败 1 次（原始输出 `cargo-desktop-run-1-failed-first.txt`），其后 4 轮全包、单独 3 轮与 4 进程并发 16 轮均通过，未复现。未推送、未写 GitHub。
- 2026-11-04：原生补证 implementer 在合并构建（`7767e7fd`）上复核原生观察，并补走验收 ④ 的门控决定与 Turn 绑定，记录见「原生补证（合并构建）」与 `deliveries/60-turn-context-snapshots/native-2/`；未改产品代码，State 保持 open。未推送、未写 GitHub。
- 2026-11-04：协调者整合核对通过，本地 closed／completed，清除认领；见 Closeout record。
