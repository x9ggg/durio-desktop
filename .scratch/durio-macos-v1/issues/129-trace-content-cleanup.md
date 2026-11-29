# 129：追踪内容清理

ID: 129
Type: task
Status: ready-for-agent
State: closed
Resolution: completed（2026-11-29 用户接受）
Assignee: none
Blocked by: 126, 132
Parent: 125
Stage: P2
GitHub: none
GitHub last known: not-created
Sync: pending（2026-11-29 用户接受、本地 closed／completed 并合入 main；远端恢复并获授权后创建真实映射、同步实现／评审修复／原生验收／关闭并回读）
Updated: 2026-11-29（用户接受，本地合入 main）

父规格：[125：数据生命周期](125-data-lifecycle.md)。沿用其已确认范围、领域契约、测试接缝与授权边界；编号为本地编号。

**What to build:** 用户在 Run 列表里选中 Run，或选「某日期之前的全部」，点「清除…」做内容清理。删掉对话、请求、工具结果与附件，留下骨架、用量和费用。清理写进撤销与清除账本，快照恢复后重放，内容不会随旧核心库回来。

**Blocked by:** [126](126-blob-references-and-maintenance-job.md)（Blob 回收）、[132](132-run-list-pages-off-main-thread.md)（Run 列表的选择）。

## Acceptance criteria

- [ ] 经真实 Run 入口造出带 Trace 与附件的 Run，做内容清理后：
  - 用户输入原文、请求体、流事件、最终回复、工具参数与结果、附件，以及派生缓存都删除；
  - Run／Turn 的身份与关系、时间、状态、模型与 Provider、工具名与退出码、usage、费用与价格版本都保留；
  - 用量合计不变。
- [ ] Run 列表和 Trace 视图在原内容处显示「内容已清理」，不称完整；骨架里没有 Prompt 片段，也没有能还原已清内容的载荷。
- [ ] 改动批次与检查点不受影响。对已清理的 Run 再清理一次，没有额外效果。
- [ ] 进行中或暂停的 Run 不能清理，提示先结束；按日期选时自动跳过它们，并列出跳过了几个、为什么。
- [ ] 应用内确认框写明哪些附件仍被其他记录引用、因此仍在本机。
- [ ] 清理写一条账本。之后从清理前存下的快照做快照恢复，账本重放后结果与清理后一致，启动诊断写明「已按账本重放 N 条清除」。

## Scope and verification

规格第 5 节，以及第 6 节的账本部分：本票建立 `ledger/` 与快照恢复后的重放，130 复用。确认框里的应用内副本列表与「一并删除」由 130 加。先核实 Run、Turn、Session 的对应关系，以及 `turn.input` 之外还有哪些内联内容（规格「实施时需要核实的事实」第 2、3 条），还有账本重放应该接在快照恢复流程的哪一步。

