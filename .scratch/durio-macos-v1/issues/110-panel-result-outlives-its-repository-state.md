# 110：面板操作结果文字不在仓库状态变化后继续当作当前结果

ID: 110
Type: task
Status: ready-for-agent
State: closed
Resolution: completed（2026-11-26 用户接受）
Assignee: none
Blocked by: none
Parent: 86
Stage: P2
GitHub: none
GitHub last known: not-created
Sync: pending（2026-11-26 用户接受、本地 closed／completed 并合入 main；远端恢复并获授权后创建真实映射、同步实现／验收／关闭并回读）
Updated: 2026-11-26（用户接受，本地合入 main）

父规格：[86：P2 Git](86-p2-git-operations.md)。沿用其范围、领域契约、测试接缝与授权边界；编号为本地编号。本票承接[票 103](103-stale-panel-result-text.md) 的待裁定项①与 101–107 原生界面验收的两条同类观察，不影响 87–107 的接受与 P2「Git 操作面」行的结果。

**现象：** 上一次面板 Git 操作的结果文字，在仓库状态已经变化之后仍作为当前结果显示。已观察到四种情形：

1. 同一分支上 HEAD 被外部移动（提交、reset）后，「Git 操作已完成」仍在。票 103 只在分支名变化、游离 SHA 变化、分支↔游离切换时隐藏旧结果；`GitHead` 在分支上不带 SHA，视图看不出同分支的移动。
2. Git 读取失败时旧结果被隐藏，读取恢复且 HEAD 不变后它又显示出来。
3. 外部删掉 `.git/index.lock` 后，改动列表仍显示上一次的「…index.lock: File exists」；外部提交并开始合并后，CommitBox 仍显示「Git 操作已完成 [main 9f041bd] …」。
4. 手动点改动区的「刷新 Git」之后，上一次操作的结果文字仍然显示（2026-11-24 并入）。

**来源：** 票 103 Comments 2026-11-18 的待裁定项①②；[101–107 原生验收记录](../deliveries/p2-followups-101-107/native-20261120/README.md)「新观察」A 段第 2 条、B 段第 3 条，证据在 `/Users/nineofour/Durio-artifacts/p2-followups-101-107/native-20261120/`：`seg-a/ax/103-2b-same-branch-commit.tsv`、`seg-a/ax/106-4-recovered.tsv`、`seg-b/ax/105-1b-empty-name-refocus.tsv`、`seg-b/ax/107-3b-merging.tsv`。

## Acceptance criteria

- [x] 同一分支上 HEAD 被外部移动后，上一次面板操作的结果文字不再作为当前结果显示。（自动化覆盖；2026-11-24 原生验收通过，含只移动 HEAD、暂存状态不变的一次）
- [x] Git 读取失败后恢复时，失败之前的面板结果不重新出现。（自动化覆盖；2026-11-24 原生验收通过）
- [x] 外部变化使上一次结果所描述的前提不再成立时（例如 index.lock 已消失、已开始合并），该结果不再作为当前结果显示。（自动化覆盖；2026-11-24 原生验收通过：index.lock 消失、开始合并两例）
- [x] 手动刷新 Git 状态之后，上一次面板操作的结果文字不再作为当前结果显示。（自动化覆盖；2026-11-24 原生验收通过）
- [x] 票 103 已覆盖的情形不回退；操作记录里的历史条目不受影响。（自动化覆盖，票 103 的用例按新机制改写；2026-11-24 原生验收通过）

## 裁定（2026-11-23）

用户 2026-11-23 回复「都按推荐」，批准协调者的推荐：这三种情形合成一张票，不塞进票 103。实现方式未裁定。已知约束：让视图看出同分支 HEAD 移动需要协议带上分支上的 HEAD SHA，Rust 侧约 17 处构造点（票 103 Comments）；票 103 待裁定项②（调用本身抛错的提示、宿主报告「HEAD 未采集」的结果在 HEAD 变化时不隐藏）在本票实施时一并考虑。

本票只批准开票，未批准开始实施。

## Scope and verification

按 [docs/agents/testing.md](../../../docs/agents/testing.md)：行为变化先取得有效 RED，再做最小实现；复用既有用例与真实入口夹具。只改本票描述的现象，不顺手调整相邻行为。

## Comments

