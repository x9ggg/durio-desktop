# 116：快照恢复后停用保存的审批规则

ID: 116
Type: task
Status: ready-for-agent
State: closed
Resolution: completed（2026-11-26 用户接受）
Assignee: none
Blocked by: 115
Parent: 114
Stage: P2
GitHub: none
GitHub last known: not-created
Sync: pending（2026-11-26 用户接受、本地 closed／completed 并合入 main；2026-11-26～27 原生验收补做，2026-11-27 记录；远端恢复并获授权后创建真实映射、同步实现／评审修复／关闭／原生验收并回读）
Updated: 2026-11-27（原生验收补做记录）

父规格：[114：P2 近通过行收尾](114-p2-near-pass-rows.md)。沿用其已确认范围、领域契约、测试接缝与授权边界；编号为本地编号。

**What to build:** 做过快照恢复后，快照里保存的审批规则一律先停用，由用户在审批规则列表里逐条重新启用，快照之后撤销过的权限不会悄悄恢复生效。

**Blocked by:** [115](115-snapshot-restore-entry.md)。

## Acceptance criteria

- [ ] 快照恢复的确认框写明：恢复后保存的审批规则会停用。
- [ ] 快照恢复后，在启动流程完成迁移、进入主界面之前，恢复出的库里所有 Workspace 的保存规则停用，不删除。
- [ ] 停用恰好发生一次：之后的重启不再停用用户重新启用的规则；停用中途退出后再启动，规则仍全部停用。
- [ ] 快照早于停用状态出现的 schema 版本时，迁移完成后其中的规则同样停用。
- [ ] 停用的规则不参与审批匹配：原本由它放行的操作重新需要审批。
- [ ] 审批规则列表把这些规则显示为「快照恢复后已停用」，提供逐条「重新启用」；重新启用后规则恢复生效。
- [ ] 停用与重新启用都使规则集版本前进，与既有的删除规则走同一生效路径。

## Scope and verification

不做账本重放；模型服务配置等其余记录按快照原样恢复。停用状态以核心库前向迁移新增；待处理标记放在核心库之外的数据区里，停用与清除标记在同一事务里完成。

