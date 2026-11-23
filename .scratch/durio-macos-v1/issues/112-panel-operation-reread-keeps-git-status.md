# 112：面板 Git 操作之后的重读保留已显示的 Git 状态

ID: 112
Type: task
Status: ready-for-agent
State: closed
Resolution: completed（2026-11-24 用户接受）
Assignee: none
Blocked by: none
Parent: 86
Stage: P2
GitHub: none
GitHub last known: not-created
Sync: pending（2026-11-24 用户接受、本地 closed／completed 并合入 main；远端恢复并获授权后创建真实映射、同步实现／验收／关闭并回读）
Updated: 2026-11-24（用户接受，本地合入 main）

父规格：[86：P2 Git](86-p2-git-operations.md)。沿用其范围、领域契约、测试接缝与授权边界；编号为本地编号。本票承接[票 108](108-panel-sections-vanish-after-config-change.md) 实现记录备注②与 108、109 原生界面验收的新观察 1，不影响 87–109 的接受与 P2「Git 操作面」行的结果。

**现象：** 面板 Git 操作结束后（操作因工具链未登记而「未启动」时也一样），提交历史回到第一页，已点开的提交详情与 diff 被清掉，分支选择器里已输入的新分支名被重置。例：翻出 65 行历史并点开一个提交后暂存一个文件，列表回到 50 行、详情消失。

**原因：** 面板操作之后的刷新（`gitPanelView.ts` 的 `publishRecord` → 端口 `refresh` → `gitTreeView.ts` 的 `refresh`）先清空已显示的 Git 状态，分支、提交历史与操作记录随之卸载再挂载。票 108 只让文件事件与 Run 变化触发的重读保留状态，这个入口当时不在范围内。

**来源：** [108、109 原生验收记录](../deliveries/p2-followups-108-109/native-20261123/README.md)「新观察」第 1 条与 R-7；证据在 `/Users/nineofour/Durio-artifacts/p2-followups-108-109/native-20261123-recheck/`：`ax/r7-*.tsv`。

## Acceptance criteria

- [x] 面板 Git 操作结束后的 Git 状态重读期间，改动分组、CommitBox、分支、提交历史与操作记录不消失，也不显示「正在读取 Git 状态…」；新状态（含读取失败）到达后替换。操作没有执行（被拒、「未启动」）时同样。（自动化覆盖；2026-11-23 原生验收通过，快照都落在重读完成之后，重读进行中的那一段没有采到）
- [x] 操作没有改变提交历史时（暂存、取消暂存、被拒或未启动的操作），提交历史已加载的后续页、已点开的详情与 diff 保留，分支选择器里已输入的新分支名不丢；操作改变了历史或分支时（提交、切换分支），按票 108 的规则换成新的第一页。（流程层自动化覆盖；2026-11-23 原生验收通过）
- [x] 不回退：操作结束到新状态到达之间，不能基于旧状态再发起一次面板操作。现状下这段时间各行与控件不显示，所以不会发生；保留状态之后要继续成立。（自动化覆盖；原生未验证，时间窗采不到）
- [x] 不回退：操作结果文字仍显示在发起操作的控件处（票 103／104），最迟在新状态到达时出现；读取失败时不显示旧状态（票 103／106）；换掉工作区文件的操作之后仍按磁盘核对打开的缓冲。（自动化覆盖；2026-11-23 原生验收通过）
- [x] 手动「刷新」按钮与切换 Workspace 的行为不变，仍先清空。（自动化覆盖；2026-11-23 原生验收了手动刷新，切换 Workspace 原生未验）

## 裁定（2026-11-23）

用户 2026-11-23 回复「都按建议，继续」，批准协调者的建议：面板操作之后的刷新与文件事件同样处理，读取期间保留当前 Git 状态；手动「刷新」按钮保持现状。协调者提交建议时已标明这一条超出票 108 原来的范围、可以不做。本票批准开票并开始实施。

第三条验收是协调者开票时加的不回退条目，不在提交给用户的建议原文里：保留状态会让旧的行与控件在操作结束后多显示一小段时间，这一条要求这段时间里不能据此再发起操作。做法由实现者决定。

已知的相邻行为，本票不改：`gitPanelNotice` 在 HEAD 与结果记录的位置不同时不显示结果文字，所以保留状态之后，切换分支的结果文字要等新状态到达才出现。[票 110](110-panel-result-outlives-its-repository-state.md) 的三种情形不在本票内。

## Scope and verification

按 [docs/agents/testing.md](../../../docs/agents/testing.md)：行为变化先取得有效 RED，再做最小实现；复用既有用例与真实入口夹具。只改本票描述的现象，不顺手调整相邻行为。

