# 48：升级数据前自动快照

ID: 48
Type: task
Status: ready-for-agent
State: closed
Resolution: completed（用户按已披露范围接受本票交付；历史证据缺口与未验证项保留）
Assignee: none
Blocked by: none
Parent: 47
Stage: P1
GitHub: none
GitHub last known: not-created
Implementation commits: 1f54500f（票外：证据工具误判修复）, 92cfd743, 15e0f6a4, 0ed428cc, 6b29e14c, 900f8f2b（首轮代码候选）；review-1 修复 645bf36b（评审归档）, 4a412656, 8142ee9f, abdb7001, 3de03a83（review-1 代码候选）；review-2 残留修复 731701fe（评审归档）, fdc0bbdc, 059becf6, cc27fb32, 5824968c（当前代码候选）；记录另行提交
Sync: pending（实现、复审、范围接受与关闭仅本地记录；恢复后发布完整交付及 Closeout record，再以 completed 关闭并回读）
Updated: 2026-11-03（独立代码复审与收尾核对通过；用户接受并本地关闭）

父规格：[47：P1 创建并运行](47-p1-create-and-run.md)。沿用其已确认范围、领域契约、验证规则与授权边界；编号为本地编号。

**本地已关闭。** 用户在收到候选 `c82c121b6ffccec787840fe3b8a22961dab0f89c` 的收尾核对通过结论后要求「进行收尾」，据此在本票范围内接受交付并本地关闭；代码候选仍为 `5824968c5779a53f463d4c25239fa986547067fc`。`Status` 保留分诊角色，`State` 表达生命周期；下方历轮「待复审／待验收」保留当时状态，最新结论见 [Closeout record](#closeout-record2026-11-03本地接受与关闭)。父票 47 不修改、不关闭，本次接受不等于整个 P1 或完整 V1 验收。

**What to build:** 启动时保护旧数据库、保留 P0 历史；迁移失败或 schema 过新时显示可诊断状态。

**Blocked by:** None（无前置；本票已接受并本地关闭，负责人已清除；后续票仍按各自依赖与授权推进）。

## Acceptance criteria

- [x] 打开既有 P0 数据区时，在首次前向迁移前生成可核对的自动快照；新建数据区与已有数据区走各自正确路径，用户能看到升级结果和快照依据。
- [x] 迁移后原有 Project、Workspace、Session、Run、工具和 Trace 的身份、关联与已知事实保持；旧记录没有的新字段保留缺失，不补造授权、审批或验证结论。
- [x] 快照失败、数据库损坏或迁移中断时不带着不确定的新状态继续启动执行；可见诊断说明实际完成到哪一步，保留原库和失败材料。
- [x] 旧构建遇到较新 schema 明确拒绝写入；异常退出标记与完整性核对可回读，恢复流程不得复活已经失效的权限事实。
- [x] 用 P0 数据夹具验证成功升级、必要写入失败、强杀后重新打开及较新 schema 拒绝；仅证明进程崩溃边界，不宣称断电不丢。

## Scope and verification

围绕一次可观察的启动升级路径完成存储、宿主结果和界面诊断；不建设完整备份／导出产品。

验证沿用[父规格的 Testing Decisions](47-p1-create-and-run.md#testing-decisions)与[18 行验收映射](47-p1-create-and-run.md#18-行验收映射)；本票通过只证明本切片，不自动宣告整个 P1 通过。领域依据：[票 19](19-storage.md)、[票 21](21-macos-deployment.md)。以现行决议为准，原型与旧记录不覆盖父规格的收口顺序。

## Delivery record（2026-11-03，本地提交、未推送；待独立复审与用户验收）

实施者：Claude Code 本地会话（`implement`＋`ub-mode`），分支 `codex/p1-48-upgrade-snapshot`，基线 `a2672fa7`，最终代码候选 `900f8f2b`。只用临时数据区、数据库夹具与合成 P0 记录；未读取、迁移或清理真实应用数据区，未读凭证／Keychain，未 source 服务 env，未调用模型；未推送、合并、发布或写 GitHub。交付材料：[deliveries/48-upgrade-snapshot](../deliveries/48-upgrade-snapshot/README.md)。本记录不表示票 48 已验收，也不宣告 P1 任何阶段行通过；父票 47 未改。

**提交：** `1f54500f`（票外工具修复，见下）、`92cfd743`（实现）、`15e0f6a4`（CRAP 拆分与重启测试竞态）、`0ed428cc`、`6b29e14c`（UI 视图 CRAP／去重）、`900f8f2b`（测试辅助简化，变异复核所致）；本记录另行提交。

### 实现

| 部分                           | 内容                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                             |
| ------------------------------ | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------ |
| 打开顺序（`store/startup.rs`） | ① 只读连接检查既有核心库：文件不存在或为空库（`user_version = 0` 且无对象）即新数据区；上次未正常退出时先 `PRAGMA quick_check`，非唯一 `ok` 即 `Damaged`。② 版本高于本构建 → `NewerSchema`，此前没有任何可写连接或 PRAGMA 写入。③ 需要升级才快照：`VACUUM INTO backups/core-v<版本>-<uuidv7>.db.partial` → `fsync` → 只读核对 `user_version` 与 `quick_check` → 改名并同步目录 → 读回字节数与 SHA-256；名称唯一，从不覆盖既有文件，失败留下的 `.partial` 不当作快照。④ 可写连接设 WAL／FULL／外键，**全部待执行迁移在一个事务内**完成后才写 `user_version`；任何一条失败整体回滚，库保持原版本。 |
| 结果数据（协议）               | `StartupReport{dataArea, previousExit, store}`；`StoreStartup` 为 `Ready{integrity, schema: Created／Current／Upgraded{from,to,snapshot}}` 或五种阻止：`Unreadable`、`Damaged{findings}`、`NewerSchema`、`SnapshotFailed`、`MigrationFailed{failedVersion, snapshot?}`；每个变体只带实际完成的步骤。TS 由 `pnpm protocol:gen` 生成。                                                                                                                                                                                                                                                             |
| 退出标记（`data_area.rs`）     | 复用独占锁文件：取得独占权时读出上一持有者留下的内容（非空即 `Abnormal{marker}`），再写入本进程 pid 并 `fsync`；`Host::shutdown` 才清空；被阻止的启动退出时还原取得前的内容，原始异常退出依据不被覆盖。                                                                                                                                                                                                                                                                                                                                                                                          |
| 宿主与 UI                      | `Host::start` 在核心库失败时返回 `Launched::Blocked`，不拉起 Gateway、监督器、中继；每次启动的报告追加一行到 `logs/host.log`（JSON Lines，`fsync`，不改写旧行）。`setup` 被阻止时只注册报告；`startup_report` 命令供 UI 读取；退出时按就绪／阻止分别处理标记（`try_state`，不再对缺失的 `Host` panic）。UI「启动」面板逐步显示上次退出、完整性核对、版本、快照、迁移、Gateway 与执行；被阻止时只显示该面板。                                                                                                                                                                                     |

### 验收逐项

| 验收条目                                                                         | 结果   | 证据                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                    |
| -------------------------------------------------------------------------------- | ------ | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| 1 新建与既有分开；首次前向迁移前可核对快照；用户看到结果与依据                   | 已实现 | `a_fresh_data_area_gets_a_new_core_store_and_no_snapshot`、`a_store_already_at_this_version_opens_without_a_snapshot`、`upgrading_a_p0_store_first_saves_a_snapshot_that_can_be_checked`（快照在 `backups/`、唯一文件、SHA-256／字节与磁盘一致、只读 `user_version = 6`、`quick_check = ok`、内容为迁移前记录）；视图测试；截图 48-01。                                                                                                                                                                                                                 |
| 2 P0 身份、关联、已知事实保持；新事实保持缺失                                    | 已实现 | `upgrading_keeps_p0_identities_and_relations_and_leaves_unknown_facts_missing`：Project／Workspace／Run／Turn 输入与输出、ModelRequest 与 Attempt usage、两个 ToolCall 的身份、`proposed_by`、`result_request_id`、来源 ToolCall 均保持；旧 `cancelled` 仍为 `unknown`，不补造退出码。本票没有新增 schema；既有 v1–v6 升级测试继续通过。                                                                                                                                                                                                                |
| 3 快照失败、损坏、迁移中断不带不确定状态继续；诊断给实际进度；保留原库与失败材料 | 已实现 | `a_snapshot_that_cannot_be_saved_stops_the_upgrade_before_it_starts`（`backups/` 只读）、`a_failed_migration_rolls_the_whole_upgrade_back_and_keeps_the_snapshot`（第 8 条迁移失败后库仍 v6、v7 的改动也未保留）、`after_an_abnormal_exit_a_damaged_store_is_reported_and_left_as_it_is`（数据页写坏：两次打开都是同一 `Damaged`，所有文件字节不变、不重建）、`a_store_from_a_newer_build_blocks_startup_before_anything_runs_and_says_why`（不建 `run/`、无 `gateway.log`，`host.log` 两次追加且首条保留）；视图测试覆盖各阻止状态的步骤；截图 48-03。 |
| 4 较新 schema 拒绝写入；异常退出标记与完整性核对可回读；恢复不复活失效权限       | 已实现 | `a_store_written_by_a_newer_build_is_refused_without_being_written`：数据区除锁文件外**每个文件**字节不变（夹具用回滚日志模式；旧实现会改成 WAL，RED 即因 `core.db` 摘要变化）；数据区三项标记测试；`host.log` 回读；`after_an_abnormal_exit_an_intact_store_passes_the_check_and_keeps_later_writes`（异常退出后 `quick_check` 通过，升级后的写入仍在、未回到快照、不再快照）。截图 48-02、48-03 与同场回读。权限边界见下。                                                                                                                            |
| 5 P0 夹具证明升级、写入失败、强杀重开、较新拒绝；只证明进程崩溃边界              | 已实现 | 上列测试；`a_host_killed_during_migration_reopens_the_original_version_and_keeps_the_first_snapshot`：以测试二进制子进程运行真实 `CoreStore` 迁移，在其向 WAL 写入未提交页（>4 MiB）时 `SIGKILL`；重开报告 `Abnormal{子进程 pid}`、`quick_check` 通过、库仍 v7 并再次升级、第二份快照另存、第一份快照字节不变。实机另做一次 `kill -9` 后重开（48-02）。未模拟 OS 崩溃或断电。                                                                                                                                                                           |

**恢复与权限边界：** 本票没有恢复入口，迁移前快照不会被自动读取或回写；异常退出后只做核对，不回滚、不重放。P0 没有持久授权事实，中继端点与一次性 token 只在内存中。因此本票的恢复流程不会复活已失效的权限；从快照恢复与账本重放（票 19 Q12）不在本票。

### RED→GREEN

- Rust 12 项 RED（`checks/red-rust`）：缺少 `Created`／快照、较新 schema 下 `core.db` 被改写、迁移逐条提交（失败后停在 v7）、只读目录下仍继续迁移、损坏未检出、异常退出未识别、阻止启动仍返回错误字符串。GREEN 16 项（含 4 项钉住既有行为的用例）。首次保存被证据工具误判为 `COMPILE_ERROR`，原样保留在 `red-rust-misclassified`。
- TS 6 项 RED（空壳视图）→ GREEN；之后补 1 项覆盖「新数据区首次迁移失败、无快照」，实现之后补写、首跑即通过。
- `a_store_already_at_this_version…`、`upgrading_keeps_p0_identities…`、`a_clean_exit_is_not_reported_as_abnormal`、宿主无执行侧数据区用例在骨架上已通过，属于钉住行为，不是先红后绿。

### ub-mode 工具结果（`checks/`）

- crapper：Rust 本票函数最高 9.0（`inspect`、`acquire`、`save_snapshot`）；`startup::open` 曾为 11，拆出 `protect`／`schema_change` 后为 6。TS `startupView.ts` 最高 8.0；三处 switch 曾为 10.0–10.1，抽出就绪分支并补齐未覆盖分支后降低。测试专用 `reacquire` 8.1。
- dryer（0.8）：`readyVersion`／`readyMigration` 1.00 → 合并为 `readySteps`；最终无候选。
- mutator（隔离 worktree，`--no-coverage --timeout-factor 3`）：Rust 32 点 31 KILLED。存活 `host.rs:60` `exit(1)→exit(0)` 为票 43 旧代码的第二实例退出码，本票未改，沿用已登记的未覆盖。`data_area.rs:71` 两个 KILLED 经手工复核为误报（手工运行存活）：`<→<=` 判为等价；`&&→||` 促成删除错误文案判断（`900f8f2b`）。`:67` 手工复核 KILLED（正是重试所防的竞态）。TS 5/5；工具不变异返回对象中的状态与文案，另做 4 个手工变异，`compare` 均 KILLED。

### 检查与实机

- `pnpm check`（最终代码 `900f8f2b`）：PASS；Rust 160（宿主 144）、前端 33、Gateway 24、脚本 36。每个提交的 pre-commit hook 也跑过 `pnpm check`；`92cfd743` 第一次提交时 hook 的 cargo 测试失败一次，原始输出未保存、无法归因，随后串行 3 次与 hook 重跑均通过。
- 4 进程并发 ×4 轮的整套宿主测试：本票测试 16/16 通过；失败只出现在未改动模块的时序测试（`gateway` 日志写出 10 次、`run_manager` 1 次），属于超载下的既有现象。
- 实机（debug＋`custom-protocol`，隔离 `HOME`）：升级、强杀后重开、较新 schema 阻止三个场景，截图与回读见交付目录。

### 剩余问题与未覆盖

- 「上次未正常退出」只来自退出标记：上次正常退出时不跑 `quick_check`，此时的 OS 级损坏要到实际读写才暴露（票 19 Q13 的触发条件即如此）。`Host::start` 在核心库就绪后的其他失败（如监督器 socket）仍使 `setup` 中止且无窗口，标记留到下次报告。
- 未提供「从快照恢复」「新建空库」入口，也没有快照保留 3 份的清理（默认值不是验收项，清理可能误删原始恢复依据，留给后续）；`.partial` 失败材料不会自动清理。
- 数据目录仍不可配置；实机只用 debug 构建观察，不代表 Tier A 签名构建；scratchpad 路径过长会使监督器 socket 超过 `SUN_LEN`（既有限制）。
- 写标记时先截断再写：若恰在两步之间崩溃，下次会被视为正常退出、跳过核对（窗口极短，未处理）。
- 本机残留多个既有测试拉起的伪 Gateway `node -e` 进程（部分来自更早票据的变异 worker），未清理。

### 票外修复

`1f54500f`：`check:evidence` 把 cargo 在测试失败时必然打印的 `error: test failed, …` 判为 `COMPILE_ERROR`，导致任何 cargo RED／变异都无法记为 `TEST_FAILED`（`048e195a` 引入）。最小修复排除该行与 `error: N targets failed`，并补测试（旧规则下 RED、修复后通过）。

## Review fixes（2026-11-03，review-1；本地提交、未推送；待独立复审与用户验收）

来源：独立复审报告（范围 `a2672fa7`→`4baa8241`，代码候选 `900f8f2b`），报告、固定候选与两组探针的文本输出原样归档在 [deliveries/48-upgrade-snapshot/review-1](../deliveries/48-upgrade-snapshot/README.md#review-1-修复材料)，`SOURCE-SHA256.txt` 记录源目录全部文件（含未复制的探针二进制与合成库）的哈希。起点 `4baa8241`，工作区干净、父票 47 哈希一致。实施者同上；只用临时数据区与合成数据，未读真实数据区、凭证或 Keychain，未调用模型；未推送、未写 GitHub。上方 Delivery record 保留为首轮历史，其中「写标记时先截断再写……未处理」一条已由 R1 取代。

| 发现                                                         | 触发（修复前）                                                                                                                                                                                                                                                           | 修复                                                                                                                                                                                                                                                                      | 闭合证据                                                                                                                                                                                                                                                                                                                    |
| ------------------------------------------------------------ | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------ | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | --------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| R1 · STD-48-01 / SPEC48-01（P1）：标记更新窗口抹去异常退出   | 新测试在子进程里以 `RLIMIT_FSIZE=0` 让标记写入那一刻被强杀（SIGXFSZ→SIGKILL）或写入失败（EFBIG），覆盖「取得数据区」与「被阻止启动退出时还原」两处；旧代码四种组合重开均为 `Clean`，损坏库得到 `Ready { integrity: NotRun }`（`review-1/checks/r1-red-rust-4baa8241-5`） | `4a412656`：退出标记移到独立的 `exit.marker`，每次整体替换（写 `.partial`、fsync、改名、同步目录），打断后保留原内容；`durio.lock` 只加锁、从不改写或替换，各实例始终锁同一文件。正常退出、被阻止启动还原、取得数据区语义不变                                             | 同一测试四种组合重开为 `Abnormal`、核心库 `Damaged`；data_area／host／startup 21 项 GREEN（`r1-green-rust-worktree-on-4baa8241`），含正常退出、被阻止启动保留原异常依据（改为真实子进程持有者）、同进程／跨进程第二实例拒绝、强杀迁移重开。手工变异「标记原地截断重写」KILLED                                               |
| R2 · STD-48-02 / SPEC48-02（P2）：可写打开失败丢弃已完成步骤 | 新测试经 `Host::start` 打开只读旧库（`backups/` 可写、上次异常退出）：旧代码报 `Unreadable`，快照实际已生成；TS 视图无此状态（`r2-red-rust-on-4a412656`、`r2-red-ts-on-4a412656`）                                                                                       | `8142ee9f`：新增 `StoreStartup::WriteOpenFailed { integrity, from, to, detail, snapshot }`，`protocol:gen` 生成 TS；面板保留核对、版本（或「已是 vN」）、快照（或为何无需快照），迁移步骤标为失败：可写打开失败、没有开始迁移。启动仍被阻止，不拉起 Gateway、监督器或中继 | Rust：报告、`host.log` 同一报告、快照路径／字节／SHA-256／`user_version`／旧记录与磁盘一致、原库未迁移、无 `run/` 与 `gateway.log`；已是本版本的只读库同样保留核对、无快照。TS 9 项。独立探针以同一源码生成真实报告并经 `viewStartup` 投影、只读回读快照（`review-1/r2-closure-probe`）。手工变异「丢快照」「丢核对」KILLED |
| R3 · DOC-48-01（P3）：48-01 图注超出画面                     | 图注写有 Workspace `/ws` 与 Run `hi → reply`，原图只到 Workspace 标题上沿                                                                                                                                                                                                | 交付 README 图注限定为画面可见内容，追加勘误，指向自动测试 `upgrading_keeps_p0_identities…`（`green-rust-3-reacquire`、`pnpm-check-900f8f2b`）；原图、日志与哈希不变                                                                                                      | 原图 SHA-256 复核一致；未重拍、未把旧截图当作新候选证据                                                                                                                                                                                                                                                                     |

**相邻分支核对（R2 同根因）：** `NewerSchema`、`SnapshotFailed`、`MigrationFailed` 已带各自进度；新数据区可写打开失败也归入 `WriteOpenFailed { from: 0 }`。`inspect` 中 `quick_check` 通过后再读版本失败仍会折叠为 `Unreadable`、丢掉「核对通过」：该分支需要刚通过全量页核对后立即出现读错误，无法诚实触发，未改。曾考虑先读版本再核对，但 R1 夹具显示数据页损坏会令 `sqlite_schema` 读取失败，那样会把损坏库误报为 `Unreadable`，因此放弃。新增 1 项钉住行为：非数据库文件为 `Unreadable`、不写入、无快照。

> **勘误（2026-11-03，review-2；上段原文保留为 review-1 当时的判断）：** 「该分支需要刚通过全量页核对后立即出现读错误，无法诚实触发」不成立。这是 review-1 修复时实施者的推断，当时没有做触发实验。review-2 用确定性输入触发了它：`user_version` 按 `u32` 读取，文件头里的负版本（P0 v7 库仅翻转偏移 60 的 0x80 位得到 -2147483641，`quick_check` 仍为 `ok`；或 `PRAGMA user_version = -1`）在核对通过后产生转换错误，报告成为不带核对结果的 `Unreadable`，界面显示「无法读取核心库，未能核对」。同一根因的另一出口当时也未被列出：异常退出后打开已有空库，`quick_check` 实际通过，却被「新数据区」折叠为 `NotRun`，只读时界面同屏出现「上次未正常退出」与「上次正常退出，未执行」。「先读版本再核对」被放弃的理由仍然成立，review-2 修复也没有调换顺序。上段「非数据库文件为 `Unreadable`」的钉住行为已随修复改为在版本一步失败，见下方 [Review fixes（review-2）](#review-fixes2026-11-03review-2-残留本地提交未推送待独立复审与用户验收)。

**RED／GREEN 与无效运行：** `r1-red-rust-4baa8241` 为 `RUNNER_ERROR`（node 进程 PATH 无 cargo），`-2`／`-3` 是有效 RED 但损坏落在 schema 页、表现为 `Unreadable`，`-4` 只观察到 `kill`；均保留，`-5` 为最终 RED。R1 第一次提交的 hook 在未改动的 `gateway::tests::the_log_writer_finishes_once_both_streams_close` 失败（日志缺 `err-line`），完整输出未保存，只有终端尾部摘录 `hook-r1-first-attempt-excerpt.txt`；该用例单独运行 PASS，同一暂存树完整 `pnpm check` PASS，随后提交时 hook PASS。

**ub-mode 工具（`review-1/checks/`）：**

- crapper：`8142ee9f` 的 `acquire` 11.0、`snapshotStep` 10.0；`abdb7001` 拆出 `read_previous_exit`、`noSnapshot` 后 Rust／TS 最高均 9.0。`crapper-rust-8142ee9f.txt` 无效（worktree 缺 node sidecar，覆盖率以 101 退出、全按 0%），`-2` 为有效重跑（覆盖率只跑 data_area／host／store）。
- dryer 0.8（`abdb7001`，含测试文件）：无候选。
- mutator（隔离 worktree，`--no-coverage --mutate-all --timeout-factor 3`）：Rust 26/26 KILLED；`data_area.rs:63` 是测试专用 `reacquire` 截止时间的 `<→<=`，沿用首轮「等价」判断，本轮未复核。工具在 `write_marker` 与 `WriteOpenFailed` 分支没有变异点，另做 3 个手工变异，`compare` 均 KILLED。TS 7 杀 2 存活（`readySteps` 中 `noSnapshot` 参数互换），`3de03a83` 补原因断言后两项手工变异 KILLED。

**检查：** 最终代码候选 `3de03a83` 的 `pnpm check` PASS（`review-1/checks/pnpm-check-3de03a83`）：Rust 165（宿主 149）、前端 35、Gateway 24、脚本 36，共 260；旧候选的 253 项不复用为本轮结论。每个代码提交的 hook 均 PASS（R1 首次除外，见上）。

**剩余与未验证：**

- 门控只覆盖「让文件变大的写入」时刻被强杀或失败；改名、目录同步本身被打断依赖 POSIX `rename` 的原子性，未单独注入。断电／OS 崩溃仍未覆盖。
- 900f8f2b 开发构建写在 `durio.lock` 里的标记不再被读取（P0 从未写入该文件，未发布），这类开发数据区会被视为正常退出。
- 修复后未重新实机运行桌面应用或截图；R2 的 UI 结论来自视图测试与投影探针。
- 首轮已披露事项不变：首次 hook 失败无原始输出、两份中间度量输出被覆盖／删除、既有工具误报与无效运行，本轮复跑不追认。快照恢复入口、三份快照清理、完整五步启动与既有进程清理不在本轮。

## Review fixes（2026-11-03，review-2 残留；本地提交、未推送；待独立复审与用户验收）

来源：独立复审 review-2（范围 `4baa8241`→`b277a814`，代码候选 `3de03a83`）。R1、R3 无残留；R2 相邻分支仍丢已完成的核对（SPEC48-R2-01／STD48-R2-01，P2，合并为一项）。汇总报告、两份独立报告、候选身份、审计与三组探针（源码、原始输出、合成库）原样复制在 [deliveries/48-upgrade-snapshot/review-2](../deliveries/48-upgrade-snapshot/README.md#review-2-残留修复材料)，`SOURCE-SHA256.txt` 列出源目录除 cargo `target/` 外的全部文件及未复制的探针可执行文件，复制件逐一核对一致。起点 `b277a814`，工作区干净、父票 47 哈希一致；未发现漂移。实施者：Claude Code 本地会话（`implement`＋`ub-mode`）；只用临时数据区与合成数据，未读真实数据区、凭证或 Keychain，未 source 服务 env，未调用模型；未推送、合并、发布或写 GitHub。上方 review-1 记录保留为历史，第 104 行判断的勘误见该段之后。

**根因：** `inspect` 把「需要保护的既有库」与「实际做过的完整性核对」放在同一个 `Option<Existing>` 里，又让核对之后的所有读取错误共用不带核对结果的 `Unreadable`。两个出口因此都丢掉已经通过的 `quick_check`。

| 分支               | 触发（修复前）                                                                                                                                                                                                                                                                                                                               | 修复                                                                                                                                                                                                                                                                                                                                                                | 闭合证据                                                                                                                                                                                                                                                                                                                                                                                   |
| ------------------ | -------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------ |
| A · 空库           | 已有空 SQLite 库（`user_version = 0`、无对象）＋上次异常退出：`quick_check` 实际通过，`then_some` 折叠为 `None`，`open` 重置为 `NotRun`。可写时 `Ready { NotRun, Created }`；核心库只读时 `WriteOpenFailed { integrity: NotRun, from: 0 }`，界面同屏「上次未正常退出」「上次正常退出，未执行」（`review-2/spec-probe/empty-readonly*.json`） | `fdc0bbdc`：`inspect` 返回 `(IntegrityCheck, Option<Existing>)`，`Existing` 只表示需要保护的旧数据，`open` 直接使用实际核对结果。新数据区无需快照、可写打开失败仍阻止启动的语义不变                                                                                                                                                                                 | 经 `CoreStore::open`：无文件／空库 × 正常／异常退出四种组合，只有「空库＋异常退出」为 `Passed`，均为 `Created`、无快照。经 `Host::start`：只读空库报 `WriteOpenFailed { Passed, 0, 7, snapshot: None }`，`host.log` 为同一报告，没有 `run/` 与 `gateway.log`，数据区除锁文件、退出标记与新追加的 `host.log` 外字节不变、无新增文件                                                         |
| B · 版本读取／解释 | `quick_check` 通过后按 `u32` 读 `user_version`，负版本的转换错误进入 `Unreadable { detail }`：P0 v7 库翻转偏移 60 的 0x80 位得到 -2147483641，报告无核对结果，界面「无法读取核心库，未能核对」（`review-2/standards-probe/p0-*.json`、`review-2/review/version-read-probe/`）                                                                | `fdc0bbdc`：新增 `StoreStartup::VersionUnreadable { integrity, detail }`，表示已打开核心库、核对已有结果，但版本或对象计数读取／解释失败；版本未知，不强制转换、不截断、不默认成 0、不当新库。`Unreadable` 收窄为「无法以 SQLite 打开、没有任何核对」。异常退出后先核对、再读版本的顺序不变。`protocol:gen` 生成 TS；视图显示核对通过、版本一步失败、其后各步未进行 | 经 `Host::start`：翻转版本位的 P0 v7 库报 `VersionUnreadable { Passed, "…-2147483641…" }`，同一报告进 `host.log`，执行侧未拉起，数据区除锁文件、退出标记与新追加的 `host.log` 外字节不变、无新增文件，回读版本仍为 -2147483641、Workspace `/ws` 与 Run 输出 `reply` 仍在。经 `CoreStore::open`（正常退出）：非数据库文件与 `user_version = -1` 均为 `VersionUnreadable { NotRun }`、不写入 |

**相邻改动（单独提交，可单独取舍）：** 回归「文件不存在＋异常退出」时发现同一矛盾的第三个出口：该组合下核对本就无从执行（`Ready { NotRun, Created }`，报告正确），但视图把所有 `NotRun` 都解释为「上次正常退出，未执行」。`059becf6` 只改视图：异常退出后的 `NotRun` 显示「新数据区，还没有可核对的核心库，未执行」。异常退出且文件存在时一定会核对（`Passed`／`Damaged`）或打开失败（`Unreadable`），因此该解释只在新数据区出现。此项超出 review-2 点名的两条分支，若复审认为不需要，可单独撤回该提交。

> **用户接受（2026-11-03，review-3 之后追加；上段原文保留）：** review-3 将此项列为 P3 范围问题 SPEC48-R3-SCOPE-01；用户随后明确接受保留 `059becf6`，见 [Review-3 收尾](#review-3-收尾2026-11-03)。

**行为变化：** 正常退出时非数据库文件原为 `Unreadable`（review-1 钉住），现为 `VersionUnreadable { NotRun }`：正常退出时首次读取文件的就是版本一步，诊断仍含 `file is not a database`，界面完整性核对显示「上次正常退出，未执行」，比原先的「未能核对」更准确。打不开的文件（权限 000）仍为 `Unreadable`，新增钉住用例。异常退出后的非数据库文件与数据页损坏仍由 `quick_check` 报为 `Damaged`，诊断未降格。正常退出时 schema 页损坏原为 `Unreadable`，现同样归入版本一步（未单独测试）。

**RED／GREEN（`review-2/checks/`）：**

- Rust RED `r2b-red-rust-on-b277a814`：4 项均 `TEST_FAILED` 且原因符合预期：空库＋异常退出为 `NotRun`；只读空库为 `(NotRun, 0, 7, None)`；P0 版本位翻转为 `Unreadable { …-2147483641 out of range… }`；非数据库文件为 `Unreadable`。运行树为 `b277a814` 的 `startup.rs`／`startupView.ts` 原样，仅先加入未被产出的协议变体与新测试（数据形状先行），输入哈希见回执。
- TS RED `r2b-red-ts-on-b277a814`：2 项 `TEST_FAILED`：旧视图没有 `versionUnreadable` 的步骤（`undefined`）；异常退出的新数据区显示「上次正常退出，未执行」。
- GREEN `r2b-green-rust-worktree-on-b277a814`（data_area／host／store::startup 28 项）与 `r2b-green-ts-worktree-on-b277a814`（11 项），均在提交前工作区。之后只有 `cargo fmt`、表格测试改用局部 `use`（无行为变化）与 `cc27fb32` 的 CRAP 整理，由各提交 hook 的 `pnpm check` 与最终检查覆盖。
- B 的宿主用例在 RED 后改过一处断言：原写 `tc1` 为 `cancelled`，但 v7 夹具已经过第 7 条迁移、本应为 `unknown`；RED 的失败点在它之前的 `let-else`（`Unreadable`），未被执行。改为按复审描述回读 Workspace `/ws` 与 Run 输出 `reply`。
- 闭合探针 `review-2/closure-probe/`：仓库源码生成真实报告并经 `viewStartup` 投影（run2 绑定 `cc27fb32`，其后 `5824968c` 只加测试；run1 为提交前工作区，历史保留）。五个场景：只读空库、可写空库、无文件（均异常退出）、P0 版本位翻转（异常退出）、`user_version = -1`（正常退出）。被阻止的三个场景核心库前后 SHA-256 一致、数据区没有新增文件；视图不再出现「上次未正常退出」与「上次正常退出，未执行」同屏。

**ub-mode 工具（`review-2/checks/`，隔离 worktree）：**

- crapper：`crapper-rust-059becf6.txt` 无效（llvm-cov 输出目录不存在，报告未写出，全按 0%），保留；`-2` 为有效重跑（覆盖率只跑 data_area／host／store），`startup.rs` 最高 `inspect`、`save_snapshot` 9.0。TS 在 `059becf6` 时 `versionStep`、`snapshotStep` 为 10.0（新增 case 所致）；`cc27fb32` 让失败之后的各步走 `default`（`NOT_REACHED`）并抽出 `knownVersion`，最高 `versionStep` 9.0，行为不变。
- dryer 0.8（`059becf6`，含测试文件与协议）：无候选。
- mutator（`--no-coverage --mutate-all --timeout-factor 3`）：TS 10/10 KILLED（含 `previousExit.kind === 'clean'`）。Rust `startup.rs` 21 个点 19 KILLED、2 存活：`:136` `objects > 0 → > 1` 是本轮分出的「有无需要保护的旧数据」判定边界，`5824968c` 补用例「版本 0 但有对象的库先快照再迁移」，手工施加同一变异后 `compare` KILLED；`:223` 为 `92cfd743` 的事务开始失败时报告的版本号（`from + 1 → from`），本轮未改，开始事务失败无法诚实触发，记录未处理。
- 手工变异（工具不变异返回值里的状态与核对字段）：Rust「空库丢核对」「版本失败退回 `Unreadable`」「版本失败丢核对」与上面的 `:136`，TS「版本失败后核对显示未进行」「版本一步落到 `default`」，`compare` 均 KILLED，基线与变异运行使用同一计划，源码运行后还原并核对哈希（`manual-mutants-*-cc27fb32/`）。

**检查：** 最终代码候选 `5824968c` 的 `pnpm check` PASS（`review-2/checks/pnpm-check-5824968c`）：Rust 170（宿主 154）、前端 37、Gateway 24、脚本 36，共 267。较 `3de03a83` 的 260 项，宿主新增 6 项、移除 1 项（原非数据库文件用例并入版本一步的表格用例），净增 5；前端新增 2 项；260 项结果属旧候选，不复用为本轮结论。`fdc0bbdc`、`059becf6`、`cc27fb32`、`5824968c` 提交时 hook 的 `pnpm check` 均 PASS；文档 `pnpm docs:check` PASS。

**剩余与未验证：**

- 修复后未重新实机运行桌面应用或截图；UI 结论来自视图测试与闭合探针。
- 「核对之后读取版本时发生瞬时 I/O 错误」仍无诚实触发方式；它与转换失败走同一出口，由负版本用例覆盖该出口，未单独注入。
- 对象计数查询失败（`sqlite_schema` 不可读）在异常退出后通常先被 `quick_check` 报为 `Damaged`；正常退出时归入版本一步。两种情况都未单独测试。
- review-1 及更早已披露的事项不变：改名／目录同步未单独注入、OS 崩溃与断电未覆盖、旧 `durio.lock` 标记不再读取、快照恢复入口与清理不在本票。

## Review-3 收尾（2026-11-03）

本节只做记录与证据归档，没有产品修复，代码候选不变。实施者：Claude Code 本地会话（`implement`＋`ub-mode`）。起点 `176c206e`，工作区干净，父票 47 SHA-256 与 `30f281b1…8f564` 一致，未发现漂移。未推送、合并、发布或写 GitHub；未读真实数据区、凭证或 Keychain，未调用模型。

**材料：** review-3 汇总、两份独立报告、候选身份与审计原样复制在 [deliveries/48-upgrade-snapshot/review-3](../deliveries/48-upgrade-snapshot/README.md#review-3-材料)。`SOURCE-SHA256.txt` 记录三个源目录的路径及全部 15 个文件的 SHA-256；复制件逐字节一致，没有缺失材料。

**1. 代码复审结论（review-3，范围 `b277a814`→`176c206e`）：** Standards 0 项。Spec：A（空库丢核对）与 B（版本读取／解释失败丢核对）已闭合，需求遗漏 0、错误实现 0，没有剩余产品缺陷或 P0–P2 阻塞。代码候选仍为 `5824968c`。唯一发现是 P3 范围问题 SPEC48-R3-SCOPE-01：`059becf6` 超出 review-2 限定的 A／B 两条分支。

**2. 范围接受：** 用户于 2026-11-03 明确选择「保留 059becf6，明确接受这项额外文案修正」（`059becf6e61692518a6d3b420ab5af4b2723e108`）。SPEC48-R3-SCOPE-01 因此已获用户接受。评审报告中的 P3 原结论保持原样，接受只在本节及上方「相邻改动」段后的追加说明中记录。这是事后接受，不表示实施 review-2 修复时的原授权已经包含该分支。接受范围只是「无核心库文件＋异常退出」时完整性核对说明的修正；它不是整票验收，也不授权关闭、合并或发布。

**3. 验收状态：** 本票仍为 `State: open`，等待整票用户验收；未关闭、未发布、未合并。

**复用的证据（非本轮运行）：** 最终代码 `5824968c` 的 `pnpm check` 267 项 PASS（`review-2/checks/pnpm-check-5824968c`），review-3 核对其 76 个输入哈希及产物哈希均匹配；review-3 独立 Standards／Spec 报告。本轮没有重跑 `pnpm check`、crapper／dryer／mutator、探针或原生桌面流程，没有为纯记录工作制造 RED 或新增测试，只运行 `pnpm docs:check` 与差异检查（`apps/`、`crates/`、`packages/`、依赖与构建配置相对 `176c206e` 无变化）。

**仍保留的限制（接受文案修正不等于接受或消除这些限制）：**

- 没有新的原生桌面观察；UI 结论来自视图测试与真实报告投影。
- 瞬时 I/O、`sqlite_schema` 独立失败、改名／目录同步注入、OS 崩溃与断电均未覆盖。
- 更早轮次的历史证据缺口不变（首次 hook 失败无原始输出、被覆盖／删除的中间度量输出、无效运行等），本轮不追认；`startup.rs:223` 的旧存活变异仍为已披露限制。

## Closeout record（2026-11-03，本地接受与关闭）

**授权与候选：** 用户先明确接受保留 `059becf6`，随后在 `c82c121b` 收尾核对通过、无新增待修复项的结论后要求「进行收尾」。据此按既有本地收尾约定接受本票并设为 `closed／completed`、清除负责人。接受绑定完整候选 `c82c121b6ffccec787840fe3b8a22961dab0f89c`，产品代码为 `5824968c5779a53f463d4c25239fa986547067fc`。沿用本地提交授权；本轮只更新本地记录和归档，不修改产品、测试、依赖或构建配置，不推送、合并、发布或写 GitHub。

**复审与验收依据：** 五项验收按上方 Delivery record 与历轮 Review fixes 的证据映射接受：迁移前快照、新旧数据区区分、P0 身份及已知事实保留、失败阻止与准确进度、较新 schema 拒绝和进程强杀后重开。review-1 的 R1／R2 与图注问题、review-2 的 A／B 均已闭合；review-3 独立 Standards 0 项，Spec 无功能缺陷，唯一 P3 范围偏离已由用户明确接受。`176c206e → c82c121b` 的纯记录提交经协调者本地双轴核对，Standards／Spec 均 0 项；15 份原归档与源文件逐字节一致。核对报告与审计原样归档在 [closeout-review](../deliveries/48-upgrade-snapshot/closeout-review/REPORT.md)，来源及 SHA-256 见同目录清单。

**验证与保留项：** 复用代码 `5824968c` 的 `pnpm check` 267 项 PASS、76 个输入及原始产物哈希核对、已完成的独立复审与闭合探针。本轮仅检查文档、差异、链接和归档一致性，没有重新运行产品测试、质量工具、原生桌面或真实模型。旧原图、日志、评审及 RED／GREEN 保持原字节；归档 `source.diff` 的原有空白不为检查而清洗。没有新的原生桌面观察；瞬时 I/O、`sqlite_schema` 独立失败、改名／目录同步注入、OS 崩溃与断电、旧存活变异及更早证据缺口仍按前文事实保留。本次接受这些已披露边界下的本票交付，不把未验证项变成通过，不扩为完整恢复／备份产品或 P1 阶段验收。

**状态与后续：** 本地 `State: closed`、`Resolution: completed`、`Assignee: none`；`GitHub: none`、`GitHub last known: not-created`、`Sync: pending`。父票 47 原字节未变（SHA-256 `30f281b1bbdc715968c1c439879cf7b6e97aa7ef0daae547941f8da3a758f564`）。票 49 的独立 worktree 与票据不改、不合并；后续工作核对各自前置，不因本票关闭自动开工。远端恢复并获同步授权后发布完整历史与接受记录，再以 completed 关闭并回读，不把本地关闭写成 GitHub 已关闭。

## Comments

- 2026-11-03：用户确认 29 张纵向切片后，本票作为 47 的子票在本地发布；标题、范围与直接依赖沿用已确认方案。未认领、未实施、未提交、未推送或写 GitHub，父票 47 保持不变。
- 2026-11-03：Claude Code 本地会话认领并实施，实现与验证本地提交（最终代码候选 `900f8f2b`），交回独立复审与用户验收；未关闭本票，父票 47 未改，未推送、未写 GitHub。
- 2026-11-03：Claude Code 本地会话按独立复审 review-1 修复 R1（标记更新窗口）、R2（可写打开失败丢失进度）、R3（48-01 图注），当前代码候选 `3de03a83`，交回独立复审；未关闭本票，父票 47 未改，未推送、未写 GitHub。
- 2026-11-03：Claude Code 本地会话按独立复审 review-2 修复 R2 相邻分支的进度丢失（空库、版本读取／解释失败），更正 review-1 第 104 行判断，另以单独提交修正异常退出新数据区的核对说明；当前代码候选 `5824968c`，交回独立复审。未关闭本票，父票 47 未改，未推送、未写 GitHub。
- 2026-11-03：独立复审 review-3：A／B 已闭合、无剩余产品缺陷，Standards 0 项，Spec 唯一 P3 为 `059becf6` 超出原限定范围；用户同日明确接受保留 `059becf6`。Claude Code 本地会话归档 review-3 材料并追加 [Review-3 收尾](#review-3-收尾2026-11-03)，代码候选仍为 `5824968c`。本票仍 open，待整票用户验收；父票 47 未改，未推送、未写 GitHub。
- 2026-11-03：用户在 review-3 额外范围已接受、`c82c121b` 收尾记录核对通过后要求「进行收尾」；据此接受本票限定交付并本地关闭、清除负责人，代码仍为 `5824968c`。既有证据与未验证项保留，父票 47 不变，票 49 独立工作区不动；沿用本地提交授权，未推送、合并或写 GitHub。
