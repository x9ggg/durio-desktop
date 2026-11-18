# 96：提交

ID: 96
Type: task
Status: ready-for-agent
State: closed
Resolution: completed（2026-11-18 用户接受）
Assignee: none
Blocked by: 87, 93
Parent: 86
Stage: P2
GitHub: none
GitHub last known: not-created
Sync: pending（2026-11-18 用户接受、本地 closed／completed 并合入 main；远端恢复并获授权后创建真实映射、同步实现／验收／关闭并回读）
Updated: 2026-11-18（用户接受，本地合入 main）

父规格：[86：P2 Git](86-p2-git-operations.md)。沿用其已确认范围、领域契约、测试接缝与授权边界；编号为本地编号。

**What to build:** 用户在 CommitBox 里写提交信息并提交已暂存的内容。提交用用户自己的身份，仓库的 hook 照常运行；失败时看到原始输出。

**Blocked by:** [87](87-git-environment-and-agent-convention.md)、[93](93-panel-git-operations-init-and-staging.md)。

## Acceptance criteria

- [ ] 提交内容恰好是 index：外部做的部分暂存只提交已暂存的部分，工作区余下的修改仍在（P2 场景 4）。
- [ ] 提交前列出将提交的文件；index 为空时不能提交；提交信息必填并原样成为提交信息（含多行、引号与非 ASCII 字符）。
- [ ] 含待审阅改动的文件可以提交，CommitBox 提示数量；提交后这些文件的审阅状态不变（P2 场景 5）。
- [ ] 有未保存缓冲时列出清单；提交内容是磁盘版本，不含缓冲（P2 场景 5）。
- [ ] 缺少作者姓名或邮箱时在派发前拒绝并给出指引，仓库不发生变化。
- [ ] hook 失败、仓库强制签名时提交失败：界面显示 git 的原始输出，index 不变，结果记录为失败（P2 场景 6）。
- [ ] 成功的提交在两段式记录的结果里带提交 SHA；状态与提交历史随即刷新。
- [ ] 不提供 `--no-verify`、amend 与「生成提交信息」。

## Scope and verification

合并进行中的预填合并信息在票 99。

