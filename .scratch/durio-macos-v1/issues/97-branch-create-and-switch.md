# 97：分支创建与切换

ID: 97
Type: task
Status: ready-for-agent
State: closed
Resolution: completed（2026-11-18 用户接受）
Assignee: none
Blocked by: 93
Parent: 86
Stage: P2
GitHub: none
GitHub last known: not-created
Sync: pending（2026-11-18 用户接受、本地 closed／completed 并合入 main；远端恢复并获授权后创建真实映射、同步实现／验收／关闭并回读）
Updated: 2026-11-18（用户接受，本地合入 main）

父规格：[86：P2 Git](86-p2-git-operations.md)。沿用其已确认范围、领域契约、测试接缝与授权边界；编号为本地编号。

**What to build:** 用户在 BranchPicker 里从当前位置创建并切换到新分支，或切换到已有分支。未提交的内容不会被静默清理；Agent 还在写入时不能切换。

**Blocked by:** [93](93-panel-git-operations-init-and-staging.md)。

## Acceptance criteria

- [ ] BranchPicker 列出本地分支与远端跟踪分支，标出当前分支；被其他 worktree 占用的分支带标签且不可切换。
- [ ] 「创建分支」从当前 HEAD 创建并切换，工作区与 index 原样（P2 场景 7）；名称不合法或已存在时拒绝并说明。
- [ ] 选择远端跟踪分支时创建同名本地分支并跟踪它，不联网。
- [ ] 切换会覆盖未提交内容时被拒：界面列出阻塞文件，只提供「取消」与「先去提交」，工作区与 index 不变（P2 场景 7）。
- [ ] 该 Workspace 有未收束的写入 Run 时切换不可用并说明原因；切换执行期间持有写入归属，与 Agent 写入、恢复串行（P2 场景 8 的切换部分）。
- [ ] 有未保存缓冲时先走既有的未保存门控。
- [ ] 切换后：干净缓冲按磁盘新内容重载，脏缓冲进入冲突状态，版本变化的待审阅文件刷新审阅（P2 场景 9 的重载部分）；批次与检查点不被删除或改写。
- [ ] 游离 HEAD 时可以提交，并提供「从这里创建分支」。

## Scope and verification

不提供强制切换、自动 stash、丢弃后切换、检出任意提交、分支删除与重命名。切换前不自动建检查点。

