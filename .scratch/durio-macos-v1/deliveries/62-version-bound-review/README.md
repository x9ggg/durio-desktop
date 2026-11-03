# 票 62 交付：按实际版本审阅与接受改动

票据：[issues/62-version-bound-review.md](../../issues/62-version-bound-review.md)。分支 `codex/p1-62-version-bound-review`，基线 `357b892e`（集成分支 `codex/p1-remaining` 的认领提交），worktree `/Users/nineofour/.codex/worktrees/durio-p1-t62/Durio-desktop`。只用隔离 HOME、合成项目目录、临时数据区与合成凭证；未调用真实模型，未读写 Keychain／凭证，未改动 TCC、证书或签名；未推送、未写 GitHub。

## 实现概要

| 部分 | 位置 | 说明 |
| --- | --- | --- |
| 批次结果 | `run_manager.rs`（`HeldBatch`／`Settle`）、`review::record_result` | 基线完整的批次把写入归属包在 `HeldBatch` 里；最后一个持有者丢弃它（Run 已结束、在途命令都有结局）时，先按与基线相同的保护范围再捕获一次 Workspace 并记为结果检查点，再释放写入归属。结果记不下只报告，批次显示为没有结果、不可审阅 |
| 改动与版本 | `review.rs` | 基线与结果比较：创建、修改、删除、重命名（「基线中的文件不在了、内容相同的文件出现在别处」且一一对应），结果捕获有缺口的路径为「结果未确认」。每项给出基线、批次结果、磁盘现在三个版本（`ObjectVersion`：文件按 SHA-256＋大小，链接按目标；权限位与 mtime 不在其中）。读磁盘不跟随链接，上级目录被换成链接时该路径视为不存在 |
| 接受 | `Review::accept`、`store/review.rs` | 逐文件（一个文件）或整批（批次全部改动）接受「磁盘现在」的版本；接受前重新读取磁盘核对展示的版本，任一已变、或整批视图漏了改动，返回 `Stale` 且什么都不记录；写入者未收束、不属于本批次、结果未确认的改动拒绝。接受只追加（`change_acceptance`），不写任何文件 |
| 失效与混合来源 | `review.rs`（`review_state`、`sources`） | 现在的版本被接受过才是「已接受」；否则待审阅并带上最近一次接受（旧接受不作用于新内容）。票 51 的 `file_save` 在批次期间、或批次结果之后写入了现在内容的保存 → 「含你的修改」；结果之后内容又变而没有记录 → 「归属不确定」。无标示的改动只是批次期间观察到的改动，不断言出自 Agent |
| Inline Diff | `Review::diff`、`reviewDiff.ts` | 批次基线（按内容标识核对后的 Blob）对磁盘现在；文本两侧才逐行比较（5 MiB 上限），二进制、目录、链接只比较版本。Monaco 只读 inline 视图，关闭 revert 图标与 gutter 菜单，hunk 只有上一处／下一处导航 |
| 迁移 | `store.rs` 末尾 1 条（`-- 票 62：`） | `change_batch_result`（每批次至多一个结果检查点）、`change_acceptance`（接受，版本以 JSON 记） |
| 协议 | `crates/protocol/src/app.rs`、`packages/protocol/src/index.ts` | 新增 `ObjectVersion`、`DiskObject`、`ChangeKind`、`ChangeSource`、`AcceptScope`、`Acceptance`、`ReviewState`、`ReviewFile`、`BatchResult`、`BatchReview`、`DiffSide`、`NotTextReason`、`FileDiff`、`ShownFile`、`AcceptChanges`、`AcceptOutcome`、`StaleFile`、`AcceptRefusal`；未修改既有类型 |
| Tauri 命令 | `main.rs` | `review_batches(workspaceId)`、`review_diff(batchId, path)`、`accept_changes(request)` |
| 界面 | `reviewView.ts`（纯函数）、`ReviewPanel.tsx`、`App.tsx` | 「改动审阅」面板按批次倒序；Run 变化、文件监听事件与回到窗口时重读。所有判断在纯函数里，组件至多一个分支 |