- 2026-11-23：按用户「都按推荐」新建。未认领、未实施；未推送、未写 GitHub。
- 2026-11-24：用户回复「都按推荐，继续」，批准协调者的推荐：[票 112 原生验收](../deliveries/p2-followups-112/native-20261123/README.md)的新观察 2（手动刷新之后上一次操作的结果文字仍在）并入本票，即上面第 4 种情形与对应的一条验收。同一轮的新观察 1（index 读取失败再恢复后，分支处重新出现更早那次切换分支的结果文字）是第 2 种情形的又一次观察，证据在 `/Users/nineofour/Durio-artifacts/p2-followups-112/native-20261123/`（`ax/n8*-*.tsv`）。仍只开票，未批准实施。
- 2026-11-24：用户回复「按推荐，先做 111 再做 110」，批准开始实施本票（在票 111 之后做本票）；此前「只批准开票，未批准开始实施」就本票解除。未授权推送与写 GitHub。
- 2026-11-24，实现（分支 `impl/110`，基于 `ba8f2bf3f`（`impl/111`）；协议提交 `ee27eb2c9`，修复提交 `84964d041`）：面板操作的结果文字只在仓库头部状态与操作之后读到的那次相同时作为当前结果，之后一旦显示出不同的状态，结果就从面板状态里移除，不再回来。
  - 协议（`ee27eb2c9`）：`crates/protocol/src/git.rs` 的 `GitRepository` 新增 `branch_commit: Option<String>`（HEAD 在分支上时分支指向的提交；未出生分支与游离 HEAD 为空，游离 HEAD 的提交只在 `head` 里）与 `index_locked: bool`（读取此刻 `index.lock` 是否存在）。SHA 不放进 `GitHead::Branch`：`git_read/observation.rs` 以 `before.head != after.head` 判定 `GitEffect::BranchSwitched`，同分支提交会被当成切换；放在 `GitRepository` 也让每项事实只有一个来源。`GitHead` 未改，它的其他使用处（`GitEffect::BranchSwitched`、`GitBranches.head`、`git_read/branches.rs:94`、`observation.rs:142` 的 `tips`、`turn_context/git_conflicts.rs:55`）语义不变。构造点：Rust 2 处（`git_read.rs` 的 `repository_status` 与 `git_read/tests.rs` 的期望值），TS 6 处测试夹具，生成文件 `packages/protocol/src/index.ts` 由 `pnpm protocol:gen` 重新生成。`GitTreeStatus::Ready` 的 `repository` 改为 `Box<GitRepository>`（与已装箱的 `changes` 一致），否则 clippy `large_enum_variant` 拒绝（第一次提交尝试，日志 `commit-attempt-1-clippy-large-enum/`）；序列化不变。
  - 前端（`84964d041`）：`gitTreeView.ts` 的读取把读到的状态交回（`panelChanged` 等入口的 Promise 以它完成，切换 Workspace 取消时为空）。`gitPanelView.ts`：端口 `refresh` 交回状态；`GitPanelState.noticeAt` 换成 `basis`（操作重读交回的那次；调用本身抛错、没有重读时取当时显示的那次）；新入口 `statusShown(status)` 接收界面显示的每次 Git 状态，`sameRepository` 是「仓库已经变了」的唯一判定：比较 `repository` 整体（JSON 序列化相等），不比较文件改动；读取失败与清空（手动刷新、切换 Workspace）总算变化；基准尚未交回（重读在途）时只有这两种算变化。判定为变化时面板状态只留 `workspaceId` 与 `working`：结果文字、落点、`untilToolchain`、`blocked`（切换被拒的阻塞文件）作为同一条结果的组成部分一起移除。`gitPanelNotice(state, place)` 只按落点取文字，不再看 Git 状态；宿主的 `after` 不再参与比较（协议字段与「结束时 HEAD 未采集」文字不动），票 103 待裁定项②随之解决。手动刷新（情形 4）按「已显示的状态被清空」判定，没有另接线：票 112 之后只有手动刷新与切换 Workspace 会清空，后者本就重置面板。`GitPanelControls.tsx` 的 `useGitPanel` 多收 `shown`（`FilesPanel.tsx` 传 `git.status`），以 `useLayoutEffect` 交给面板，绘制前完成，失败或已变的状态不与旧结果同帧显示。
  - 时序：基准取自重读的返回值，不取自界面何时显示新状态；流程层用例全部在两种到达顺序下运行（`status with the reread`：渲染时同步交给面板，先于续延；`status after the reread`：攒下渲染过的状态，在续延之后按序交）。
  - 测试：`git_read/tests.rs` 新增「the_repository_status_tells_the_commit_its_branch_points_to」「the_repository_status_tells_whether_the_index_is_locked」（`GitFixture` 真实仓库），既有「identifies_a_repository_and_its_current_branch_without_changing_it」期望值补两项。`gitPanelView.test.ts` 新增 8 条×两种顺序：同分支外部提交／reset 移除且 reset 回原处不复现（验收 1）；读取失败后恢复不复现（验收 2）；index.lock 消失移除、只改文件保留，开始合并移除（验收 3）；手动刷新移除（验收 4）；阻塞文件随结果移除；抛错结果与 HEAD 未采集的结果在 HEAD 移动后移除；非仓库目录中的结果在仍非仓库时保留、变成仓库或仓库消失时移除。
  - 改写的既有断言：①票 103「the last panel result is not shown while Git is unreadable or after HEAD moved elsewhere」改写为「the last panel result is not shown after a failed read or after HEAD moved elsewhere (tickets 103, 110)」：原用例对同一面板状态多次调用 `gitPanelNotice` 换不同的 Git 状态，新规则下移除是永久的、判定不在显示时，所以每种情形单开一次流程（读取失败、分支名变化、游离、游离 SHA 移动、游离回到分支），各自先核对同一状态仍显示、变化后不显示。②其余 13 处 `gitPanelNotice(state, git, place)` 去掉 `git` 参数（签名变化），断言内容不变：104 的落点与工具链用例、112 的四条组合用例。③`panelOverTree` 接上 `statusShown` 并带到达顺序参数。④测试端口 `refresh: async () => {}` 改为交回 `undefined`（17 处，类型变化），`gitTreeView.test.ts` 的 `Retrigger`、`completed` 与 `ReviewPanel.tsx` 的 `refreshGit`、`followWindowFocus` 的参数类型放宽为 `Promise<unknown>`。
  - 证据 `.scratch/checks/110/`（计划在 `plans/`）：Rust RED `rust-red/`（3 条 TEST_FAILED，断言 `a commit on the same branch shows in the status`、`another Git process holds the index` 与期望值不符；取 RED 时字段已以 `None`／`false` 存在）→ GREEN `rust-green/`、`rust-green-boxed/`、`rust-green-final/`。面板 RED `panel-red/`（14 条 TEST_FAILED，断言分别为 `an outside commit on the same branch`、`the read recovered on the same state, the earlier result stays gone`、`the index lock is gone`、`a merge started`、`gone after the manual refresh`、阻塞文件用例的结果文字未移除、`HEAD moved after the refusal`；取 RED 时 `statusShown` 已以空函数存在、端口已交回状态）→ GREEN `panel-green/`、`green-final/`（gitPanelView 与 gitTreeView 两个文件 60 条）。验收 5：修前 `regression-before-fix/`（103／104／112 与切换被拒用例原样通过），修后 `regression-after-fix/`（改写后的同一组加 gitCommitView）。
  - 变异：`mutation-run.sh` 11 个 TS 手工变异，对 `green-final/` 11／11 KILLED（`compare-m*-report.json`）：m1 不比较 `repository`、m4 重读不记基准、m9 读取不交回状态由同分支提交用例杀死；m2 失败算相同由读取恢复用例杀死；m3 清空算相同由手动刷新用例杀死；m5 抛错不记基准、m7 不记录显示的状态由抛错结果用例杀死；m6 移除时保留阻塞文件由阻塞文件用例杀死；m8 非仓库总算相同由非仓库用例杀死；m10 只比 HEAD 与分支提交由 index.lock 用例杀死；m11 不按落点显示由 104 落点用例杀死（m2、m11 第一次比较写错诊断文字为 INVALID，见 `invalid/`）。`mutation-run-rust.sh` 3 个 Rust 变异对 `rust-green-final/` 3／3 KILLED：r1b 分支提交恒空、r2 游离时也给分支提交由分支提交用例杀死，r3 index 恒未锁由 index.lock 用例杀死（第一轮 r1 写成 `=> None` 编译失败，第一轮比较因基线不在变异之前为 INVALID，都在 `invalid/`）。没有运行 mutator。
  - 度量：crapper TS（`metrics/crapper-ts.txt`）`sameRepository` CC 8、CRAP 8.0，`publishRecord` 8.0，`submitPanel` 8.0，`statusShownPanel` 3.0，`readGit`／`requestGit` 3.0，`rereadAfterOperation`、`gitPanelNotice`、`cancelGit`、`followGitTree` 2.0，均覆盖 100%；`useGitPanel` CRAP 2.0（无渲染层测试）。Rust（`metrics/crapper-rs.txt`，覆盖取自只跑 `git_read::` 的 `cargo llvm-cov`，`metrics/llvm-cov.txt`）`repository_status` CC 9、覆盖 96.9%、CRAP 9.0。提交 hook 的完整 `pnpm check` 都 exit 0：`ee27eb2c9` desktop Node 573、gateway 48、fixtures 145，Rust 合计 1275 通过／0 失败／26 ignored（主 crate 1143／22 ignored），日志 `commit-ee27eb2c9/pre-commit-pnpm-check.log`（sha256 `998b943653ca9ecfbdbbd6ef750ae1d87d092f76911b838c73223d7915914499`）；`84964d041` desktop Node 589、gateway 48、fixtures 145，Rust 1275／0／26（主 crate 1143／22），日志 `commit-84964d041/pre-commit-pnpm-check.log`（sha256 `814ba75a304198df1da69d76dcb24f49c6aae3503b1bf64e8b87d11dc7156b6d`）。
  - 备注：①切换分支的结果文字现在在操作结束时就显示在分支选择器处（票 112 时要等新状态到达）；重读期间 `working` 仍为真，新状态到达后与基准比较。②操作记录的历史条目来自宿主记录，本票未改动它的读取与呈现。③别的 Git 进程短暂持有 `index.lock` 时正好赶上一次读取，结果会提前消失，按方案接受，未加去抖。④`index_locked` 只读出，界面不据此禁用或提示。⑤基准尚未交回时（重读在途）读到的不同状态不算变化，之后与基准比较；抛错时若当时没有显示任何状态，基准为空，之后只有失败与清空会移除它。⑥能否提交的原因（`commit_unavailable`）含「没有已暂存的改动」，所以面板之外暂存或取消暂存全部文件也会让结果移除；只改工作区文件不会。⑦相邻未改：票 112 记下的「操作未启动后重读期间工具链核对报告可执行，`working` 提前变回假」照旧。
  - 未验证：`useGitPanel` 的 `useLayoutEffect` 接线、`FilesPanel.tsx` 传入 `git.status` 无渲染层自动测试，靠阅读核对（流程层由 `panelOverTree` 按同一接线覆盖）。没有启动应用、没有原生界面验收。未推送、未写 GitHub；State、Status、验收框未改。
