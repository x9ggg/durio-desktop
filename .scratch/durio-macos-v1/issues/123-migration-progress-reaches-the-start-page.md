# 123：迁移进度送达启动页

ID: 123
Type: task
Status: ready-for-agent
State: closed
Resolution: completed（2026-11-29 用户接受）
Assignee: none
Blocked by: none
Parent: 114
Stage: P2
GitHub: none
GitHub last known: not-created
Sync: pending（2026-11-29 用户接受、本地 closed／completed 并合入 main；远端恢复并获授权后创建真实映射、同步实现／评审修复／原生验收／关闭并回读）
Updated: 2026-11-29（用户接受，本地合入 main）

父规格：[114：P2 近通过行收尾](114-p2-near-pass-rows.md)。沿用其范围、领域契约、测试接缝与授权边界；编号为本地编号。本票修复[票 117：迁移进度](117-migration-progress.md)原生验收 A-5 的失败。117 保持 closed，Resolution 不改。

**现象：** 新构建打开一个需要多步迁移的旧核心库时，启动页从头到尾只显示「阶段：保存迁移前快照…」，迁移写库期间从不显示「迁移 · 第 k 步／共 n 步」，违反票 117 第 1、2 条。迁移结束后才跳到「正在启动 Gateway 并等待握手…」和主界面。前端有这句文案（`apps/desktop/src/startupView.ts:33`），宿主也逐步发布了进度，界面就是收不到。

**证据：** [规格 114 原生验收](../deliveries/114-p2-near-pass/native-20261126/README.md)的 A-5。夹具 da-E 是 v6 库，100 万条 Run，969 MB，需要 39 步迁移。跑了两次，迁移写库的约 97 秒里共采了 162 次 AX 转储，第二次另有 80 张截图，全是快照阶段。证据目录 `/Users/nineofour/Durio-artifacts/native-113-114/114a/`：`a5-run2/progress-E.log`、`a5-run2/file-times.txt`、`shots/progress-E-run2/*.png`、`a5-run1/`。被测构建 `impl/113` `303fb1a6e`，`durio-desktop` sha256 `f4bb91386f09fe49b62acb46c22d0280934ff8030c2ac15dde93a5a4371ca25b`。

**可能原因（协调者读代码的推测，未经证实）：**

- 宿主确实每步都发布了进度：`store/startup.rs` 的 `migrate` 每条迁移前回调，回调接到 `Boot::migration`。
- 但 `host.rs:293` 的 `CoreStore::open_reporting` 是在异步任务里同步执行的。这个任务由 `main.rs:1042` 的 `tauri::async_runtime::spawn` 起，所以迁移期间一直占着一条 tokio 工作线程。
- 前端 `startup_report` 命令（`main.rs:179`）的等待者被 `Boot` 唤醒后，大概率排进了这条被占线程的 LIFO 槽，迁移结束前得不到执行。
- 自动测试 `host.rs` 的 `the_host_publishes_each_migration_step_before_it_starts_anything_else`（约 944 行起，976 行附近断言进度）只检查了发布顺序，没有走真实运行时里「另一个等待者在迁移期间收到进度」这条路径，所以没有发现问题。

这个推测要由实现者先用 RED 测试确认；如果 RED 指向别的原因，以 RED 为准，并在 Comments 里写明。

## Acceptance criteria

- [ ] 在真实应用里满足票 117 第 1、2 条：迁移期间启动页显示阶段（保存迁移前快照、迁移），迁移阶段显示「第 k 步／共 n 步」，不显示百分比。
- [ ] 有一个能复现送达失败的 RED 自动测试：在改动前失败，表明迁移期间等待者收不到进度；改动后通过。
- [ ] 用 PREPARED 的 da-E 夹具原生复验：用 `/Users/nineofour/Durio-artifacts/p2-114-int/native-a/tools/bigstore.py` 重建，迁移期间能看到「迁移 · 第 k 步／共 39 步」，且迁移结束前仍不进主界面。

## Scope and verification

