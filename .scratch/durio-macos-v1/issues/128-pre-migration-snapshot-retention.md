# 128：迁移前快照只保留 3 份

ID: 128
Type: task
Status: ready-for-agent
State: closed
Resolution: completed（2026-11-29 用户接受）
Assignee: none
Blocked by: 126
Parent: 125
Stage: P2
GitHub: none
GitHub last known: not-created
Sync: pending（2026-11-29 用户接受、本地 closed／completed 并合入 main；远端恢复并获授权后创建真实映射、同步实现／评审修复／原生验收／关闭并回读）
Updated: 2026-11-29（用户接受，本地合入 main）

父规格：[125：数据生命周期](125-data-lifecycle.md)。沿用其已确认范围、领域契约、测试接缝与授权边界；编号为本地编号。

**What to build:** 维护作业只保留时间最近的 3 份迁移前快照，更早的删除，数据区不再因每次升级而增大。快照恢复保留在 `replaced/` 下的被替换库不自动清理。

**Blocked by:** [126](126-blob-references-and-maintenance-job.md)（维护作业）。

## Acceptance criteria

- [ ] `backups/` 里超过 3 份迁移前快照时，维护作业删除较早的，只留时间最近的 3 份。
- [ ] `replaced/` 下的被替换库不被删除。
- [ ] 核心库未就绪时，例如停在启动阻止页或快照恢复页，不删除任何快照。
- [ ] 删除后，快照恢复的列表（票 115）只显示留下的快照。

## Scope and verification

规格第 4 节。快照的命名与存放位置见票 115、48 的实现。