验证沿用[父规格的 Testing Decisions](114-p2-near-pass-rows.md#testing-decisions)：接缝 ①（启动流程与审批匹配）与 ③（审批规则列表）；核心库迁移沿用「从旧版本升级后数据仍在」的测试方式。领域依据：[票 19](19-storage.md#answer)「撤销不随恢复回退」、[票 57](57-scoped-approvals.md)、[票 59](59-revoke-and-stop-tree.md)。本票通过只证明本切片，不自动宣告 P2「迁移」行通过。

## Comments

- 2026-11-26，实现（durio-impl-116，分支 `impl/116`，起点 `int/p2-near-pass-114` 的 `a32fe358a`，交回前合并该分支最新 tip）：
  - 核实的事实：保存规则在 `workspace_rule`（删除只记 `removed_at`），规则集版本在 `workspace_rule_set`；审批匹配只有两处读规则：`RunManager::effective`（Run）与 `workspace_execution::rules`（终端、Git 面板），都经 `CoreStore::workspace_rules`。票 115 的快照恢复只在 `snapshot_restore::restore` 里替换核心库，经 `BlockedStartup::restore_snapshot` 调用；恢复后由 `request_restart` 重新走启动流程，迁移在 `CoreStore::open` 里完成。
  - 实现：迁移新增一条 `ALTER TABLE workspace_rule ADD COLUMN disabled TEXT CHECK (disabled IN ('snapshotRestore'))`，值即原因，NULL 为启用，旧规则保持启用。`store/approvals.rs`：`workspace_rules` 只返回生效（未停用）的规则，两处匹配不用改；新增 `listed_workspace_rules`（列表用，含停用的）、`disable_rules_after_snapshot_restore`（一个事务：受影响 Workspace 的规则集版本加一，再把仍在的启用规则标为停用，不删除）、`enable_workspace_rule`（与 `remove_workspace_rule` 同形：带条件更新加版本加一，同一事务）。待处理标记是数据区根目录的 `snapshot-restore-rules-pending`（内容为快照名）：`restore` 通过版本检查后、移走核心库之前写下并落盘，任一步失败时删掉。启动流程只加一处：`host.rs::start_in_account` 在核心库打开（含迁移）之后、Gateway 等启动之前调用 `snapshot_restore::disable_rules_after_restore`：标记在就停用，提交之后删标记并同步目录；停用失败时启动返回错误，不进入主界面，标记保留。`RunManager::enable_workspace_rule` 与 `main.rs` 命令 `enable_workspace_rule`。协议 `WorkspaceRuleView.disabled: Option<RuleDisabled>`、新枚举 `RuleDisabled::SnapshotRestore`（`pnpm protocol:gen`）。前端：`confirmSnapshotRestore` 加一行「恢复后保存的审批规则会停用，需要在审批规则列表里逐条重新启用……」；`rulesView` 把停用的规则显示为「#id … · 快照恢复后已停用」并带 `reEnable`；`RunsPanel.tsx` 的 `RulesList` 为它显示「重新启用」按钮，答复后的列表以宿主为准。
  - 测试：`host::tests::a_snapshot_restore_disables_every_saved_rule_once_and_a_re_enabled_rule_stays_enabled`（接缝 ①：核心库为停用状态出现之前的版本，两个 Workspace 各有规则、其中一条已删除；真实升级留下快照 → 新 schema 被拒 → 快照恢复 → 启动时 `Upgraded{from: 旧版本}`，全部停用且仍在，删除的仍不在，版本各加一；重新启用 #1 版本再加一；再次启动 #1 仍启用、其余仍停用）、`host::tests::a_start_that_stops_while_disabling_leaves_every_rule_disabled_after_the_next_start`（触发器让停用进行到第二个 Workspace 时失败：这次启动返回错误；去掉触发器后的下一次启动全部停用、版本各只加一）、`run_manager::tests::approvals::a_rule_disabled_after_a_snapshot_restore_asks_again_until_it_is_re_enabled`（真实 Gateway／Pi／监督器：保存规则 → 停用 → 同一越界写入重新请求审批，`rule_version` 为 2，拒绝后文件未写；重新启用 → 版本 3，下一次 Run 不再请求审批，授权来源是该规则 v3）。TS：`snapshotRestoreView.test.ts`「票 116: the confirmation says …」、`approvalView.test.ts`「票 116: a rule disabled after a snapshot restore says so and offers re-enabling it, and only it」；`rulesView` 既有用例的数据补了 `disabled: null`。三个把当前库退回旧版本再升级的既有夹具（`store.rs::revert_user_process_recovery_for_test`、`store/batches/tests.rs` 的 `upgrading_old_checkpoints_…`）按先例补了 `ALTER TABLE workspace_rule DROP COLUMN disabled`，否则重放本票迁移时报 `duplicate column name`（第一次提交 hook 发现，`store::recovery` 的那条经同一 revert 函数修好）。
  - 证据 `.scratch/checks/116/`（计划为 `plan-*.json`）：`red-host-invalid-fixture` 是第一次 RED，夹具插入规则时撞上外键，不算有效 RED，保留；修正夹具（合成数据关闭外键，不建来源审批）后 `red-host` 两条 TEST_FAILED，命中预期行为（规则未停用、版本未变；停用失败的启动没有被挡住）。`red-ts` 两条 TEST_FAILED（确认文案缺这一行；列表没有停用显示）。GREEN：`green-host`、`green-host-2`（加入 `main.rs` 命令之后的基线）、`green-ts`。匹配用例是在实现之后写的，第一次运行就通过（`green-matching`、`green-matching-2`），不算 RED，用下面的变异证明它有效。`green-restore` 是票 115 的「恢复中途失败」用例在本票改动下的基线。
  - 变异（手工施加，同参数运行，运行后还原；`compare-*.json`／`mutant-*-report.json`）6 个全部 KILLED（Rust 5、TS 1）：`match-filter`（`workspace_rules` 不排除停用的，匹配用例）、`disable-version`（停用不加版本）、`marker-on-failure`（先删标记再停用：中途失败后下一次启动规则全部启用）、`enable-version`（重新启用不加版本）、`marker-kept-on-failure`（恢复失败不删标记，票 115 的失败用例按数据区摘要发现）、`ts-reenable-all`（所有规则都给「重新启用」）。mutator 没有运行，变异点是手工选的。
  - 度量（`metrics/`）：覆盖由 `cargo llvm-cov` 只跑上面 4 条 Rust 用例得到（`llvm-cov.txt`）。crapper：`restore` 9.3、`start_in_account` 9.0、`rule_row` 8.0（第一次 16.5：停用原因的解析在行映射里，按 `action(r, at)` 的先例拆出 `disabled`，并信任 schema 的 CHECK）、存储层 `enable_workspace_rule` 6.0、`rules_where` 5.0、`RunManager::enable_workspace_rule` 4.0、`disable_rules_after_restore` 4.0、`disable_rules_after_snapshot_restore` 4.0、`RunManager::workspace_rules` 3.0、`disabled` 2.0、`listed_workspace_rules`／`workspace_rules` 1.0。TS 没有跑覆盖，只有圈复杂度：`rulesView` 5、`confirmSnapshotRestore` 4。dryer 对改动文件没有候选（`dryer.txt`）。
  - 备注（请协调者裁定）：①「停用与清除标记在同一事务里完成」：标记在核心库之外，跨文件与 SQLite 做不到真正的同一事务。现在的做法是停用在一个事务里提交之后才删标记；提交后、删除前退出时，下一次启动再停用一遍，结果仍是全部停用（这时用户还没进入主界面，不可能已经重新启用），版本不会因无变化而再加。②标记写在替换核心库之前，而不是 115 建议的「恢复成功后」：否则替换完成、写标记之前退出时，恢复出的规则会不经停用直接生效。代价是写标记之后、替换之前退出时，下一次启动停用的是原核心库的规则（偏保守）。③停用失败时启动返回错误（与其他准备失败一样进诊断），没有新增启动页。④停用的规则仍可以直接删除；列表上同时有「删除」和「重新启用」。⑤重新启用只扩大授权，没有经过撤权那条停止在途命令的路径（`revoke_rule`）；在途命令照旧按启动时的授权运行。
  - 未验证：没有启动应用，也没有做原生验收；「重新启用」按钮与确认框新的一行只经视图函数测试与阅读代码。终端、Git 面板经 `workspace_execution::rules` 的匹配与 Run 用同一个存储函数，没有单独的用例。未推送、未写 GitHub；State、Status、验收框未改。
- 2026-11-26，合并（merger，集成分支 `int/p2-near-pass-114`）：
  - 并入 `impl/116` 的 `cc5b7cc7c`（含 `80d6eff01`；该提交已先合入集成分支 `feefb271c`），合并提交 `ac252e492`（`merge(116): integrate impl/116 into int/p2-near-pass-114`），无冲突；`git diff ac252e492 impl/116` 为空。
  - 检查：经 `scripts/agent-checks/heavy.sh pnpm check` 重跑，exit 0（桌面 TS 595 通过 0 失败，Rust 23 组 `test result: ok`）。未复用实现者 hook 结果：impl-116 worktree 中没有 hook 日志可核对（未跟踪与忽略文件里均无），且 HEAD 是合并提交。日志 `~/Durio-artifacts/p2-114-int/116-merge-ac252e492-pnpm-check.log`。
- 2026-11-26，评审修复（durio-fix-114，分支 `impl/114-review-fix`，起点 `int/p2-near-pass-114` 的 `e09759a49`；评审报告 `~/Durio-artifacts/p2-114-int/review/code-review.md`）：
  - S3（`c7cac6f32`）：恢复失败只删除本次写下的待处理标记；调用前已存在、尚未被启动消费的标记保留。原来 `let _ = remove_file` 删不掉也不报，现在删不掉时原因里写明标记路径与错误（找不到文件不算）。用例 `a_failed_restore_keeps_the_pending_marker_an_earlier_restore_left`、`a_pending_marker_the_failed_restore_cannot_remove_is_named_in_the_reason`（数据区根目录在写下标记后变为只读）。证据 `.scratch/checks/114-review-fix/S3/red`（TEST_FAILED：标记被删；原因里没有标记）、`S3/green`；mutator 对 `!earlier_marker`、`!= NotFound` 均 KILLED。D5（标记先于替换写下）按裁定维持；复制挪到写标记之前，标记与移走之间没有新增步骤。
  - 度量见 `.scratch/checks/114-review-fix/metrics/README.md`。未推送、未写 GitHub；State、Status、验收框未改。
- 2026-11-26，协调者：已并入 `int/p2-near-pass-114`，评审修复也已并入。State 记为「已实现，待用户接受」。原生验收没有做：会话里没有界面驱动，用户裁定记为未验证。待确认的现状与评审裁定汇总在[规格 114 的 Comments](114-p2-near-pass-rows.md#comments)。未推送、未写 GitHub。
- 2026-11-26 用户回复「接受」：接受本票；原生验收未验证照原样保留。`main` 从 `1cd08564e` 以 `git merge --ff-only` 快进到 `int/p2-near-pass-114` 的 `ee52a74dc`，[合入回读](../deliveries/114-p2-near-pass/main-merge.json)；场景索引见 [SCENARIOS](../deliveries/114-p2-near-pass/SCENARIOS.md)。未推送、未写 GitHub。
- 2026-11-27，原生验收（2026-11-26 补做）：A-4 全部通过，A-3 补证第 4 条。确认框写明规则会停用；恢复后 #1、#3、#4 停用不删除，列表显示「快照恢复后已停用」与「重新启用」；停用的 #4 不放行越界写，重新需要审批；逐条重新启用后规则集 v3、同样的 Run 不经审批执行；重启后不再停用；从早于 `disabled` 列的 v44 快照恢复，迁移后规则同样停用。ws-a 的列表只用 `rules.sh` 核对。记录见[规格 114 原生验收](../deliveries/114-p2-near-pass/native-20261126/README.md)，证据 `/Users/nineofour/Durio-artifacts/native-113-114/114a/`（`rules-*.txt`、`ax/a4-*`、`shots/a4-*`）。未推送、未写 GitHub。