- 范围只限进度送达启动页。不碰 100 万条 Run 迁移后主线程卡在 `list_runs`（`run_manager.rs:1481` → `store/runs.rs:361`）的问题，它是接下来「数据生命周期」规格访谈的输入。
- 按 [docs/agents/testing.md](../../../docs/agents/testing.md)：先取得有效 RED，再做最小实现；复用既有用例与真实入口夹具。只改本票描述的现象，不顺手调整相邻行为。
- 修好并经用户接受后，P2「迁移（开发构建内）」行重新登记。

## Comments

- 2026-11-27：2026-11-27 用户在提问框中选择推荐项「A-5 开修复票 123，P2 迁移行改回未登记通过，修好后重新登记」，据此新建。未认领、未批准实施；未推送、未写 GitHub。
- 2026-11-27，实现（durio-impl-123，分支 `impl/123`，基于 `int/data-lifecycle-125` 的 `dd21ea0ef`）：
  - 根因核实：RED 证实了推测。宿主启动任务跑在多线程运行时的工作线程上，`CoreStore::open_reporting` 在这条线程上同步执行。迁移回调发布进度时唤醒启动页的等待者，等待者被排在这条正被占住的工作线程上（按 tokio 调度读代码：从工作线程内唤醒会进该线程的 LIFO 槽，别的工作线程偷不走）。所以整段迁移期间等待者都不会执行。RED 能证明「迁移期间收不到」，但不能单独区分 LIFO 槽和其他「留在本线程」的机制；把迁移移出工作线程以后就通过了。
  - 改动：`host.rs:293` 起，`start_in_account` 用 `tokio::task::spawn_blocking` 打开核心库（`area`、`boot` 各克隆一份传入），在异步任务里等它返回；panic 按 `workspace.rs:266` 的先例 `expect`。`main.rs` 不用改（启动 spawn、`list_runs` 都没动）。测试接缝：`Boot` 新增只在测试里编译的 `after_publish`（`host/boot.rs:48`），在发布线程上、每次发布之后执行，用来模拟一步耗时的迁移。正式构建的发布路径不变。
  - 测试：新增 `host::tests::the_start_page_hears_a_migration_step_while_the_store_is_still_migrating`（`host.rs:1008`）。`multi_thread` 运行时，2 个工作线程。合成 v6 核心库沿用 `the_host_publishes_each_migration_step_before_it_starts_anything_else`（`host.rs:952`）的夹具。启动页是同一运行时上 spawn 的任务，像 `startup_report` 那样循环调用 `Boot::after(上次看到的)`；宿主像 `main.rs` 那样用 `tokio::spawn` 跑 `Host::start_in_account`。第 1 步迁移发布后，发布线程不让出，最多等 5 秒，看启动页能否收到任一「迁移 · 第 k 步」。断言为能收到。
  - 场景落点（供 SCENARIOS 汇总）：
    1. 迁移期间启动页等待者收到「第 k 步／共 n 步」（真实运行时路径）：`host.rs:1008` `the_start_page_hears_a_migration_step_while_the_store_is_still_migrating`（新增）。
    2. 先发布快照阶段，再逐步发布迁移，最后一步迁移之后才进入隔离、Gateway：`host.rs:952` `the_host_publishes_each_migration_step_before_it_starts_anything_else`（既有，登记）。
    3. 等待者依次看到快照阶段和每一步迁移：`host/boot.rs:118` `a_waiter_sees_the_snapshot_stage_and_each_migration_step_as_it_comes`（既有，登记）。
    4. 启动行写明阶段与「第 k 步／共 n 步」，不含百分比：`apps/desktop/src/startupView.test.ts:338` `while migrating, the startup line names the stage and step k of n without a percentage`（既有，登记；本票没改前端）。
  - 证据 `.scratch/checks/123/`：RED `red/`（TEST_FAILED：`left: Ok(false)`，5 秒内启动页没收到任何迁移步骤）；GREEN `green/`（PASS）。
  - 变异（基线 `green/`，两个都 KILLED，源码已按备份还原，`cmp` 一致）：m1 `mutant-m1-sync-open`：改回在工作线程上同步打开，`Ok(false)`；m2 `mutant-m2-no-progress`：迁移回调不发布进度，`Err(Empty)`。比较报告 `compare-*-report.json`。
  - 度量（`metrics/`）：覆盖率由 `cargo llvm-cov -p durio-desktop -- host::` 生成（26 个用例全部通过，`metrics/lcov.info`）。crapper 没有把这份 lcov 对上源码，覆盖率一律报 0%（`crapper-rs.txt`，只取其中的 CC），所以覆盖率按函数行区间从 lcov 算（`coverage-by-lines.txt`）：`start_in_account` CC 9，97.3%（143/147 行），CRAP 9.0；`Boot::publish` CC 2，100%，CRAP 2.0；`after_publish` 只在测试里编译，CC 1。
  - 验收条：①未验证（需要原生复验，见下）。代码层面，进度现在能在迁移期间送达，前端文案原本就有。②新实现：RED／GREEN 见上。③未验证：原生复验不归本会话（没有界面驱动）。
  - 原生复验所需步骤（供协调者在 cmux 里做）：在本分支 HEAD 上用 `scripts/agent-checks/heavy.sh` 构建开发版桌面应用（按 `docs/agents/environment.md` 的构建入口），记下 `durio-desktop` 的 sha256；用 `/Users/nineofour/Durio-artifacts/p2-114-int/native-a/tools/bigstore.py` 重建 PREPARED 的 da-E（v6、100 万条 Run、39 步迁移），作为隔离数据区放好；启动后在迁移写库的约 97 秒里多次 AX 转储并截图，确认出现「阶段：迁移 · 第 k 步／共 39 步…」、没有百分比、迁移结束前不进主界面。迁移之后主线程卡在 `list_runs`，那是规格 125 的范围（票 132），不算本票失败。
  - 备注：①`after_publish` 是 `Boot` 上只在测试里编译的钩子，与既有的 `published` 记录器同类，正式构建没有新增接缝。②`start_in_account` 里打开核心库之后的其他同步步骤（如 `disable_rules_after_restore`）仍在工作线程上执行。它们很短，而且不发布进度，没有改。
  - 未验证：原生复验（验收条①③）。未推送、未写 GitHub；State、Status、验收框未改。
