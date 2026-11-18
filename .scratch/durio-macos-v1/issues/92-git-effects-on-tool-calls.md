# 92：Git 效果记在 ToolCall 上

ID: 92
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

**What to build:** Agent 在 Run 里让仓库发生了变化（提交、切换或增删分支、改写历史、开始或结束合并类操作）时，会话时间线上对应的 ToolCall 显示这次 Git 效果。

**Blocked by:** [88](88-git-identification-and-tree-status.md)。

## Acceptance criteria

- [x] Run 的工作目标是 Git Workspace 时，每次 ToolCall 派发前与结果到达后各取一份观察快照（HEAD、当前分支、本地分支引用、进行中的 Git 操作）；非 Git Workspace 不观察。
- [x] 脚本化 Run 依次提交、切换分支、改写历史后，三种 Git 效果各自记在对应的 ToolCall 上，新提交带 SHA（P2 场景 13 的记录部分）。
- [x] ToolCall 记录区分三种取值：有效果、无变化、未采集（带原因）；快照读取失败记为未采集且不影响该 ToolCall 的执行与结果（P2 场景 14 的未采集部分）。
- [x] 同一时段该 Workspace 有运行中的终端实例时，Git 效果标「归属不确定」。
- [x] Git 效果随 ToolCall 记录持久化，重开应用后可读回；沿用 ToolCall 到 ModelRequest 的既有关联，不新建到 Trace 的关联。
- [x] 会话时间线上该 ToolCall 显示效果摘要、「归属不确定」与「未采集」；界面写明不跟踪 index、stash、远端引用与仓库配置。
- [x] 文案只表述「发生在该 ToolCall 期间」，不声称由 Agent 造成。

## Scope and verification

面板操作造成的「归属不确定」、提交历史里的 durio 标记与「操作记录」列表在票 100。Provider 原生工具执行的粒度降级不在本票。