验证沿用[父规格的 Testing Decisions](86-p2-git-operations.md#testing-decisions)：接缝 ①②③；场景 7、8、9。领域依据：[票 41](41-git-operations-surface.md#answer) Q4、[票 09](09-file-git-recovery.md#answer)。 本票通过只证明本切片，不自动宣告 P2「Git 操作面」行通过。

## Delivery record

- 实现分支：`ticket/97-branch-create-and-switch`；产品提交 `d39a7302f54e3c2ed97d3ef9d006e27d92970bf8`（tree `24d7a9f03`）；同步 INT `6961343` 的合并提交 `00fd256b59bd27c8ddf5c5d1ae156a3b6f7e8163`；接续用例提交 `ed84a45859dc7d97cf04d93b3ee9647ea0605985`（tree `d91a70634`，起点 INT `0c3accb68`，仅测试与交付文档）；起点 `12b200af3`。
- `int/p2-git-86` 先后快进到 `00fd256b5` 与 `ed84a4585`。`ed84a4585` 的完整 hook 没有留下 stagedTree 记录，无法按哈希复用，因此在 INT 经 heavy.sh 重跑完整 `pnpm check`：exit 0（Rust 1244／0／26 既有 ignored，desktop 518、Gateway 48、fixtures 145；新用例在其中通过）。
- 证据：[实现交付](../deliveries/86-p2-git/97/README.md)（八条验收逐项绑定，8 份有效 RED、GREEN、CRAP 最高 9.0、Rust 11 K、TS 当前站点 29 K＋3 等价存活）；[merger 记录与 TS 变异逐站点审计](../deliveries/86-p2-git/97/MERGER.md)；原件根 `/Users/nineofour/Durio-artifacts/p2-git-86/97/`。
- 覆盖 P2 场景 7、9，自动通过；场景 8 只通过切换部分（「中止」待 99）。不宣告 P2「Git 操作面」整行通过。
- 限制：第八条「游离 HEAD 时可以提交」由 96 的提交动作原生满足，只有 GREEN、没有 RED，本票为此没有改产品代码，也就不涉及 CRAP／变异（裁定 A3）。读取阻塞文件失败时 `switchBlockers` 为空，Git 原始输出仍保留；面板自身收束未确认时不单独保留写入归属。未运行原生 UI、真实模型／Provider、默认应用数据区、真实 Keychain／签名／TCC。自主裁定 A2、A3 和协调者裁定见下方 Comments。
- 评审修复（2026-11-18）：`fix/86-review-fixes` 经 fresh merger 正常快进并入 INT `e389755560afac61b390202084320ba1f19d8c18`（tree `1700c2887`），INT 经 heavy.sh 完整 `pnpm check` exit 0；S-H3 `87c0e9654`：BranchPicker 行可用性 `GitBranch.unavailable` 由宿主与切换预检同一处给出，视图只呈现，`red-sh3-host`／`red-sh3-view`→`green-sh3-host-2`／`green-sh3-view`；S-H1 `ccdf9a807` 会移动工作文件的动作由宿主 `Reach` 一处分类（`movedFiles`）；证据 `/Users/nineofour/Durio-artifacts/p2-git-86/review-fixes/`，[实现交付](../deliveries/86-p2-git/review-fixes/README.md)、[集成审计](../deliveries/86-p2-git/review-fixes/MERGER.md)。State 不变。

## Comments

- 2026-11-18 自主裁定（实现者 A2）：
  - 名称不合法／已存在、目标分支不存在／是当前分支／被其他 worktree 占用、远端跟踪分支的同名本地分支已存在，均在派发前由读取模块判定并拒绝（返回说明，不登记面板操作记录）；依据 86「创建分支：只从当前 HEAD」与 93 既有「派发前拒绝」做法，避免解析 git 文案。
  - 切换被拒的阻塞文件：Git 以非零退出拒绝后，由读取模块计算「HEAD 与目标提交之间不同、且在 index／工作区／未跟踪中有未提交内容」的文件，随结果记为 `switchBlockers`；不解析 stderr、不重试、不追加强制参数。原始输出仍完整保留。
  - 写入归属：切换与跟踪在派发时以 `now_or_never` 取得该 Workspace 的写入归属（与 Restore 同一协调者、同一判定），并随独立的结果收束任务持有到结果记下；调用方取消不提前释放。有停止未决（`unsettled_run`）或归属被占用时拒绝，BranchPicker 读取时显示同一原因（一处判定）。创建分支不移动文件，不取归属（86：面板操作除切换与中止外不取归属）。
  - 未保存门控：沿用发送任务的门控（同一记录决定的宿主入口），以 `purpose: 'switch'` 改写说明与按钮；「保留未保存修改并切换」不给标签打「任务只用了磁盘版本」。切换结束后编辑器按磁盘核对全部打开标签（干净重载、脏缓冲进入冲突），审阅沿用文件监听刷新。
- 2026-11-18 自主裁定（协调者裁定，merger 执行）：只集成，不技术关闭。来源 `ticket/97-branch-create-and-switch`／`00fd256b59bd27c8ddf5c5d1ae156a3b6f7e8163`（产品 `d39a7302f`，已合入 INT `6961343`）正常快进进入 `int/p2-git-86`，tree `a0f637825540aa485d6badcb904d6cd46e45c81a` 与合并提交正常完整 hook（`pnpm check` exit 0）验证的 stagedTree 相同。前七条验收已有保存的自动证据；第八条中「从这里创建分支」已有证据，但「游离 HEAD 时可以提交」的提交动作属票 96，96 尚未并入，没有证据。关票条件要求逐条有证据，所以本票保持 open。集成不阻塞其他条目，也最容易撤回。待 96 并入后，补一条「游离 HEAD 下面板提交成功」的自动用例（经 heavy.sh 保存 RED／GREEN），再审计关票。依据：ORIGINAL-REQUEST「关票条件与票据更新」；[merger 记录](../deliveries/86-p2-git/97/MERGER.md)。
- 2026-11-18 自主裁定（接续实现者 A3）：游离 HEAD 下面板提交由 git 与 96 的提交动作原生满足，本票未改产品代码，因此只有通过的行为测试、没有 RED。新增宿主用例 `committing_on_a_detached_head_stays_detached_at_the_new_commit`（合入 INT `0c3accb68` 后，经 heavy.sh 首跑即 PASS：`~/Durio-artifacts/p2-git-86/97/green-detached-commit-first-run/`；格式化后按提交字节重跑 `green-detached-commit/` PASS），断言产生以原 HEAD 为父的新提交、HEAD 仍游离并指向它、分支引用不动、BranchPicker 读到该 SHA；视图 `green-detached-view` 证明显示短 SHA 与「从这里创建分支」。无变更函数，CRAP／变异不适用。State 不改，关票审计留给协调者。
- 2026-11-18（fresh merger，关票审计）：INT 从 `0c3accb68` 正常快进到 `ed84a4585`。该提交的完整 hook 没有 stagedTree 记录，因此在 INT 经 heavy.sh 重跑完整 `pnpm check`，exit 0。逐条核对八条验收都有保存的自动证据；第八条两半：「从这里创建分支」对应 `green-create`、`green-branch-view`、`green-detached-view`，游离 HEAD 下面板提交对应 `green-detached-commit`，它的 227 项输入与 INT HEAD 逐字节相同。8 份 RED 为 TEST_FAILED，GREEN 为 PASS；第八条没有 RED，按 A3 和 96 A5 的先例接受。TS 变异逐站点审计：32 份 compare 的 receipt 哈希、基线、源码身份全部核对；当前站点 29 个 K 都有 receipt 和 compare，1 个 INVALID 原件保留，用 97 自己的用例诊断重新比较后为 KILLED；3 个存活（`?? ''`、`?? []`、`?? 'task'` 改成 `||`）在取值域内结果相同，判为等价；第一轮的 4 个存活在第二轮被杀死；editorView 旧行 1384 上的 2 个 K 已被新代码取代，作历史记录、不计入。满足关票条件，技术关闭，待用户接受；[merger记录](../deliveries/86-p2-git/97/MERGER.md)。

- 2026-11-18 自主裁定（评审修复 S-H3，依据：CODING_STANDARDS「一个结论只有一个来源」→ 99 A1 与本票 `unavailable` 的既有做法 → 最小可逆）：BranchPicker 每一行能否选由宿主给出（`GitBranch.unavailable`），与派发前预检同一处判定：本地行为「已是当前分支」或「已在其他 worktree 打开」，远端行为远端跟踪分支不存在、不属于已配置的远端或同名本地分支已存在。视图只按它禁用并显示原因，不再自行由 `current`／`occupiedAt` 推算；修复前远端分支的同名本地分支已存在时行仍可点、点后被拒。按文件的暂存／取消暂存／放弃按宿主分组呈现，宿主派发前按同一分组核对；视图里永不成立的冲突过滤删去。证据：`/Users/nineofour/Durio-artifacts/p2-git-86/review-fixes/`（red-sh3-host／red-sh3-view → green-sh3-host-2／green-sh3-view）。本条只追加 Comments，不改 State。

- 2026-11-18（第二轮评审修复 F4，无新产品裁定，依据 CODING_STANDARDS「结果如实列出被跳过的对象」）：Git 拒绝切换后阻塞文件读不出时（实测：从尚无提交的分支切出，没有 HEAD 可比），结果带 `switchBlockersUnread`「阻塞文件未读出：原因」，面板结果文字在 git 原始输出之后列出；此前静默为空列表、拒绝视图随之隐藏。旧记录缺该字段时按无（`serde(default)`）。证据：`/Users/nineofour/Durio-artifacts/p2-git-86/review-fixes-2/` `red-f4-host`、`red-f4-view` → `green-f4-host`、`green-f4-view`。本条只追加 Comments，不改 State。

## Acceptance and main integration record（2026-11-18）

用户于 2026-11-18 回复「接受，合并」：接受本票，并授权本地合入 `main`。`main` 从 `02d829fcc949dd50e8da2da94be84eb95ce50741` 以 `git merge --ff-only` 快进到 `int/p2-git-86` 的 `7a33cf31902999efe886b536f2fcd917f7b57117`，无冲突。产品树与通过完整 `pnpm check` 的候选 `b20e2293b` 相同，复用该次检查，[合入回读](../deliveries/86-p2-git/main-merge.json)。证据全部是自动证据，没有原生界面验收。未推送、未写 GitHub。
