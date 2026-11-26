# 113：已打开的 diff 随仓库状态更新，读取失败时说明原因

ID: 113
Type: task
Status: ready-for-agent
State: closed
Resolution: completed（2026-11-27 用户接受）
Assignee: none
Blocked by: none
Parent: 86
Stage: P2
GitHub: none
GitHub last known: not-created
Sync: pending（2026-11-26 本地新建并在 `impl/113` 实现；2026-11-26 原生验收通过；2026-11-27 用户接受、本地 closed／completed 并快进合入 main；远端恢复并获授权后创建真实映射、同步实现／评审／原生验收／关闭并回读）
Updated: 2026-11-27（用户接受，本地合入 main）

父规格：[86：P2 Git](86-p2-git-operations.md)。沿用其范围、领域契约、测试接缝与授权边界；编号为本地编号。本票承接 110、111 原生界面验收的新观察 1、2，是既有行为，不是这两票引入的，不影响 87–112 的接受与 P2「Git 操作面」行的结果。

**现象：**

1. 已打开的 diff 不随仓库状态更新：面板提交、外部提交、开始合并之后，diff 头仍显示旧的 blob。index 读取失败再恢复后它才重读，显示「文件尚有合并冲突，没有单一的 index 版本」；之后中止合并、暂存、切换分支，这句话一直留着。
2. index 读取失败时，diff 区只剩「比较基线」选择框和「关闭 Diff」按钮，没有任何说明。

**来源：** [110、111 原生验收记录](../deliveries/p2-followups-110-111/native-20261124/README.md)「新观察」第 1、2 条；证据在 `/Users/nineofour/Durio-artifacts/p2-followups-110-111/native-20261124/`：`ax/b3b-*`、`ax/a3-recovered-*`、`ax/b6e-after-*`、`ax/a2-diff-broken-*.tsv`。

## Acceptance criteria

- [x] 已打开的 diff 在它所比较的内容变化后（提交、暂存、切换分支、开始或中止合并，含外部造成的）显示新的内容，不继续显示旧的 blob。
- [x] 合并中止或冲突解决之后，「文件尚有合并冲突」这类说明不再保留。
- [x] Git 读取失败时，diff 区说明当前无法显示的原因，不只剩控件。
- [x] 不回退：已打开的 diff 在内容没有变化的重读中不闪、不丢失滚动位置与所选比较基线；票 111 给出的原因文字不变。

## 裁定（2026-11-26）

2026-11-26 用户在提问框中选择「开新票，先不实施」，批准协调者的推荐：两条观察合成一张票。协调者提交推荐时已标明这一条超出原始需求、可以不做。本票只批准开票，未批准开始实施；实现方式未裁定。

第四条验收是协调者开票时加的不回退条目，不在提交给用户的推荐原文里。

## Scope and verification

按 [docs/agents/testing.md](../../../docs/agents/testing.md)：行为变化先取得有效 RED，再做最小实现；复用既有用例与真实入口夹具。只改本票描述的现象，不顺手调整相邻行为。

## Comments