验证沿用[父规格的 Testing Decisions](125-data-lifecycle.md#testing-decisions)：接缝 ①。本票通过只证明本切片。

## Comments

- 2026-11-27，实现（durio-impl-128，分支 `impl/128`，起点 `int/data-lifecycle-125` 的 `b07979ec4`；交回前集成分支没有新提交）：
  - 核实的事实：迁移前快照由 `store/startup.rs::save_snapshot` 写在 `backups/core-v<版本>-<UUIDv7>.db`，失败材料是 `.db.partial`；快照恢复的列表 `snapshot_restore::options` 按文件名里的 UUIDv7 从新到旧排列，`.partial` 不算快照。被替换库在 `replaced/core-<毫秒>/`，不在 `backups/` 下。维护作业只在宿主就绪后启动（票 126 的 `host.rs:419`），启动阻止页与快照恢复页走不到那里。
  - 放置（规格第 4 节，按协调者指示由我判断）：放在维护作业里，不放在快照写入处。理由：规格第 2、4 节写的就是维护作业；写入处在迁移流程里，核心库尚未就绪，删除会和「核心库未就绪不删」相冲；放在作业里也自然满足「删除前按此刻核对」。逻辑在新模块 `snapshot_retention.rs`，`maintenance.rs` 只在 `run_once` 的日志记录里登记一行（`:99`，`"snapshots": crate::snapshot_retention::prune(&self.area)`）。
  - 实现：`snapshot_retention::prune`（`src-tauri/src/snapshot_retention.rs:20`）每次运行时重新调用 `snapshot_restore::options` 取此刻的快照列表，留前 3 份，删除其余。快照的认定与先后与恢复页共用同一份列表，所以删除之后恢复页列出的正是留下的那几份；「时间最近」按 UUIDv7 的保存时间，不按文件名（v9 晚于 v10 保存时也对）。结果 `kept`／`removed`（从旧到新）／`failed` 作为维护记录的 `snapshots` 字段写进宿主日志。没有时间片：一次只删几份文件。没有新增迁移，`MIGRATIONS` 未动。测试辅助 `test_support::snapshot_saved_at`（`:647`）按 `save_snapshot` 的命名写一份指定保存时间的 SQLite 快照。
  - 场景落点（路径相对 `apps/desktop/`）：
    - （持久化 P2）「迁移前快照保留 3 份」①：
      - `snapshot_retention::tests::maintenance_keeps_only_the_three_latest_pre_migration_snapshots`（`src-tauri/src/snapshot_retention/tests.rs:70`）：五份快照经真实 `Maintenance::run_once` 只留保存时间最近的三份；`.partial` 保留；`replaced/` 下文件摘要不变；`snapshot_restore::options` 只列出留下的三份；宿主日志记录 `kept: 3` 与被删的两份。
      - `snapshot_retention::tests::three_snapshots_or_fewer_are_all_kept`（`:117`）：三份全部保留，跑两次无额外效果。
      - `host::tests::a_ready_host_keeps_only_the_three_latest_snapshots`（`src-tauri/src/host.rs:751`）：真实 `Host::launch` 就绪后的维护作业删到三份。
    - （跨行）「维护作业」① 中「核心库未就绪时不运行」：
      - `host::tests::a_blocked_start_keeps_every_pre_migration_snapshot`（`host.rs:774`）：新 schema 被拒的启动页（同时提供快照恢复）上五份快照一份不删。
      - 既有 `host::tests::a_blocked_start_does_not_run_maintenance`（`host.rs:709`，票 126），只登记。
  - 验收条：
    - ①新实现。
    - ②新实现（用例断言 `replaced/` 不变；实现本来只看 `backups/`）。
    - ③只补证据：由票 126 的宿主接线保证，本票加了带快照的宿主用例。
    - ④新实现（与恢复页共用列表，用例回读 `options`）。
  - 证据 `.scratch/checks/128/`（计划在 `plans/`）：
    - RED `red/`：桩 `prune` 什么都不删，`maintenance_keeps_only_…` 与 `a_ready_host_keeps_only_…` 按行为失败（快照仍是五份），TEST_FAILED。同次运行里 `three_snapshots_or_fewer_are_all_kept` 在桩上就通过（「不删」本来成立），由变异 m2 证明；`a_blocked_start_keeps_every_…` 没有进 RED，它证明的是票 126 已有的行为。
    - GREEN `green/`：4 条通过，也是变异基线；`green-final/`：之后 `cargo fmt` 改了 `prune` 的换行、按 clippy 把测试里的 `.last()` 改为 `.rev().next()`，复跑 4 条通过；`green-final-2/`：提交 hook 的 clippy 又要求 `.filter().next()` 改为 `.find()`，最终版本复跑 4 条通过。
  - 变异（`mutants/`，以 `green/` 为基线，同参数；源码在脚本里施加并还原，已核对）：全部 KILLED。
    - m1 保留 4 份；
    - m2 保留 2 份（`three_snapshots_or_fewer` 也失败）；
    - m3 按文件名而非保存时间排序；
    - m4 维护作业不调用 `prune`；
    - m5 日志里被删的快照改为从新到旧。
    - 「核心库未就绪不运行」这一分支在票 126 的宿主代码里，本票没有对它做变异。
  - 度量（`metrics/`：`cargo llvm-cov` 只跑本票 4 条用例，CC 取自 `crapper --no-coverage`，覆盖按函数行区间算，见 `coverage-by-lines.txt`）：`prune` CC 6、覆盖 71.4%、CRAP 6.8（未覆盖的是列不出 `backups/` 与删除失败两个分支）；`run_once` CC 2、CRAP 2.0。
  - 备注（请协调者裁定）：
    - ①保存失败留下的 `backups/*.db.partial` 不算快照，本票不删，会一直留着。要不要一并清理超出票面，未做。
    - ②删除失败只记进 `failed`，`kept` 仍记为 3；下一次运行会重新核对再删。
    - ③与票 127 并行：两票都只往 `run_once` 的日志记录里加一个字段，合并时这一处可能文本冲突，两行都保留即可。
  - 未验证：
    - 原生复验不归本会话，记为未验证。复验步骤：
      1. 在 `impl/128` 上构建应用包；
      2. 在测试数据区 `backups/` 里放五份 `core-v<版本>-<UUIDv7>.db`（可用旧库升级五次得到，或按 `test_support::snapshot_saved_at` 的命名放入）和一个 `replaced/core-<毫秒>/core.db`；
      3. 启动进入主界面后，`logs/host.log` 的 `"event":"maintenance"` 记录里 `snapshots.kept` 为 3、`removed` 为最早的两份，`backups/` 只剩三份，`replaced/` 不变；
      4. 把核心库 `user_version` 改为 99 启动到阻止页，打开快照恢复：列出的正是那三份，`backups/` 不变，没有 `maintenance` 记录。
    - 全量 `cargo test` 以提交 hook 的 `pnpm check` 为准。
    - 未推送，未写 GitHub；State、Status、验收框未改。
- 2026-11-28，合并（durio-merge-128，merger）：
  - 并入：`impl/128` 的 `908b52ffa`（feat(128): keep only the three latest pre-migration snapshots），合并提交 `d1d42fa3a`（`--no-ff`，父提交 `b07979ec4`）；无冲突，实现者起点即 `b07979ec4`，其间集成分支没有新提交。
  - 检查：复用实现者提交 hook 的 `pnpm check`，未重跑。依据：`git diff d1d42fa3a impl/128` 排除 `.scratch/` 与 `docs` 后为空，产品文件与 `908b52ffa` 完全相同；impl-128 worktree 除 `.scratch/checks/128/commit/` 外无未提交改动。日志 `.scratch/checks/128/commit/pre-commit-pnpm-check.log`（原样复制自 impl-128 worktree，与 `~/Durio-artifacts/p2-125-int/128-commit.log` 逐字节相同）末行 `"status":"PASS"`、`"exitCode":0`；全仓 Rust 合计 1338 通过／0 失败／26 忽略。
  - 未改 State、Status、验收框；未推送，未写 GitHub。
- 2026-11-29，协调者：已并入 `int/data-lifecycle-125`，评审修复也已并入。State 记为「已实现，待用户接受」。原生验收还没有做，要在 cmux 里做，记为未验证。待确认的现状、裁定与已知限制汇总在[规格 125 的 Comments](125-data-lifecycle.md#comments)。未推送、未写 GitHub。
- 2026-11-29，协调者（原生验收）：原生通过。5 份迁移前快照在启动后只留最近 3 份，`replaced/` 不动。快照是复制文件改名放进去的。记录见[规格 125 原生验收](../deliveries/125-data-lifecycle/native-20261129/README.md)。
- 2026-11-29 用户在提问框中选择「接受并快进 main」：接受本票；待确认的现状与已知限制按[规格 125 的 Comments](125-data-lifecycle.md#comments)所列一并接受。`main` 从 `dd21ea0ef` 以 `git merge --ff-only` 快进到 `int/data-lifecycle-125` 的 `87a9c2d44`，[合入回读](../deliveries/125-data-lifecycle/main-merge.json)；原生验收见[记录](../deliveries/125-data-lifecycle/native-20261129/README.md)。未推送、未写 GitHub。
