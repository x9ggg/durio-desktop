# 131：Trace 导出与范围越权

ID: 131
Type: task
Status: ready-for-agent
State: closed
Resolution: completed（2026-11-29 用户接受）
Assignee: none
Blocked by: 132
Parent: 125
Stage: P2
GitHub: none
GitHub last known: not-created
Sync: pending（2026-11-29 用户接受、本地 closed／completed 并合入 main；远端恢复并获授权后创建真实映射、同步实现／评审修复／原生验收／关闭并回读）
Updated: 2026-11-29（用户接受，本地合入 main）

父规格：[125：数据生命周期](125-data-lifecycle.md)。沿用其已确认范围、领域契约、测试接缝与授权边界；编号为本地编号。

**What to build:** 用户在 Run 列表里选中 Run，或选「某日期之前的全部」，点「导出…」，选一个目录。得到一个应用外可读的导出包：manifest、按实体的 JSONL、附件与映射、`usage.csv`。导出经过脱敏扫描。同时证明 Run 里的 Agent 读不到 durio 存下的 Trace。

**Blocked by:** [132](132-run-list-pages-off-main-thread.md)（Run 列表的选择）。

## Acceptance criteria

- [ ] 导出用一个读事务的一致快照生成：
  - `manifest.json`：格式版本、范围、时间点、应用版本、脱敏说明、缺口清单；
  - 按实体的 JSONL；
  - `attachments/`：按内容标识命名，并附映射；
  - `usage.csv`。

  这些内容与实际记录一致，引用关系保留，不重复算账。

- [ ] `usage.csv`：每次 Attempt 的每个测量版本一行，另附按 Run 和按币种的小计行。缺失值留空，并有一列说明「未上报」「估算」或「真实为 0」，不写成 0；列出覆盖范围。
- [ ] 已清理内容的 Run 只导出骨架，并标「内容已清理」。导出不含凭证、Provider 私有状态与索引。如果 129 尚未合入，用直接写入「已清理」状态的夹具验证这一条。
- [ ] 目标目录由用户每次选择。脱敏扫描命中已知凭证时导出失败并说明原因，不留半成品目录；正常导出的目录里没有已知凭证明文。
- [ ] 经真实 Run 入口，Run 里读应用数据区里的核心库、Blob 与 `ledger/` 被拒。

## Scope and verification

规格第 7、8 节。先核实诊断导出的脱敏扫描（`diagnostics/export.rs`）能否直接用于导出目录，以及 Seatbelt 禁区（`supervisor.rs:479-488`）是否覆盖整个应用数据区。授权只读查询接口不在本票范围。