## Comments

- 2026-11-23：按用户「都按建议，继续」新建并批准实施。未认领；未推送、未写 GitHub。
- 2026-11-23，实现（分支 `impl/112`，修复提交 `89fc66b98`，基于 `69e4a2f57`）：面板 Git 操作之后的重读保留已显示的 Git 状态，重读期间操作控件保持禁用。
  - 做法：`apps/desktop/src/gitTreeView.ts` 的 `followGitTree` 新增入口 `panelChanged: () => requestGit(s, true)`，与 `reread`／`runChanged`／`fileEvent` 同样保留（哪些触发保留仍只在 `followGitTree` 一处）；`GitPanelControls.tsx` 的 `useGitPanel` 把面板端口的 `refresh` 接到 `git.panelChanged`。手动「刷新」按钮（`App.tsx:334` → `control.git.refresh`）与 `attach` 不变，仍先清空。不回退（第三条）：`gitPanelView.ts` 的 `publishRecord` 呈现结果文字时 `working` 保持 `true`，新拆出的 `rereadAfterOperation` 在 `port.refresh()` 完成后、且面板 `revision` 未变时才以 `{ ...s.state, working: false }` 放开；其间 `attach`／`cancel`／新的操作改变了 `revision` 就不再改动面板，旧重读不会结束新 Workspace 的操作。`submitPanel`／`askPanel` 本就在 `working` 时拒绝，所以操作结束到新状态到达之间不能再发起面板操作。换掉工作区文件时仍在重读之后按磁盘核对缓冲（`moved`）。`gitPanelNotice` 未改：切换分支的结果文字在新状态到达后出现在 BranchPicker 处。
  - 测试：`gitTreeView.test.ts` 新增「a reread after a panel Git operation keeps the CommitBox, branches, history and operation log while it is in flight (ticket 112)」（复用票 108 的 `keepsSectionsWhileRereading`）、「a failed reread after a panel Git operation shows the failure, not the previous status (ticket 112)」「the manual refresh button and switching Workspace still clear the shown status first (ticket 112)」。`gitPanelView.test.ts` 新增按 FilesPanel／useGitPanel 接线组合 `followGitPanel` 与 `followGitTree` 的四条：「after a panel operation the rows stay, and no operation starts until the reread shows the new status (ticket 112)」（完成、未启动、Git 退出码 1 三种结局：重读期间状态保留、`working` 为真、暂存控件禁用、第二次请求不执行；新状态到达后替换、放开、结果文字仍在 `changes` 处）、「a switch result appears at the branch control once the reread shows the new branch, and buffers are rechecked after it (ticket 112)」「a failed reread after a panel operation hides the previous status and its result (ticket 112)」「a reread that ends after switching Workspace leaves the new Workspace’s operation running (ticket 112)」。既有断言未改动。
  - 证据 `.scratch/checks/112/`：RED `keep-red/`（两条 keep 用例 TEST_FAILED，断言 `the shown status stays while the panel rereads`、`the panel keeps the shown status while it rereads`；取 RED 时 `panelChanged` 已以不保留的 `requestGit(s)` 存在，与改前的 `refresh` 等价）；`working-red/`（只做保留之后重跑同一计划：gitTreeView 用例已通过，组合用例失败于 `the controls stay disabled while the shown status predates the operation`，即第三条的有效 RED）。其余五条修前首跑即通过，记为回归证据 `regression-before-fix/`。GREEN `green/`（拆函数前）、`green-final/`（最终源码）。
  - 变异：`mutation-run.sh` 七个手工变异，对最终源码 `final-*` 7／7 KILLED（`compare-final-*-report.json`）：m1 面板重读不保留、m3 结果呈现时 `working: false`、m4 重读后不放开、m6 放开时丢掉结果文字，均由「after a panel operation the rows stay…」杀死；m2 手动刷新改为保留由「the manual refresh button…」杀死；m5 去掉 `revision` 核对由「a reread that ends after switching Workspace…」杀死；m7 先核对缓冲再重读由「a switch result appears…」杀死。无前缀的 `m1`…`m7` 与 `compare-m*` 是拆函数前源码上的同一组，7／7 KILLED，保留。mutator（`metrics/mutator.txt`，`gitPanelView.ts` 281、297 行）3／3 KILLED；`panelChanged` 是对象字面量里的箭头函数，mutator 找不到变异点，由 m1 覆盖。无存活、无等价、无未判定。
  - 度量：crapper（`metrics/crapper-final.txt`）`publishRecord` CC 9、CRAP 9.0，`rereadAfterOperation` 2.0，`followGitTree` 2.0，均覆盖 100%；`useGitPanel` CRAP 2.0（无渲染层测试）。初版把放开写在 `publishRecord` 内，CC 10、CRAP 10.0（`metrics/crapper-before-split.txt`），因此拆出 `rereadAfterOperation`。提交 hook 的完整 `pnpm check` exit 0：desktop Node 573、gateway 48、fixtures 145，Rust 合计 1269 通过／0 失败／26 ignored（主 crate 1137／0／22），日志 `commit-89fc66b98/pre-commit-pnpm-check.log`（sha256 `5bdb3663e3217a8248de9cccf465247a0bbd527e67143f1e15085c71b0de3910`）。
  - 备注：①重读期间 `working` 为真，CommitBox 原因行显示「Git 操作正在进行」、分支行与创建保持禁用，时长为 75 ms 合并窗口加宿主读取。②相邻未改：操作「未启动」后重读期间若工具链核对（`TOOLCHAIN_CHECKED` 或回到窗口）报告可执行，`toolchainPanel` 以 `initialGitPanelState` 重置面板，`working` 在新状态到达前变回假；此时操作未执行，显示的状态仍与仓库一致。
  - 未验证：`GitPanelControls.tsx` 的接线（端口 `refresh` 接 `panelChanged`）与分支、提交历史在 React 层不再卸载、已输入的新分支名与已点开的详情保留，无渲染层自动测试，靠阅读核对（流程层由 `historyWorkspaces`／`changesPresentation` 判定与票 108 的 `branchFlow`／`historyFlow` 覆盖）。没有启动应用、没有原生界面验收。未推送、未写 GitHub；State、Status、验收框未改。