验证沿用[父规格的 Testing Decisions](86-p2-git-operations.md#testing-decisions)：接缝 ①③；场景 4、5、6。领域依据：[票 41](41-git-operations-surface.md#answer) Q3。 本票通过只证明本切片，不自动宣告 P2「Git 操作面」行通过。

## Delivery record

- 实现分支：`ticket/96-commit`；产品提交 `5b1bd7d66105718b26a8acd56e3ffd26313ce4a0`（tree `00cc664a3`）；同步当前 INT `a45751dce` 的合并提交 `06a64d85e6639264a04b69be9aefa1387e1120bc`；正式交回（docs）`86c05ad5c6fde0fa06a9eac15def53b4f090a86a`；起点 `ff5eeda2e`。
- `int/p2-git-86` 正常快进到 `86c05ad5c`（tree `3be27af1a`），INT 上经 heavy.sh 完整 `pnpm check` exit 0（Rust 1243／0／26 既有 ignored，desktop 518、Gateway 48、fixtures 145）。
- 证据：[实现交付](../deliveries/86-p2-git/96/README.md)（八条验收逐项绑定，9 份有效 RED、GREEN、17 函数 CRAP 最高 9.0027、41 有效 K＋2 等价存活）；[merger 记录与变异审计](../deliveries/86-p2-git/96/MERGER.md)；原件根 `/Users/nineofour/Durio-artifacts/p2-git-86/96/`。
- 覆盖 P2 场景 4、5、6，自动通过；不宣告 P2「Git 操作面」整行通过。
- 限制：未运行原生 UI、真实模型／Provider、默认应用数据区、真实 Keychain／签名身份／TCC，强制签名用失败签名程序模拟；合入 INT 时一次 `free_port` 竞态失败（无关用例，原样重试通过）作为历史失败保留，未定因、未修复。自主裁定 A1–A5 见下方 Comments。
- 评审修复（2026-11-18）：`fix/86-review-fixes` 经 fresh merger 正常快进并入 INT `e389755560afac61b390202084320ba1f19d8c18`（tree `1700c2887`），INT 经 heavy.sh 完整 `pnpm check` exit 0；P-4 `c570fbd9f`：缺作者身份仍派发前拒绝、git 不运行，但每次拒绝留一条「未启动」失败记录并带指引（41 Q9 场景 6），原 `records().is_empty()` 断言按规格改为三条记录，`red-p4`→`green-p4`；S-H2 `5baf8ad69` 提交与继续共用一处全仓库未解决冲突计数；证据 `/Users/nineofour/Durio-artifacts/p2-git-86/review-fixes/`，[实现交付](../deliveries/86-p2-git/review-fixes/README.md)、[集成审计](../deliveries/86-p2-git/review-fixes/MERGER.md)。State 不变。

## Comments

- 2026-11-14 自主裁定（A1）：票 41 Answer Q3 要求原样提交整个 index，票 22 Answer「打开、身份与 Git 识别」及「多 Workspace 下的 Git 界面与两种审阅范围」（行 100／165）要求操作当前选定 Workspace、提供「改为打开仓库根」。二者交界采用派发前核对整个 Repository：若 index 含 Workspace 范围外的已暂存内容或未解决冲突，拒绝并指引打开仓库根；不静默部分提交。真实拒绝与根目录继续证据在本票交付中登记。本条不改父规格或已决 Answer。
- 2026-11-18 自主裁定（A2）：宿主在派发前也拒绝空 index 与空白提交信息（边界校验，与 CommitBox 一致）。理由：提交使用 `--cleanup=verbatim` 原样保留信息，此模式下 git 不会拒绝空或纯空白信息；只靠界面会留下宿主入口的缺口。
- 2026-11-18 自主裁定（A3）：身份预检读取本次授权生成、边界内 git 实际使用的账户配置（`GIT_CONFIG_GLOBAL`，只含账户的 user.name／user.email）与仓库共享配置 `commondir/config`；空白值视为缺失（git 本身拒绝空身份）。不评估 `includeIf` 条件与 `config.worktree`：只会在这些少见配置下多拒绝，不会让 git 以自动推断的身份提交。依据：真实 RED 证明缺 user.name 时边界内 git 会用推断身份 exit 0 提交。
- 2026-11-18 自主裁定（A4）：沿用 A1，Workspace 内的未解决冲突同样在派发前拒绝，指引先标记已解决；范围外冲突或已暂存内容（含从范围外重命名进来的旧路径）指引打开仓库根。
- 2026-11-18 自主裁定（A5）：hook 失败、强制签名失败、提交后审阅状态不变、未保存缓冲不入提交，均由 git 与既有两段式记录原生满足，本票未改产品代码，因此只有通过的行为测试、没有 RED；变异中相关语义点仍需被这些测试杀死。`--no-verify`／amend／生成提交信息不提供：协议 `GitPanelAction::Commit` 只携带 `message`，参数固定。
- 2026-11-18（fresh merger）：来源已含 INT `a45751dce`，INT 正常快进到 `86c05ad5c`；该 tree 比合并提交 hook 验证的 tree 多一笔文档提交，故在 INT 经 heavy.sh 重跑完整 `pnpm check`，exit 0。变异审计：41 K 均有 receipt 与 compare KILLED；2 个存活（`add_file` 的 force 标志）在新建空 `Config` 上每级只添加一次，按 git2／libgit2 语义等价；5 个无 receipt 的 overlay 结果不计，同位置已有有效 K；未运行的 eof 标志与基线逐字相同，不属于本票变更，本行的变更部分已被杀死。满足关票条件，技术关闭，待用户接受；[merger记录](../deliveries/86-p2-git/96/MERGER.md)。

- 2026-11-18 自主裁定（评审修复 P-4，依据：票 41 Q9 场景 6 原文「hook 失败、缺作者身份、仓库强制签名 → 提交失败并显示原输出，index 不变，记录为失败」，41 优先于规格 86 §3「缺少作者身份时在派发前拒绝」；两者同时满足）：缺作者身份仍在派发前拒绝、git 不运行，但与 hook 失败、强制签名一样留下一条两段式记录：意图照常登记，结果为「未启动」并带缺失项与设置指引（没有 git 输出，指引即用户看到的原因）。index 为空、提交信息为空、范围外内容与未解决冲突的派发前拒绝不在 Q9 的三种失败里，仍不登记。原用例末尾「拒绝不留记录」的断言按 Q9 改为三次拒绝各有一条未启动记录且保留指引（规格驱动的行为变化，不是删减）。证据：`/Users/nineofour/Durio-artifacts/p2-git-86/review-fixes/red-p4` → `green-p4`。本条只追加 Comments，不改 State。

- 2026-11-18 自主裁定（第二轮评审修复 F1，依据：CODING_STANDARDS「一个结论只有一个来源」「一个决定只放一处」→ 既有 `GitInProgress.continueUnavailable`／`GitBranch.unavailable` 做法 → 最小可逆）：由仓库状态决定的提交不可用原因由宿主随状态下发（`GitRepository.commitUnavailable`，`git_read::panel::commit_unavailable` 一处判定），派发前预检直接用派发时读到的同一份状态里的这一句拒绝；CommitBox 只呈现它。先后以宿主为准：index 含 Workspace 以外内容（A1）→ 整个仓库仍有未解决冲突（票 95）→ 没有已暂存改动且不在合并中 → 仓库根在上级。是否在合并取 `GitRepository.operation`，不再由视图按 `mergeMessage` 推断。视图本地只保留状态未到、操作进行中、提交信息为空（协调者裁定）；空信息的边界拒绝（A2）保留，排在状态原因之后，使宿主与视图对同一状态给出同一句（可见变化：子目录 Workspace 且信息为空时，宿主拒绝原因由「请填写提交信息」变为引导打开仓库根，与视图一致）。状态原因去掉「，未提交」后缀，因为它也是派发前的说明。连带的「能否暂存」（视图 `[...unstaged, ...untracked]` 与宿主 `working_changes`）未收敛：视图是按宿主下发的分组呈现，宿主派发前按同一分组做边界核对；要让视图只呈现结论需按文件下发动作清单，协议改动明显大于收益。证据：`/Users/nineofour/Durio-artifacts/p2-git-86/review-fixes-2/` `red-f1-host`、`red-f1-view` → `green-f1-host`、`green-f1-view`。本条只追加 Comments，不改 State。

- 2026-11-18 用户裁定（用户回复「裁定项目都按你推荐」；以下是协调者的推荐，经此批准）：P-4 的文案被接受：缺作者身份时界面保留「Git 操作未启动：…」。该操作照常进入操作记录，结局是未启动并带指引；「未启动」如实表述 git 没有运行，视作满足票 41 Q9 的「记录为失败」。本条只追加 Comments，不改 State。

## Acceptance and main integration record（2026-11-18）

用户于 2026-11-18 回复「接受，合并」：接受本票，并授权本地合入 `main`。`main` 从 `02d829fcc949dd50e8da2da94be84eb95ce50741` 以 `git merge --ff-only` 快进到 `int/p2-git-86` 的 `7a33cf31902999efe886b536f2fcd917f7b57117`，无冲突。产品树与通过完整 `pnpm check` 的候选 `b20e2293b` 相同，复用该次检查，[合入回读](../deliveries/86-p2-git/main-merge.json)。证据全部是自动证据，没有原生界面验收。未推送、未写 GitHub。
