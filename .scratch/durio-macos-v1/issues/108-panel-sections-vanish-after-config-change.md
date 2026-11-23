# 108：外部修改仓库配置后，面板的提交、分支、历史与操作记录不短暂消失

ID: 108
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

处理顺序：第 8／9。协调者推荐的处理顺序，用户 2026-11-18 回复「9 条都开票，按你推荐排优先级」批准。编号即顺序。

**现象：** 外部修改 `.git/config` 后有一次界面快照里，CommitBox、分支、提交历史、操作记录整块缺失，「改动」区下面直接是上一次的失败结果文字；几秒后恢复。只观察到一次，没有稳定复现步骤。

**来源：** [P2 Git 原生验收记录](../deliveries/86-p2-git/native-20261118/README.md)的观察；证据在 `/Users/nineofour/Durio-artifacts/p2-git-86/native-20261118/`：part2 场景 6b（`ax/s6b-04-pre.tsv` 对比 `ax/s6b-04b-panel.tsv`）。

## Acceptance criteria

- [x] 给出稳定的复现步骤，或说明它是一次状态刷新中的正常过渡。（见 Comments 的调查记录：文件事件触发刷新时先清空状态，自动测试层稳定复现）
- [x] 若是缺陷：状态刷新期间这些区块不消失，或显示加载中的说明。（自动化覆盖文件事件与 Run 变化；2026-11-23 原生验收通过，尽力采样；手动刷新与面板操作之后的刷新不在范围内，仍会先清空）

## 裁定（2026-11-23）

调查结论：这条现象在自动测试层可稳定复现，属于文件事件触发刷新时先清空已显示 Git 状态的现有行为（见下方 2026-11-23 调查记录：`requestGit` 先 `showGit(s, { workspaceId })`，等 75 ms 合并窗口与宿主读取后才再显示）。用户 2026-11-23 回复「都按推荐」，批准协调者的推荐按缺陷修：文件事件和 Run 变化触发的刷新在读取期间保留当前状态，沿用票 105 的 `keep` 机制；读取失败照旧用失败原因替换显示（票 103／106 不回退）。`refresh` 的其它调用方（手动刷新按钮、面板操作之后的刷新）不在本次范围。

用户同日回复「分支和历史的加载闪动也按你推荐处理」，批准协调者的推荐在本票内修（实现记录备注①所述的两处）：

1. **分支**：仓库状态或面板操作变化触发的重读，读取期间保留已显示的分支；新结果到达后替换；读取失败时显示失败原因，不保留旧的选择。切换 Workspace 时照旧清空；还没有任何内容时照旧显示「分支读取中…」。
2. **提交历史**：仓库状态变化触发的重读，读取期间保留已显示的内容（列表、已加载的后续页、已点开的详情与 diff），不显示把列表清空的加载态。新的第一页到达后：与当前显示的第一页相同（同样的提交 SHA 序列、同样的 `next`）时全部保留，后续页、详情、diff、分页游标都不动；不同时换成新的第一页，后续页、详情与 diff 清掉（票 94「HEAD 变了拒绝续页」的语义不回退）。读取失败时照旧清空并显示原因；还没有任何内容时照旧显示「正在读取提交历史…」；「刷新提交历史」按钮是显式刷新，行为不变。
3. `gitHistoryView.ts` 的 `more`／`select`／`diff` 及其 `busy` 语义不变；较早的读取不覆盖较新的结果（`revision` 机制）不回退。

## Scope and verification

按 [docs/agents/testing.md](../../../docs/agents/testing.md)：行为变化先取得有效 RED，再做最小实现；复用既有用例与真实入口夹具。只改本票描述的现象，不顺手调整相邻行为。

## Comments

