# 94：提交历史

ID: 94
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

**What to build:** 用户可以浏览当前分支的提交历史，点开任一提交查看它改动的文件及其 diff。

**Blocked by:** [90](90-uncommitted-changes-and-diff-targets.md)。

## Acceptance criteria

- [x] Git 面板提供当前分支的只读提交列表，每条显示短 SHA、标题、作者与时间。
- [x] 列表分页加载；提交很多的仓库也能打开并继续翻页。
- [x] 点开提交显示文件清单；每个文件的 diff 标题标明比较对象为该提交对其第一父提交，根提交按全新增显示。
- [x] 合并提交按对第一父提交显示，并标明它是合并提交。
- [x] 游离 HEAD 时列表从当前提交开始；空仓库显示「还没有提交」。
- [x] 读取失败显示原因。

## Scope and verification

无图谱、blame、搜索与跨分支比较。durio 标记在票 100。

验证沿用[父规格的 Testing Decisions](86-p2-git-operations.md#testing-decisions)：接缝 ①③。领域依据：[票 41](41-git-operations-surface.md#answer) Q2。 本票通过只证明本切片，不自动宣告 P2「Git 操作面」行通过。

## Comments

- 2026-11-14 自主裁定：从 INT `c665fb5669e56d5ffc9e404f7a846e61784f7304` 建立 `ticket/94-commit-history`，按当前 HEAD 可达历史展示（包含合并双方历史），文件与 Diff 沿票 22 的当前 Workspace 范围并排除嵌套仓库。跨范围重命名在各自范围表现为新增／删除；第一父提交与根提交的比较语义不变。
- 2026-11-14 自主裁定：每页 50 条，游标携带原 HEAD 与偏移；翻页时 HEAD 改变则拒绝续页并提示刷新，避免混合两份历史。完整 SHA 用于读取，短 SHA 8 位及显式 UTC 时间用于显示；异常时间显示原始 Unix 秒。没有图谱、搜索、跨分支比较或 Git 写操作。
- 2026-11-14 实施证据入口：[94 交付](../deliveries/86-p2-git/94/README.md)。有效 RED／GREEN 与原始失败均保留；工作尚在度量与提交核验阶段，State 保持 open，不代表 P2 整行通过或 GitHub 已同步。

- 2026-11-14 自动切片验收已逐项通过；9 组有效 RED、31 个宿主模块用例、纯视图回归、41 个函数 CRAP <10、33 工具＋10 语义候选有效 K 完整。历史失败与无效记录保留，未做原生 UI 或真实 Provider。State 保持 open，待正常提交与 merger 的整合检查后技术关闭。
- 2026-11-18 偶发失败诊断：`history_pages_show_real_commit_metadata…` 的 `could not parse HEAD`／`object not found` 是夹具缺陷。git 2.54 提交后脱离到后台的自动维护（重打包）与夹具紧接着的提交并发，删掉最新提交对象。修复 `fix/86-flake-94-history` 的 `e97815f07`：夹具 git 调用关闭 `maintenance.auto`。修前 8 并行 5/200 失败，修后 0/400；产品读取如实报告缺失对象，不是产品缺陷。详见 [flake-94-history](../deliveries/86-p2-git/flake-94-history/README.md)。State 不变。

## Delivery record

- 2026-11-14：本地技术关闭，Resolution `completed（技术关闭，待用户接受）`。实现分支 `ticket/94-commit-history`，原产品提交 `0a73ba82fbe112fdc25fa2870fdeea0bdf68a38b`、正式交回 `736224491ab13da046e3f0fdea3371e87e1caa63`；同步当前 INT 并正常快进为 `76047883df11f1e7432bc6057b56d27dd305f655`，tree `44d1f3e06a0a0549072bd522c3f22ae82ed788df`。详见 [94 merger](../deliveries/86-p2-git/94/MERGER.md)。
- 六项自动验收、9 组有效 RED、原 31 宿主／45 视图 GREEN、41 函数 CRAP <10、33 工具＋10 语义候选的 43 项有效 K 均独立核验。合并后 40 函数字节相同，组合协议函数实际刷新覆盖率 100%、CRAP 3、dryer 无重复；未新增产品判定或变异点。
- 来源正常完整 hook `pnpm check` PASS：Rust 1198 passed／0 failed／26 既有 ignored，desktop 491／Gateway 48／scripts 145。434 项受控输入提交前后及 INT 一致；INT 独立 target 稳定回归 35 宿主＋48 视图全部通过，192＋96 输入前后及当前一致。
- 1456 份来源原件、113 回执／339 原始产物及全部比较原件核验。历史重命名存活已由增强夹具杀死。17 条历史 INVALID 索引原样保留；当前其中 16 条仍无 receipt，另 1 条 run `1794638456517670000-34785` 是过早历史分类，后续已有独立有效 K 且计入上述 43 项，其旧 wrapper-failure 指针不存在。不是 17 条都仍无回执；详见 merger 的交叉核验。
- 3233 份 ignored 原件加 7 份刷新副本（合计 3240 份）已持久保全并逐 SHA 复核；来源干净、已集成、无占用后正常回收，保留票分支。本票只证明只读提交历史切片；100 的 92／94 前置满足，仍等 96，场景 13 的历史标记与跳转未完成。
- 未做原生 UI、真实 Provider／模型、默认 App 数据、真实凭证、Keychain／TCC；未推送、未合 main、未写 GitHub。父票 86 保持 open，41 和 P2 场景结果不改，最终组合候选双轴评审由总流程承担。
- 2026-11-18 偶发修复：`history_pages_show_real_commit_metadata…` 偶发的 `could not parse HEAD`／`object not found` 是测试夹具缺陷（git 2.54 后台自动维护与夹具后续提交并发），由 `fix/86-flake-94-history` 的 `e97815f07` 修复，只改 `test_support/git.rs`、不改产品；修前 8 并行 5/200 失败，修后 0/400。经最终 merger 并入 INT 最终候选 `747f937638e639f29722740177c951fa81b1ad8b`，其完整 `pnpm check` exit 0（`/Users/nineofour/Durio-artifacts/p2-git-86/final-check/`）。详见 [flake-94-history](../deliveries/86-p2-git/flake-94-history/README.md)。State 不变。

## Acceptance and main integration record（2026-11-18）

用户于 2026-11-18 回复「接受，合并」：接受本票，并授权本地合入 `main`。`main` 从 `02d829fcc949dd50e8da2da94be84eb95ce50741` 以 `git merge --ff-only` 快进到 `int/p2-git-86` 的 `7a33cf31902999efe886b536f2fcd917f7b57117`，无冲突。产品树与通过完整 `pnpm check` 的候选 `b20e2293b` 相同，复用该次检查，[合入回读](../deliveries/86-p2-git/main-merge.json)。证据全部是自动证据，没有原生界面验收。未推送、未写 GitHub。