- 2026-11-23：协调者核对实现。产品改动三处（`gitTreeView.ts` 新增 `panelChanged`，`GitPanelControls.tsx` 把端口 `refresh` 接到它，`gitPanelView.ts` 的 `publishRecord` 让 `working` 持续到重读完成并拆出 `rereadAfterOperation`），与实现记录一致；从提交 hook 日志重新计数：exit 0 由实现者记录，Rust 1269 通过／0 失败／26 ignored，desktop 573、gateway 48、fixtures 145，日志 sha256 `5bdb3663e3217a8248de9cccf465247a0bbd527e67143f1e15085c71b0de3910`；7 个 `compare-final-*-report.json` 都是 KILLED。本票只有一个实现分支，没有另建集成分支，候选就是 `impl/112`。State 记为已实现，待用户接受；未推送、未写 GitHub。
- 2026-11-23：在 `impl/112`（`9a7e8ef42`）的开发构建上做了原生界面验收，记录见[原生验收记录](../deliveries/p2-followups-112/native-20261123/README.md)。N-1…N-6、N-8 通过：暂存、取消暂存、未启动的操作之后 65 行历史、详情、diff、新分支名与提交信息都保留；提交后顶端出现新提交并回到第一页；切换分支后历史与状态头换成新分支，结果文字在分支选择器处；手动刷新仍清空。N-7（重读完成前不能再发起操作）未验证，时间窗采不到，只有自动测试覆盖。所有快照都在点击调用返回之后采，证明的是重读完成后的稳态，重读进行中的那一段没有采到。新观察 6 条未修。
- 2026-11-24 用户裁定（用户回复「都按推荐，继续」；以下是协调者的推荐，经此批准）：原生验收的新观察 1（index 读取失败再恢复后更早的结果文字又出现）不单独处理，它是[票 110](110-panel-result-outlives-its-repository-state.md) 已记录的第 2 种情形；新观察 2（手动刷新之后上一次操作的结果文字仍在）并入票 110 的范围，票 110 仍不启动；新观察 3（结果文字原样带出 git 的输出）不做，是既有呈现。本票按现有范围接受。

## Acceptance and main integration record（2026-11-24）

用户于 2026-11-24 回复「都按推荐，继续」，批准协调者的推荐：接受本票，并授权本地合入 `main`。`main` 从 `69e4a2f57826eec33df6d44203745a63f7d42d35` 以 `git merge --ff-only` 快进到 `impl/112` 的 `0ea09fe6ef5236cbdf6e198435a4e8c03dc3f359`，无冲突。产品文件与通过提交 hook 完整 `pnpm check` 的 `89fc66b98` 相同，复用该次检查，[合入回读](../deliveries/p2-followups-112/main-merge.json)。原生界面验收见 [native-20261123](../deliveries/p2-followups-112/native-20261123/README.md)，其中未验证的条目（N-7）与限制照原样保留。未推送、未写 GitHub。
