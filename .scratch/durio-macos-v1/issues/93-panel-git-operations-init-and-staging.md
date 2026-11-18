# 93：面板写操作通路：初始化 Git、暂存、取消暂存、放弃更改

ID: 93
Type: task
Status: ready-for-agent
State: closed
Resolution: completed（2026-11-18 用户接受）
Assignee: none
Blocked by: 90
Parent: 86
Stage: P2
GitHub: none
GitHub last known: not-created
Sync: pending（2026-11-18 用户接受、本地 closed／completed 并合入 main；远端恢复并获授权后创建真实映射、同步实现／验收／关闭并回读）
Updated: 2026-11-18（用户接受，本地合入 main）

父规格：[86：P2 Git](86-p2-git-operations.md)。沿用其已确认范围、领域契约、测试接缝与授权边界；编号为本地编号。

**What to build:** 用户可以在 durio 里初始化仓库、按文件暂存与取消暂存、确认后放弃某个文件的更改。这是面板第一组写操作，同时建立「面板操作在执行边界内运行一条 git 命令并留下两段式记录」的通路。

**Blocked by:** [90](90-uncommitted-changes-and-diff-targets.md)。

## Acceptance criteria

- [x] 面板发起的每个 Git 操作都是系统 git 的一条非交互命令，在该 Workspace 的执行边界内运行；隔离自检未通过或工具链不一致时不执行并说明原因。
- [x] 命令以参数数组传递、不经 shell，文件路径作为路径参数而非选项被解释；带空格、前导连字符或非 ASCII 字符的文件名同样正确。
- [x] 每个操作先登记意图、再登记结果（成功或失败、原始输出、前后 HEAD）；记录写不下时不执行。
- [x] 非 Git 目录在 CommitBox 位置显示「初始化 Git…」；初始化后目录成为仓库，既有文件内容不变，状态随即可见。
- [x] 在「仓库未提交改动」里勾选与取消勾选即暂存与取消暂存整个文件；文件树右键菜单提供同样的操作。
- [x] 外部做的部分暂存在面板展示与刷新后保持原样，只有用户对该文件显式操作时才改变。
- [x] 「放弃更改」需确认，确认框写明将丢失的内容；取消则不发生任何变化。
- [x] 这些操作不建立改动批次，也不占用 Agent 的写入归属。

## Scope and verification

不含提交、分支与合并类操作。不提供 hunk／行级暂存。

