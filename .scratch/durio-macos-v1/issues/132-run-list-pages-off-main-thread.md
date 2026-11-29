# 132：Run 列表分页、不在主线程执行，以及选择

ID: 132
Type: task
Status: ready-for-agent
State: closed
Resolution: completed（2026-11-29 用户接受）
Assignee: none
Blocked by: none
Parent: 125
Stage: P2
GitHub: none
GitHub last known: not-created
Sync: pending（2026-11-29 用户接受、本地 closed／completed 并合入 main；远端恢复并获授权后创建真实映射、同步实现／评审修复／原生验收／关闭并回读）
Updated: 2026-11-29（用户接受，本地合入 main）

父规格：[125：数据生命周期](125-data-lifecycle.md)。沿用其已确认范围、领域契约、测试接缝与授权边界；编号为本地编号。

**What to build:** 有 100 万条 Run 时主界面也能很快操作：Run 列表按页读取、滚动加载，读取不在主线程执行。列表提供多选与「某日期之前的全部」两种选法，供 129–131 的清除与导出共用。

**Blocked by:** None（可立即开始）。

## Acceptance criteria

- [ ] `list_runs` 按页返回：每页 100 条，新的在前，用键集翻页。翻页期间有新 Run 写入时，不重复、不遗漏。
- [ ] 命令是异步命令，数据库读取放在阻塞线程，不在主线程执行。自动测试走真实的命令与运行时路径（教训见票 123）。
- [ ] 前端滚动到底时加载下一页；原来依赖全量列表的地方改用按身份读取，行为不变。
- [ ] Run 列表可以多选，也可以选「某日期之前的全部」。后者由宿主按日期求出 Run 集合，不靠前端翻完全部页。
- [ ] 原生复验：用 114 原生验收的 da-E 夹具（`/Users/nineofour/Durio-artifacts/p2-114-int/native-a/tools/bigstore.py` 重建，100 万条 Run），进入主界面后 2 秒内可以操作，列表首屏显示，滚动能加载下一页。

## Scope and verification

规格第 9 节。先核实前端哪些地方依赖全量列表。选择只提供选法与选中集合；「清除…」「导出…」的动作由 129–131 加。

