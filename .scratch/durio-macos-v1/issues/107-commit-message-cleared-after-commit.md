# 107：提交成功后清空提交信息框

ID: 107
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

处理顺序：第 7／9。协调者推荐的处理顺序，用户 2026-11-18 回复「9 条都开票，按你推荐排优先级」批准。编号即顺序。

**现象：** 面板提交成功后，上一条提交信息仍留在 CommitBox 的输入框里。

**来源：** [P2 Git 原生验收记录](../deliveries/86-p2-git/native-20261118/README.md)的观察；证据在 `/Users/nineofour/Durio-artifacts/p2-git-86/native-20261118/`：part2 场景 4（`ax/s4-02-after-commit.tsv`）。

## Acceptance criteria

- [x] 提交成功后输入框清空；合并进行中时的预填信息仍按 git 准备的内容出现。（自动化覆盖；2026-11-20 原生验收通过）
- [x] 提交失败或未启动时保留用户已填的信息。（自动化覆盖；2026-11-20 原生验收：失败时通过，刷新期间编辑只验证到失败之后的时段；未启动未验证，属预期：105 已禁用按钮）

## Scope and verification

按 [docs/agents/testing.md](../../../docs/agents/testing.md)：行为变化先取得有效 RED，再做最小实现；复用既有用例与真实入口夹具。只改本票描述的现象，不顺手调整相邻行为。

## Comments

- 2026-11-18：按用户「9 条都开票」新建。未认领、未实施；未推送、未写 GitHub。
- 2026-11-18：实现分支 `impl/107`，HEAD `4649c5363`。CommitBox 仅在提交以 exit 0 结束时把信息重置为未动过（合并进行中仍预填 git 准备的信息）；失败、未启动、结局未确认与请求被拒均保留已填信息。证据 `.scratch/checks/107/`：RED `red/`（新用例 TEST_FAILED）、GREEN `green/`、`green-2/`；`messageAfterCommit` 变异 10／10 杀死，`requestPanel`／`submitPanel` 改动行 2／2 杀死；实现者 `pnpm check` 通过。
- 2026-11-18：实现者备注。①提交成功但随后刷新 Git 状态出错时，信息框会保留已填信息；未处理，待裁定。②两条验收只有自动化覆盖，原生界面未验证。
- 2026-11-18：merger 以 `--no-ff` 并入 `int/p2-followups-101-107`（合并 `8f410bc4b`，无冲突，合并树与 `4649c5363` 相同）。经 `scripts/agent-checks/heavy.sh pnpm check` 运行合入检查，exit 0：Rust 1262 通过／0 失败／26 ignored，Node 145 通过／0 失败；日志 `.scratch/checks/107/merge/pnpm-check.log`。State 记为已实现，待用户接受；未推送、未写 GitHub。
- 2026-11-19：评审修复并入 `int/p2-followups-101-107`（合并 `b46761e13`，`impl/review-fix` HEAD `ea46d284d`，评审清单 `.scratch/checks/review-fix/review-findings.md`，证据与度量 `.scratch/checks/review-fix/`（汇总 `metrics/README.md`）；合入 `pnpm check` exit 0（Rust 1269／0 失败／26 ignored，Node 748））。S3 `5d6cb20d3`：提交结束后经状态 setter 的当前值更新信息框，成功清空，失败／未启动保留当前输入，不再用点击时捕获的旧值覆盖；RED `s3-red` → GREEN `s3-green`。T1 `2764a6eb2`：`gitPanelSucceeded` 成为唯一成功判定（git exit 0 即生效，进程收集未确认只影响结局文字），`finishedText` 与 `messageAfterCommit` 共用；exit 0 且收集未确认时清空信息框。State 不变；未推送、未写 GitHub。
- 2026-11-20：在集成分支 `38e9bc2b8` 的开发构建上做了原生界面验收（`durio-desktop` sha256 `18e02790…da03b`，证据 `/Users/nineofour/Durio-artifacts/p2-followups-101-107/native-20261120/`，清单 `evidence-sha256.txt` 的 sha256 为 `a3f6abe7…f492df84e`），记录见[原生验收记录](../deliveries/p2-followups-101-107/native-20261120/README.md)。B 段结果：提交成功清空与合并预填「Merge branch 'other'」通过；pre-commit hook 失败时保留已填信息通过；刷新期间编辑（S3）只验证到失败之后的时段，提交进行中输入框禁用（「Git 操作正在进行」），运行中键入的内容根本没进入输入框；未启动时保留未验证，属预期：105 已禁用按钮。State 不变；未推送、未写 GitHub。

## Acceptance and main integration record（2026-11-23）

用户于 2026-11-23 回复「都按推荐」，批准协调者的推荐：接受本票，并授权本地合入 `main`。`main` 从 `78b5fb917e3a69853e0510477376ecf65f39498b` 以 `git merge --ff-only` 快进到 `int/p2-followups-101-107` 的 `462964546a96ad9e5ecc8af605b93d373b07d375`，无冲突。产品树与通过完整 `pnpm check` 的合并 `b46761e13` 相同，复用该次检查，[合入回读](../deliveries/p2-followups-101-107/main-merge.json)。原生界面验收见 [native-20261120](../deliveries/p2-followups-101-107/native-20261120/README.md)，其中未验证的条目与限制照原样保留。未推送、未写 GitHub。
