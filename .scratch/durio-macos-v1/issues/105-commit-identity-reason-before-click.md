# 105：缺作者身份时 CommitBox 在提交前就给出原因

ID: 105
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

处理顺序：第 5／9。协调者推荐的处理顺序，用户 2026-11-18 回复「9 条都开票，按你推荐排优先级」批准。编号即顺序。

**现象：** 仓库配置里 `user.name` 为空时，CommitBox 提交前没有不可用原因，按钮可点；点击后才显示「Git 操作未启动：缺少提交者身份（user.name）；请在账户 Git 配置（~/.gitconfig）或仓库配置中设置后重试，未提交」并留一条记录。其它由仓库状态决定的原因已经随状态下发（`GitRepository.commitUnavailable`），身份预检（`git_read::commit_identity`）不在其中。账户层缺身份在原生环境里构造不出来，这条观察来自仓库层的空值。

**来源：** [P2 Git 原生验收记录](../deliveries/86-p2-git/native-20261118/README.md)的观察；证据在 `/Users/nineofour/Durio-artifacts/p2-git-86/native-20261118/`：part2 场景 6c 探索项（`ax/s6c-03-empty-name.tsv`、`s6c-01…`、`s6c-03…`）。

## Acceptance criteria

- [x] 缺姓名或邮箱时，CommitBox 在点击前显示缺少哪一项和去哪里设置，提交按钮不可用。
- [x] 点击前的原因与派发前预检取自同一处判定，随仓库状态下发（CODING_STANDARDS「一个决定只放一处」）。
- [x] 请求仍到达宿主时（界面状态过期），宿主照旧在派发前拒绝并留「未启动」记录（票 96、票 102）。
- [x] 有身份时行为不变；账户层缺身份有一条经真实接缝的自动用例覆盖提交前的呈现。

## 裁定（2026-11-18）

用户 2026-11-18 回复「待裁定的都按你推荐，不开始实施」，按协调者建议裁定：缺姓名或邮箱时，CommitBox 在点击前就显示缺哪一项和去哪里设置，提交按钮不可用。协调者原建议里「取消那条未启动记录」与票 102 的裁定（缺身份留「未启动」记录）相抵触，这里以票 102 为准：宿主的派发前预检和记录保留，按钮不可用后正常使用中不会再触发它，只在状态过期的请求到达宿主时出现。

裁定前的问题与选项：票 41 写「缺失时拒绝并给指引」，现行为在点击后满足它；提前提示是否值得做由用户定。P-4 裁定保留了缺身份留「未启动」记录这一点：提前禁用按钮后这条记录不会再产生，需要一并裁定。协调者建议提前提示，并取消那条记录。

## Scope and verification

按 [docs/agents/testing.md](../../../docs/agents/testing.md)：行为变化先取得有效 RED，再做最小实现；复用既有用例与真实入口夹具。只改本票描述的现象，不顺手调整相邻行为。

## Comments

