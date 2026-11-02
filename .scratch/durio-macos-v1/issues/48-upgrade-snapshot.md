# 48：升级数据前自动快照

ID: 48
Type: task
Status: ready-for-agent
State: open（实现与 review-1 修复已本地提交，待独立复审与用户验收；未关闭）
Assignee: Claude Code 本地会话（2026-11-03 起实施，同日完成 review-1 修复；分支 codex/p1-48-upgrade-snapshot，基线 a2672fa7）
Blocked by: none
Parent: 47
Stage: P1
GitHub: none
GitHub last known: not-created
Implementation commits: 1f54500f（票外：证据工具误判修复）, 92cfd743, 15e0f6a4, 0ed428cc, 6b29e14c, 900f8f2b（首轮代码候选）；review-1 修复 645bf36b（评审归档）, 4a412656, 8142ee9f, abdb7001, 3de03a83（当前代码候选）；记录另行提交
Sync: pending（本地认领实施；恢复后按真实映射同步正文、父子及阻塞关系与实施记录）
Updated: 2026-11-03（review-1 修复完成，待独立复审与用户验收）

父规格：[47：P1 创建并运行](47-p1-create-and-run.md)。沿用其已确认范围、领域契约、验证规则与授权边界；编号为本地编号。

**What to build:** 启动时保护旧数据库、保留 P0 历史；迁移失败或 schema 过新时显示可诊断状态。

**Blocked by:** None（无前置；具备后续认领条件，本次不启动实施）。

## Acceptance criteria

- [ ] 打开既有 P0 数据区时，在首次前向迁移前生成可核对的自动快照；新建数据区与已有数据区走各自正确路径，用户能看到升级结果和快照依据。
- [ ] 迁移后原有 Project、Workspace、Session、Run、工具和 Trace 的身份、关联与已知事实保持；旧记录没有的新字段保留缺失，不补造授权、审批或验证结论。
- [ ] 快照失败、数据库损坏或迁移中断时不带着不确定的新状态继续启动执行；可见诊断说明实际完成到哪一步，保留原库和失败材料。
- [ ] 旧构建遇到较新 schema 明确拒绝写入；异常退出标记与完整性核对可回读，恢复流程不得复活已经失效的权限事实。
- [ ] 用 P0 数据夹具验证成功升级、必要写入失败、强杀后重新打开及较新 schema 拒绝；仅证明进程崩溃边界，不宣称断电不丢。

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

## Comments

- 2026-11-03：用户确认 29 张纵向切片后，本票作为 47 的子票在本地发布；标题、范围与直接依赖沿用已确认方案。未认领、未实施、未提交、未推送或写 GitHub，父票 47 保持不变。
- 2026-11-03：Claude Code 本地会话认领并实施，实现与验证本地提交（最终代码候选 `900f8f2b`），交回独立复审与用户验收；未关闭本票，父票 47 未改，未推送、未写 GitHub。
- 2026-11-03：Claude Code 本地会话按独立复审 review-1 修复 R1（标记更新窗口）、R2（可写打开失败丢失进度）、R3（48-01 图注），当前代码候选 `3de03a83`，交回独立复审；未关闭本票，父票 47 未改，未推送、未写 GitHub。