验证沿用[父规格的 Testing Decisions](86-p2-git-operations.md#testing-decisions)：接缝 ①（经真实执行监督器）与 ③；为场景 4 的「部分暂存原样保留」提供前提。领域依据：[票 41](41-git-operations-surface.md#answer) Q1／Q3、[票 22](22-project-workbench.md#answer)「文件树」、[票 25](25-isolation-route.md#answer)。 本票通过只证明本切片，不自动宣告 P2「Git 操作面」行通过。

## Comments

- 2026-11-14 fresh merger：八项自动验收及关闭条件成立，现已技术关闭（待用户接受），详见[集成记录](../deliveries/86-p2-git/93/MERGER.md)。96／97前置满足；场景4仅部分暂存保持前提通过，仍待96的提交断言。历史外层SOURCE_CHANGED、四次未接受变异与失败原件保留。

- 2026-11-14 A1 自动验收完成：上述勾选仅代表[逐项自动证据](../deliveries/86-p2-git/93/README.md#逐项验收)，不代表原生界面接受或集成关闭。15 组有效 RED；当前 GitPanel 22 例、纯视图 11 例及监督器 30 例基线通过；111 宿主相关＋30 监督器覆盖率运行通过。107 个变更函数 CRAP 全部 <10（最大 9.0011），84 个唯一当前接受变异 K（66 工具、18 语义），4 条历史存活/非接受原件保留。正在正常完整 hook 提交，State 保持 open；merger 须先同步最新 INT 并验证。

- 2026-11-14：A1 从集成产品 `4541715f4f0ee3c176d297c80b6c63fef9c9fe9b` 的独立票树开始实现，保持 open。原始证据与恢复检查点在 `/Users/nineofour/Durio-artifacts/p2-git-86/93/`，行动与理由见[交付日志](../deliveries/86-p2-git/93/ACTIONS.md)。初始化、意图不可写拒绝、记录回读及常规暂存／取消暂存已有有效 RED／GREEN；其余验收与度量未完成。
- 2026-11-14 自主裁定：面板仍只运行系统 Git 的一条命令，程序与参数不经 shell；文件参数同时使用 literal pathspec 和 `--`，避免把实际名为 `*.txt` 或 `:(glob)*` 的文件解释为范围。原始 stdout／stderr 字节先保存在 Blob，界面才按各流分别解码；非零退出、监督器失联和 HEAD 读取缺口分别呈现，不解析 Git 文案决定结局。依据为票 86「Git 操作模块」与仓库两段式记录、Blob 库约定。
- 2026-11-14 自主裁定：外部gitdir/commonDir不因读取识别或`.git`指针而自动获得执行授权。独立gitdir与linked worktree在现有精确Workspace规则允许metadata写入后可暂存/取消暂存；默认拒绝、授权允许、换指针不扩权均有真实Seatbelt证据。沿用票25的边界与既有规则入口，不新增隐式授权或审批入口。
- 2026-11-14 自主裁定：放弃未暂存重命名的新路径时，一条Git命令只能删除所选新路径，不能同时完整逆转旧/新两路径。确认文案明确新文件永久删除、原路径仍为删除且刷新后可单独恢复；真实测试依次验证两次显式操作，不宣称一次撤销整个重命名。
- 2026-11-14 自主裁定（测试范围）：依票86 Testing Decisions保留三处既有接缝，不新增TSX/React组件测试辅助；新增呈现判断进入纯视图函数。mutator对实际变更代码采证，原字节未改的旧JSX表达式以固定基线diff/AST映射列为未变范围；CRAP仍覆盖完整变更函数并要求<10。原生界面走查未运行。

- 2026-11-18 用户裁定（用户回复「裁定项目都按你推荐」；以下是协调者的推荐，经此批准）：仓库根在上级的子目录 Workspace 里，暂存、取消暂存、放弃、提交、分支、标记已解决、继续、中止由宿主判为不可用并引导「打开仓库根」，这一现行为被接受，作为票 86 §3 的澄清。执行边界覆盖不到上级的 `.git`，这些命令在边界内必然失败；不为此扩大执行边界。状态、diff 与历史的读取仍覆盖子路径。本条只追加 Comments，不改 State。

## Delivery record

- A1 来源分支：`ticket/93-panel-git-operations-init-and-staging`；产品提交 `78961c09ffce7135ec21e72ee0f189b643386e6a`，tree `565512060ffb216ea0fec0c7695589fbcf13b59b`。
- 已完成八项自动验收、15 组有效 RED／GREEN、107 个变更函数 CRAP <10（最大 9.0011）、84 个唯一当前接受 K（66 工具＋18 语义）；历史失败和存活原样保留。证据与自主裁定见[交付记录](../deliveries/86-p2-git/93/README.md)。
- 正常完整 hook `pnpm check` PASS：前端 488、Gateway 48、脚本 145、Rust 1194 passed／26 原有 ignored。外层 receipt 因正常提交改变 Git HEAD 为 SOURCE_CHANGED；708 个输入前后哈希无差异，61 个暂存文件等于提交内容，精确证明随交付保存。
- 仅为 P2 场景 4 提供外部部分暂存保持的前提，提交内容仍待 96；其它场景和 Git 操作面不自动通过。无原生界面、真实模型或用户接受证据。
- fresh merger 已同步并正常快进集成 `ff5eeda2e6e283b605885abf4fb831d229b44023`，tree `503f23a4d5c0e923c666766b0c6431a1cff373e2`；来源完整hook1220／0／26＋502／48／145通过，INT稳定30监督器＋127宿主＋83视图全PASS。尾迁移、冲突静态行、历史面板与协议12均保留，技术关闭（待用户接受）；[merger证据及正常回收](../deliveries/86-p2-git/93/MERGER.md)。未推送、未合main、未写GitHub。

- 2026-11-18 自主裁定（评审修复 P-1，依据：票 22 Answer「Git 识别」（子目录显示「仓库根在上级」并附「改为打开仓库根」）→ 规格 86 US2／§1 → 票 96 A1／A4 与 99 限制的既有做法（子目录 Workspace 的执行边界够不到上级仓库元数据，实测 git 在边界内报 `unable to get current working directory`）→ 最小可逆）：仓库根在所选 Workspace 之上时，面板写操作（暂存、取消暂存、放弃、提交、创建／切换／跟踪分支、标记为已解决、继续、中止）由宿主判为不可用，原因统一为「仓库根在上级，执行边界够不到仓库元数据；请改为打开仓库根后操作」，派发前拒绝、不登记、不拉起 git。同一判定 `git_read::writes_unavailable` 供 `GitRepository.writesUnavailable`（文件动作、CommitBox、「改动」页签头、冲突行）、BranchPicker 的 `unavailable`、`GitInProgress` 的继续／中止原因与派发前预检共用。动作自身的原因（例如仍有未解决冲突、范围外已暂存内容）先说，都满足后才引导打开仓库根，所以既有子目录用例的原因不变；99 的子目录继续用例在全部冲突解决后原期望「可继续」，现改为期望引导打开仓库根，并在打开仓库根后断言可继续（规格驱动，不降低）。「让 durio 解决」只改工作文件，照常可用。证据：`/Users/nineofour/Durio-artifacts/p2-git-86/review-fixes/`（red-p1-host-2／red-p1-view → green-p1-host／green-p1-view）。本条只追加 Comments，不改 State。
- 评审修复（2026-11-18）：`fix/86-review-fixes` 经 fresh merger 正常快进并入 INT `e389755560afac61b390202084320ba1f19d8c18`（tree `1700c2887`），INT 经 heavy.sh 完整 `pnpm check` exit 0；P-1 `61ab8bcd3`：子目录 Workspace 的面板写操作由宿主 `git_read::writes_unavailable` 一处判为不可用并引导打开仓库根，派发前拒绝、不登记，`red-p1-host-2`／`red-p1-view`→`green-p1-host`／`green-p1-view`；证据 `/Users/nineofour/Durio-artifacts/p2-git-86/review-fixes/`，[实现交付](../deliveries/86-p2-git/review-fixes/README.md)、[集成审计](../deliveries/86-p2-git/review-fixes/MERGER.md)。State 不变。

## Acceptance and main integration record（2026-11-18）

用户于 2026-11-18 回复「接受，合并」：接受本票，并授权本地合入 `main`。`main` 从 `02d829fcc949dd50e8da2da94be84eb95ce50741` 以 `git merge --ff-only` 快进到 `int/p2-git-86` 的 `7a33cf31902999efe886b536f2fcd917f7b57117`，无冲突。产品树与通过完整 `pnpm check` 的候选 `b20e2293b` 相同，复用该次检查，[合入回读](../deliveries/86-p2-git/main-merge.json)。证据全部是自动证据，没有原生界面验收。未推送、未写 GitHub。
