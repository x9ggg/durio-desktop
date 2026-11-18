# 88：Git 识别与文件树状态

ID: 88
Type: task
Status: ready-for-agent
State: closed
Resolution: completed（2026-11-18 用户接受）
Assignee: none
Blocked by: none
Parent: 86
Stage: P2
GitHub: none
GitHub last known: not-created
Sync: pending（2026-11-18 用户接受、本地 closed／completed 并合入 main；远端恢复并获授权后创建真实映射、同步实现／验收／关闭并回读）
Updated: 2026-11-18（用户接受，本地合入 main）

父规格：[86：P2 Git](86-p2-git-operations.md)。沿用其已确认范围、领域契约、测试接缝与授权边界；编号为本地编号。

**What to build:** 打开目录后，durio 识别它与 Git 的关系，并在文件树上显示每个文件的 Git 状态与当前分支。状态随文件变化自动刷新，也能手动刷新；读不出来时显示原因。

**Blocked by:** None（无前置，可立即开始）。

## Acceptance criteria

- [x] 引入票 21 选定的 Git 读取库作为宿主读取项目仓库的唯一入口；宿主进程不调用 git 可执行文件。
- [x] 正确识别五种情况：普通仓库、linked worktree、仓库根在所选目录之上、目录内含嵌套仓库、非 Git 目录。
- [x] 仓库根在上级时显示「仓库根在上级：…」并提供「改为打开仓库根」，状态只含 Workspace 子路径内的条目。
- [x] 文件树显示来自主 Repository 的状态字母 M／A／U／D／R／C 与当前分支名（游离 HEAD 时为短 SHA）；嵌套仓库打标记且其内部不显示状态；非 Git 目录标「不是 git 仓库」、无字母。
- [x] 仓库配置了 hook、filter、fsmonitor 时，读取状态不执行其中任何程序（P2 场景 2）。
- [x] 状态读取失败时界面显示原因，不显示上一次的状态（P2 场景 3）。
- [x] 文件变化、仓库元数据变化与手动刷新都会触发重新读取；连续触发合并为一次，读取不阻塞界面。
- [x] 建立真实仓库测试夹具：用系统 git 在临时目录摆出所需状态，清除继承的 Git 路由环境变量并使用独立全局配置，供后续各票复用。

## Scope and verification

只读取与呈现文件树层面的状态。三组未提交改动的面板、Diff、提交历史与任何写操作不在本票。

