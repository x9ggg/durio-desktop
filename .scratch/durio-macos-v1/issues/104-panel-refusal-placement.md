# 104：面板拒绝原因显示在对应控件处，前提满足后不再保留

ID: 104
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

处理顺序：第 4／9。协调者推荐的处理顺序，用户 2026-11-18 回复「9 条都开票，按你推荐排优先级」批准。编号即顺序。

**现象：** 不属于提交的拒绝原因也显示在 CommitBox「提交已暂存改动」按钮下方：分支创建被拒（「分支名「…」不合法」「分支「…」已存在」）、工具链未登记都在那里，而发起操作的 BranchPicker 或文件行附近没有提示。工具链未登记的提示在登记成功后仍留在原处，直到下一次操作结果替换它。

**来源：** [P2 Git 原生验收记录](../deliveries/86-p2-git/native-20261118/README.md)的观察；证据在 `/Users/nineofour/Durio-artifacts/p2-git-86/native-20261118/`：part2 补点 B 与 7a（`ax/b-03-after-stage.tsv`、`ax/s7a-03-invalid-name.tsv`、`ax/s7a-06-existing-name.tsv`）。

## Acceptance criteria

- [x] 分支创建、切换、跟踪被拒的原因显示在 BranchPicker 处。
- [x] 暂存、取消暂存、放弃、标记已解决被拒的原因显示在改动列表处。
- [x] 工具链登记成功后，「项目工具链未登记…」不再显示。
- [x] 提交被拒的原因仍在 CommitBox，既有用例不回退。

## Scope and verification

按 [docs/agents/testing.md](../../../docs/agents/testing.md)：行为变化先取得有效 RED，再做最小实现；复用既有用例与真实入口夹具。只改本票描述的现象，不顺手调整相邻行为。

## Comments

- 2026-11-18：按用户「9 条都开票」新建。未认领、未实施；未推送、未写 GitHub。
- 2026-11-19：实现分支 `impl/104`，HEAD `2ea1de4fe`（已含集成分支 `a6c6e9182`）。修复提交 `ea9e76e04`（面板结果显示在发起它的控件处）、`6a7de5dd2`（工具链登记后不再显示工具链拒绝），测试补充 `ebe3630f6`。改动在 `gitPanelView.ts`／`gitPanelView.test.ts`、`GitBranchPicker.tsx`、`GitChangesPanel.tsx`、`GitPanelControls.tsx`、`ReviewPanel.tsx`。证据在 `.scratch/checks/104-*`：`104-place-red`、`104-toolchain-red`（TEST_FAILED）→ `104-place-green`、`104-place-green-2`、`104-toolchain-green`（PASS），合入集成分支后 `104-place-green-merged`、`104-toolchain-green-merged`（PASS）；`104-toolchain-red-no-method` 不是有效 RED，未作为 RED 证据。度量与变异汇总见 `.scratch/checks/104-metrics/README.md`。四条验收均由自动化覆盖满足。
- 2026-11-19 备注：①落点按动作划分（`PLACE` 表），成功／失败结果文字也随之移到 BranchPicker 或改动列表；commit／init／continue／abort 仍在 CommitBox 下。②从文件树右键菜单（GitFileMenu）暂存时结果显示在改动列表，若当前在「本会话批次改动」标签则暂时看不到。③工具链不可执行期间所有派发前被拒的结果都标记 `untilToolchain`，工具链可执行后一并清除（如无工具链时非法分支名的拒绝也会在登记后消失），前端不匹配宿主原文。④`publishPanel` CRAP 11.1，留到评审修复阶段。⑤原生界面未验。
- 2026-11-19：merger 以 `--no-ff` 并入 `int/p2-followups-101-107`（合并 `b2374b540`，无冲突）。经 `scripts/agent-checks/heavy.sh pnpm check` 运行合入检查，exit 0：Rust 1266 通过／0 失败／26 ignored，Node 744 通过／0 失败（desktop 551、gateway 48、fixtures 145）；日志 `.scratch/checks/104/merge/pnpm-check.log`。State 记为已实现，待用户接受；未推送、未写 GitHub。
- 2026-11-19：评审修复并入 `int/p2-followups-101-107`（合并 `b46761e13`，`impl/review-fix` HEAD `ea46d284d`，评审清单 `.scratch/checks/review-fix/review-findings.md`，证据与度量 `.scratch/checks/review-fix/`（汇总 `metrics/README.md`）；合入 `pnpm check` exit 0（Rust 1269／0 失败／26 ignored，Node 748））。S1 `da76d96d8`：工具链状态未知（首读未返回或读取失败）按不可执行处理，派发前拒绝照样标 `untilToolchain`，读取失败把状态置为不可执行；RED `s1-red` → GREEN `s1-green`。S4 `cacf7b3a4`：窗口聚焦只在 `useGitPanel` 一处监听，同时重读 Git 状态与工具链，`FilesPanel` 不再监听聚焦；React 接线行仍无自动化覆盖。T4 `151239a70`：已执行记录分支拆为 `publishRecord`，`publishPanel` CRAP 11.1 → 3，备注④了结。T3 的 `Environment` 枚举也涉及本票，见票 102。T2 未修：要以宿主分类判定工具链拒绝，需新增错误类型并给 NotStarted 加分类字段，属协议改动，且会推翻备注③已接受的取舍（工具链不可执行期间派发前拒绝一并清除、前端不匹配宿主原文），维持现状。State 不变；未推送、未写 GitHub。
- 2026-11-20：在集成分支 `38e9bc2b8` 的开发构建上做了原生界面验收（`durio-desktop` sha256 `18e02790…da03b`，证据 `/Users/nineofour/Durio-artifacts/p2-followups-101-107/native-20261120/`，清单 `evidence-sha256.txt` 的 sha256 为 `a3f6abe7…f492df84e`），记录见[原生验收记录](../deliveries/p2-followups-101-107/native-20261120/README.md)。B 段结果：四条均通过。切换、跟踪被拒原因显示在 BranchPicker 处；取消暂存、放弃、标记已解决被拒（外部 `index.lock`）原因显示在改动列表处；工具链登记后提示消失，切走窗口再回来也不出现；hook 拒绝仍在 CommitBox 下。备注③的「登记后一并清除」未单独构造。State 不变；未推送、未写 GitHub。
- 2026-11-23 用户裁定（用户回复「都按推荐」；以下是协调者的推荐，经此批准）：评审项 T2 维持现状，不改协议；备注③的取舍（工具链不可执行期间派发前拒绝的结果在登记后一并清除、前端不匹配宿主原文）继续有效。

## Acceptance and main integration record（2026-11-23）

用户于 2026-11-23 回复「都按推荐」，批准协调者的推荐：接受本票，并授权本地合入 `main`。`main` 从 `78b5fb917e3a69853e0510477376ecf65f39498b` 以 `git merge --ff-only` 快进到 `int/p2-followups-101-107` 的 `462964546a96ad9e5ecc8af605b93d373b07d375`，无冲突。产品树与通过完整 `pnpm check` 的合并 `b46761e13` 相同，复用该次检查，[合入回读](../deliveries/p2-followups-101-107/main-merge.json)。原生界面验收见 [native-20261120](../deliveries/p2-followups-101-107/native-20261120/README.md)，其中未验证的条目与限制照原样保留。未推送、未写 GitHub。
