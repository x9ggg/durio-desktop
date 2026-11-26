# 115：快照恢复：两个启动页上的入口

ID: 115
Type: task
Status: ready-for-agent
State: closed
Resolution: completed（2026-11-26 用户接受）
Assignee: none
Blocked by: none
Parent: 114
Stage: P2
GitHub: none
GitHub last known: not-created
Sync: pending（2026-11-26 用户接受、本地 closed／completed 并合入 main；2026-11-26～27 原生验收补做，2026-11-27 记录；远端恢复并获授权后创建真实映射、同步实现／评审修复／关闭／原生验收并回读）
Updated: 2026-11-27（原生验收补做记录）

父规格：[114：P2 近通过行收尾](114-p2-near-pass-rows.md)。沿用其已确认范围、领域契约、测试接缝与授权边界；编号为本地编号。

**What to build:** 用旧构建打开了新构建写过的数据，或者迁移失败时，用户在启动页上选一份迁移前快照做快照恢复，不用自己去数据区里搬文件；被替换的核心库保留下来。

**Blocked by:** None（可立即开始）。

## Acceptance criteria

- [ ] 新 schema 被拒的启动页与迁移失败的启动页都提供「快照恢复」入口。
- [ ] 入口列出数据区里全部迁移前快照，标出保存时间与 schema 版本；版本高于本构建的快照不可选，并说明原因。读取快照版本不修改快照文件。
- [ ] 确认框写明所选快照的时间、这之后的记录不在恢复后的库里、被替换的核心库保留在哪里；取消则什么都不变。
- [ ] 确认后，当前核心库连同 WAL 与共享内存文件移到数据区里一个带时间戳的目录，不删除；所选快照复制为新的核心库，快照文件本身不动；Blob 库不动。
- [ ] 任一步失败时，核心库回到恢复前的状态，启动页显示原因。
- [ ] 恢复后重新走启动流程；快照版本低于本构建时照常迁移，迁移前先做一份新的迁移前快照。

## Scope and verification

不含快照恢复后的审批规则停用（票 116），不含核心库损坏、完整备份的恢复与「保留 3 份」的清理。启动页的列表、不可选原因与确认文案由纯视图函数得出。

