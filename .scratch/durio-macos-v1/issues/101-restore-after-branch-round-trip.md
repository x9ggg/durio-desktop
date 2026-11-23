# 101：切换分支再切回后，内容与批次结果相同的文件可以恢复，原因文字如实

ID: 101
Type: task
Status: ready-for-agent
State: closed
Resolution: completed（2026-11-23 用户接受）
Assignee: none
Blocked by: none
Parent: 86
Stage: P2
GitHub: none
GitHub last known: not-created
Sync: pending（2026-11-23 用户接受、本地 closed／completed 并合入 main；远端恢复并获授权后创建真实映射、同步实现／验收／关闭并回读）
Updated: 2026-11-23（用户接受，本地合入 main）

父规格：[86：P2 Git](86-p2-git-operations.md)。沿用其范围、领域契约、测试接缝与授权边界；编号为本地编号。本票是 P2 Git 原生界面验收后的跟进票，不影响 87–100 的接受与 P2「Git 操作面」行的结果。

处理顺序：第 1／9。协调者推荐的处理顺序，用户 2026-11-18 回复「9 条都开票，按你推荐排优先级」批准。编号即顺序。

**现象：** 批次捕获后切到另一分支再切回，文件内容与批次结果相同，整批拒绝（恢复）仍「整批暂缓」，原因写「冲突：结果未确认：读取失败：路径上的对象已被替换」。读取其实成功了；被拒是因为 `git checkout` 换了文件对象，`apps/desktop/src-tauri/src/restore.rs` 的 `confirmed_version` 在内容版本一致但对象身份不同时返回 `unconfirmed("路径上的对象已被替换")`。效果是切过分支的文件都恢复不了，用户看到的原因又指向一次没有发生的读取失败。

**来源：** [P2 Git 原生验收记录](../deliveries/86-p2-git/native-20261118/README.md)的观察；证据在 `/Users/nineofour/Durio-artifacts/p2-git-86/native-20261118/`：part3b 场景 9 第 3 步第一次尝试（`ax/s9-3d-restored.tsv`、`s9-3d-disk.txt`、`shots/s9-3c-precheck-main.png`）。

## Acceptance criteria

- [ ] 普通文件的内容版本与批次结果一致、只有对象身份不同（例如切换分支再切回）时，恢复照常执行，并说明该路径上的对象在批次之后被替换过。（部分满足：修改类改动满足，原生观察场景 9 的 `durio-marker.txt` 属此类；内容相同、身份不同的新建文件或重命名文件仍暂缓，原因已改为 Replaced，待用户裁定，见 Comments；2026-11-20 原生验收通过（修改类，`durio-marker.txt`））
- [x] 符号链接、目录等非普通文件在对象身份不同时仍暂缓；原因如实写对象被替换，不出现「读取失败」。（自动化覆盖；2026-11-20 原生验收通过）
- [x] 内容版本与批次结果不一致的文件仍按冲突暂缓，既有恢复用例不回退。（自动化覆盖；2026-11-20 原生验收通过）
- [x] 批次没有保存对象身份的历史记录，行为不变。（自动化覆盖；2026-11-20 原生验收通过，旧批次在隔离 core.db 中模拟构造）

## 裁定（2026-11-18）

用户 2026-11-18 回复「待裁定的都按你推荐，不开始实施」，按协调者建议裁定：内容版本与批次结果一致、只是对象身份不同的**普通文件**允许恢复，对象身份不同只作为说明显示；符号链接、目录及其它对象类型，以及内容不一致的文件，保持现有的暂缓。原因文字一并改正。

裁定前的问题与选项：对象身份校验是 P1 的既有规则。票 91 写「文件版本与批次结果版本不符时…按冲突处理；HEAD 不同本身不构成拒绝理由」，没有说内容相同而对象被 checkout 替换时怎么办。两条路：A 内容版本一致即可恢复，对象身份只作提示；B 保持暂缓，只改原因文字并给「仍然恢复」的确认。协调者建议 A 仅限普通文件且内容哈希一致的情形，其余保持现状。

## Scope and verification

按 [docs/agents/testing.md](../../../docs/agents/testing.md)：行为变化先取得有效 RED，再做最小实现；复用既有用例与真实入口夹具。只改本票描述的现象，不顺手调整相邻行为。

## Comments