## 提交

| 提交 | 内容 | 提交时检查 |
| --- | --- | --- |
| `b03a0323` | 宿主：批次结果、审阅、接受、迁移、协议、Tauri 命令 | pre-commit `pnpm check` PASS（`checks/pre-commit-host.txt`，输入为暂存树＝工作区产品文件） |
| `6814626c` | 界面（`reviewView.ts`、`ReviewPanel.tsx`、`reviewDiff.ts`）、宿主拆分（CRAP）、去重（dryer）——最终代码 | 前两次 pre-commit 在负载约 83 时因既有用例 `gateway::tests::both_output_streams_reach_the_log_as_complete_records` 失败、未提交（`checks/pre-commit-ui-attempt1-fail.txt`、`-attempt2-fail.txt`；该用例单独连跑 3 次均通过）；第三次 `pnpm check` PASS（`checks/pre-commit-ui.txt`，输入为暂存树＝工作区产品文件） |

## 证据索引

| 路径 | 内容 |
| --- | --- |
| `plans/host-red.json` → `checks/host-red` | 宿主 RED：18 项全部失败。协议类型、迁移与 Review／存储 API 为返回空值的桩，测试先于实现写成；失败原因均为「没有可审阅的批次／结果」 |
| `checks/host-green` | 19 项通过（含票 53 升级用例，已撤掉本票两张表） |
| `checks/ts-red`、`checks/ts-red-2` | 界面 RED：`reviewView.ts` 骨架返回空值，9 项、1 项（`emptyLine`）失败 |
| `checks/ts-green`、`checks/ts-green-2` | 界面 GREEN（9、10 项） |
| `checks/crapper-rust-1-invalid-no-coverage-dir.txt` | 无效：覆盖率输出目录不存在，llvm-cov 退出 1，全部按 0% 计 |
| `checks/crapper-rust-2.txt` | 首个有效 Rust 结果：本票 `store::review::review_batch` 13、`Review::accept` 11 超标 |
| `checks/crapper-rust-3-invalid-flaky-under-load.txt` | 无效：负载约 78 时既有用例 `gateway::tests::both_output_streams_reach_the_log_as_complete_records` 与 `run_manager::tests::when_the_host_cannot_record_run_status_it_shows_the_gap_and_stops_the_run`（假 Gateway 写探针文件与读取之间的竞态）失败 |
| `checks/crapper-rust-4.txt` | 拆分后：本票函数最高 `stale_files`／`acceptances` 9.0；超标的 `on_run_event`／`setup`／`forward_status` 为 `main.rs` 既有函数，本票未改 |
| `checks/c8-ts-*.txt`、`checks/crapper-ts-1.txt`、`-2.txt` | 全部前端测试 c8 覆盖后（组件纳入）：首轮 `InlineDiffView` CC 5／0% → 30，去分支后 2.0；本票其余组件 ≤ 6、纯函数 ≤ 6；`GatewayPanel` 12 为票 43 既有 |
| `checks/dryer-1.txt`、`-2.txt` | 阈值 0.8：消除本票两处真重复（`store` 中 JSON 列解析与 `parse_reason` 合一为 `parse_json`；`Facts` 组件复用 `RunsPanel`）。剩余与本票相关的只有 `reviewView.ts` 的 `versionText`／`changeText`／`refusalText` 与既有 switch 文案函数的结构匹配（dryer 抹去字面量后 `switch (x.kind) { case …: return … }` 骨架相同，各自映射不同的领域枚举），不是重复逻辑 |
| `checks/mutator-ts-1.txt` | `reviewView.ts` 31/31 KILLED（隔离副本 `scratchpad/wt62m`）；之后补了「已接受 · 不存在」标签用例覆盖 `reviewText` 的非文件分支 |
| `checks/mutator-rust-1.txt` | `review.rs`、`store/review.rs` 34/34 KILLED |
| `checks/manual-mutants/` | mutator 只做运算符变异，另做 4 个手工变异（脚本 `plans/manual-mutants.py`）：m1 先释放写入归属再捕获结果、m2 接受不核对磁盘版本、m3 读磁盘时穿过被换成链接的目录、m4 忽略批次期间的用户保存——均 KILLED。m1 首次 compare 因诊断串列了两条（只有一条会出现）为 INVALID（`report.json`），改正后 `report-2.json` KILLED；m1 依赖时序（第二个 Run 在结果捕获前取得归属），属概率性杀死 |
| `checks/pre-commit-*.txt` | hook 原始输出（含失败的尝试） |
| `screenshots/`、`native/` | 原生 WebView 走查，见下 |