验证沿用[父规格的 Testing Decisions](114-p2-near-pass-rows.md#testing-decisions)：接缝 ①（临时数据区与真实核心库上的启动流程）与 ③；先例是「新构建写过的库被拒绝且未被写入」「迁移失败整次回滚并保留快照」。实施时先核实迁移前快照的命名、存放位置，以及能否只读地读出 schema 版本。票 117 改同一个启动页，二者宜由同一实现者串行完成。领域依据：[票 21](21-macos-deployment.md#answer)启动步骤表、[票 19](19-storage.md#answer)迁移与损坏条目、[票 48](48-upgrade-snapshot.md)。本票通过只证明本切片，不自动宣告 P2「迁移」行通过；迁移失败页的入口同时是持久化 P2「迁移中断：可回到快照」一项的证据。

## Comments

- 2026-11-26，实现（durio-impl-115，分支 `impl/115`，起点 `94616c447`，提交前已快进到 `int/p2-near-pass-114` 的 `f0f62d9d2`）：
  - 核实的事实：迁移前快照由 `store/startup.rs::save_snapshot` 写在数据区 `backups/core-v<版本>-<UUIDv7>.db`，失败材料是 `.db.partial`。schema 版本能只读得到：SQLite 文件头偏移 60 的 4 字节（大端）就是 `user_version`，只读字节、不以 SQLite 打开，因此不会建 `-wal`／`-shm`，也不改文件；保存时间取自文件名里的 UUIDv7。
  - 实现：新模块 `apps/desktop/src-tauri/src/snapshot_restore.rs`。`options` 列出 `backups/` 里所有名字符合的快照（按 UUIDv7 从新到旧，`.partial` 不算），返回保存时间与文件头版本（不是 SQLite 文件或版本为负数时为 `Unreadable`）。`restore` 先在列表里找到所选快照，版本高于本构建或无法读出时拒绝，什么都不动。通过后：建 `replaced/core-<Unix 毫秒>/`，把 `core.db` 与存在的 `-wal`、`-shm`、`-journal` 改名移入；再把快照复制到 `core.db.partial`，落盘后改名为 `core.db`，并同步目录。任一步失败都把移走的文件移回原处，删掉空目录，返回原因；移回也失败时，原因里写明文件现在在哪。快照只被读取，`blobs/` 不碰。宿主：`BlockedStartup::snapshot_restore_options`／`restore_snapshot` 只在 `NewerSchema` 与 `MigrationFailed` 时可用，每次恢复的结果作为 `snapshot-restore` 事件追加到 `logs/host.log`。`main.rs` 新增 `snapshot_restore_options`、`restore_snapshot` 两个命令，恢复成功后调用 `AppHandle::request_restart()` 重新走启动流程。重启发出的 `ExitRequested`（`RESTART_EXIT_CODE`）不走退出确认；`RunEvent::Exit` 照常执行被阻止启动的收束，退出标记还原，激活 socket 移除；新进程的单实例认领最多等 3 秒拿锁。协议新增 `SnapshotRestoreOptions`、`SnapshotChoice`、`SnapshotSchema`、`SnapshotRestored`（`pnpm protocol:gen`），`store.rs` 新增 `SCHEMA_VERSION`，`MIGRATIONS` 改为 `pub(crate)`。前端：`startupView.ts` 的 `StartupView.snapshotRestore` 给出入口是否出现；新文件 `snapshotRestoreView.ts` 的 `viewSnapshotChoices`（列表、不可选原因、空列表提示）与 `confirmSnapshotRestore`（确认文案；不可选的快照没有确认框）都是纯函数；`App.tsx` 的 `SnapshotRestorePanel` 只负责呈现：被阻止且提供恢复时显示，选择后在页面内弹出确认，取消只是关掉确认，不调用宿主，失败时显示「快照恢复未完成」和原因。
  - 测试（接缝 ① 与 ③）：`snapshot_restore::tests::` 有 5 条：`the_restore_entry_lists_every_pre_migration_snapshot_with_its_time_and_version_without_touching_them`（快照来自真实升级；另有较新版本、非 SQLite、`.partial` 三个文件；列出前后数据区每个文件的摘要都不变）、`restoring_keeps_the_replaced_store_and_the_next_startup_migrates_the_snapshot_after_a_new_snapshot`（被替换的 `core.db`、`-wal`、`-shm` 原样在 `replaced/` 下；新核心库与快照逐字节相同；`backups/`、`blobs/` 不变；再经 `CoreStore::open` 得到 `Upgraded{from: 6}`，并另存一份新快照）、`a_snapshot_newer_than_this_build_or_not_in_the_list_is_refused_without_changing_anything`、`a_restore_that_fails_partway_puts_the_core_store_back_as_it_was`（用 `core.db.partial` 目录挡住第二步：移走之后失败，数据区所有文件摘要回到之前）、`a_snapshot_at_this_builds_version_is_restored_and_opens_without_migrating`。`host::tests::` 有 3 条：`a_newer_schema_page_restores_a_snapshot_and_the_next_start_migrates_it`（真实 `Host::start` 被阻止 → 列出 → 恢复 → `host.log` 回读 → 第二次 `Host::start` 就绪并升级）、`the_migration_failed_page_offers_snapshot_restore`、`other_blocked_pages_do_not_offer_snapshot_restore`。TS `snapshotRestoreView.test.ts` 有 3 条：只有两个启动页给出入口；时间、版本与不可选原因（含等于本构建版本可选）；确认文案。
  - 证据 `.scratch/checks/115/`（计划为 `plan-*.json`）：RED 有 `red-rust`（4 条，桩实现返回空列表或「未实现」，TEST_FAILED）、`red-host`（2 条，桩实现返回空错误）、`red-ts`（3 条，空壳视图）。`the_migration_failed_page_offers_snapshot_restore` 与 `a_snapshot_at_this_builds_version_…` 是实现之后补写的，第一次运行就通过，不算 RED；后者为杀死边界变异而补。GREEN：`green-rust`（7 条）、`green-rust-2`（8 条，含补写用例）、`green-ts`、`green-ts-2`（补「等于本构建版本」一例之后）。
  - 变异（手工施加，同参数运行，运行后还原；`compare-*.json`／`mutant-*-report.json`）：Rust 8 个全部 KILLED：`put_back` 不移回、去掉版本门槛、版本 `<=`→`<`、文件头偏移 60→56、`CORE_FILES` 去掉 `-wal`、排序不反向、`install_copy` 不改名、宿主门槛去掉 `MigrationFailed`。TS 5 个：去掉 `migrationFailed` 入口、确认框不排除被拒快照、去掉不可选原因均 KILLED；`>`→`>=` 第一次 SURVIVED（`mutant-ts-boundary-report.json`），补等于本构建版本的快照后 KILLED（`mutant-ts-boundary-2-report-b.json`；同目录的 `-report.json` 因诊断串选错为 INVALID，保留）。mutator 工具没有运行，变异点是手工选的。
  - 度量（`metrics/`）：crapper Rust 的覆盖由 `cargo llvm-cov` 只跑本票 7 条用例得到（`llvm-cov.txt`）：`restore` 8.0、`choice` 8.0、`header_version` 5.8、`BlockedStartup::restore_snapshot` 5.1、`options` 5.0、`move_aside` 4.0、`put_back` 3.5、`install_copy` 3.2、`offers_snapshot_restore` 3.0。TS 的覆盖由 c8 只跑两个视图测试文件得到：`viewStartup` 6.0，`confirmSnapshotRestore`／`viewSnapshotChoices` 4.0，`refusal` 3.0；全量 c8 运行没有跑完、没有产出报告，不作结论。dryer 0.8 第一次发现新测试里的 `digests`／`walk` 与启动测试重复（1.00／0.91），已把 `file_digests`、`walk`、`sha256` 移到 `test_support.rs` 共用，复跑没有候选（`dryer-final.txt`）。clippy 第一次因 `sort_by` 报错，改为 `sort_by_key`。
  - 备注（请协调者裁定）：①除票面写的 WAL 与共享内存外，也一并移走 `core.db-journal`：留下的热回滚日志会在打开时被应用到复制出来的快照上。②被替换的库放在 `replaced/core-<Unix 毫秒>/`，确认框写的是「移到 `<数据区>/replaced/` 下以恢复时刻命名的目录」，实际路径在恢复结果、页面提示与 `host.log` 里。③给票 116 的接点：恢复成功后，`BlockedStartup::restore_snapshot` 是写数据区待处理标记的唯一位置；确认框文案在 `confirmSnapshotRestore` 里加一行即可；停用可以放在 `CoreStore::open` 迁移之后、`Host` 启动之前。本票没有写任何标记。④恢复在异步命令里同步复制文件，快照很大时会占住一个 tokio 工作线程。
  - 未验证：没有启动应用，也没有做原生验收。`request_restart` 的真实重启与交接、确认框的取消、页面上的失败原因，只靠阅读代码核对。没有覆盖的路径：复制中途失败时删除 `.partial`、移回本身失败时的提示。未推送、未写 GitHub；State、Status、验收框未改。
- 2026-11-26，合并（merger）：`impl/115` 上票 115 的提交 `aa9df0a35`（不是分支最新 tip；实现者在同一分支继续做票 117）以 `--no-ff` 并入 `int/p2-near-pass-114`，合并提交 `5aabec476`，无冲突。`aa9df0a35` 已含集成分支原 HEAD `f0f62d9d2`，合并树与 `aa9df0a35` 完全相同（`git diff --quiet aa9df0a35 5aabec476` 为真），所以复用实现者提交 hook 的 `pnpm check`，没有重跑：日志 `impl-115` worktree 的 `.scratch/checks/115/commit/pre-commit-pnpm-check.log`（未入库），末行 `"status":"PASS"`、`"exitCode":0`，无 `FAILED`／`✖`，含本票 `snapshot_restore::tests::*` 用例通过。该日志的修改时间（17:41）晚于提交时间（17:36），内容与本票提交一致，未进一步追查。State、Status、验收框未改。
- 2026-11-26，评审修复（durio-fix-114，分支 `impl/114-review-fix`，起点 `int/p2-near-pass-114` 的 `e09759a49`；评审报告 `~/Durio-artifacts/p2-114-int/review/code-review.md`）：
  - S1（`c7cac6f32`）：恢复先把快照完整复制到 `core.db.partial` 并落盘，再建 `replaced/`、写标记、移走当前核心库、改名；复制期间当前 `core.db` 一直在原处，崩溃不再让下次启动建空库。复制落盘之后、移走之前有一个 `cfg(test)` 观察点 `BEFORE_REPLACING`。新用例 `the_current_core_store_stays_in_place_until_the_snapshot_copy_is_on_disk`、`a_restore_that_fails_after_moving_the_core_store_moves_it_back`（移走 `core.db` 后 `core.db-wal` 移不过去，全部移回）。证据 `.scratch/checks/114-review-fix/S1/red`（TEST_FAILED：复制时 `core.db` 已不在）、`S1/green`。
  - S2（`c7cac6f32`）：上次中断留下的 `core.db.partial` 被覆盖，不再报 File exists。`a_partial_copy_left_by_an_interrupted_restore_does_not_block_the_next_one`；`.scratch/checks/114-review-fix/S2/red`（TEST_FAILED：File exists）、`S2/green`。
  - T1（`b5089aed8`、`c27268fb5`）：协议 `SnapshotChoice.refusal`（`pnpm protocol:gen`）。宿主 `snapshot_restore::refusal` 在列出时写入原因，`restore` 用同一个值拒绝，视图只显示；拒绝文案统一为视图原来的写法。证据 `.scratch/checks/114-review-fix/T1/green-rust`、`green-ts`；变异 `<=`→`<` KILLED（`T1/mutant-boundary-report.json`）；mutator 第一轮两个存活，去掉多余的 `?? undefined`、补「名称不在列表」断言后 7／7。
  - T2（`b5089aed8`）：协议 `StartupReport.snapshotRestore`。`host::offers_snapshot_restore` 是唯一定义，既填启动报告，也是两个恢复命令的门槛；`startupView.ts` 只读该字段。证据 `.scratch/checks/114-review-fix/T2/green-rust`、`green-ts`；变异去掉 `MigrationFailed` KILLED（`T2/mutant-no-migration-failed-report.json`）。T1、T2 是结构修改，没有行为 RED。
  - 度量见 `.scratch/checks/114-review-fix/metrics/README.md`。未推送、未写 GitHub；State、Status、验收框未改。
- 2026-11-26，协调者：已并入 `int/p2-near-pass-114`，评审修复也已并入。State 记为「已实现，待用户接受」。原生验收没有做：会话里没有界面驱动，用户裁定记为未验证。待确认的现状与评审裁定汇总在[规格 114 的 Comments](114-p2-near-pass-rows.md#comments)。未推送、未写 GitHub。
- 2026-11-26 用户回复「接受」：接受本票；原生验收未验证照原样保留。`main` 从 `1cd08564e` 以 `git merge --ff-only` 快进到 `int/p2-near-pass-114` 的 `ee52a74dc`，[合入回读](../deliveries/114-p2-near-pass/main-merge.json)；场景索引见 [SCENARIOS](../deliveries/114-p2-near-pass/SCENARIOS.md)。未推送、未写 GitHub。
- 2026-11-27，原生验收（2026-11-26 补做）：构建 `impl/113` `303fb1a6e`（含本票），`durio-desktop` sha256 `f4bb9138…`。A-1 新 schema 被拒的启动页、A-2 确认恢复与重启交接、A-3 迁移失败的启动页全部通过：两个启动页都有「快照恢复」入口；列表标出时间与版本，v46 不可选并说明原因，读取版本不改快照；确认框内容齐全，取消什么都不变；确认后旧进程约 0.5 秒退出释放锁，被替换的库移到 `replaced/core-<毫秒>/`，快照不动，照常迁移并先另存迁移前快照；`replaced/` 不可写时恢复失败，核心库不变，启动页显示原因；之后再恢复成功。记录见[规格 114 原生验收](../deliveries/114-p2-near-pass/native-20261126/README.md)，证据 `/Users/nineofour/Durio-artifacts/native-113-114/114a/`（`ax/a1-*`、`ax/a2-*`、`ax/a3-*`、`area-A-*`、`area-C-*`、`da-A/pids.log`、`da-C/pids.log`）。未推送、未写 GitHub。