- 2026-11-26：按用户选择「开新票，先不实施」新建。未认领、未实施；未推送、未写 GitHub。
- 2026-11-26：用户以 `/implement #113` 启动实施；此前「只批准开票，未批准开始实施」就本票解除。用户在提问框中选择两项推荐：测试接缝定在 `followComparison` 与 diff 区原因的纯函数两处，React 接线不加测试、靠读代码与原生验收；批次基线／检查点 diff 也随仓库状态重读。后一项提交时已标明超出原始现象、可以不做。未授权推送与写 GitHub。
- 2026-11-26，实现（分支 `impl/113`，提交 `95f78853a`，基于 `main` 的 `308b9e78a`）：只改 `apps/desktop/src` 的前端，Rust 与协议没有改。
  - 根因：`DiffView.tsx` 的 `ComparisonPanel` 只在请求对象变化时读取。请求只取决于所选文件、比较基线和 Git 是否就绪，所以提交、暂存、切换分支、开始或中止合并之后都不重读。index 读取失败时就绪变为 false，请求为空，diff 区被清空。恢复后请求换了新对象，才重读一次，之后又不再变化，所以「文件尚有合并冲突…」一直留着。读取失败期间只剩控件，因为错误段落只显示读取本身的错误，而这时根本没有读取。
  - 改动：`changesPresentation` 多交出按 Workspace 限定的 `status`。`ComparisonPanel` 的请求依赖这个 `status`，Git 状态每读到一次（窗口聚焦、Run 变化、文件事件、面板操作之后），比较就重新打开一次。是否就绪仍取 `gitReady`，不在组件里重判。清理改为只在卸载时执行。`gitDiffView.ts` 的 `followComparison` 记下上次打开的请求和当前显示：再次打开同一请求时算作重读，读取期间保留当前的内容或原因；新内容与当前相同时保留原对象，Inline Diff 不重新挂载，滚动位置也不丢。读取成功后替换旧原因，读取失败后去掉旧内容。不同的请求，以及清空之后再打开，仍先显示「正在读取比较内容…」。新增 `selectedDiffError`：Git 比较因 Git 读取失败而没有读取时，返回 `gitHeader` 的「Git 读取失败：<原因>」，与状态头逐字相同，票 111 的原因文字不变；批次比较缺批次、手动刷新期间都不给原因。批次与检查点比较同样随 `status` 重读。
  - 测试（`apps/desktop/src/gitDiffView.test.ts`）：`reopening the same comparison after the repository changes keeps the shown diff until new contents arrive (ticket 113)` 和 `a Git comparison not read because Git failed says why, in the words of the status header (ticket 113)`。既有断言未改动。
  - 证据 `.scratch/checks/113/`（计划在 `plans/`）：RED `follow-red/`（TEST_FAILED：同一比较重读时显示 `{ loading: true }`，没有保留当前 diff）、`reason-red/`（先抽出现状桩：只返回读取自身的错误；TEST_FAILED：期望状态头原因，实际是残留的「文件尚有合并冲突…」）；GREEN `green/`、`green-final/`（加了「清空后重开先显示正在读取」的断言后）、`green-after-review/`（评审修复后）。
  - 变异（基线 `green-final/`，`mutation-run.sh`，`compare-*-report.json` 全部 KILLED）：m1 重读也显示正在读取；m2 总是保留旧内容；m3 从不保留原对象；m4 清空不忘记上次请求；m5 不区分批次与 Git 比较；m6 有请求时也给状态头原因；m7 不给原因。
  - 提交 hook 的完整 `pnpm check` exit 0：desktop Node 591、gateway 48、fixtures 145；Rust 1275 通过／0 失败／26 ignored。日志 `commit-95f78853a/pre-commit-pnpm-check.log`，sha256 `a04ce18f9addfc9e2487eb07e0e9cda01412bb850b1616861aed6cca4cc9cc18`。
  - 评审：Standards 与 Spec 两个子 agent 并行评审。Standards 指出组件里重判 `status?.state === 'ready'`，与 `gitReady` 重复，违反 CODING_STANDARDS「一个决定只放一处」，已改为继续传 `gitReady`。其余三条是判断题：`gitReady` 与 `status` 同时传可能是 Data Clumps；`selectedDiffError` 的四个参数；`JSON.stringify` 作比较键，仓库已有同样写法。这三条未改。Spec 没有发现缺失或错误。
  - 备注：①手动刷新时状态先清空，Git 比较也被清空，之后整份重读，滚动位置会丢。改动前也是这样，与 `followGitTree`「手动刷新先清空」一致，没有改。②每次 Git 重读都会再调用一次 `git_diff`（批次比较是 `review_diff`），频率与 Git 重读相同；读取不写 index，不会反过来触发 Git 重读。③重读期间旧的原因文字留到新结果到达为止。
  - 未验证：没有启动应用，没有做原生界面复验。React 接线（请求依赖 `status`、只在卸载时清理）只有代码阅读与评审推演，需要原生验收覆盖：面板提交、外部提交、开始合并、中止合并、暂存、切换分支之后 diff 头更新；index 写坏时 diff 区显示原因；内容没变的重读（窗口聚焦、无关文件事件）不闪、滚动位置与比较基线保留。外部操作依赖文件监听覆盖 `.git`，这一点只读了代码。未推送、未写 GitHub；State、Status、验收框未改。
- 2026-11-26，协调者评审（`308b9e78a...4947c4982`，Standards 与 Spec 两路子 agent 并行，只读）与处理。用户回复「判断按你推荐，然后收尾」，按以下推荐处理：
  - Standards，没有硬违规。新发现一条判断题：「这个比较是否读 Git」判了两次，写法不同（`comparisonRequest` 用 `choice === 'batch' || choice === 'checkpoint'`，`selectedDiffError` 用 `choice in GIT_COMPARISONS`），触及 CODING_STANDARDS「一个决定只放一处」。已修：提交 `643c3f0e6`，两处共用 `gitDiffView.ts` 的 `isGitComparison`，行为不变，不需要 RED。未改：`useMemo` 依赖 `status` 但函数体不读（旁边已有注释）；此前已知的三条判断题维持原结论。
  - Spec，没有缺失、没有范围蔓延。评审在 `file_watch/tests.rs` 找到 `.git` 下 refs、config 变化会触发状态刷新的测试，外部操作的覆盖不再只靠读代码推断。①点「刷新 Git」先清空 diff、丢滚动位置：字面上不符合验收第 4 条，但这是原有行为，与 `followGitTree`「手动刷新先清空」一致；本票只改描述的现象，因此不修。验收第 4 条按「随 Git 状态的自动重读」理解，不包括手动刷新。②Git 状态持续变化、`git_diff` 又比状态重读慢时，每次 diff 读取都被下一次取代，期间一直显示旧内容，直到变化停下。风险低，不修，交原生验收顺带观察。
  - 证据 `.scratch/checks/113/`：GREEN `green-after-code-review/`；变异 `mutation-run-code-review.sh`，基线 `green-after-code-review/`，`compare-r2-m5-any-choice-git-report.json`（`selectedDiffError` 不判是否读 Git）与 `compare-r2-m8-every-choice-reads-git-report.json`（`isGitComparison` 恒为真）均 KILLED，都被 `a missing batch is not a Git failure` 断言抓到。
  - 提交 hook 的完整 `pnpm check` exit 0：desktop Node 591、gateway 48、fixtures 145；Rust 1275 通过／0 失败／26 ignored。日志 `commit-643c3f0e6/pre-commit-pnpm-check.log`，sha256 `b8589d8c09cf135dafcdfc16ceffd4f1e43a9c47ac43149072c5a46a1d5476b0`。
  - 仍未验证：原生界面验收尚未做，范围与上一条「未验证」相同，另加备注②。未推送、未写 GitHub；State、Status、验收框未改。