验证沿用[父规格的 Testing Decisions](86-p2-git-operations.md#testing-decisions)：接缝 ①（宿主模块接口）与 ③（视图函数）；场景 2、3。领域依据：[票 22](22-project-workbench.md#answer)「打开、身份与 Git 识别」「文件树」、[票 21](21-macos-deployment.md#answer)、[票 25](25-isolation-route.md#answer)「宿主 Git 再执行」。 本票通过只证明本切片，不自动宣告 P2「Git 操作面」行通过。

## Delivery record（2026-11-14，实现交回）

- 实现分支：`ticket/88-git-identification-and-tree-status`；交付说明与逐项证据：[88 README](../deliveries/86-p2-git/88/README.md)，过程与无效尝试：[ACTIONS](../deliveries/86-p2-git/88/ACTIONS.md)。产品提交 `4595b66b93e54835ec5aacd5ef6de9cd05eab59f`，提交 hook 的完整 `pnpm check` PASS；原始日志与计数见交付 [检查记录](../deliveries/86-p2-git/88/full-check.json)。
- 自动验收沿用接缝 ①／③：27 个宿主／真实文件监听用例、13 个前端视图用例；Rust 45、TypeScript 31 个当前候选均有有效 KILLED 比较。原存活点已补充行为断言，冗余配置已删除；保留历史存活与无效记录。
- 表中勾选只表示本票自动切片已具备证据，State 保持 open，等待 merger 并入当前集成分支及检查后裁定技术关闭。场景 2 仅覆盖状态读取，Diff 由票 90 负责；未运行原生 UI、真实 Provider 或 P2 整体验收。
- 原始证据：`/Users/nineofour/Durio-artifacts/p2-git-86/88/`，不依赖待清理 worktree 内的 ignored 文件。未推送、未写 GitHub、未合 main。
- 评审修复（2026-11-18）：`fix/86-review-fixes` 经 fresh merger 正常快进并入 INT `e389755560afac61b390202084320ba1f19d8c18`（tree `1700c2887`），INT 经 heavy.sh 完整 `pnpm check` exit 0；S-H4 `3bc06f538`：游离 HEAD 文案收敛为 `gitHeadText`／`detachedHeadText` 唯一写法「游离 HEAD @短 SHA」（41 Q2），`red-sh4`→`green-sh4`；证据 `/Users/nineofour/Durio-artifacts/p2-git-86/review-fixes/`，[实现交付](../deliveries/86-p2-git/review-fixes/README.md)、[集成审计](../deliveries/86-p2-git/review-fixes/MERGER.md)。State 不变。

## Comments

### 自主裁定（2026-11-14）

- 游离 HEAD 在视图显示完整 SHA 的前 8 位；删除条目为只读说明行，不能对不存在的路径执行文件操作。
- 同一 Workspace 以 75 ms 内部窗口合并触发，最多一次在途读取与一次合并后续读取；切换 Workspace 立即使旧结果失效。该窗口不承诺大仓库读取时长。
- Git 元数据损坏显示失败原因并清空旧字母，同时保留 Workspace 文件监听以观察修复。未初始化 submodule 依据 index gitlink 标记；子模块内部改动及其坏配置不覆盖主 Repository 文件状态。

## Integration closeout（2026-11-14，技术关闭）

- 完整交回 `87ee8bc315ee75952bf650284628d222d4c815cf` 先合入当前 INT，保留同一 Git 依赖说明与两套测试模块声明；正常合并提交 `2a239255dd28f86ea0f587d7f4df9097ea38c60c`，tree `522a830716e8466279f59b4f39365bda40604cb1`，随后正常快进进入 `int/p2-git-86`。无新增行为修改。
- 2101 份原件、220 receipts／660 raw 哈希、17 份产品文件与 76 个最终 KILLED 比较已独立核验；原 RED／度量／变异对未变的读取与视图源码继续适用。合并树完整 `pnpm check` PASS：desktop 455、Gateway 48、scripts 145；Rust 1155 passed／0 failed／26 ignored。INT 稳定 HEAD 下宿主／监听／Git 环境 GREEN 35/35、视图 GREEN 13/13。
- 八项自动验收与并入后检查成立，故 State closed，Resolution `completed（技术关闭，待用户接受）`。场景 3 自动通过；场景 2 只通过状态读取切片，Diff 仍待 90；不表示 P2 Git 操作面整体通过。原无效 RED、超时／缺 receipt、存活变异及覆盖率失败原件全部保留。
- [merger 记录](../deliveries/86-p2-git/88/MERGER.md)及 [原件索引](../deliveries/86-p2-git/88/MERGER-ARTIFACTS.json)记录合并、检查、24 份 ignored 原件保全和正常 worktree 回收；来源分支保留 `2a239255dd28f86ea0f587d7f4df9097ea38c60c`。下游 90／91／92 前置已满足，由协调者分派。
- 只用临时数据、合成凭证与假上游；未运行原生 UI／真实 Provider、未推送、未合 main、未写 GitHub。上述实现交回段的 open 是合入前历史状态，本节为当前本地技术状态；沿用已有自主裁定，无新增产品裁定。

- 2026-11-18 自主裁定（评审修复 S-H4，依据：票 41 Q2「游离 HEAD @短 SHA」→ CODING_STANDARDS「一个决定只放一处」→ 最小可逆）：游离 HEAD 的写法只在 `gitTreeView.ts` 的 `gitHeadText`／`detachedHeadText` 定义一次，文件树状态头、「改动」页签头、BranchPicker、时间线 Git 效果、操作记录与恢复预检都复用它。可见变化：文件树状态头由只显示短 SHA 改为「游离 HEAD @短 SHA」（41 Q2 对状态头的原文）；Git 效果里的 HEAD 位置由「游离 HEAD @ 完整 SHA」改为同一短写法；操作记录由「游离 HEAD@…」补上空格。规格只要求新提交「带 SHA」，那里的完整 SHA 不变；没有一处规格要求 HEAD 位置显示完整 SHA。证据：`/Users/nineofour/Durio-artifacts/p2-git-86/review-fixes/red-sh4` → `green-sh4`。本条只追加 Comments，不改 State。

## Acceptance and main integration record（2026-11-18）

用户于 2026-11-18 回复「接受，合并」：接受本票，并授权本地合入 `main`。`main` 从 `02d829fcc949dd50e8da2da94be84eb95ce50741` 以 `git merge --ff-only` 快进到 `int/p2-git-86` 的 `7a33cf31902999efe886b536f2fcd917f7b57117`，无冲突。产品树与通过完整 `pnpm check` 的候选 `b20e2293b` 相同，复用该次检查，[合入回读](../deliveries/86-p2-git/main-merge.json)。证据全部是自动证据，没有原生界面验收。未推送、未写 GitHub。