- 2026-11-18：按用户「9 条都开票」新建。未认领、未实施；未推送、未写 GitHub。
- 2026-11-23：用户回复「都按推荐」，批准协调者的推荐：与票 109 一起派一次复现尝试；复现不出来就按「一次状态刷新中的过渡」记录并关闭。
- 2026-11-23，调查（只加测试，未改产品；分支 `impl/108`）：**结论倾向「一次状态刷新中的过渡」**，机制在自动测试层稳定复现，当前 `main` 仍然存在；观察到的那张 AX 快照与任何一次 React 渲染都对不上，判断为快照本身不一致（推断，原生界面未复现）。
  - 机制（`fd6ab757a` 与 `9605d411d` 相同）：工作区根目录递归监听覆盖仓库内 `.git/config`，任一文件事件经 `apps/desktop/src/FilesPanel.tsx:126` 调 `followGitTree` 的 `fileEvent`（当前 `gitTreeView.ts:114-115`），`requestGit` 先用 `showGit(s, { workspaceId })` 清掉已显示的状态（当前 `gitTreeView.ts:154`；`fd6ab757a` 为 `:144`），75 ms 合并窗口后（当前 `:165`，窗口内每个新事件重新计时）才发起读取，读取结果回来才再显示（`:174`）。状态为 `undefined` 期间：「改动」区标题行显示「正在读取 Git 状态…」（`gitChangesView.ts:131`），分组为空（`:85`），`gitReady` 为假（`:71`）；CommitBox 隐藏（`gitCommitView.ts:29`、`:44-47`）；分支、提交历史、操作记录不挂载（`ReviewPanel.tsx:228-239`、`gitHistoryView.ts:79-80`）；上一次结果文字由 `GitPanelBox`（`ReviewPanel.tsx:227`）照常显示。状态回来后分支、提交历史与操作记录重新挂载并各自重读，先短暂显示「分支读取中…」（`GitBranchPicker.tsx:70`、`gitBranchView.ts:5`）等加载文字。同一清除也发生在 `EVENT_RUN_CHANGED`（`FilesPanel.tsx:129`）和面板操作后的 `refresh`。
  - 101–107 的影响：`4682232b5` 给 `requestGit` 加了 `keep`，只有窗口聚焦的 `reread` 保留当前状态；提交说明明写「File-event refreshes are unchanged (ticket 108's scope)」。`6239f6bcd`、`cacf7b3a4` 只涉及聚焦监听。文件事件路径未变。
  - 与证据对照：`ax/s6b-04-pre.tsv`（22:00:31）里分组和标题 `main` 都在，缺的是 CommitBox、分支、历史、操作记录；同一次渲染里分组可见要求状态 ready，而 ready 时这四块必然渲染，所以代码给不出这个组合。快照中 `Verification` 标题的坐标仍是 y=1846，与完整面板的 `s6b-03`、`s6b-04b` 相同；如果这四块（约 1000 px）真的从布局中消失，它应当上移。`shots/s6b-04b-panel.png`（22:00:36）与 `shots/s6b-03-sign-failed.png`（22:00:16）字节相同（SHA-1 `a17230e9…`）。据此推断，这张 AX 快照是 WebKit 无障碍树在一次 DOM 更新中途的不一致视图，真实画面的过渡是上面那个「正在读取 Git 状态…」状态。验收记录里没有写明修改 `.git/config` 的时刻，所以这次快照与配置修改的先后无法核对。
  - 用户看到的现象：每次文件事件触发的刷新中，「改动」标题行变为「正在读取 Git 状态…」，下面的分组、CommitBox、分支、历史、操作记录同时消失，只留上一次结果文字。持续时间 = 75 ms 合并窗口（事件连发时顺延）+ 宿主 `git_tree_status` 读取时间（读取进行中又来事件，要等这次读完再排一轮）。之后分支、历史、操作记录还有一段各自的加载显示。2026-11-20 以 0.2～0.5 s 间隔采样没有采到，与这个时长相符。
  - 复现：`apps/desktop/src/gitTreeView.test.ts` 新用例「a .git/config file event hides the CommitBox, branches, history and operation log until the reread returns (ticket 108)」把 `.git/config` 文件事件喂给 `followGitTree`，再用 ReviewPanel 所用的 `changesPresentation`／`gitCommitView`／`historyWorkspaces` 断言：事件后立即进入上述状态，74 ms 时尚未读取，75 ms 开始读取，读取挂起期间保持该状态，结果回来后四块恢复。这是刻画当前行为的用例，当前代码与 `fd6ab757a` 首跑都通过：`.scratch/checks/108/transition-main/`、`.scratch/checks/108/transition-fd6ab757a/`（在 `fd6ab757a` 的 detached worktree 中运行，移植补丁见 `transition-fd6ab757a-ported-test.patch`）。
  - 如果要求刷新期间不闪：最小修法是让 `fileEvent`（以及 `refresh`）也走 `requestGit(s, true)`，失败读取照常替换（沿用票 105 的 `keep`）。另需确认分支、历史在 `revision` 变化时也不清空，这一点没有核对。未实施。
  - 未验证：没有启动应用、没有做原生复现，也没有证实 WebKit 无障碍树不一致的推断；React 接线（`ReviewPanel.tsx`）没有渲染层自动测试，靠阅读代码核对。未推送、未写 GitHub；Status、State、验收框未改。
- 2026-11-23，实现（分支 `impl/108`，修复提交 `1f3ce7512`，基于调查提交 `3b8851336`）：`apps/desktop/src/gitTreeView.ts` 的 `followGitTree` 里 `fileEvent` 改走 `requestGit(s, true)`；新增入口 `runChanged: () => requestGit(s, true)`，`apps/desktop/src/FilesPanel.tsx:129` 的 `EVENT_RUN_CHANGED` 改调 `control.git.runChanged()`。`refresh`（`App.tsx:334` → `ReviewPanel.tsx:166` 手动刷新按钮；`GitPanelControls.tsx:36` → `gitPanelView.ts:288` 面板操作之后）与 `attach`（切换 Workspace，首次读取显示「正在读取 Git 状态…」）行为不变，仍先清空；75 ms 合并窗口与读取在途时的排队不变。
  - 测试：调查用例「a .git/config file event hides the CommitBox, branches, history and operation log until the reread returns (ticket 108)」按裁定改写为三条：「a .git/config file event keeps …」「a Run change keeps the CommitBox, branches, history and operation log while the reread is in flight (ticket 108)」（事件后、74 ms、读取挂起期间四块判定不变，新结果到达后替换，并核对首次读取仍显示加载文字）与「a failed reread after a file event or a Run change shows the failure, not the previous status (ticket 108)」。
  - 证据 `.scratch/checks/108/`：RED `keep-red/`（两条 keep 用例 TEST_FAILED，断言 `the panel keeps the shown status while it rereads`；取 RED 时 `runChanged` 已以不保留的 `requestGit(s)` 存在，与改前的 `refresh` 等价，RED 命中行为断言而非缺失入口）；失败用例修前首跑即通过，记为回归证据 `failure-regression-before-fix/`；GREEN `keep-green/`（三条通过）。变异 `mutation-run.sh`：m1 文件事件不保留、m2 Run 变化不保留、m3 读取失败时保留旧状态、m4 `keep` 取反，4／4 KILLED（`compare-keep-*-report.json`；m1、m2 各自只杀死对应触发来源的用例）。
  - 度量：crapper（`metrics/crapper.txt`）变更函数 `followGitTree` CC 2、覆盖 100%、CRAP 2.0；`useFileEvents` CRAP 2.0（无测试覆盖）。提交 hook 的完整 `pnpm check` exit 0（desktop Node 558、gateway 48、fixtures 145，Rust 主 crate 1137 通过／0 失败／22 ignored），日志 `commit-1f3ce7512/pre-commit-pnpm-check.log`。
  - 备注：①状态保留后分支与提交历史不再卸载，BranchPicker 中输入的新分支名不再丢失；但两者以 `revision={git.status}` 为依赖，每次新状态到达仍各自重读并短暂显示加载文字（`GitBranchPicker.tsx:28`、`:66-76` 的 `setRead({})` → `gitBranchView.ts:5`「分支读取中…」；`GitHistoryPanel.tsx:27-30` → `gitHistoryView.ts:37-38` 以空历史重读 → `:122`「正在读取提交历史…」，已选提交详情也被清掉）；操作记录（`GitOperationLog.tsx:23-26`、`gitOperationLogView.ts:110-119`）读取期间保留旧内容，不闪。未修，待裁定。②手动刷新与面板操作后的刷新仍会清空，是否也保留待用户决定。③`FilesPanel.tsx` 的接线行无渲染层自动测试，靠阅读核对。
  - 未验证：没有启动应用、没有原生界面复现或验收。未推送、未写 GitHub；State、验收框未改。
- 2026-11-23，实现备注①（分支 `impl/108`；分支提交 `f07387e76`，历史提交 `26e48b9bc`，基于 `b41ba6b60`）：按本日第二次裁定，分支与提交历史在状态变化重读期间保留已显示内容。备注①已由本次修复处理；备注②（手动刷新与面板操作后的 `refresh` 仍清空 Git 状态）不在本次范围，未改。
  - 分支（`f07387e76`）：读取从 `GitBranchPicker.tsx` 的 `useBranches` 移到 `apps/desktop/src/gitBranchView.ts` 新增的 `branchFlow`（形状同 `operationLogFlow`，沿用 `latestOnly`），`useBranches` 只做接线。重读不再先 `setRead({})`：状态变化与面板操作开始／结束触发的重读期间保留已显示的分支（操作进行中行与创建照旧禁用），新列表到达后替换；失败时显示「分支读取失败：…」且不保留旧的选择；较早的读取不覆盖较新的结果，卸载后没有迟到的列表。切换 Workspace 照旧从空开始：`ReviewPanel.tsx` 以 `key={id}` 重新挂载 BranchPicker，`branchFlow` 按 Workspace 新建；首次读取照旧显示「分支读取中…」。
  - 提交历史（`26e48b9bc`）：`apps/desktop/src/gitHistoryView.ts` 的 `historyFlow` 新增 `reread`，`GitHistoryPanel.tsx` 的 effect 改调它，「刷新提交历史」按钮仍调 `refresh`（行为不变）。`reread` 读取期间不改动显示；新第一页与当前显示的第一页相同（提交 SHA 序列与 `next` 相同）时什么都不动，后续页、详情、diff、游标以及进行中的 `more`／`select`／`diff` 都保留；不同时换成新的第一页，后续页、详情与 diff 清掉，进行中的读取作废；失败时清空并显示原因。还没有显示第一页（首次挂载或一次读取失败清空之后）时等同 `refresh`，照旧显示「正在读取提交历史…」。较新的 `refresh`／`reread` 与 `dispose` 使较早的 `reread` 作废；`more`／`select`／`diff` 与 `busy` 语义、`revision` 机制不变。为把 `historyFlow` 的 CC 压到 10 以下，`load` 的 try/catch 拆为 `settle`，第一页记账拆为 `shownFirstPage`／`unchanged`。
  - 测试：`gitBranchView.test.ts` 新增「a reread after a status or panel change keeps the shown branches until the new list arrives (ticket 108)」「a failed branch reread shows the reason without the previous choices, and an older read never wins (ticket 108)」；`gitHistoryView.test.ts` 新增五条（相同第一页全部保留并不打断进行中的续页；不同第一页的五种差异各自替换；失败清空、之后的重读显示加载文字、读取期间被失败清空后重读到达仍显示第一页；刷新按钮仍清空；较早的重读不胜出与卸载）。既有断言未改动。
  - 证据 `.scratch/checks/108/`：分支 RED `branches-red/`（断言 `the picker keeps the shown branches while it rereads`；取 RED 时 `branchFlow` 已以先 `render({})` 的旧语义存在），失败／顺序用例修前首跑即通过记为回归证据 `branches-failure-regression-before-fix-2/`，GREEN `branches-green-2/`。`branches-failure-regression-before-fix/` 是计划的名称过滤也选中了 RED 用例的无效运行（RUNNER_ERROR），保留未用；`branches-green/` 是格式化与收紧一条断言前的 GREEN。历史 RED `history-red/`（初版用例）与 `history-red-2/`（最终用例对修前代码 `reread = refresh` 重跑），断言 `the panel keeps the shown history while it rereads`；`history-cleared-red/` 是实现中途发现的缺陷（重读期间一次失败的 `select` 清空列表后，重读到达时 `unchanged` 读取 `undefined` 抛 TypeError）的 RED；回归证据 `history-regression-before-fix/`、`-2/`；GREEN `history-green-3/`（`history-green/`、`-2/` 是之前版本）。
  - 变异：分支 `branches-mutation-run.sh` bm1 重读清空、bm2 失败时保留旧列表、bm3 较早读取胜出、bm4 `dispose` 无效，4／4 KILLED（`compare-branches-*-report.json`）。历史 `history2-mutation-run.sh` 对最终源码 16 个：重读清空、失败时保留、相同时仍替换（清掉后续页与详情）、不同时保留、不同时保留详情、显式刷新改为保留、失败后不清第一页记账、较早重读胜出、刷新不使重读作废、忽略 SHA、忽略 `next`、只比 `next`、`dispose` 不使重读作废、第一页从不记下、续页被当成第一页、清空后当作相同，16／16 KILLED（`compare-history2-*-report.json`）；`history-mutation-run.sh` 与 `compare-history-*` 是拆函数前源码上的 16／16 KILLED，保留。mutator（`metrics-branches-history/mutator-history.txt`，`gitHistoryView.ts` 14–96 行）17／17 KILLED；`branchFlow` 无 mutator 可识别的变异点（`mutator-branches.txt`），由手工变异覆盖。无存活、无等价、无未判定。
  - 度量：crapper（`metrics-branches-history/crapper.txt`）变更函数 `historyFlow` CC 7、CRAP 7.0（最高），`shownFirstPage` 4.0，`settle` 3.0，`unchanged` 3.0，`branchFlow` 1.0，均覆盖 100%；`useBranches`、`GitHistoryPanel` CRAP 2.0（无渲染层测试）。两次提交 hook 的完整 `pnpm check` 都 exit 0；最后一次（`26e48b9bc`）desktop Node 565、gateway 48、fixtures 145，Rust 主 crate 1137 通过／0 失败／22 ignored，日志 `commit-26e48b9bc/pre-commit-pnpm-check.log`（分支提交的在 `commit-f07387e76/`）。
  - 未验证：`GitBranchPicker.tsx`、`GitHistoryPanel.tsx` 的接线（effect 改调 `reread`、按钮仍调 `refresh`、`useMemo` 按 Workspace 新建 `branchFlow`）无渲染层自动测试，靠阅读核对；把按钮也改成 `reread` 这类变异只能在流程层以 `refresh` 用例覆盖。没有启动应用、没有原生界面验收。未推送、未写 GitHub；State、验收框未改。
- 2026-11-23：集成分支 `int/p2-followups-108-109`：`impl/109`（`e693f75e8`）与 `impl/108`（`b41ba6b60`，随后 `38818b9dc`）以 `--no-ff` 并入，无冲突，HEAD `9777aafa7`。经 `scripts/agent-checks/heavy.sh pnpm check` 运行合入检查，exit 0：Rust 1269 通过／0 失败／26 ignored，Node 759 通过／0 失败（desktop 566、gateway 48、fixtures 145）；日志 `/Users/nineofour/Durio-artifacts/p2-followups-108-109/integration/pnpm-check-2.log`（sha256 `1ede80491eb5579fcf51b38c8ff2c7cd255365ab7608fffa7a045bd5c91055f4`）。State 记为已实现，待用户接受；未推送、未写 GitHub。
- 2026-11-23：在集成分支的开发构建上分两轮做了原生界面验收，记录见[原生验收记录](../deliveries/p2-followups-108-109/native-20261123/README.md)。第一轮（`a6571164d`）：108-1…108-5 通过（108-1、108-5 为尽力采样），108-6 记下修复前现状（任何文件事件都会清掉已点开的提交详情与 diff）。第二轮（`9777aafa7`，含分支与提交历史的重读修复）：R-1…R-6 通过——历史没变时详情、diff 与后续页保留，历史变了时换成新的第一页，「刷新提交历史」不变，分支在持续文件事件下不闪并随外部新建／删除更新。未修的新观察：面板操作之后（含「未启动」）提交历史回到第一页并清掉详情，原因是面板操作之后的刷新仍先清空 Git 状态（备注②，范围之外，待用户决定）；index 读取失败再恢复后新分支名输入框的文字丢失。
- 2026-11-23 用户裁定（用户回复「都按建议，继续」；以下是协调者的建议，经此批准）：备注②里面板操作之后的刷新也保留已显示的 Git 状态，与文件事件同样处理，不在本票内做，开为[票 112](112-panel-operation-reread-keeps-git-status.md)；手动「刷新」按钮维持现状，仍先清空。原生验收的新观察「index 读取失败再恢复后，新分支名输入框里的文字丢失」不做：读取失败时不显示旧状态是既有决定（票 103／106），这是它的附带后果。本票按现有范围接受。

## Acceptance and main integration record（2026-11-23）

用户于 2026-11-23 回复「都按建议，继续」，批准协调者的建议：接受本票，并授权本地合入 `main`。`main` 从 `57d2ef127cd9e301f184421054cb9098d55a29d3` 以 `git merge --ff-only` 快进到 `int/p2-followups-108-109` 的 `875361b681349a3606050e72aee9d7b2265fe809`，无冲突。产品文件与通过完整 `pnpm check` 的合并 `9777aafa7` 相同，复用该次检查，[合入回读](../deliveries/p2-followups-108-109/main-merge.json)。原生界面验收见 [native-20261123](../deliveries/p2-followups-108-109/native-20261123/README.md)，其中未验证的条目与限制照原样保留。未推送、未写 GitHub。