- 2026-11-26，merger 把 `main` 的 `f0c3fe356`（规格 114 的票 115–122 及其接受记录）合入 `impl/113`，合并提交 `227c31ba7`（父 `2b965198b`、`f0c3fe356`）。
  - 冲突只在两份协调文档，产品代码与测试自动合并，113 的 `DiffView.tsx`、`gitDiffView.ts`、`changesPresentation` 一带无冲突。`.scratch/durio-macos-v1/README.md`：「当前状态」两边新增的段落都保留，按时间排（main 的 114–122 四段在前，113 一段在后，再接 110、111 的接受记录）；表格「授权」取 main 的行，在 110、111 接受一项前插回「用户以 `/implement #113` 启动票 113」；「下一步」取 main 的行，把「113 待用户启动」改为「113 已在 `impl/113` 实现，待原生界面验收后请用户接受」；随后用 Prettier 对齐表格。`SYNC.md`：两边新增的小节都保留，按时间交错（113 实现 → P2 盘点与规格 114 → 113 评审 → 拆票 → 实现 → 接受）。
  - 合并树上经 `scripts/agent-checks/heavy.sh pnpm check` exit 0：desktop Node 597、gateway 48、fixtures 145，共 790 通过／0 失败；Rust 1317 通过／0 失败／26 ignored（23 组）。无偶发失败，未重跑。日志 `merge-main-f0c3fe356/pnpm-check.log`，sha256 `1f3cb1ba7d89d31edc67edcff8f8794c7607961471cb4720a5b2a771c3f47685`；合并提交经 `heavy.sh` 提交，提交 hook 的完整 `pnpm check` 也 exit 0，日志 `merge-main-f0c3fe356/commit-hook.log`，sha256 `024ef6324cf06c5f2f787bca8908bc89922c6b3c5b832934c024480649ee69db`。
  - 未做原生界面验收；worktree 保留。未推送、未写 GitHub；State、Status、验收框未改。
- 2026-11-26，原生界面验收（cmux 里的执行者，构建 `impl/113` `303fb1a6e`，`durio-desktop` sha256 `f4bb9138…`）：B-1～B-5 全部通过，没有违反验收条目的缺陷。B-1 面板暂存、面板提交、外部提交、开始合并、中止合并、切换分支之后 diff 头都换成新的 blob；B-2 中止合并与解决冲突后「文件尚有合并冲突…」消失；B-3 index 截短或签名被改时 diff 区显示「Git 读取失败：<原因>」，与状态头逐字相同，恢复后回来；B-4 内容没变的重读（切走再回来、无关文件事件）不闪，滚动位置与比较基线保留，票 111 原因文字不变；手动「刷新 Git」重读并滚回顶部，属原有行为（实现者备注①）；B-5 每 0.3 秒一次的连续变化下没有长时间停在旧内容（备注②）。四条新观察（首字符未被吞、原生 select 可用 AX 切换、「工作区对 HEAD」基线不显示冲突说明、手动刷新回到第 1 行）2026-11-27 用户选择记为现状。记录见[原生验收](../deliveries/p2-followup-113/native-20261126/README.md)，证据 `/Users/nineofour/Durio-artifacts/native-113-114/113/`。
- 2026-11-27 用户在提问框中选择「接受并快进 main」：接受本票。协调者执行 `git merge --ff-only impl/113`，`main` 从 `f0c3fe356` 快进到 `303fb1a6e`（tree `6de217420`），工作区干净；被测构建就是这个 HEAD。复用合并提交 `227c31ba7` 上的完整 `pnpm check`（exit 0，Rust 1317／0／26，Node 790：desktop 597、gateway 48、fixtures 145，记录者从日志重新数过；日志 `.scratch/checks/113/merge-main-f0c3fe356/pnpm-check.log`，sha256 `1f3cb1ba7d89d31edc67edcff8f8794c7607961471cb4720a5b2a771c3f47685`），之后只多了 `.scratch/` 记录。见[合入回读](../deliveries/p2-followup-113/main-merge.json)。worktree `.claude/worktrees/impl-113` 与分支 `impl/113` 未删除。未推送、未写 GitHub。
