# 90：仓库未提交改动与 Diff 比较对象

ID: 90
Type: task
Status: ready-for-agent
State: closed
Resolution: completed（2026-11-18 用户接受）
Assignee: none
Blocked by: 88
Parent: 86
Stage: P2
GitHub: none
GitHub last known: not-created
Sync: pending（2026-11-18 用户接受、本地 closed／completed 并合入 main；远端恢复并获授权后创建真实映射、同步实现／验收／关闭并回读）
Updated: 2026-11-18（用户接受，本地合入 main）

父规格：[86：P2 Git](86-p2-git-operations.md)。沿用其已确认范围、领域契约、测试接缝与授权边界；编号为本地编号。

**What to build:** 「改动」页签在「本会话批次改动」旁出现「仓库未提交改动」：状态头，以及已暂存、未暂存、未跟踪三组。点开任何一项看到的 diff 都标明在比较什么。

**Blocked by:** [88](88-git-identification-and-tree-status.md)。

## Acceptance criteria

- [x] 「改动」页签并列「本会话批次改动」与「仓库未提交改动」，命名不同；非 Git Workspace 只有前者。
- [x] 状态头显示当前分支或「游离 HEAD @短 SHA」，以及相对上游的领先／落后并标「相对上次获取」；该数字只用本地已有的远端跟踪引用得出，不联网。
- [x] 已暂存、未暂存、未跟踪三组分开；忽略文件与嵌套仓库不列。
- [x] 同一文件既有已暂存又有未暂存改动时在两组各出现一次，并标「部分暂存」。
- [x] 同时属于本会话批次的文件带「待审阅」标记。
- [x] 未暂存项的 diff 标题为工作区对 index，已暂存项为 index 对 HEAD（P2 场景 1）。
- [x] DiffView 的可选基线增加 HEAD 与 index，与批次基线、检查点分开显示。

## Scope and verification

只读。暂存、提交、分支与合并冲突分组在后续票。

验证沿用[父规格的 Testing Decisions](86-p2-git-operations.md#testing-decisions)：接缝 ①③；场景 1。领域依据：[票 22](22-project-workbench.md#answer)「多 Workspace 下的 Git 界面与两种审阅范围」、[票 41](41-git-operations-surface.md#answer) Q2。 本票通过只证明本切片，不自动宣告 P2「Git 操作面」行通过。

## Comments

- 2026-11-14：fresh merger 先同步当前 INT，再将合并提交 `4541715f4f0ee3c176d297c80b6c63fef9c9fe9b` 正常快进并入 `int/p2-git-86`。来源正常完整 hook 与 INT 稳定受影响检查均通过；七项自动验收、19 组有效 RED／GREEN、CRAP／dryer／变异证据成立，本票技术关闭，待用户接受。三处冲突只组合 90 的 Diff 与 91 的恢复预检接线，两套行为均保留。详细身份、限制、证据保全及正常回收见下方 Delivery record。

- 2026-11-14「自主裁定」：依据票 22 Answer「多 Workspace 下的 Git 界面与两种审阅范围」、票 41 Answer Q2 及规格 86 §8，“本会话批次改动”和“待审阅”必须来自当前 Session。既有 `Review::batches` 返回整个 Workspace；因此沿 `RunsPanel.tsx` 的 `inWorkspace`／续作 Task 选择入口，使用 `RunSummary.sessionId` 得到该 Session 在当前 Workspace 的 Run 集合，前端纯投影过滤批次。点击“新任务”后尚无 Session，显示选择 Run／发送新任务说明；尚未读到新受理 Run 时不沿用旧会话。没有改变 Session 存储、Run 受理或审批。切换会话、跨会话同路径待审阅和已打开 Diff 的清除见交付目录的 `red-session-scope`／`green-session-scope`、`red-session-diff-scope`／后续 GREEN 原始证据。
- 2026-11-14「自主裁定」：已有审阅 Diff 的批次基线来自写入前检查点；增加可独立选择的“批次结果检查点”，再与 Git 的 HEAD／index 放在不同选项组。检查点内容沿核心库／Blob 原有读取和版本校验，不改变接受状态。Git 未知／读取失败时保留范围入口并清空旧条目，以显示读取说明；确定为非 Git 后只保留本会话范围。

## Delivery record（2026-11-14，技术关闭，待用户接受）

- 分支：`ticket/90-uncommitted-changes-and-diff-targets`；实现产品 `2184ab90c23444631843f0657b370389fe095432`，完整原交回 `a5da9770f799ff9d727a1a22ca474753eeb9e3b9`；同步并集成后的产品 `4541715f4f0ee3c176d297c80b6c63fef9c9fe9b`，tree `d3a9e35c916c7ebdc3a4b66e12f9c004cedff43a`。
- 七项验收逐项映射：[实现交付](../deliveries/86-p2-git/90/README.md#逐项自动验收)。19 组有效 RED 均为目标用例的实际断言失败；宿主 66／前端 69 原始 GREEN 保留。77 个变更函数 CRAP 全部 <10，最高 9.375；合并后 74 个函数原字节未变，另 3 个重新测量为 2／3／6；dryer 没有涉及变更函数的 ≥0.8 重复。当前不同变异候选 109 KILLED＋1 已证明等价存活；历史失败、重复运行和存活原件均保留。
- 来源合并提交正常完整 `pnpm check` PASS：Rust 1172 passed／0 failed／26 原有 ignored，Node 477＋48＋145 passed／零 skip；INT 稳定回归为 Rust 148 passed／1 原有 ignored、前端 76 passed。输入前后及当前一致，原始产物哈希核验通过。原产品提交外层 `SOURCE_CHANGED` 原样保留，不改判。
- P2 场景 1 自动通过；与已集成 88 组合，场景 2 的状态及 Diff 不执行项目程序自动通过。不宣称 P2 Git 整行或原生 UI 验收通过；父规格 86 保持 open。93／94／95 的前置已满足。
- 原始证据：`/Users/nineofour/Durio-artifacts/p2-git-86/90/`；[集成记录与证据索引](../deliveries/86-p2-git/90/MERGER.md)。已保全来源 ignored 度量、覆盖率、原始 profile、覆盖二进制及生成 schema；确认干净、已集成且无占用后正常回收 worktree，保留分支。
- 沿用上述两个自主裁定，merger 未新增产品裁定。未运行原生 UI、真实 Provider／模型、真实凭证／Keychain／TCC 或默认应用数据区；未推送、未合 main、未写 GitHub。最终集成候选的 Standards／Spec 双轴评审及完整检查仍待后续流程。

## Acceptance and main integration record（2026-11-18）

用户于 2026-11-18 回复「接受，合并」：接受本票，并授权本地合入 `main`。`main` 从 `02d829fcc949dd50e8da2da94be84eb95ce50741` 以 `git merge --ff-only` 快进到 `int/p2-git-86` 的 `7a33cf31902999efe886b536f2fcd917f7b57117`，无冲突。产品树与通过完整 `pnpm check` 的候选 `b20e2293b` 相同，复用该次检查，[合入回读](../deliveries/86-p2-git/main-merge.json)。证据全部是自动证据，没有原生界面验收。未推送、未写 GitHub。