## 原生 WebView 走查（真实 Tauri 应用）

构建：`deliveries/50-edit-and-save/scripts/desktop-check.sh build`（`custom-protocol` debug，工作区＝提交 `b03a0323`＋未提交界面，即之后界面提交的内容；`durio-desktop` SHA-256 `6faed23fd0555ed36e2152c839f1a77421fc7c093cddeaf4045e99122c49b4d7`，`durio-supervisor` `2cd381ac046f1b643b35cecede361f09fb4749c1af6fa75d2a52527196e6bc09`）。隔离 HOME `scratchpad/t62/iso`；`desktop-check.sh seed` 经产品打开流程预置 Workspace `scratchpad/t62/ws62`（不经系统面板）；模型走 `DURIO_MODEL_*` 开发接缝＋本机假上游（`127.0.0.1:52196`，合成凭证），未调用真实模型；界面中「发现工具链」→ 勾选 Node／npm／pnpm →「确认登记所选」只写隔离数据区。cmux-cua 像素点击＋前台键入；GUI 锁取得后操作、结束释放。

Workspace 初始：`edit.txt`（4 行）、`gone.txt`、`old.txt`、`durio-marker.txt`、`durio-probe.sh`（改 `edit.txt` 第 2 行并加第 5 行、删 `gone.txt`、`mv old.txt new.txt`、新建 `made.txt`）。

| 截图 | 观察 |
| --- | --- |
| `62-00` | 发送前「改动审阅」：「当前 Workspace 还没有可审阅的 Change Batch。」及接受语义说明 |
| `62-01` | `run durio-fake:shell-probe` 后（受限 shell，Seatbelt 内）：Change Batch #1「4 项改动 · 4 项待审阅」，Run、基线、批次结果检查点与捕获时间；`edit.txt` 修改、`gone.txt` 删除、`made.txt` 新建、`new.txt` 重命名（自 old.txt），各有基线／批次结果／磁盘现在版本 |
| `62-02`、`62-03` | `edit.txt` 的 Inline Diff：「批次基线（检查点 …）→ 磁盘现在」，删行／加行，无 revert 图标；「下一处」移到第二个 hunk |
| `62-04` | 在 Diff 中「接受此文件（磁盘现在的版本）」：绿色提示「已接受所展示的版本。这只是审阅决定：没有写入任何文件，不代表 Run 已结束或验证已通过。」；`edit.txt` 已接受 · e048aff4b7c3，其余待审阅 |
| `62-05`、`62-06` | 打开 `new.txt` 的 Diff（快照为 938934…）后在宿主外改写 `new.txt`（`printf > new.txt`，54654b…），再在旧 Diff 中点接受：红色「展示的版本已过时，没有记录接受：new.txt（现在：文件 · 54654b0d7f36 · 40 字节）」，列表刷新，`new.txt` 标「归属不确定」待审阅；核心库没有 938934 的接受行（`native/core-db-readback.txt`） |
| `62-07` | 「整批接受」：「4 项改动 · 全部已接受」，`gone.txt` 已接受 · 不存在 |
| `62-08` | 宿主外 `printf >> edit.txt` 后（无界面操作，文件监听触发刷新）：`edit.txt`「归属不确定」「待审阅 · 旧接受不作用于新内容，已刷新为待审阅」，磁盘现在 6676e369dfaf |
| `62-09` | 在 durio 编辑器打开 `made.txt`、键入并保存：`made.txt`「含你的修改」「待审阅 · 旧接受不作用于新内容…」 |
| `62-10` | 同一时刻的「发送一句话」：Run「已完成 · SYNTHETIC_PROBE_SEEN」与 Trace 中「Change Batch #1 · 写入者已收束，写入归属已释放」——Run 结束、批次收束与上面的审阅状态分开显示 |
| `62-11` | `run durio-fake:shell-gated`（命令等待 `durio-go`）进行中：新批次「写入者仍持有写入归属：命令结束、写入者收束后才能审阅」，批次结果「尚未记录」，整批接受禁用 |
| `62-12`、`62-13` | 命令等待期间在编辑器再次保存 `made.txt`，再在宿主外 `touch durio-go` 让命令退出：新批次「3 项改动」：`durio-go` 新建（宿主外创建，无标示——shell 期间的外部写入无法与命令区分，如实不标来源）、`durio-shell.pid` 新建、`made.txt` 修改「含你的修改」（批次期间的保存）；上一批次的 `made.txt` 也随磁盘现在变为 8ba016… |
| `native/core-db-readback.txt` | ⌘Q 后只读回读：两个 `change_batch` 均 `released`；两个 `change_batch_result` 的 `captured_at` 都晚于各自批次的 `ended_at`（写入者收束后才捕获）；`change_acceptance` 5 行（`edit.txt` 逐文件＋整批 4 行，`new.txt` 只有 54654b…）；`file_save` 两行，第二行 `ended_at` 落在第二个批次 `opened_at`～结果 `captured_at` 之间；检查点条目的 `content_blob` 与磁盘 SHA-256 一致。隔离 HOME 中 `grep` 合成凭证 0 命中 |
| `native/app.log` | 应用日志：隔离自检 Passed、三次监督器收束、Gateway 收束；无凭证内容 |

