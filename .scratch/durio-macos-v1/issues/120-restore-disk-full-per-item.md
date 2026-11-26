# 120：恢复时磁盘满逐项报告

ID: 120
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

**What to build:** 恢复改动写到一半磁盘满了，用户看到按文件列出的结果：哪些已恢复、哪些失败、哪些未知，而不是「全部成功」。

**Blocked by:** None（可立即开始）。

## Acceptance criteria

- [ ] 恢复写入中途遇到 ENOSPC 时，已写完的项记为成功，写入失败的项记为失败，无法确定的项记为未知。
- [ ] 界面不显示全部成功。
- [ ] 不自动重放；之后再次发起恢复时按既有的恢复前检查处理，不覆盖之后的新内容。

## Scope and verification

不做恢复前的空间预检；低空间阈值阻止新写入批次留给数据生命周期规格。既有的「恢复中断」路径已能按项报告时，本票只补证据。

验证沿用[父规格的 Testing Decisions](114-p2-near-pass-rows.md#testing-decisions)：接缝 ①，在恢复的写入处注入 ENOSPC。优先用既有的故障注入方式；恢复的文件写入处没有可注入的位置时，只在恢复模块内部加最窄的一个，不改变对外接口。先例是「中断后按项读回未知」。`hdiutil` 小卷上的实跑由协调者在原生验收中完成。领域依据：[票 09](09-file-git-recovery.md#answer) `09:98,139`。本票通过只证明本切片，不自动宣告 P2「Git 能力与恢复」行通过。

## Comments

- 2026-11-26，实现（分支 `impl/120`，基于 `int/p2-near-pass-114` 的 `94616c447`）：**产品行为没有改动**。核实「既有中断路径是否已按项报告」：恢复写入是逐项进行的，每项先写进同目录临时文件，再改名替换。写入失败时，`settle_outcome` 按此刻的磁盘判定该项：仍是恢复前的版本记为未动（「写入失败，磁盘未变：…」），既不是恢复前也不是基线的版本记为未知。整次的状态由存储层按项汇总为 `Partial`／`NothingRestored`。所以 ENOSPC 已经按项报告，本票只加了注入点和证据。恢复模块原先没有可以注入 errno 的位置（`before_write`／`after_write` 两个探针只能改磁盘，不能让系统调用失败），按规格只在 `restore.rs` 内部加了一个 `#[cfg(test)]` 接缝：`WriteStep`（`restore.rs:57`）、线程局部的 `WRITE_FAULT`、`injected_fault`（`:72`），接入两处：`prepare_file` 写入内容之前（`:959`，此时临时文件已建立），以及 `publish` 删掉旧目录之后、改名到目标名之前（`:902`）。正式构建不含这些代码，对外接口不变。
  - 测试：新增 `restore::tests::a_disk_full_restore_reports_each_item_and_is_not_replayed`（`restore/tests.rs:1441`）。批次里有三项：a.txt、b.txt 改了内容，c 由文件换成了空目录。用既有的 `before_write` 探针按路径设定 ENOSPC：b.txt 在暂存这一步失败，c 在发布这一步失败。结果是 `Partial`；a.txt 已恢复，b.txt 未动且原因写明 `No space left on device`，c 为未知。磁盘上 a=a1、b=b2、c 不存在，没有残留 `.durio-restore-*` 临时文件，记录只有 1 条（不重放）。之后关闭注入，用户把 b.txt 写成 `user b3`，再对 b.txt 单文件恢复：状态为 `Held`，b.txt 冲突，内容仍是 `user b3`，a.txt 不变，记录 2 条。
  - 验收条：①新实现的只有测试与接缝，按项报告的产品行为原本就有。②只补证据：登记既有的 `restoreView.test.ts:150` `a partial restore never reads as a whole-batch restore and lists every real outcome`（部分恢复不含「全部」，逐项列出未动与未知），本票没有改前端。③只补证据，由新用例的后半段证明：没有重放；再次恢复走既有的恢复前检查（`confirmed_version` 判 `ChangedSince`），不覆盖之后的新内容。中断时未记下结局的项读回为未知，这条仍由既有的 `an_interrupted_restore_reads_back_as_interrupted_with_unknown_items`（`:1404`）证明。
  - 证据 `.scratch/checks/120/`：RED `red/`（接缝已定义、尚未接入调用点：三项都报告已恢复，`left: Restored, right: Partial`，TEST_FAILED，确认注入确实打到了写入处）。GREEN 依次是 `green/`、`green-2/`（第二次恢复改为只针对 b.txt 单文件）、`green-3/`（第二次恢复前关闭注入；最终版本）。
  - 变异（基线 `green-3/`，`final3-mutant-*-report.json`，全部 KILLED，源码已按备份还原并核对一致）：m1 写入失败的项改报为已恢复；m2 `is_untouched` 恒为真，c 被报成未动；m3 暂存失败后不清理临时文件，触发残留断言；m4 去掉 `confirmed_version` 的「之后有改动」核对，b.txt 被覆盖，状态为 `Restored`≠`Held`。早期记录：`mutant-*`、`final-mutant-*` 以 `green/`、`green-2/` 为基线。其中 `compare-m2-…-report.json` 判 INVALID，原因是诊断串选错，同一份变异记录用 `compare-m2b` 重比为 KILLED。`final-mutant-m4` 虽然判 KILLED，杀死它的却是第二次恢复时仍然生效的注入，不是恢复前检查，因此改出了 `green-3`。
  - 度量：crapper（`metrics/crapper-rs.txt`，覆盖取自 `cargo llvm-cov` 只跑 `restore::` 用例，`metrics/lcov.info`，产品源码与 green-3 相同）：`publish` CC 10、93.3%、CRAP 10.0；`stage` 9.0；`apply_write` 9.0；`settle_outcome` 6.1；`prepare_file` 5.0；`is_untouched` 5.0；`injected_fault` 3.0；`put` 3.0。`publish`、`prepare_file` 各多出的 1 点 CC 来自测试构建里的 `?`。
  - 备注：①协议里没有「失败」这一结局，「写入失败」沿用既有的 `Untouched`，原因写在 detail 里，界面显示为「未动：写入失败，磁盘未变：No space left on device (os error 28)」。要在界面上单独显示「失败」需要改协议与前端，超出本票，未做。②遇到 ENOSPC 后，后面的项照常尝试写入（每项各自失败或成功），不在第一次 ENOSPC 时停下。这是既有行为，本票没有改。③核心库与 Workspace 在同一卷上时，磁盘满还会让记下结局失败：恢复会返回错误，记录读回为中断，未记下结局的项为未知（既有中断路径）。本票只在 Workspace 写入处注入，没有覆盖核心库也写满的组合。
  - 合并：`git merge int/p2-near-pass-114`（`a32fe358a`）无冲突，合并提交 `9a81ba9d4`。合并后本票用例重跑 PASS（`green-merged/`），完整 `pnpm check` exit 0（Rust 1300 通过／0 失败／26 ignored，日志 `merged/pnpm-check.log`）；本票产品提交 `725c98022` 已通过提交 hook 的 `pnpm check`。
  - 未验证：`hdiutil` 小卷上的实跑与原生界面由协调者另做。真实 ENOSPC 可能出在别的系统调用上（如 `openat` 建立临时文件、`fchmod`、`set_modified`），没有逐一注入，按代码阅读它们走同一条判定路径。未推送、未写 GitHub；State、Status、验收框未改。
- 2026-11-26，合并（merger）：`git merge --no-ff impl/120` 并入 `int/p2-near-pass-114`，并入的 impl/120 HEAD 为 `33d1b6bd2`（产品提交 `725c98022`，实现者回并集成分支的合并提交 `9a81ba9d4`），合并提交 `145c803d3`，无冲突（impl/120 已含集成分支当时的 HEAD `a32fe358a`）。检查：复用，未重跑。依据：合并结果整棵树与 impl/120 HEAD 完全相同（`git diff --quiet HEAD impl/120`），`9a81ba9d4` 到 `33d1b6bd2` 之间只改 `.scratch/`；实现者在 `9a81ba9d4` 上跑的完整 `pnpm check` 日志 `.scratch/checks/120/merged/pnpm-check.log` 走完了 `&&` 链的最后一段 `cargo test --workspace`，Rust 1300 通过／0 失败／26 ignored，即 exit 0。State、Status、验收框未改。已删除 worktree `.claude/worktrees/impl-120`，分支 `impl/120` 保留。
- 2026-11-26，评审修复（durio-fix-114，分支 `impl/114-review-fix`，起点 `int/p2-near-pass-114` 的 `e09759a49`；评审报告 `~/Durio-artifacts/p2-114-int/review/code-review.md`）：
  - D2（`4cdcb99bf`，2026-11-26 用户裁定）：协议 `RestoreItemOutcome` 新增 `Failed { detail }`（Rust 协议源定义，`pnpm protocol:gen` 生成 TS）。写入失败而磁盘仍是恢复前的版本（ENOSPC、只读目录）记为 `Failed`，detail 为「磁盘仍是恢复前的版本：…」；恢复面板显示「失败：…」。「同批有冲突，整批暂缓」仍是 `Untouched`，`Unknown` 不变；整体状态的推导不变（`Failed` 不算已恢复）。旧记录里写入失败的 `Untouched` 不迁移。用例 `a_disk_full_restore_reports_each_item_and_is_not_replayed`、`a_failure_part_way_reports_each_item_as_it_really_ended` 与 TS `a partial restore never reads as a whole-batch restore …` 改为期望「失败」。证据 `.scratch/checks/114-review-fix/D2/red-rust`、`red-ts`（TEST_FAILED：仍为 Untouched／文案缺失）、`green-rust`、`green-ts`。
  - 度量见 `.scratch/checks/114-review-fix/metrics/README.md`。未推送、未写 GitHub；State、Status、验收框未改。
- 2026-11-26，协调者：已并入 `int/p2-near-pass-114`，评审修复也已并入。State 记为「已实现，待用户接受」。原生验收没有做：会话里没有界面驱动，用户裁定记为未验证。待确认的现状与评审裁定汇总在[规格 114 的 Comments](114-p2-near-pass-rows.md#comments)。未推送、未写 GitHub。
- 2026-11-26 用户回复「接受」：接受本票；原生验收未验证照原样保留。`main` 从 `1cd08564e` 以 `git merge --ff-only` 快进到 `int/p2-near-pass-114` 的 `ee52a74dc`，[合入回读](../deliveries/114-p2-near-pass/main-merge.json)；场景索引见 [SCENARIOS](../deliveries/114-p2-near-pass/SCENARIOS.md)。未推送、未写 GitHub。
- 2026-11-27，原生验收（2026-11-26 补做）：C-2 通过。24 MB APFS 小卷上，Workspace 在卷上、核心库不在；写满后整批拒绝显示「部分恢复（1 / 5 项已恢复）」，a～d.bin 各自「失败：…No space left on device (os error 28)」，e.txt「已恢复」，与磁盘一致；40 秒内没有自动重放；腾出空间、外部改 c.bin 后再恢复先「有冲突，整批暂缓」，「只恢复无冲突项」后 a、b、d.bin 回到基线，c.bin 保留新内容。这次没有构造出「未知」项，第 1 条只验证了成功与失败；用户 2026-11-27 裁定记为限制，「未知」由自动测试覆盖。已恢复的 e.txt 再次恢复时算作冲突，记为现状。记录见[规格 114 原生验收](../deliveries/114-p2-near-pass/native-20261126/README.md)，证据 `/Users/nineofour/Durio-artifacts/native-113-114/114b/`（`ax/c2-*`、`shots/c2-*`、`c2-*-sha256.txt`）。未推送、未写 GitHub。