- 2026-11-27，合并（durio-merge-123）：以 `--no-ff` 把 `impl/123`（`8fb579ca0`，含 `48564b31e`）并入 `int/data-lifecycle-125`，合并提交 `7766cdd74`，无冲突（`impl/123` 基于集成分支当时的 HEAD `dd21ea0ef`）。检查：复用，未重跑。依据：合并结果的产品文件（除 `.scratch/` 与 `docs/`）与 `impl/123` HEAD 完全相同，且 `48564b31e` 与 `impl/123` HEAD 的产品文件也相同；`.scratch/checks/123/commit-hook.log` 是 `48564b31e` 提交 hook 跑的 `pnpm check`，末行 `"status":"PASS"`、`"exitCode":0`，各 `test result` 均为 0 failed。State、Status、验收框未改；未推送、未写 GitHub。
- 2026-11-29，协调者：已并入 `int/data-lifecycle-125`，评审修复也已并入。State 记为「已实现，待用户接受」。原生验收还没有做，要在 cmux 里做，记为未验证。待确认的现状、裁定与已知限制汇总在[规格 125 的 Comments](125-data-lifecycle.md#comments)。未推送、未写 GitHub。
- 2026-11-29，协调者（原生验收）：在 100 万条 Run 的夹具上原生复验通过。迁移 v6 → v51 共 45 步，启动页显示「迁移 · 第 k 步／共 45 步」，步数会变，没有百分比；迁移结束前不进主界面。执行者后来在迁移后的库上改过夹具，Astra 裁定本票的结论不受影响（有效的两次运行都在改动之前）。记录见[规格 125 原生验收](../deliveries/125-data-lifecycle/native-20261129/README.md)。
- 2026-11-29 用户在提问框中选择「接受并快进 main」：接受本票；待确认的现状与已知限制按[规格 125 的 Comments](125-data-lifecycle.md#comments)所列一并接受。`main` 从 `dd21ea0ef` 以 `git merge --ff-only` 快进到 `int/data-lifecycle-125` 的 `87a9c2d44`，[合入回读](../deliveries/125-data-lifecycle/main-merge.json)；原生验收见[记录](../deliveries/125-data-lifecycle/native-20261129/README.md)。未推送、未写 GitHub。
