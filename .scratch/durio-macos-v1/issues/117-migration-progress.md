# 117：迁移进度

ID: 117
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

**What to build:** 新构建首次启动做迁移时，用户在启动页上看到它进行到哪个阶段、第几步；迁移结束前进不了主界面。

**Blocked by:** None（可立即开始）。

## Acceptance criteria

- [ ] 迁移期间启动页显示阶段：保存迁移前快照、迁移。
- [ ] 迁移阶段显示「第 k 步／共 n 步」，一步是一次 schema 迁移；不显示百分比。
- [ ] 迁移结束前不进入主界面，宿主不受理命令。

## Scope and verification

阶段与步数文案由纯视图函数得出。实施时先核实迁移步数能否在开始迁移前得知。

验证沿用[父规格的 Testing Decisions](114-p2-near-pass-rows.md#testing-decisions)：接缝 ①（启动流程）与 ③。票 115 改同一个启动页，二者宜由同一实现者串行完成。领域依据：[票 21](21-macos-deployment.md#answer)「期间显示进度、不接受新命令」与启动步骤表。本票通过只证明本切片，不自动宣告 P2「迁移」行通过。

## Comments

- 2026-11-26，实现（durio-impl-115，分支 `impl/115`，接在票 115 的 `aa9df0a35` 之后，提交前已快进到 `int/p2-near-pass-114` 的 `0eb5d9193`）：
  - 核实的事实：迁移步数在开始迁移前就知道。`store/startup.rs::open` 先只读读出 `from`（`user_version`），`n = 迁移条数 − from`，然后才保存快照、开始迁移。全部迁移在一个事务里逐条 `execute_batch`，一条就是一步。
  - 实现：协议新增 `MigrationProgress`（`snapshot`，或 `migrating{step, of}`），`StartupProgress::Running` 增加 `migration` 字段（`pnpm protocol:gen`）。`startup::open` 多收一个进度回调：需要快照时，`protect` 在 `save_snapshot` 之前回报 `Snapshot`；`migrate` 在每条迁移执行前回报 `Migrating{step: 1..n, of: n}`。`CoreStore::open_reporting` 是产品入口；`CoreStore::open`／`open_migrating` 只在测试里保留，传空回调。宿主 `start_in_account` 把回调接到 `Boot::migration`，它在核对数据目录阶段发布 `Running{step: data, migration}`。`Boot::after` 的游标原来是阶段，现在是「与上次看到的进度不同」，所以同一阶段里每一步都能送达；`startup_report` 命令的 `after` 参数随之改为上一次的 `StartupProgress`。`Boot` 只在测试里多记一份按顺序的发布历史（`published`），因为 watch 只保留最新值。前端：`startupView.ts` 新增纯函数 `viewStartupProgress`，文案为「阶段：保存迁移前快照…」「阶段：迁移 · 第 k 步／共 n 步…」，不出现百分比；原来在 `App.tsx` 的阶段文案也移到这里。`App.tsx` 改为保存整个进度对象，把它作为下一次的 `after` 传回。
  - 测试：`store::startup::tests::upgrading_reports_the_snapshot_stage_then_each_migration_before_it_runs`（P0 v6 库：先 `Snapshot`，此时 `backups/` 为空；随后第 1..n 步，此时快照已存在）、`store::startup::tests::a_store_already_at_this_version_reports_no_migration`（钉住行为：桩实现上就通过，不算 RED）、`host::boot::tests::a_waiter_sees_the_snapshot_stage_and_each_migration_step_as_it_comes`（等待者不会拿到自己已经看过的进度；依次拿到快照、每一步、隔离自检）、`host::tests::the_host_publishes_each_migration_step_before_it_starts_anything_else`（真实 `start_in_account` 在 v6 库上运行：发布顺序是快照 → 第 1..n 步 → 隔离自检 → Gateway → 工具链；实现之后补写，它的价值由下面的接线变异证明）、TS `while migrating, the startup line names the stage and step k of n without a percentage`。
  - 证据 `.scratch/checks/117/`：RED 有 `red-rust`（2 条 TEST_FAILED：回调没有被调用，结果为 `[]`；`Boot::migration` 是空实现，1 秒内没有新进度）、`red-ts`（空串）。GREEN：`green-rust`、`green-rust-2`（含宿主接线测试）、`green-ts`。
  - 变异（手工施加，`compare-*.json`／`mutant-*-report.json`）：Rust 7 个全部 KILLED：步号不从 1 开始、不回报快照阶段、`of` 写成迁移总条数、快照保存后才回报快照阶段、`Boot::migration` 发布成隔离自检阶段、`after` 总是立即返回、宿主不接回调。TS 2 个全部 KILLED：显示的步号用 `of`、去掉快照阶段文案。mutator 工具没有运行。
  - 度量（`metrics/`）：crapper Rust 的覆盖由 `cargo llvm-cov` 只跑 `host::boot::`、`store::startup::` 与宿主接线用例得到：`inspect` 9.0、`save_snapshot` 9.0、`open` 7.0、`migrate` 5.0、`protect` 3.0，`Boot` 的各个方法 ≤ 2.0（`fail`、`finish`、`settled` 在这次覆盖里没有运行，CRAP 2.0）。TS：`viewStartupProgress` 5.0。dryer 0.8 没有候选。
  - 第三条验收「迁移结束前不进入主界面，宿主不受理命令」：只补了证据，没有新增产品行为。宿主接线测试证明隔离自检、Gateway 与工具链都在最后一步迁移之后才开始，`Launched::Ready` 也在这之后才返回。`Host` 只在 `Launched::register` 时登记为 Tauri 托管状态（既有用例 `host::tests::a_ready_launch_registers_its_startup_report_and_the_host`），所以依赖 `State<Host>` 的命令在这之前都不可用；前端只在收到 `finished` 之后才显示主界面面板（`App.tsx` 的 `Started`）。命令被拒绝这一点没有直接的自动测试，靠阅读代码核对。
  - 备注（请协调者裁定）：①新数据区（`from = 0`）建库也走同一个循环，会显示「迁移 · 第 k 步／共 n 步」（n 为全部迁移条数），没有快照阶段。票面写的是「新构建首次启动做迁移时」，建库是否也该显示为迁移，请裁定。②watch 只保留最新值，迁移很快时界面会跳过中间几步，只显示当时最新的一步；每一步都会发布，但界面不保证每步都停留可见。原生验收需要一个步数多、每步慢的隔离数据区，父规格已经写了这一点。③`Boot` 增加了只在测试里使用的发布历史字段。
  - 未验证：没有启动应用，也没有做原生验收。界面在迁移期间的实际显示，以及迁移期间命令被拒绝，都没有在真实应用上看过。未推送、未写 GitHub；State、Status、验收框未改。
- 2026-11-26，合并（merger，集成分支 `int/p2-near-pass-114`）：
  - 并入 `impl/115` 的 `6e52e979b`（票 117；票 115 的 `aa9df0a35` 此前已并入），合并提交 `d04d32bcf`（`merge(117): integrate impl/115 (6e52e979b) into int/p2-near-pass-114`），无冲突。
  - 检查：复用实现者提交 hook 的 pnpm check，未重跑。依据：`git diff d04d32bcf impl/115 -- . ':!.scratch' ':!docs'` 为空，合并结果的产品文件与 `impl/115` HEAD 完全相同；hook 日志末行 `"checks":"pnpm check","exitCode":0`，无失败用例。日志原为 impl-115 worktree 中未跟踪的文件，已原样复制到 `.scratch/checks/117/commit/pre-commit-pnpm-check.log`，随本记录提交。
- 2026-11-26，协调者：已并入 `int/p2-near-pass-114`，评审修复也已并入。State 记为「已实现，待用户接受」。原生验收没有做：会话里没有界面驱动，用户裁定记为未验证。待确认的现状与评审裁定汇总在[规格 114 的 Comments](114-p2-near-pass-rows.md#comments)。未推送、未写 GitHub。
- 2026-11-26 用户回复「接受」：接受本票；原生验收未验证照原样保留。`main` 从 `1cd08564e` 以 `git merge --ff-only` 快进到 `int/p2-near-pass-114` 的 `ee52a74dc`，[合入回读](../deliveries/114-p2-near-pass/main-merge.json)；场景索引见 [SCENARIOS](../deliveries/114-p2-near-pass/SCENARIOS.md)。未推送、未写 GitHub。
- 2026-11-27，原生验收（2026-11-26 补做）：A-5 **失败**，违反第 1、2 条。da-E（v6、100 万条 Run、969 MB、39 步迁移）跑两次，迁移写库的约 97 秒里共 162 次转储（第二次另有 80 张截图）全是「阶段：保存迁移前快照…」，没有出现「迁移」阶段，也没有「第 k 步／共 39 步」。不显示百分比、迁移结束前不进主界面通过；宿主不受理命令未验证（启动页没有可发命令的入口）。2026-11-27 用户选择推荐项：开修复票 [123](123-migration-progress-reaches-the-start-page.md)，P2「迁移（开发构建内）」行改回「未登记通过」，修好后重新登记。本票保持 closed，Resolution 不改。迁移后主界面卡在 `list_runs` 不开票，记为数据生命周期规格访谈的输入。记录见[规格 114 原生验收](../deliveries/114-p2-near-pass/native-20261126/README.md)，证据 `/Users/nineofour/Durio-artifacts/native-113-114/114a/`（`a5-run1/`、`a5-run2/progress-E.log`、`shots/progress-E-run2/`、`a5-busy-sample.txt`）。未推送、未写 GitHub。