- 2026-11-18：按用户「9 条都开票」新建。未认领、未实施；未推送、未写 GitHub。
- 2026-11-18：用户裁定待裁定项按协调者建议。Status 改为 `ready-for-agent`；按用户指示不开始实施。
- 2026-11-19：实现分支 `impl/101`，HEAD `a88212888`（已含集成分支 `be4b95054`）。修复提交 `ebf31f06b`（内容相同、对象被分支往返替换的文件可以恢复），测试补充 `dc665bb39`，证据提交 `b302c66b7`。改动在 `restore.rs`、`restore/tests.rs`、`restore/tests/provenance.rs`、`store/restore.rs`、`crates/protocol/src/app.rs`、`packages/protocol/src/index.ts`、`restoreView.ts`／`restoreView.test.ts`。证据在 `.scratch/checks/101/`：`red-1`、`red-2`、`red-ts`（TEST_FAILED）→ `green-rust-2`、`green-ts`（PASS），合入集成分支后 `green-rust-merged`、`green-ts-merged-2`（PASS）；`green-rust` 为 RUNNER_ERROR，未作为通过证据。变异 `cmp-file-only-dropped`、`cmp-overwrites-always`、`cmp-replaced-false`、`cmp-settle-false`、`cmp-ts-replaced-conflict`、`cmp-ts-replaced-note` 六份报告均 KILLED。验收 2、3、4 满足；验收 1 对修改类改动满足（原生观察场景 9 的 `durio-marker.txt` 属此类）。
- 2026-11-19 备注：①**待用户裁定**：内容相同、身份不同的新建文件或重命名文件仍暂缓（原因已改为 Replaced）。恢复这类文件要删除或移走另一个对象，既有用例 `workspace_boundary_restore_does_not_remove_equal_replacement_objects` 与 `workspace_boundary_restore_rechecks_equal_content_at_the_write_boundary` 明确禁止；协调者保持暂缓。②相邻问题未修：恢复写入失败但磁盘未变时，`is_untouched` 仍按批次结果身份比对，被替换过的文件记为「未知」而非「未动」，超出本票。③协议：`Restored` 新增 `replaced: bool`（serde default），新增 `RestoreConflict::Replaced`。④`run_manager::tests::turns::conflict_resolution_is_an_ordinary_reviewable_run_and_rejection_restores_the_markers` 在实现期间失败过一次、单独重跑通过，疑似不稳定用例；本次合入检查中该用例通过。⑤原生界面未验。
- 2026-11-19：merger 以 `--no-ff` 并入 `int/p2-followups-101-107`（合并 `3640db7d1`，无冲突）。经 `scripts/agent-checks/heavy.sh pnpm check` 运行合入检查，exit 0：Rust 1266 通过／0 失败／26 ignored，Node 742 通过／0 失败（desktop 549、gateway 48、fixtures 145）；日志 `.scratch/checks/101/merge/pnpm-check.log`。State 记为已实现，待用户接受；未推送、未写 GitHub。
- 2026-11-20：在集成分支 `38e9bc2b8` 的开发构建上做了原生界面验收（`durio-desktop` sha256 `18e02790…da03b`，证据 `/Users/nineofour/Durio-artifacts/p2-followups-101-107/native-20261120/`，清单 `evidence-sha256.txt` 的 sha256 为 `a3f6abe7…f492df84e`），记录见[原生验收记录](../deliveries/p2-followups-101-107/native-20261120/README.md)。A 段结果：条目 1 通过（修改类改动：`durio-marker.txt` 经分支往返、inode 改变后恢复，显示「已恢复（该路径上的对象在批次之后被替换过，内容仍是批次结果）」）；条目 2、3 通过；条目 4 通过（模拟构造：在隔离 core.db 里把 `checkpoint_entry.object_identity` 置为 SQL NULL，显示「结果未确认：读取失败：历史批次没有保存此对象的身份」）。内容相同、身份不同的新建／重命名文件未构造，仍待用户裁定。新观察：同会话两个批次都标「Change Batch #1」，属票 109。State 不变；未推送、未写 GitHub。
- 2026-11-23 用户裁定（用户回复「都按推荐」；以下是协调者的推荐，经此批准）：备注①维持现状。内容相同、身份不同的新建文件或重命名文件继续暂缓，原因显示为 Replaced；恢复这类文件要删除或移走另一个对象，既有用例明确禁止。备注②的相邻问题未裁定、未修。

## Acceptance and main integration record（2026-11-23）

用户于 2026-11-23 回复「都按推荐」，批准协调者的推荐：接受本票，并授权本地合入 `main`。`main` 从 `78b5fb917e3a69853e0510477376ecf65f39498b` 以 `git merge --ff-only` 快进到 `int/p2-followups-101-107` 的 `462964546a96ad9e5ecc8af605b93d373b07d375`，无冲突。产品树与通过完整 `pnpm check` 的合并 `b46761e13` 相同，复用该次检查，[合入回读](../deliveries/p2-followups-101-107/main-merge.json)。原生界面验收见 [native-20261120](../deliveries/p2-followups-101-107/native-20261120/README.md)，其中未验证的条目与限制照原样保留。未推送、未写 GitHub。