验证沿用[父规格的 Testing Decisions](86-p2-git-operations.md#testing-decisions)：接缝 ②，由假上游脚本化 bash 中的 git 命令；场景 13、14。领域依据：[票 41](41-git-operations-surface.md#answer) Q8。 本票通过只证明本切片，不自动宣告 P2「Git 操作面」行通过。

## Delivery record（2026-11-14，技术关闭，待用户接受）

- 来源分支 `ticket/92-git-effects-on-tool-calls`；实现产品 `e597eb9ec81fed280aa8c11e100b6896cfe47e15`，冻结交回 `374204aa751d2ae3d5288d7acf7daa6773ca8916`；同步并集成后的产品 `17bed633badc6ed1aa1ce361ee83d89a99534ba8`，tree `75e5dc673f4fe842716495ef7cd5133dd9ccf305`。
- 七项验收逐项映射见[实现交付](../deliveries/86-p2-git/92/README.md#自动验收)。13 组有效 RED、最终宿主／迁移／生命周期基线及 41 项视图 GREEN、36 函数 CRAP 最大 9.0、dryer 无 ≥0.8 重复；44 有效 K＋1 等价存活及历史失败原件均保留。合并后 35 函数字节不变，组合协议生成函数刷新 CRAP 为 3、覆盖率 100%。
- 来源合并提交正常完整 `pnpm check` PASS：Rust 1186 passed／0 failed／26 原有 ignored，desktop 480、Gateway 48、scripts 145 全通过。INT 独立 target 聚焦 339 passed／4 原有 ignored＋前端 41 passed，输入和原始产物哈希一致；首次计划漏选两个用例的 `INCOMPLETE` 保留，补齐筛选后得到完整 PASS。91→92 迁移顺序与三个旧 schema 回归均核验通过。
- P2 场景 13 只通过 ToolCall 记录切片，历史跳转待 100；场景 14 的未采集切片及终端交叠归属通过，面板并发归属待 100。两项整场景保持未完成，不代表 P2 Git 整体验收，父规格 86 保持 open。
- 原始证据 `/Users/nineofour/Durio-artifacts/p2-git-86/92/`；[集成记录及机器索引](../deliveries/86-p2-git/92/MERGER.md)。343 份 ignored 原件和刷新副本保全后，干净且无占用的来源 worktree 正常回收，分支保留。
- 沿用既有自主裁定，merger 未新增产品裁定。未运行原生 UI、真实 Provider／模型、真实凭证／Keychain／TCC 或默认应用数据区；未推送、未合 main、未写 GitHub；最终候选双轴评审与完整检查仍待后续。

## Comments

- 2026-11-14 自主裁定：按票41的前后观察定义，新提交取本地分支及HEAD的可达提交差集；切到既有分支不伪造新提交。分支快进到已有提交单列「分支前移」，不误报无变化或历史改写；不扩展面板写操作范围。文件工具跨步骤观察，步骤之间停止也保存已观察事实，服务类ToolCall沿同一契约。
- 2026-11-14 实现进展：`ticket/92-git-effects-on-tool-calls` 的11项宿主／真实Run切片、旧库迁移与三态重开回读通过；41项纯视图用例通过。覆盖率带受影响生命周期回归74 passed／1既有ignored，36个变更产品函数CRAP均<10、dryer无≥0.8重复。变异和正常提交检查尚在进行，State保持open。逐项验收、原始失败与边界见[本票交付](../deliveries/86-p2-git/92/README.md)。共享README／SYNC留merger同步。
- 2026-11-14 自主裁定：游离HEAD上提交也会改变观察到的GitHead，因此时间线把该类事实统一写为「HEAD／分支变化」，不把detached→detached误称为切换分支；协议与观察逻辑不变。既有纯视图用例扩展该场景，`red-view-head-wording`有效失败后`green-view-head-wording`41项通过；受影响TS变异随最终检查刷新。

- 2026-11-14 实现验证收口：最终22项宿主／迁移／生命周期基线、41项视图检查通过；35工具候选为34有效K＋1已证明等价，另10语义候选全部K。36个变更产品函数CRAP最大9.0，dryer无≥0.8重复。证据摘要及逐项比较已冻结在本票交付目录，当前进行正常提交完整hook；保持open待merger集成核对。

- 2026-11-14 实现交回：产品提交 `e597eb9ec81fed280aa8c11e100b6896cfe47e15` 已经正常完整pre-commit `pnpm check`通过（exit0、暂存/提交tree一致）。逐项验收、44个有效变异K＋1项等价证明、36函数CRAP<10及原始日志哈希均在[交付目录](../deliveries/86-p2-git/92/README.md)。保持open，等待merger合入当前INT及受影响验证；未推送/合main/原生UI/真实Provider验收。

- 2026-11-14 fresh merger：逐项验收、有效 RED/GREEN、度量／变异、正常完整 hook 和并入后检查成立，92 本地技术关闭（待用户接受）；主题 README/SYNC 与场景切片同步，原始失败和等价存活保留。

- 2026-11-18 用户裁定（用户回复「裁定项目都按你推荐」；以下是协调者的推荐，经此批准）：「新提交」按本地分支及 HEAD 的可达差集计算的语义被接受。Agent 在 Run 期间把远端跟踪分支快进、合并或检出为本地分支时，由此进入本地分支的他人提交也记为「新提交」，并在提交历史带 durio 标记。标记表述的是「这次 ToolCall 期间出现在本地分支」（票 86 User Story 61「追到是哪次模型调用引发的」），不表述作者。这一情形由协调者读 `git_read/observation.rs` 的 `new_commits` 确认，没有实跑，也没有核对是否已有专门用例。本条只追加 Comments，不改 State。

## Acceptance and main integration record（2026-11-18）

用户于 2026-11-18 回复「接受，合并」：接受本票，并授权本地合入 `main`。`main` 从 `02d829fcc949dd50e8da2da94be84eb95ce50741` 以 `git merge --ff-only` 快进到 `int/p2-git-86` 的 `7a33cf31902999efe886b536f2fcd917f7b57117`，无冲突。产品树与通过完整 `pnpm check` 的候选 `b20e2293b` 相同，复用该次检查，[合入回读](../deliveries/86-p2-git/main-merge.json)。证据全部是自动证据，没有原生界面验收。未推送、未写 GitHub。