验证沿用[父规格的 Testing Decisions](125-data-lifecycle.md#testing-decisions)：接缝 ① 与 ③；2 秒这一条靠原生复验，不在自动测试里计时。本票通过只证明本切片。

## Comments

- 2026-11-27，实现（durio-impl-132，分支 `impl/132`，起点 `int/data-lifecycle-125` 的 `dd21ea0ef`）：
  - 先核实：①前端依赖 `list_runs` 全量列表的有 5 处：`RunsPanel` 的列表本身、`composerTask`（续作说明）、`selectedReviewSession`（本会话批次）、`followToolCallJumps`（提交历史／操作记录跳到 ToolCall）、`readTaskUsage`（Task 用量，另有 Rust 端到端用例 `price_history.mjs` 走它）。②在 114 的 da-E 形状上实测（`bigstore.py` 造 100 万条 Run 并迁移到当前版本）：按 rowid 取 100 条只要 1 ms，但 `SUMMARY_SELECT` 的轮次列逐行数整条 Task，单页 15–17 秒；只给 `run(task_id)` 加索引仍要 5.7 秒，因为 da-E 的 100 万条 Run 都在同一个 Task 里。`model_request`、`tool_call` 的 `run_id` 已有唯一约束带来的索引，不是瓶颈。
  - 实现：
    - 宿主：`CoreStore::run_page`（`store/runs.rs:366`）按 Workspace 读一页 100 条，新的在前，用 rowid 键集翻页，`next` 为 None 表示没有更早的。`selected_runs`（`:388`）求选择对应的 Run 集合：选中的若干 Run 只留本 Workspace 里存在的；「某时刻之前」按 `accepted_at` 在核心库里求出。`task_runs`（`:413`）按 Task 读取。`RunManager` 同名三个方法（`run_manager.rs:1489` 起）加上记录缺口投影。
    - 命令：`list_runs(workspaceId, after)`、`count_selected_runs(workspaceId, selection)`、`task_runs(taskId)`（`main.rs:642`、`:653`、`:664`）都是异步命令，读库经既有 `off_main` 放到阻塞线程。协议新增 `RunPage`、`RunSelection`（`crates/protocol/src/app.rs`，`pnpm protocol:gen` 生成 TS）。
    - 迁移（`store.rs:1084`）：`run` 新增 `turn_seq`，按 Task 内 rowid 顺序回填。新 Run 由迁移建的 `AFTER INSERT` 触发器 `run_turn_seq` 写入「Task 内最大轮次 + 1」，受理语句不变。另建 `run(task_id, turn_seq)`、`run(workspace_id)` 两个索引。`SUMMARY_SELECT` 改为直接读 `turn_seq`。同一夹具上单页降到 3–42 ms；回填 100 万行约 17 秒，计入启动迁移。
    - 前端：`runListView.ts` 负责分页与选择：`rereadRunList`／`readNextPage`／`nearBottom`，以及 `togglePick`／`pickBefore`／`isPicked`／`selectionOf`／`pickLine`。`RunsPanel` 的 `useRunList`（`RunsPanel.tsx:117`）在宿主事件后从头重读已显示的页数，列表滚到底时读下一页。续作说明与本会话批次改用 `useTaskRuns`（`:150`）按 Task 读取；跳转改为 `run_detail` 按身份读取；`readTaskUsage` 改用 `task_runs`。`RunPickBar`（`:456`）与每行的勾选框提供两种选法；按日期选择时个数由宿主求出。「清除…」「导出…」入口没有加，留给 129–131。
  - 场景落点（规格「（跨行）Run 列表规模」行，接缝 ①③）：
    - 分页在并发插入下不重复、不遗漏（①）：`store::runs::tests::list::the_run_list_reads_pages_of_100_newest_first_and_a_run_accepted_while_paging_is_neither_repeated_nor_skipped`（`apps/desktop/src-tauri/src/store/runs/tests/list.rs:41`）。
    - 按日期求出的 Run 集合正确（①）：`…::list::choosing_every_run_before_a_date_is_resolved_by_the_host_and_a_picked_set_keeps_only_runs_of_the_workspace`（`list.rs:76`）。
    - 命令走异步路径（①，经 Tauri 模拟运行时的真实派发，核心库被占住时递交）：`run_list_commands::list_runs_reads_the_store_off_the_thread_that_delivered_the_command`（`apps/desktop/src-tauri/src/run_list_commands.rs:159`）、`…::selecting_runs_and_reading_a_task_also_stay_off_the_delivering_thread`（`:176`），以及 `…::list_runs_waiting_on_a_busy_store_leaves_the_async_runtime_free_for_other_commands`（`:200`）：并发数多于工作线程数的 `list_runs` 等库时，另一个异步命令仍能答复。这一条也能抓到「异步命令里直接同步读库、占住 tokio 工作线程」的写法，即票 123 的失效方式。
    - 按身份读取（①）：`…::list::the_runs_of_a_task_read_by_its_identity_newest_first`（`list.rs:110`）；升级后数据仍在：`…::list::upgrading_keeps_each_existing_run_at_its_turn_in_its_task`（`list.rs:147`）。
    - 前端视图（③）：`apps/desktop/src/runListView.test.ts:30`（翻页至最后）、`:42`（宿主变化后重读，新 Run 在前、不重复）、`:53`（滚到底读下一页）、`:59`（多选与按日期选择）、`:80`（选择说明与宿主个数）；`gitOperationLogView.test.ts:251`（跳到不在已读页里的 Run；停止跟随后到达的答复不选择）；`usageView.test.ts:202`（Task 用量按 Task 向宿主读取）。
  - 证据 `.scratch/checks/132/`：RED `red-host/`（5 条 TEST_FAILED：三个存储方法是桩，分别得到 `[251, 252, 252]`、`[]`、`[]`；同步命令下「list_runs held the delivering (main) thread」「count_selected_runs held the delivering thread」）、`red-ui/`（7 条 TEST_FAILED：桩返回空，`runs.find is not a function`，`list_runs` 替身不再应答）。GREEN `green-host/`、`green-ui/`；前端变异基线 `baseline-ui/`；host 最终基线 `final-baseline-host/`（最终源码）。`upgrading_keeps_…` 与 `list_runs_waiting_on_a_busy_store_…` 是实现之后补的，没有有效 RED，由下面的 m5、m1 证明能失败。
  - 变异（host 以 `final-baseline-host/` 为基线，见 `final-report-*.json`；前端以 `baseline-ui/` 为基线，见 `report-u*.json`。全部 KILLED，源码已按备份还原并核对）：
    - m1：`list_runs` 去掉 `off_main`、在异步命令里直接读库，由 `:200` 杀死（「took every runtime worker」）。
    - m2：键集条件 `<` 改为 `<>`；m3：去掉 Workspace 过滤。均由 `list.rs:41` 杀死。第一轮（`report-m*.json`，基线 `baseline-host/`，轮次当时写在受理语句里）中 m2、m3、m5 因诊断串选错判 INVALID，用 `-b` 重比为 KILLED。改用触发器后，在最终源码上重跑了全部 6 个。
    - m4：「之前」改为含当时，由 `list.rs:76` 杀死。
    - m5：迁移不回填，由 `list.rs:147` 杀死（`turn_seq` 为 Null）。
    - m6：触发器从 0 起算，由 `list.rs:110` 杀死。
    - 前端 u1–u5：只重读一页、日期含当天零点、停止跟随后仍选择、按日期选择时勾选不切换、个数不显示。均 KILLED。u3 第一轮存活，补了「读取中停止跟随」一步后重存基线。
  - 度量（`metrics/`）：Rust 覆盖取自 `cargo llvm-cov` 只跑 `store::runs::tests::` 与 `run_list_commands::`（`lcov.info`、`crapper-rs.txt`）：`CoreStore::selected_runs` CC 7、90.9%、CRAP 7.0；`CoreStore::run_page` 6、94.1%、6.0；其余变更函数（`count_selected_runs`、`list_runs`、`task_runs` 三处、`RunManager::run_page`／`selected_runs`）CC 2–3、100%。TS 覆盖取自 Node 内置覆盖，只跑三个视图测试文件（`crapper-ts.txt`）：`followToolCallJumps`、`pickLine` 4.0，其余 ≤3.0，均 100%。
  - 备注（需裁定或知会）：
    1. 轮次改为受理时记下，不再即时计数。130 彻底清除删掉某 Task 中间的 Run 后，其余 Run 的轮次保持原编号，不重新编号。
    2. da-E 的 100 万条 Run 同属一个 Task。在其中选中任一 Run，续作说明与本会话批次会经 `task_runs` 读回 100 万条，打开 Trace 时 Task 用量还会逐个读 100 万次 `run_detail`（后者是既有行为，只是数据来源从全量列表换成了 `task_runs`）。真实使用中一个 Task 不会有这么多轮。本票只保证进入主界面、首屏与滚动加载；要不要给「Task 很大」单独处理，请裁定。
    3. 宿主有变化时从头重读已显示的页数。滚动很深时，每次 Run 状态变化都要重读多页，每页约 20 ms，读取不在主线程上。
    4. 退出流程 `host/quit.rs:143` 仍然调用 `CoreStore::runs()` 读全部 Run，100 万条时会拖慢退出。不在本票范围，未改。
    5. `RunManager::runs` 在正式构建里已没有调用者，改为 `#[cfg(test)]`（clippy dead_code）。既有的「降级当前库再升级」夹具按惯例补上撤销本票迁移的语句（删触发器、两个索引与 `turn_seq` 列）：`store.rs` 的 `revert_user_process_recovery_for_test` 与 `store/batches/tests.rs:47`。不补的话，那 8 个升级用例会在第 46 步报 duplicate column。另有 `store::runs::tests::upgrading_an_existing_attempt_preserves_the_send_and_leaves_its_credential_version_unknown` 原先在旧 schema 上调用产品的受理；受理会按当前结构回读 Run，旧结构里没有轮次列，所以改为按那一版的结构直接写入 Run。用例要证明的内容不变。
    6. 测试依赖新增 `tauri` 的 `test` 特性（只在 dev-dependencies，无新 crate）。
    7. GREEN 与第一轮变异证据之后运行过 `cargo fmt` 与 prettier，只改格式。`final-baseline-host/` 之后，只在 `store/runs.rs` 的测试模块里改了上面那个既有用例。
  - 提交与合并：产品提交 `431060ea3`，已通过提交 hook 的 `pnpm check`（日志 `commit/pre-commit-431060ea3.log`，Rust 1192 通过／0 失败／22 ignored）。之后 `git merge int/data-lifecycle-125`（`e6291b787`，含票 123）无冲突，合并提交 `23a887085`。合并后本票用例重跑 PASS（`green-merged-host/`、`green-merged-ui/`），完整 `pnpm check` exit 0（`merged/pnpm-check.log`，Rust 1193 通过／0 失败／22 ignored）。
  - 未验证：原生复验（第 5 条）由协调者在 cmux 里做。步骤：①在本分支 HEAD 构建应用（`pnpm --filter @durio/desktop tauri build`）；②`python3 -I …/tools/migrations.py apps/desktop/src-tauri/src/store.rs <mig>` 取迁移，再 `python3 -I /Users/nineofour/Durio-artifacts/p2-114-int/native-a/tools/bigstore.py <mig> <data>/core.db 1000000` 重建 da-E（v6 库），按 114 原生验收的 `launch.sh` 用隔离 HOME 启动；③第一次启动先迁移（比 114 多一步；Python 实测回填约 17 秒），之后进入主界面，计时到可以操作，核对列表首屏显示 100 条，滚到底加载下一页；④另可选一个日期，看「…之前的全部 Run：共 N 个」。未推送、未写 GitHub；State、Status、验收框未改。
- 2026-11-27，合并（merger，集成分支 `int/data-lifecycle-125`）：
  - 并入 `impl/132` 的 `cf5c54e78`（产品提交 `431060ea3`，实现者合并提交 `23a887085`）；`git merge --no-ff` 无冲突，合并提交 `f26e3538a`，起点为 `e6291b787`（已是 `impl/132` 的祖先）。
  - 检查：复用实现者合并后的完整 `pnpm check`。依据：合并结果与 `impl/132` HEAD 的全部文件完全相同（`git diff impl/132 f26e3538a` 为空），`23a887085` 到 `cf5c54e78` 之间只改了 `.scratch/`；日志 `.scratch/checks/132/merged/pnpm-check.log` 已随 `impl/132` 跟踪，与 impl-132 worktree 中的文件逐字节一致。日志中无失败：Rust 工作区合计 1325 通过／0 失败／26 ignored（durio-desktop 套件 1193／0／22），前端 `fail 0`（602＋48＋145 通过），无 `✖`。
  - `impl-132` worktree 已删除，分支保留。未推送、未写 GitHub；State、Status、验收框未改。
- 2026-11-29，协调者：已并入 `int/data-lifecycle-125`，评审修复也已并入。State 记为「已实现，待用户接受」。原生验收还没有做，要在 cmux 里做，记为未验证。待确认的现状、裁定与已知限制汇总在[规格 125 的 Comments](125-data-lifecycle.md#comments)。未推送、未写 GitHub。
- 2026-11-29，协调者（原生验收）：原生 6 条通过，1 条未验证、要补做。通过的是首屏 100 行、滚到底加载下一页、多选、按日期计数（约 1.3 秒）、选日期后仍可操作；这几条来自执行者调整 Workspace 之后的第二次启动。未验证的是验收第 5 条里的「进入主界面后 2 秒内可以操作」：第一次点击在主界面出现 17.4 秒后才发出，受工具延迟限制。Astra 裁定这一条必须补做，补做办法见记录。记录见[规格 125 原生验收](../deliveries/125-data-lifecycle/native-20261129/README.md)。
- 2026-11-29，协调者（原生补做）：「进入主界面后 2 秒内可以操作」原生通过（被测 `32cae9aca`）。预先布置的 ⌘P 在主界面出现后不超过 0.72 秒发出，宿主的反馈在不超过 1.12 秒内看到；带迁移（v10 → v51，41 步）与不迁移各做了一次。夹具放在 v10 而不是 v6：当前 Workspace 那张表到第 8 条迁移才有，v6 的库里不可能有。受另一会话压测影响的一次启动不计入。验收第 5 条的三项现在都有原生证据。记录见[补做](../deliveries/125-data-lifecycle/native-20261129/README.md#补做票-132-的-2-秒计时与票-130-的拒绝文案)。
- 2026-11-29 用户在提问框中选择「接受并快进 main」：接受本票；待确认的现状与已知限制按[规格 125 的 Comments](125-data-lifecycle.md#comments)所列一并接受。`main` 从 `dd21ea0ef` 以 `git merge --ff-only` 快进到 `int/data-lifecycle-125` 的 `87a9c2d44`，[合入回读](../deliveries/125-data-lifecycle/main-merge.json)；原生验收见[记录](../deliveries/125-data-lifecycle/native-20261129/README.md)。未推送、未写 GitHub。
