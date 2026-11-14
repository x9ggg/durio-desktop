# 90：仓库未提交改动与 Diff 比较对象

实现分支：`ticket/90-uncommitted-changes-and-diff-targets`。起点：`2a239255dd28f86ea0f587d7f4df9097ea38c60c`。产品提交：`2184ab90c23444631843f0657b370389fe095432`，产品 tree：`41547ce7861aeee62db04c605d4916f6b7cf4644`。已按正常流程集成至 `4541715f4f0ee3c176d297c80b6c63fef9c9fe9b`，票 90 技术关闭（待用户接受）；来源完整检查与 INT 受影响回归通过，见 [merger 记录](MERGER.md)。原始证据统一放在 `/Users/nineofour/Durio-artifacts/p2-git-86/90/`，逐文件 SHA-256 见 [RAW-MANIFEST.json](RAW-MANIFEST.json)，完整 hook 绑定见 [VALIDATION.json](VALIDATION.json)。

## 行为与接口

- `GitTreeStatus::Ready.changes` 保留已暂存、未暂存、未跟踪三组；同一文件两种版本关系独立存在，`partiallyStaged` 不改变 index。复制状态复用文件树的同一份读取判定；忽略文件与嵌套仓库不列。
- `GitRepository.upstream` 只来自已存在的远端跟踪引用，包含名称及领先／落后。未出生 HEAD、游离 HEAD、没有该引用或上游是本地分支时没有这组数字，不伪称已经获取。
- `git_read::workspace_diff` 是宿主入口；`GitComparison` 为 `indexToHead`、`worktreeToIndex`、`worktreeToHead`。从当前 Workspace 登记身份打开目录，使用既有描述符读取保护，不跟随符号链接；Git 内容通过 git2 读取。路径按 Workspace 限定，重命名沿对应的 HEAD／index／工作区路径关系比较；无单一 index 版本的未合并条目返回原因。
- `Review::checkpoint_diff` 读取同一批次已保存的结果检查点。批次基线、结果检查点与 Git 基线分开；所有比较的另一侧如实标注。检查点与 Git 比较不带接受动作，也不写入审阅、index 或磁盘。
- `RunsPanel` 通过现有续作 Task 找到 Session，再以该 Session 在当前 Workspace 的 Run 集合筛选“本会话批次改动”。同路径在其他会话中待审阅不会给本会话加标记。新任务尚无 Session 时显示选择 Run／发送任务的说明。具体自主裁定与依据见[责任票 Comments](../../../issues/90-uncommitted-changes-and-diff-targets.md#comments)。
- `ReviewPanel`、`GitChangesPanel`、`DiffView` 只负责呈现和薄宿主调用；分组、标签、选项与内容来自纯视图函数。读取失败清除旧内容，关闭或切换后的迟到结果不发布。

## 逐项自动验收

下列目录均相对原始证据根；本票自动切片不替代之后的集成与原生验收。

| 票 90 条目 | 行为证据 |
| --- | --- |
| 两种范围名称不同，非 Git 只有本会话范围 | `gitChangesView.test.ts` 的范围、非 Git、Workspace 及 Session 切换用例；`red-groups-view`、`red-refresh-scope`、`red-view-workspace`、`red-session-scope` 均有对应 GREEN。 |
| 分支／游离 HEAD、上游计数及“相对上次获取” | `upstream_counts_compare_only_the_existing_remote_tracking_reference` 在不可达远端 URL 下用本地分叉历史得到 1／2；`red-upstream` → `green-upstream`。视图覆盖游离 HEAD 与数字文案。 |
| 已暂存、未暂存、未跟踪分组；排除忽略／嵌套 | `uncommitted_changes_keep_index_and_worktree_separate_with_workspace_scope`，`red-groups` → `green-groups`；主仓库复制状态在 `red-copy-conflict` 中补足。 |
| 同文件两组且“部分暂存” | 上述真实仓库断言两组，读取前后 index 字节相同；视图逐组标注，初始 `red-groups-view` → GREEN。 |
| 本会话待审阅标记 | `switching Session changes visible batches and same-path pending badges without mixing other sessions or Workspaces`；`red-session-scope` → `green-session-scope`，已有旧会话 Diff 的清除另见 `red-session-diff-scope` → GREEN。 |
| Diff 标明并读取工作区对 index、index 对 HEAD | `diffs_read_the_actual_head_index_and_worktree_versions_without_running_repository_programs` 与 `gitDiffView.test.ts`；`red-diff`、`red-diff-view` → GREEN。同时验证 filter／fsmonitor／hook／credential helper 哨兵不执行，index 不变。 |
| HEAD、index 与批次基线／检查点分开 | `baseline choices separate batch, saved checkpoint, HEAD and index comparisons`；宿主 `choosing_a_saved_checkpoint_compares_that_result_with_disk_without_changing_review`，`red-baselines-view`、`red-checkpoint` → GREEN。 |

附加的失败路径与文件形态：unborn／新增／未跟踪／删除为空的一侧；双重重命名；symlink 与二进制；损坏 index、已替换目录、过期 Workspace ID；无单一 index 的冲突；旧请求迟到。它们分别保存在 `red-diff-edges`、`red-diff-kinds`、`red-copy-conflict` 及视图刷新切片的原始记录中。

## 度量与检查

- `green-rust-final`：66 个宿主／审阅／FSEvents 用例 PASS，协议生成检查 PASS；输入前后及当前原字节一致。最终 LCOV 保存在 `coverage-rust-final/`。
- `green-frontend-2`：69 个纯视图／控制器用例 PASS，输入原字节与当前一致，直接复用；V8 LCOV 及来源保存为 `coverage-typescript-final/`。
- 实际 crapper 最终结果见 `crapper-final.txt`、`metrics-final-provenance.json` 和 `changed-functions-final.json`。按同一 AST 提取器与起点逐函数字节比较，77 个变更函数全部 **CRAP <10**，最高为 `git_read::upstream::read` 的 **9.375**；另有 290 个未变函数保留排除依据。React／Tauri 薄接线仍纳入度量，不冒称原生 UI 已覆盖。
- 实际 dryer 最终结果 `dryer-final.txt` 仅有两对 1.00：`main.rs` 的 `toolchain_status`／`model_settings` 和 `reviewView.ts` 的 `changeText`／`refusalText`。四个函数与起点逐字相同，核对见 `dryer-scope.json`；本票变更函数没有引入 ≥0.8 的重复。
- 实际 mutator 当前源码扫描 **100 点**，每点均有私有副本的真实候选 receipt：**99 KILLED＋1 等价存活**，没有缺点（`mutation-current-sites.json`）。另有 **10 个手工语义补点全部 KILLED**，补充工具未生成的数组来源、文案、版本来源与边界变化；它们与工具执行数分开。`mutation-audit-final.json` 逐项绑定原字节、基线、失败目标和比较报告；`mutation-summary-final.json` 汇总当前不同候选为 **110 个，109 KILLED＋1 等价**。保留重测及历史原件后，全部原始运行数为 128（126 KILLED、2 SURVIVED），不把重复运行数冒充覆盖点数。
- 当前已确认的等价存活是 `chooseDiff` 中 `?? → ||`：左侧只能为五个非空 `DiffChoice` 字符串之一或 `undefined`，两式在全部有效输入下相同。`equivalent-choose-diff.json` 给出类型／数据来源证明，原始比较报告保留 `SURVIVED`。早期 `staged-group-source` 存活由两组独有路径的回归用例杀死，初次存活与修正后的记录同时保留。
- 产品提交经正常 `.githooks/pre-commit` 执行完整 `pnpm check`：协议、格式、文档、类型、Clippy 与测试全部 PASS。Node 为桌面 470、Gateway 48、夹具 145 全通过且零 skip；Rust 为 1165 passed、0 failed、26 既有 ignored，未改动这些忽略项。
- `product-commit-check` 原始外层回执保留 **SOURCE_CHANGED**，不改写成 PASS：`check:evidence` 同时要求 Git 身份不变，而被包裹命令是已经成功的 `git commit`，HEAD 从起点变为上述产品提交。输入哈希前后完全一致、无 snapshotError；子命令 exit 0，正常 hook 最终 JSON 明确 `checks: pnpm check`、`status: PASS`。详见 `product-commit-validation.json` 与提交的 `VALIDATION.json`。该外层回执不作变异基线，也不因此重复已适用的全量检查。
- 保留一次 `green-diff` 的实际失败：未登记目录的 `RegisteredRoot` 被拒为 Unverified。修正为真实 Workbench／核心库登记入口后的 `green-diff-2` 通过；没有放宽身份核对。

本票只做本地自动接缝验证。未做原生 UI、真实模型／Provider、默认应用数据区、Keychain、TCC、推送、main 合并或 GitHub 写入；不宣称 P2 Git 整行验收通过。

行动与理由见 [ACTIONS.md](ACTIONS.md)。