- 2026-11-24：实现方式由协调者定（票里原先写未裁定），派发前已向用户说明，用户没有提出异议，也没有明确回复批准：结果文字只在仓库头部状态（`GitRepository` 整体）与操作后读到的那次相同时显示，读到不同的状态、读取失败或手动刷新后移除且不再回来；协议补分支指向的提交与 `index.lock` 是否存在两项事实；只改工作区文件内容不移除。
- 2026-11-24：协调者核对实现。读了 `gitPanelView.ts`（`basis`、`statusShown`、`sameRepository`）、`gitTreeView.ts`（读取交回状态）、`GitPanelControls.tsx`（`useLayoutEffect` 接线）、`crates/protocol/src/git.rs` 与 `git_read.rs` 的改动，与实现记录一致；`GitTreeStatus` 没有从存储反序列化的地方，新增必填字段不影响旧数据。从两次提交 hook 日志重新计数：都是 Rust 1275 通过／0 失败／26 ignored，gateway 48、fixtures 145，desktop 分别 573、589；14 个 `compare-*-report.json` 都是 KILLED。候选是 `impl/110`，它以 `impl/111` 为起点，同时包含票 111。State 记为已实现，待用户接受；未推送、未写 GitHub。
- 2026-11-24：在 `impl/110`（`18e870f93`）的开发构建上做了原生界面验收，记录见[原生验收记录](../deliveries/p2-followups-110-111/native-20261124/README.md)。B-1…B-6、B-8 通过：同分支外部提交、reset 与只移动 HEAD 之后结果消失；读取失败恢复后结果不回来；外部删掉 `index.lock` 后失败文字消失；外部提交并开始合并后 CommitBox 的结果消失；手动刷新后消失；只改文件内容时保留；票 103／104／112 的抽查不回退，操作记录条目都在；切换被拒时的阻塞文件与结果一起显示、一起消失。B-7 照实记录：只有「有没有已暂存的改动」翻转时，面板之外的暂存变化才让结果移除。上游 ahead／behind 没有构造。「消失」类结论最早在外部动作之后约 4 秒采样，没有采到重读进行中的那一段。新观察 6 条未修。
- 2026-11-26 用户在提问框中选择（以下是协调者的推荐，经此批准）：接受本票即认可协调者定的实现方式。原生验收 B-7 的行为（面板之外的暂存变化使「有没有已暂存的改动」翻转时，结果文字被移除）选「保持现状」。新观察 1、2（已打开的 diff 不随仓库状态更新；读取失败时 diff 区没有说明）合成[票 113](113-open-diff-follows-repository-state.md)，只开票、未批准实施。新观察 4（外部 HEAD 移动后历史回到第一页）按票 108 的规则维持现状。

## Acceptance and main integration record（2026-11-26）

2026-11-26 用户在提问框中选择「接受并并入 main」，批准协调者的推荐：接受本票，并授权本地合入 `main`。`main` 从 `9763698b4` 以 `git merge --ff-only` 快进到 `impl/110` 的 `3f2d98606`，无冲突；`impl/110` 同时包含票 111。产品文件与通过提交 hook 完整 `pnpm check` 的 `84964d041` 相同，复用该次检查，[合入回读](../deliveries/p2-followups-110-111/main-merge.json)。原生界面验收见 [native-20261124](../deliveries/p2-followups-110-111/native-20261124/README.md)，其中未验证的条目与限制照原样保留。未推送、未写 GitHub。