验证沿用[父规格的 Testing Decisions](125-data-lifecycle.md#testing-decisions)：接缝 ①②③。本票通过只证明本切片。

## Comments

- 2026-11-28，实现（durio-impl-129，分支 `impl/129`，起点 `int/data-lifecycle-125` 的 `b07979ec4`；交回前并入 `f5d611125`（含票 128、131），合并提交 `1edcdc60d`）：
  - 核实的事实（规格「实施时需要核实的事实」第 2、3 条与账本接入点）：
    1. 每次受理都新建一个 Turn（`insert_turn_and_run`），Turn 与 Run 一一对应；Session、Task 由同一目标的后续 Turn 共用。所以清理一个 Run 可以就地清它自己的 Turn，不影响别的 Run。
    2. `turn.input` 之外的内联内容与 Blob 引用：`turn.prompt_blob`（交给 Provider 的用户消息）、`turn_context.snapshot_blob`（说明文件、项目清单、事实与附件的快照）、`attempt.request_blob`／`response_blob`（请求体与流事件）、`run.output`（最终回复，也是列表里的输出）、`tool_call.command`／`output_blob`、`tool_step.target`／`output_blob`（工具参数与结果）、`approval.purpose`（模型写的用途）。Run 列表的标题来源是 `turn.input`。磁盘上没有别的派生缓存：Pi 会话是 `SessionManager.inMemory`，每次由宿主按历史重建。
    3. 账本重放接在 `host.rs` 的启动流程里：核心库打开并迁移完成之后、`disable_rules_after_restore`（票 116）之前，由同一个待处理标记 `snapshot-restore-rules-pending` 触发，这时宿主还不受理命令。
  - 实现：
    - 存储表示：迁移（`store.rs` 的 `MIGRATIONS` 末尾，排在 132、126 之后）新增 `run.content_cleared_at`，NULL 为未清理。清理在一个事务里就地改写内容列（`store/cleanup.rs` 的 `clear`）：可空的置空（`run.output`、`tool_step.target`）；必填的文本写空串（`turn.input`、`tool_call.command`、`approval.purpose`）；必填或有语义的 Blob 引用改指一份空内容的 Blob（`attempt.request_blob`／`response_blob`、`tool_call`／`tool_step.output_blob`、`turn_context.snapshot_blob`、`turn.prompt_blob`）。`prompt_blob` 不置空，是因为它的有无表示受理时记录过上下文（票 60）。原内容的 Blob 解除引用后，由票 126 的维护作业过了宽限期回收。两处「降级再升级」夹具的撤销接在 `revert_blob_reference_indexes_for_test` 开头。
    - `CoreStore::clean_run_content`（`store/cleanup.rs:31`）有三种方式（`Cleaning`）：`Preview` 不提交；`Clean { whole }` 逐个选中时 `whole` 为真，有不能清理的就整次不做，按日期选时跳过；`Replay` 不论状态。进行中（`ended_at` 为空）与暂停（有未结束的 `run_pause`）的 Run 不清理，按原因列入 `skipped`。已清理的 Run 列入 `already_cleared`，没有额外效果。「仍在本机的附件」在同一事务里求出：清理之后，附件的 Blob 若仍被票 126 的任一引用列引用，就列入 `shared_attachments`。
    - 账本 `ledger.rs`：应用数据区的 `ledger/erasures.jsonl`，追加式。每条记类别（`contentCleanup`）、Run 身份与时间，在事务提交之前写入并落盘；写不成整次不做。条目是带 `kind` 标签的枚举 `Entry`，票 130 在里面加「彻底清除」。读取时，写到一半中断留下的末行（没有换行）不算。
    - 重放：`snapshot_restore::replay_ledger_after_restore`、`ledger::replay`。按协调者裁定重放全部条目，不按快照时间筛选：恢复后的那次启动迁移时会另存一份迁移前快照，它晚于账本条目，却仍含原内容，以后恢复它也必须重放。启动诊断的 N（`StartupReport.ledgerReplay`）记重放后起了作用的条数，不是这种启动时为 None。
    - 宿主：`trace_cleanup.rs` 的 `TraceCleanup::preview`／`clean`（按 132 的 `selected_runs` 求集合）；`Host.cleanup`；异步命令 `preview_content_cleanup`、`clean_run_content`（`main.rs`，经 `off_main`）。协议新增 `ContentCleanup`、`SkippedRun`、`CleanupRefusal`、`SharedAttachment`，以及 `RunSummary.contentClearedAt`、`StartupReport.ledgerReplay`（`pnpm protocol:gen`）。
    - 前端：「清除…」在独立组件 `ContentCleanupBar.tsx`，RunsPanel 里只挂一处；确认框在页面内，文案来自 `contentCleanupView.ts` 的 `confirmContentCleanup`，结果行来自 `cleanupOutcome`。原内容处显示「内容已清理」：列表的输入与输出（`runRow`）、Trace 标题（`traceState`，不称完整）、ToolCall 的命令与完整输出（`describeToolCall` 的 `cleared`）、Turn 上下文（`turnContextView` 的 `cleared`），请求与响应不再提供查看。启动诊断新增「撤销与清除账本」一步（`startupView.ts`）。
    - 接上票 131：`ExportRequest::cleared` 已删除，导出直接读 `run.content_cleared_at`（`store/export.rs:25` 的 `CLEARED`、runs 实体、`TraceSnapshot::content_cleared` 在 `:203`）。131 的「已清理只出骨架」用例改为先结束 run-a，再经真实的 `clean_run_content` 清理。131 在导出里置空的列比本票清理的范围宽：多了 `status_detail`、`attempts.error`、`turn_contexts.detail`、`tool_calls.detail`／`git_effects`、`tool_steps.detail`、`approvals.resources`／`detail`。导出更严没有坏处，所以保留，没有收窄。
  - 场景落点（规格「Trace 管理」行，路径相对 `apps/desktop/`）：
    - 内容清理 ②：`run_manager::tests::content_cleanup::cleaning_a_runs_content_deletes_what_was_said_and_keeps_the_skeleton_usage_and_cost`（`src-tauri/src/run_manager/tests/content_cleanup.rs:92`）。经真实 Gateway、Pi 与假上游，跑一个带说明文件、附件与工具调用的 Run。清理后 5 个合成片段都不在骨架 JSON 里；骨架与清理前逐项相同：身份与关系、时间、状态、Binding、每次 Attempt 的 usage 与价格版本、上下文的序号／角色／路径、改动批次与检查点、ToolCall 身份。请求、响应与工具输出的 Blob 由维护作业回收；与检查点内容相同的说明文件和附件快照随检查点留下。再清理一次没有额外效果。
    - 内容清理 ③：`src/contentCleanupView.test.ts:42`（列表与 Trace 显示「内容已清理」、不称完整）、`:52`（命令、完整输出、上下文内容）、`:141`（结果行）。
    - 清理的前提与跳过 ①：`store::runs::tests::cleanup::a_running_or_paused_run_is_never_cleaned_and_each_skip_says_why`（`src-tauri/src/store/runs/tests/cleanup.rs:44`）：预演什么都不改；逐个选中时整次拒绝并提示先结束；按日期选时清理其余的，并跳过进行中与暂停的，各自写明原因。③：`src/contentCleanupView.test.ts:120`。
    - 共享附件（确认框）②：`run_manager::tests::content_cleanup::an_attachment_another_run_also_sent_is_named_as_staying_on_this_machine`（`content_cleanup.rs:248`）。两个不调用工具的 Run 发了同一附件：只选其一时列出 notes.md，两个都选时不列；清理后，另一个 Run 的附件内容仍在 Blob 库。③：`src/contentCleanupView.test.ts:97`。
    - 清除不随快照恢复复活 ①：`host::tests::a_snapshot_restore_replays_the_ledger_so_cleaned_content_does_not_come_back`（`src-tauri/src/host.rs:1016`）。真实 `Host::start` 升级并留下含原内容的快照 → 清理 → 账本一条 → 启动被阻止 → 恢复 → 重放：`ledgerReplay` 为 1，`host.log` 有记录，Run 与清理后逐字段相同 → 普通启动不重放 → 再恢复那份更晚的快照，内容仍不回来。③：`src/startupView.test.ts:352`。
    - 导出已清理的 Run ①（接 131）：`trace_export::tests::a_run_whose_content_was_cleared_exports_only_its_skeleton_marked_as_cleared`（`src-tauri/src/trace_export/tests.rs:509`）。
    - 升级后数据仍在：`store::runs::tests::cleanup::upgrading_leaves_every_existing_run_uncleaned_with_its_content`（`cleanup.rs:90`），实现之后补写，没有 RED。
  - 验收条：①～③、⑤、⑥新实现；④新实现（宿主拒绝与跳过、界面文案）。
  - 证据 `.scratch/checks/129/`：
    - RED：
      - `red-host/`：宿主三条有效，桩返回空。同一次运行里的宿主重放用例因夹具把项目目录放在数据区内而被拒，不算 RED；修好夹具后重记为 `red-host-replay/`，有效。
      - `red-ui/`、`red-ui-startup/`：前端。
      - `red-export-2/`：131 接点。`red-export/` 因夹具里 run-a 未结束而被清理前提挡下，不算 RED。
    - 共享附件用例在 RED 之后改成了不调用工具的 Run：原写法会被检查点里同样的内容顺带满足，区分不出是不是另一个 Run 引用的。
    - GREEN：`green-host/`、`green-ui/`；`final-green-host/`（拆分 `clean_in` 之后的最终源码）；`green-export/`（合并之后）。
  - 变异（全部 KILLED，源码已还原并核对）：
    - 宿主，以 `final-green-host/` 为基线，见 `final-report-*.json`：
      - m1：保留工具命令；m2：保留请求 Blob；m3b：忽略暂停；m4：逐个选中时不整次拒绝；m5：附件一律列为共享；m6：不重放；m7：不写账本。
      - 拆分前另有一轮 `report-m*.json`。其中 m3 因 match 不完整编译失败，作废，改做 m3b。
    - 前端：u1b（逐个选中有跳过时仍可确认；u1 的诊断串选错，判 INVALID）、u2（已清理仍显示输出）、u3（重放一步总是显示）。
    - 导出：e1（`CLEARED` 不读标记）。
  - 度量（`metrics/`）：crapper 对不上 lcov（同票 126）。CC 取自 `crapper-rs.txt`／`crapper-ts.txt`，覆盖按函数行区间从 lcov 计算（`coverage-by-lines-rs.txt`／`-ts.txt`；Rust 覆盖取自 `cargo llvm-cov`，只跑本票 5 条宿主用例）。
    - Rust：`clean_in` CC 13、100%、CRAP 13.0；`clean_run_content` 10.0；`standing`、`clear` 8.0；`replay` 6.0；`append` 6.0（94.7%）；`sent_attachments` 5.0；`entries` 4.0（93.3%）；其余不超过 3。
    - TS：`describeToolCall` 11.0（原有 CC 9，本票加了两处 `cleared` 分支）；`confirmContentCleanup` 8.0；`traceState` 6.0；`turnContextView` 6.0；`runRow` 5.0；其余不超过 3，均 100%。
    - 未覆盖的分支：账本末行残缺与条目无法解析时的报错，没有用例。
  - 提交与检查：
    - 产品提交 `4d64953e9` 通过提交 hook 的 `pnpm check`（`commit/pre-commit-2.log`）。第一次提交（`commit/pre-commit.log`）的唯一失败是 `run_manager::tests::jobs::revoking_the_approval_of_a_keep_retry_collects_its_job`（「the call's output is absent」），原因是端口 60667 已占用，服务未启动，与本票无关（裁定 A6 纠正：原记录写成负载下偶发）。本分支单跑 3/3 通过；集成分支 `f5d611125` 的临时 worktree 上单跑 5/5 通过，用完已删除；第二次全量也通过。本票没有改它。
    - 合并提交 `1edcdc60d` 通过 hook 的 `pnpm check`（`commit/pre-commit-merge.log`）：Rust 合计 1352 通过／0 失败／26 ignored，其中 durio-desktop 1220／0／22。
  - 备注：
    1. 骨架里保留了 `run.status_detail`、`attempt.error`、上下文文件的 SHA-256 与大小、`run_event.digest`。它们是状态与完整性信息，不能还原内容；但错误摘要可能转述上游错误体，摘要能用来核对对内容的猜测。要不要也清，请裁定。
    2. 继续一个 Task 时，宿主按历史重建 Pi 会话：已清理的 Turn 的输入和回复是空串，不会再交给模型。
    3. 清理在事务提交之前写账本：如果账本写成而提交失败，以后恢复快照时，这条会把用户要求过的清理补做。
    4. 删除是普通的文件删除，不是安全擦除，确认框里写明了。
  - 未验证：原生复验由协调者在 cmux 里做。步骤：
    1. 在本分支 HEAD 构建（`pnpm --filter @durio/desktop tauri build`），用隔离 HOME 启动。
    2. 配置假上游，在一个 Workspace 里放 AGENTS.md 与 notes.md，加附件发送 `<文字> durio-fake:shell-ok`；再加同一附件发送一次不含场景标记的输入。
    3. 勾选第一个 Run，点「清除…」，核对确认框：删留范围、notes.md 仍在本机。确认后，列表与 Trace 显示「内容已清理」，用量合计不变。
    4. 运行中的 Run 不能确认；按日期选时列出跳过的个数与原因。
    5. 退出，用 `sqlite3` 把 `core.db` 的 `user_version` 改为 99，再启动。在启动页恢复迁移前快照，重启后核对启动诊断「已按账本重放 1 条清除」，Run 仍显示「内容已清理」。
  - 未推送，未写 GitHub；State、Status、验收框未改。
- 2026-11-28，合并（durio-merge-129）：`impl/129`（HEAD `b804feefc`，含产品提交 `4d64953e9` 与合并提交 `1edcdc60d`）以 `--no-ff` 并入 `int/data-lifecycle-125`，合并提交 `1f06d7813`。`impl/129` 已包含集成分支原 HEAD `f5d611125`，无冲突。
  - 检查：复用实现者合并提交 `1edcdc60d` 的提交 hook `pnpm check`（`.scratch/checks/129/commit/pre-commit-merge.log`，`exitCode` 0，Rust 合计 1352 通过／0 失败／26 ignored）。依据：合并结果的整棵树与 `impl/129` HEAD 完全相同（`git diff impl/129 1f06d7813` 为空），`b804feefc` 相对 `1edcdc60d` 只改 `.scratch/`。
  - 已删除 worktree `.claude/worktrees/impl-129`，分支 `impl/129` 保留。未推送，未写 GitHub。
- 2026-11-28，评审修复（`impl/125-review-fix`）：修复范围见 `~/Durio-artifacts/p2-125-int/review/fix-scope.md`（裁定人 gpt-6.2-astra，用户授权），评审报告 `review/code-review.md`。证据在 `.scratch/checks/125-review-fix/<条目>/`，CRAP 与变异见 `.scratch/checks/125-review-fix/metrics/README.md`。每个提交的 pre-commit 都跑过完整 `pnpm check` 并通过；未推送，未写 GitHub；State、Status、验收框未改。
  - P-1＋存疑⑤（`1f96ecf1a`）：内容清理同时按位置清掉各版本计划与用户确认里该 Turn 的输入摘录，以及该 Run 检查结果里的问题文本，原处写「内容已清理」；确认处两边都是这个占位时，不再判为仍然适用。草稿带上起草时读到的 Turn，保存时在同一把锁内按此刻重述，旧草稿不会把已清内容写回。
  - P-2＋P-8（`4f50e3908`）：清理工具调用命令，以及本 Run 经 `dev_server` 启动、只属于它的会话命令；同时重绑待核对对象的 binding：原先适用的解除仍然适用，原先已失配的仍然失配。界面显示「命令内容已清理」。
  - P-3（`469f9b63e`）：清理与彻底清除共用同一个进程谓词，已登记但尚未交出的调用也算仍在运行；迟到的检查证据不写回问题文本，迟到的 Attempt 响应改指空内容，结局与用量保留。
  - T1（`d705883d7`）＋T1b（`17951ad30`，裁定 T1b）：清掉导出视为内容的自由文本；审批资源只清 requested、resolved，保留 action，因此 `keeps` 与界面上保留作业的说明不回退；已清理 Run 的批准不再参与授权匹配。
  - T3（`8b1cd0da7`）＋T3b（`76fec7f3a`，裁定 T3b）：账本已落盘而核心库提交失败时，提示「当前清理未完成，意图已记账，恢复后会补做（原因）」；其余执行失败写「内容清理未完成：原因」，界面原样显示宿主给出的这句话。
  - T4（`15de40a03`）：本票记录中首次 hook 失败的原因改为「端口 60667 已占用，服务未启动，与本票无关」。
  - P-15（`b033c61f2`）：已清理 Run 的审批卡片，用途、命令和资源处显示「内容已清理」。
  - D-2（`25e7e08a4`）：内容清理的确认框列出可能仍含原文的应用内副本及其时间，默认保留；逐份勾选的才删除整份；写明账本防止恢复后内容复活，外部导出与 Time Machine 由用户自行管理。
- 2026-11-29，协调者：已并入 `int/data-lifecycle-125`，评审修复也已并入。State 记为「已实现，待用户接受」。原生验收还没有做，要在 cmux 里做，记为未验证。待确认的现状、裁定与已知限制汇总在[规格 125 的 Comments](125-data-lifecycle.md#comments)。未推送、未写 GitHub。
- 2026-11-29，协调者（原生验收）：原生没有失败项。确认框、清理后的显示、用量与费用保留、命令原文不再显示、账本、逐个选中与按日期选的拒绝和跳过、快照恢复后不复活，都通过。未验证的一小项是审批资源路径与保留作业授权的显示（没有造出带审批的 Run），Astra 裁定按「原生未验证，自动证据通过」接受。100 万条 Run 上按日期全选的预演 20 分钟没有出确认框，记进[票 133](133-cleanup-preview-lock-time.md)，Astra 裁定不妨碍接受本票。记录见[规格 125 原生验收](../deliveries/125-data-lifecycle/native-20261129/README.md)。
- 2026-11-29 用户在提问框中选择「接受并快进 main」：接受本票；待确认的现状与已知限制按[规格 125 的 Comments](125-data-lifecycle.md#comments)所列一并接受。`main` 从 `dd21ea0ef` 以 `git merge --ff-only` 快进到 `int/data-lifecycle-125` 的 `87a9c2d44`，[合入回读](../deliveries/125-data-lifecycle/main-merge.json)；原生验收见[记录](../deliveries/125-data-lifecycle/native-20261129/README.md)。未推送、未写 GitHub。