- 2026-11-18：按用户「9 条都开票」新建。未认领、未实施；未推送、未写 GitHub。
- 2026-11-18：用户裁定待裁定项按协调者建议；其中「取消未启动记录」一项因与票 102 的裁定相抵触而不采纳，见本票裁定一节。Status 改为 `ready-for-agent`；按用户指示不开始实施。
- 2026-11-19：实现分支 `impl/105`，HEAD `4682232b5`（已含集成分支 `f73c2fbf5`）。修复提交 `9f07741dc`（缺身份随状态在点击前下发）、`6239f6bcd`（窗口聚焦时重读 Git 状态）、`4682232b5`（重读期间保留当前状态），证据提交 `ae7eb6f82`、`a5ab34cbc`。证据在 `.scratch/checks/105/`：`red`、`focus-red`、`keep-red`（TEST_FAILED）→ `green`、`focus-green`、`keep-green`（PASS），合入集成分支后 `green-after-merge`（PASS）与 `merge/pnpm-check.log`；变异比较 `compare-*-report.json`（6 个变异均 KILLED）；`m1-no-status-fold-invalid-pre-commit-baseline` 是 INVALID 留痕，不作为结论；CRAP 见 `crapper.txt`。四条验收均由自动化覆盖满足。
- 2026-11-19 备注：①身份判定只在 `git_read::commit_identity` 一处（叠加账户 `~/.gitconfig`／XDG 与仓库配置）；状态经 `GitPanel::tree_status` 把原因下发到 `commitUnavailable`，派发预检经 `git_panel.rs::recorded_refusal` 复用，「未启动」记录原文不变。②协调者要求的两处补修：`~/.gitconfig` 不在文件监听范围，改为窗口聚焦时重读 Git 状态（`followWindowFocus` → `followGitTree.reread`），重读期间保留当前状态不闪，读取失败仍显示失败；文件事件刷新未动（属票 108 范围）。③`FilesPanel.tsx` 的 React 接线行无自动化覆盖。④原生界面未验，可复用原生验收 part2 场景 6c 的仓库层空 `user.name` 构造。
- 2026-11-19：merger 以 `--no-ff` 并入 `int/p2-followups-101-107`（合并 `535c52202`，无冲突）。经 `scripts/agent-checks/heavy.sh pnpm check` 运行合入检查，exit 0：Rust 1267 通过／0 失败／26 ignored，Node 746 通过／0 失败（desktop 553、gateway 48、fixtures 145）；日志 `.scratch/checks/105/integration/pnpm-check.log`。State 记为已实现，待用户接受；未推送、未写 GitHub。
- 2026-11-19：评审修复并入 `int/p2-followups-101-107`（合并 `b46761e13`，`impl/review-fix` HEAD `ea46d284d`，评审清单 `.scratch/checks/review-fix/review-findings.md`，证据与度量 `.scratch/checks/review-fix/`（汇总 `metrics/README.md`）；合入 `pnpm check` exit 0（Rust 1269／0 失败／26 ignored，Node 748））。T3 `67943453b`：`hand_over` 统一决定缺作者身份时登记「未启动」，行为不变（手工变异 `m-env-identity` KILLED）。State 不变；未推送、未写 GitHub。
- 2026-11-20：在集成分支 `38e9bc2b8` 的开发构建上做了原生界面验收（`durio-desktop` sha256 `18e02790…da03b`，证据 `/Users/nineofour/Durio-artifacts/p2-followups-101-107/native-20261120/`，清单 `evidence-sha256.txt` 的 sha256 为 `a3f6abe7…f492df84e`），记录见[原生验收记录](../deliveries/p2-followups-101-107/native-20261120/README.md)。B 段结果：条目 1 通过（仓库层空 user.name、user.email 各一次，点击前显示原因、按钮置灰）；条目 2 通过（尽力采样，AX 间隔约 0.2～0.5 秒；仓库配置改动不切窗口也会经文件事件刷新）；条目 3 未验证（不改 `~/.gitconfig`，由自动用例覆盖）；条目 4 通过（提交 9f041bd、合并提交 5c233a2）。State 不变；未推送、未写 GitHub。
- 2026-11-20 更正（文档漂移，原生验收 B 段发现，见[原生验收记录](../deliveries/p2-followups-101-107/native-20261120/README.md)）：本票 2026-11-19 的 Comment 写判定在 `git_panel.rs::recorded_refusal`。评审修复 T3（`67943453b`）后该函数已不存在；集成分支 `38e9bc2b8` 上判定在 `apps/desktop/src-tauri/src/git_panel.rs` 的 `Environment::hand_over`（约第 457 行）：`Environment::Unmet`（隔离自检未通过、项目工具链未登记或不一致，由 `GitPanel::environment` 依次核对）直接记未启动，`Met` 时经 `identity_refusal`（调用 `git_read::commit_identity`）判缺作者身份。规则与行为不变，旧 Comment 保留原文。未推送、未写 GitHub。

## Acceptance and main integration record（2026-11-23）

用户于 2026-11-23 回复「都按推荐」，批准协调者的推荐：接受本票，并授权本地合入 `main`。`main` 从 `78b5fb917e3a69853e0510477376ecf65f39498b` 以 `git merge --ff-only` 快进到 `int/p2-followups-101-107` 的 `462964546a96ad9e5ecc8af605b93d373b07d375`，无冲突。产品树与通过完整 `pnpm check` 的合并 `b46761e13` 相同，复用该次检查，[合入回读](../deliveries/p2-followups-101-107/main-merge.json)。原生界面验收见 [native-20261120](../deliveries/p2-followups-101-107/native-20261120/README.md)，其中未验证的条目与限制照原样保留。未推送、未写 GitHub。