验证沿用[父规格的 Testing Decisions](125-data-lifecycle.md#testing-decisions)：接缝 ①②③。本票通过只证明本切片。

## Comments

- 2026-11-28，实现（durio-impl-131，分支 `impl/131`，起点 `int/data-lifecycle-125` 的 `8935a0f2c`）：
  - 先核实：①Seatbelt 禁区 `Supervisors::denied()`（`supervisor.rs:479-488`）取的是 `self.area.root()`，覆盖整个应用数据区，`ledger/` 落在其中自动覆盖；监督器的 profile 本身是 deny-default（`crates/supervisor/src/seatbelt.rs:106`），数据区也不在任何读授权里，禁区是授权与数据区重叠时的最后一道。②诊断导出的扫描（`diagnostics/export.rs` 的 `sanitize`）只把命中替换成 `[REDACTED]`，不会让导出失败，不能直接用于导出目录。导出复用同一凭证集合（`KnownSecrets` 的 `Redactor`），按 `redact_bytes` 是否改动字节判定命中。
  - 实现：
    - 快照（`store/export.rs`）：`CoreStore::trace_snapshot`（`:155`）对同一核心库另开只读连接并开读事务（WAL），只在开始时占核心库锁，之后的读取与写盘都不占宿主连接。`ENTITIES` 列出 13 类实体（runs、tasks、sessions、turns、turn_contexts、model_requests、attempts、tool_calls、tool_steps、approvals、run_events、run_event_gaps、price_rules），每行按核心库列名与原值导出；每类声明标识列、Blob 列与内容列。选择的 Run 集合在同一快照里经 `store::runs::selected_runs` 求出（从 `CoreStore::selected_runs` 抽出的同一函数，票 132 的行为不变）。`store::runs::binding`／`model_requests` 与 `store::prices::price_book` 改为模块内可见，供快照复用。
    - 导出（`trace_export.rs`）：`export`（`:62`）在用户所选目录下先写 `.durio-trace-export-<毫秒>.partial`，依次写实体 JSONL、`attachments/`（按 SHA-256 命名）与 `attachments.jsonl`（每个附件被哪个实体、哪一行、哪一列引用；同一内容只存一份）、`usage.csv`、`manifest.json`（格式版本、范围与所选 Run、时间点、应用版本、脱敏说明、内容已清理的 Run、缺口清单、各文件条数）。随后扫描全部文件，命中已知凭证即删除临时目录并报「导出内容含已知凭证（<文件>），已取消导出，没有留下导出目录」，原因里不含凭证本身；通过后才改名为 `durio-trace-export-<毫秒>`。读 Blob 用现有 `BlobStore::get_verified`：NotFound 记「内容缺失」，InvalidData 记「内容损坏」，缺口不写文件。Run 的 `trace_gap` 与事件流缺口也进缺口清单。
    - `usage.csv`：每次 Attempt 的每个测量版本（final／snapshot／late）一行，没有任何 usage 时一行 `none` 说明原因（未上报／进行中／宿主退出时未记录）；空值留空，`value_note` 逐字段写「未上报」「真实为 0」，累计快照与迟到报告标「不计入小计」「不计价」；费用列只在最终报告行，写「估算（参考费用，非实际扣款）」或「无法计价：<原因>（不计为 0）」。另有按 Run 的小计行（只累加最终报告，未齐时写「已知小计，另有 N 次 Attempt 未上报」，`coverage` 写「N 次 Attempt 中 k 次有最终 usage 报告」）与按币种的小计行（只有金额，token 不重复列）。计价 `attempt_cost`／`could_apply` 按 `costView.ts` 的口径移植到宿主。
    - 命令与入口：`RunManager::export_runs`（`run_manager.rs:1517`），`export_runs(workspaceId, selection)`（`main.rs:666`）是异步命令：每次弹出系统目录面板（`choose_path`），取消时返回 null，导出经 `off_main` 在阻塞线程上进行。协议新增 `TraceExport`。前端 `traceExportView.ts`（`exportPicked`、`exportLine`）与独立组件 `TraceExportButton.tsx`，挂在 `RunPickBar` 里一行（`RunsPanel.tsx:502`），与 129 的「清除…」分开。
    - 计价共用用例表（协调者 2026-11-27 裁定）：`apps/desktop/src/fixtures/attemptCost.cases.json` 21 条，`costView.test.ts:277` 与 `trace_export::tests::the_reference_cost_follows_the_case_table_shared_with_the_interface` 逐条读取并断言相同结果。
  - 给 129 的接点：「内容已清理」目前不在核心库里。`ExportRequest::cleared` 由调用方给出，正式路径 `RunManager::export_runs` 传 `&[]`（`run_manager.rs:1537`）；实体查询里的 `CLEARED`（`store/export.rs:26`，即 `?2`）是唯一读取点。129 并入后，后并入的一方把 `CLEARED` 换成读 Run 的清理标记、删掉 `cleared` 参数即可，骨架规则（`Entity::content`／`blobs` 置空并加 `contentCleared: true`）不变。
  - 场景落点（规格「Trace 管理」两行）：
    - 导出可读（①②）：`trace_export::tests::exporting_picked_runs_makes_one_directory_whose_records_and_attachments_match_the_store`（`apps/desktop/src-tauri/src/trace_export/tests.rs:305`，manifest、JSONL、引用关系、共享附件只存一份及其映射）；`…::usage_csv_has_a_row_per_measurement_and_subtotals_by_run_and_currency_with_gaps_left_empty`（`:409`，CSV 空缺不写成 0）；`…::the_export_reads_one_snapshot_and_misses_what_is_written_after_it_began`（`:438`）；`…::a_missing_or_corrupt_attachment_is_listed_as_a_gap_and_not_exported_as_complete`（`:476`，缺口清单）；`…::a_run_whose_content_was_cleared_exports_only_its_skeleton_marked_as_cleared`（`:512`，已清理的 Run 只出骨架，夹具直接给出「已清理」）；`…::the_reference_cost_follows_the_case_table_shared_with_the_interface`（`:614`）；接缝 ②：`run_manager::tests::trace_export::a_real_run_exports_its_trace_tool_output_and_attachment_without_the_upstream_credential`（`apps/desktop/src-tauri/src/run_manager/tests/trace_export.rs:25`）。
    - 范围越权（②，以及导出脱敏 ①②）：`run_manager::tests::trace_export::a_command_inside_a_run_cannot_read_the_core_store_a_blob_or_the_ledger`（`run_manager/tests/trace_export.rs:105`，经真实 Run 入口读 `core.db`、一个真实 Blob、`ledger/` 下的文件，以及列出 `blobs/`、`ledger/`，均被拒）；`trace_export::tests::a_known_credential_in_the_export_fails_it_and_leaves_no_directory_behind`（`trace_export/tests.rs:569`，命中即失败、不留目录，正常导出无凭证明文）；上面 `:25` 的真实 Run 导出核对了导出目录里没有上游凭证。
    - 前端（③）：`apps/desktop/src/traceExportView.test.ts:8`（向宿主交选择、导出说明与缺口条数）、`:24`（取消不显示、失败说明原因）；`costView.test.ts:277`（共用计价表）。
  - 证据 `.scratch/checks/131/`：RED `red-host/`（6 条 TEST_FAILED，桩返回「未实现」）、`red-ui/`（2 条 TEST_FAILED，桩返回 cancelled 与空串）；GREEN `green-host/`、`green-ui/`；合并 `b07979ec4` 后的变异基线 `baseline-host/`、`baseline-ui/`；拆分函数后的最终源码 `final-host/`、`final-ui/`。共用计价表与两条接缝 ② 用例是在 GREEN 之后按协调者裁定补的，没有有效 RED，由下面的 h4、h7b 证明能失败；接缝 ② 的越权用例验的是已有的 Seatbelt 行为，按「已满足的只补证据」处理。
  - 变异（`mutate.py` 施加并用 git 还原；host 以 `baseline-host/` 为基线，前端以 `baseline-ui/` 为基线；报告 `report-*.json`）：
    - h1 扫描不判命中、h6 失败时不删临时目录：均被 `:569` 杀死。h2 已清理的 Run 不剥内容：被 `:512` 杀死。h3 去掉读事务：被 `:438` 杀死（第一轮诊断串选在后一条断言上判 INVALID，用 `-b` 重比为 KILLED）。h4 首版不再填补历史：被共用表用例杀死。h5 累计快照也计价：被 `:409` 杀死。
    - h7 只把应用数据区移出禁区：**存活**。原因见上面的核实①：profile 是 deny-default，数据区本不在读授权里。h7b 把数据区加进只读授权并移出禁区：KILLED，但杀死它的是启动 Run 前的隔离自检（「隔离自检未通过（边界内对应用数据区的访问没有被拒绝…」，Run 不受理），不是探针里的读取断言。
    - 前端 u1 不显示缺口条数、u2 取消当作完成：均 KILLED（u2 第一轮诊断串为空判 INVALID，`-b`／`-c` 用实际报错重比）。
  - 度量（`metrics/`）：Rust 覆盖取自 `cargo llvm-cov` 只跑 `trace_export::`（含接缝 ② 的两条）（`lcov.info`、`crapper-rs.txt`）。第一轮 `write_usage` CRAP 14、`save_attachments` 12，拆出 `write_run_usage`、`save_attachment` 后：`write_package` 9.0（97.6%）、`attempt_cost` 9.0、`write_usage` 9.0、`each_row`／`save_attachments`／`scan`／`Tally::run_row` 8.0，其余 ≤ 7.1。覆盖不足 100% 的有 `run_cost`（58.3%，多币种分支未覆盖）、`gap_of`（54.5%，事件流缺口分支未覆盖）、`json_value`（75%，REAL／BLOB 列）、`none_note`（66.7%）。TS 取自 Node 内置覆盖只跑 `traceExportView.test.ts` 与 `costView.test.ts`（`crapper-ts.txt`、`lcov-ts.info`）：`exportLine` 8.0、`exportPicked` 3.0，均 100%。拆分在变异之后，`final-host/` 证明拆分后行为不变。
  - 备注（需裁定或知会）：
    1. 导出包位置：所选目录下新建 `durio-trace-export-<毫秒>`，不覆盖已有目录；没有拒绝选在应用数据区里（诊断导出有这条，本票原文没要求）。
    2. 内容已清理的 Run 置空的列：runs.output／status_detail、turns.input、turn_contexts.detail、attempts.error、tool_calls.command／detail／git_effects、tool_steps.target／detail、approvals.resources／purpose／detail，以及全部 Blob 列；usage 原文与计数保留。129 若认定的「内容」范围不同，以 129 为准改 `ENTITIES`。
    3. 不导出：代码检查点与改动批次、凭证库、`providers/`、索引。`runs.jsonl` 保留 `relay_endpoint`（不含 token）与 `credential_source`（来源说明，不含值）。
    4. 按 Run 的小计在多币种时金额留空，只在 `cost_note` 里分列；没有总计行，不同币种不相加。
    5. 换算（汇率）不进 CSV，只出原币种参考费用。
  - 提交与合并：产品提交 `fda29e386` 通过提交 hook 的 `pnpm check`（日志 `commit/pre-commit.log`）；合并 `int/data-lifecycle-125` 的 `b07979ec4`（票 126）无冲突，合并提交 `d73d82931`；拆分函数与证据提交 `0cbaef928`（hook 的 `pnpm check` 通过，`commit/pre-commit-2.log`）；再合并 `1c49e8da6`（票 128）无冲突，合并提交 `db8561bee`。合并后完整 `pnpm check` exit 0（`merged/pnpm-check.log`，durio-desktop 套件 1215 通过／0 失败／22 ignored），本票用例重跑 PASS（`green-merged-host/`、`green-merged-ui/`）。
  - 未验证：原生复验由协调者在 cmux 里做。步骤：①在本分支 HEAD 构建（`pnpm --filter @durio/desktop tauri build`）；②用带真实模型凭证的隔离 HOME 启动（凭证 env 文件只 source），跑一个带附件与工具调用的 Run；③在 Run 列表勾选它（或选一个日期），点「导出…」，在系统面板里选一个目录，核对选择栏下的「已导出 N 个 Run 到 …」；④在 Finder／终端里用普通工具打开 `manifest.json`、`*.jsonl`、`attachments.jsonl` 与 `usage.csv`（Numbers 或 `column -s, -t`），核对附件文件名与映射、CSV 空格不为 0；⑤再导出一次后取消面板，确认没有新目录。「已清理的 Run 只出骨架」要等 129 并入后才能在原生界面上看到。未推送、未写 GitHub；State、Status、验收框未改。
- 2026-11-28，合并（durio-merge-131）：`git merge --no-ff impl/131` 将 `impl/131` 的 `90a003bf8` 并入 `int/data-lifecycle-125`，无冲突，合并提交 `f1f1bb7e5`（合并前集成分支 HEAD 为 `1c49e8da6`）。检查：合并结果的产品文件（排除 `.scratch/`、`docs/`）与 `impl/131` HEAD 逐字相同（`git diff --quiet impl/131 HEAD -- . ':!.scratch' ':!docs'`），因此复用实现者的合并后 `pnpm check`，没有重跑。日志为 `.scratch/checks/131/merged/pnpm-check.log`：`protocol:check`、`format:check`、`docs:check`、`typecheck`、`lint:rust`、`test` 全部跑完，所有 Rust `test result` 都是 0 failed，Node 套件均为 fail 0（apps/desktop 626／626），没有 ELIFECYCLE，可认定 exit 0。State、Status、验收框未改。
- 2026-11-28，评审修复（`impl/125-review-fix`）：修复范围见 `~/Durio-artifacts/p2-125-int/review/fix-scope.md`（裁定人 gpt-6.2-astra，用户授权），评审报告 `review/code-review.md`。证据在 `.scratch/checks/125-review-fix/<条目>/`，CRAP 与变异见 `.scratch/checks/125-review-fix/metrics/README.md`。每个提交的 pre-commit 都跑过完整 `pnpm check` 并通过；未推送，未写 GitHub；State、Status、验收框未改。
  - P-9＋D-5（`99028a662`、补测 `62ca982a0`）：导出包先在数据区的 `export-staging/` 里生成并扫描；同卷改名发布，跨卷则复制已扫描的字节，复制完整后再改名为正式目录，不覆盖已有目标。启动时只清理本应用命名的暂存。补了两条用例：启动时的清理，以及 EXDEV 时改为复制（改名函数作为参数注入）。
  - T2（`e52f3f6dd`）：所选目录在应用数据区内（含经别名指向的情况）时拒绝导出并说明原因。
  - P-12（`10baeb368`）：usage.csv 中以 = + - @ 开头的非数值文本前加 `'`；JSONL 保留原文。
  - P-11（`fea58b756`）：导出在取快照前持有 ExportHold，期间 Blob 回收不删除任何 Blob（计为 deferred），不占核心库写锁。
  - D-4（`07500875c`）：导出前按此刻的来源再选用一次：启用且获准读取的来源读取凭证并纳入扫描集，停用或撤权的来源不读；适用来源读不出凭证时停止导出；manifest 用 `redactionCoverage` 写明扫描覆盖了哪些凭证。「读不出即停止」和「停用／撤权不读」两个分支的用例在 D-4 补测提交里（`an_export_whose_enabled_credential_cannot_be_read_stops_and_writes_nothing`、`an_export_with_the_service_disabled_or_revoked_does_not_read_its_credential`，证据见 `.scratch/checks/125-review-fix/D-4-coverage/`；RED 是临时改坏分支取得的）。
- 2026-11-29，协调者：已并入 `int/data-lifecycle-125`，评审修复也已并入。State 记为「已实现，待用户接受」。原生验收还没有做，要在 cmux 里做，记为未验证。待确认的现状、裁定与已知限制汇总在[规格 125 的 Comments](125-data-lifecycle.md#comments)。未推送、未写 GitHub。
- 2026-11-29，协调者（原生验收）：原生 8 条通过，1 条未验证。通过的是导出包的内容与可读性、已清理 Run 只出骨架、CSV 空缺、包里没有凭证明文、导出目录在应用数据区内被拒、Run 里读核心库、Blob 与 `ledger/` 被拒。未验证的是「命中凭证即导出失败」：凭证在入库前就被替换，原生路径上造不出命中，Astra 裁定按「原生未验证，自动证据通过」接受。记录见[规格 125 原生验收](../deliveries/125-data-lifecycle/native-20261129/README.md)。
- 2026-11-29 用户在提问框中选择「接受并快进 main」：接受本票；待确认的现状与已知限制按[规格 125 的 Comments](125-data-lifecycle.md#comments)所列一并接受。`main` 从 `dd21ea0ef` 以 `git merge --ff-only` 快进到 `int/data-lifecycle-125` 的 `87a9c2d44`，[合入回读](../deliveries/125-data-lifecycle/main-merge.json)；原生验收见[记录](../deliveries/125-data-lifecycle/native-20261129/README.md)。未推送、未写 GitHub。
