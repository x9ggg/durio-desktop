# 123：迁移进度送达启动页

ID: 123
Type: task
Status: ready-for-agent
State: open
Assignee: none
Blocked by: none
Parent: 114
Stage: P2
GitHub: none
GitHub last known: not-created
Sync: pending（2026-11-27 本地新建；远端恢复并获授权后创建真实映射并回读）
Updated: 2026-11-27（新建）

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