截图哈希见 `screenshots/SHA256SUMS`，`native/SHA256SUMS`。

## 接口（供 63 恢复复用）

- 批次结果：`CoreStore::review_batch(batch_id) -> Option<ReviewBatch{…, baseline_id, root_path, result: Option<(checkpoint_id, captured_at)>}>`；结果检查点与基线同构，`CoreStore::checkpoint_objects(checkpoint)`／`checkpoint_gaps(checkpoint)` 读出；基线内容用票 53 的 `baseline::file_content`。
- 改动与当前版本：`Review::batches(workspace_id)` 给出每项改动的 `baseline`／`result`／`current` 与来源、审阅状态；63 的「整批预检」可直接用「`current` ≠ `result` 即该文件有后续改动、默认整批暂缓」。
- 恢复写入：63 的宿主恢复属于 durio 可协调写入，应经 `WriteCoordinator` 取得归属；恢复后内容变化会自动使旧接受失效（派生判断，不需要显式作废）。恢复写入目前没有来源记录，会显示为「归属不确定」；63 若记录恢复写入（路径、写入版本、时间），可在 `review::sources` 里像 `file_save` 一样标出「恢复」。
- 接受只追加：恢复不应删除或改写 `change_acceptance`。

## 未覆盖与缺口

- **归属的粒度**：shell 命令期间的外部写入无法与命令写入区分（`62-12` 的 `durio-go`），无标示即「批次期间观察到的改动」。「含你的修改」按 `file_save.path` 与 Workspace 根拼接的路径匹配，用户经链接路径打开并保存的文件匹配不到；批次期间的判断按毫秒时间窗。
- **权限位**：版本只含内容／链接目标，`chmod` 之类只改权限的变化不显示为改动。
- **结果未记下**：进程在写入者收束到结果落库之间退出、或结果写入失败时，批次没有结果、不可审阅（显示原因），不补造；崩溃核对属票 72。
- **两个批次都叫「#1」**：序号按 Run 内计数（票 53），不同 Run 的批次以 Run 身份区分；界面未另加跨 Run 序号。
- **Diff 快照**：打开的 Inline Diff 不随文件事件刷新（列表会），从旧 Diff 接受由宿主判为过时（`62-06` 即此路径）。
- **Tier A**：只在 ad-hoc debug 构建中观察，不代表 Tier A。无待授权事项。
