# 140：恢复改动后 Git 面板自动刷新与文件监听负载修复

ID: 140
Type: task
Status: ready-for-agent
State: closed
Resolution: completed（2026-11-30 用户接受）
Assignee: none
Blocked by: none
Parent: 114
Stage: P2
GitHub: none
GitHub last known: not-created
Sync: pending（2026-11-30 用户接受、本地 closed／completed 并快进合入 main；中样本原生 C-1 复验留待原生验收；远端恢复并获授权后创建真实映射并回读）
Updated: 2026-11-30（用户接受并快进合入 main）

父规格：[114：P2 近通过行收尾](114-p2-near-pass-rows.md)；根因诊断来源：[124：既有项目恢复后 index 写入者与 Git 面板刷新](124-index-writer-and-git-panel-refresh-after-restore.md)。编号为本地编号。

## Problem Statement

在 [票 124](124-index-writer-and-git-panel-refresh-after-restore.md) 中样本（44,898 个跟踪文件）原生验收 C-1 诊断中，确认了整批拒绝／恢复改动后 Git 面板长达 2 分钟以上不自动刷新的三项叠加缺陷，以及问题 1 的两处防御性收口点：

1. **恢复后缺少显式 Git 重读**：`ReviewPanel.tsx` 的 `performRestore` 只调用 `refresh()` 刷新审阅批次，从未调用 `control.git.reread()`，且 `restore.rs` 不发出 UI 事件，使 Git 面板完全依赖 `EVENT_FILE_WATCH`。
2. **在途同 Workspace 读取被后续事件静默丢弃**：`gitTreeView.ts` 每次收到同 Workspace 的 `fileEvent`／`reread` 都会覆盖 `s.revision`，导致已完成的 `git_tree_status` 读取结果被第 179 行 `if (s.revision === work.revision)` 丢弃；旧 Workspace 的迟到结果还会误重置新 Workspace 的防抖计时器。
3. **未防抖的文件监听触发宿主锁与磁盘 I/O 风暴**：`ReviewPanel.tsx`（`useReviews`）与 `VerificationPanel.tsx`（`useVerification`）直接将高频 `EVENT_FILE_WATCH`／`EVENT_RUN_CHANGED`／`focus` 绑定到 `invoke(...)`，单次多文件恢复会并发触发大量重叠的 `review_batches` 与 `verification_view`（以及随之触发的 `task_results`）：
   - `verification.rs` 在没有任何检查证据与需求确认时仍无条件对整个工作区运行 `manifest(root)`（SHA-256 遍历 44,898 文件／2.164 GB），且 `task_results` 对共享同一根目录的多个任务重复遍历；
   - `review.rs`（`settled`）与 `verification.rs`（`view`／`impact`）在持有全局 `Mutex<CoreStore>` 期间执行十万行级 `BTreeMap` 差异比较，严重阻塞 `git_tree_status` 与 `restore_changes`。
4. **问题 1 防御纵深**：[票 124](124-index-writer-and-git-panel-refresh-after-restore.md) 确认 `.git/index` 重写源自外部验收脚本执行 porcelain `git diff`；作为防御纵深，须在 `git_read/branches.rs` 的 `uncommitted_paths` 显式补齐 `.update_index(false)`，并修正 `run_manager/tests/existing_project.rs:25` 关于「`git diff` 不写 index」的不准确注释。

## Acceptance criteria

- [x] **Fix 1（前端显式重读 Git）**：`App.tsx` 向 `ReviewPanel` 传入 `rereadGit={files.control.git.reread}`；`ReviewPanel.tsx` 在 `restore_changes` 返回 `outcome === 'done'` 且存在任一项 `outcome` 为 `restored`、`unknown` 或 `null`（中断未记结局）时调用 `rereadGit()`，在 `refused` 或整批暂缓未写磁盘时不触发多余重读。
- [x] **Fix 2（前端保留同 Workspace 在途 Git 读取结果）**：`gitTreeView.ts` 将 `revision` 拆分为仅在 `cancelGit`（切换 Workspace／detach）时递增的 `session` 与仅在主动清空视图（`attach`／手动 `refresh`）时递增的 `cleared`；同 Workspace 的后续 `fileEvent`／`reread` 不丢弃已完成的在途读取，同时仍为排队中的后续事件运行单次合流续读；切换 Workspace 或 detach 仍严格丢弃旧读取且不干扰新 Workspace 的防抖计时器。
- [x] **Fix 3（前端高频监听防抖＋单飞合流）**：新增共享 `apps/desktop/src/watchCoalesce.ts`（统一 75ms 防抖窗口 `WATCH_COALESCE_MS`＋单飞 `inFlight`／`pending` 合流），`gitTreeView.ts` 共用同一窗口常量；`useReviews`、`useVerification` 与 `ResultRateSection` 全部经该合流器接入，高频 `EVENT_FILE_WATCH`／`EVENT_RUN_CHANGED`／`focus` 不再产生并发重叠的后端扫描，且按 `workspaceId` 过滤文件事件。
- [x] **Fix 4（Rust 宿主消除无效扫描与缩减锁持有时间＋防御纵深）**：
  - `verification.rs` 在 `facts.checks.is_empty() && confirmations.is_empty()` 时跳过 `manifest(root)`（直接用 `Manifest::default()`），`facts.checks.is_empty()` 时跳过工具链检查；`task_results` 在共享同一 `RegisteredRoot` 的任务间缓存并复用单次 `manifest(root)`，并跳过进行中任务（`task.active`）的报告重算。
  - `review.rs` 将 `batch_changes` 拆为锁内 SQLite 读出（`read_batch_snapshot`）与锁外纯内存比较（`diff_batch_snapshot`），`Review::settled` 与 `Verification::view`（`read_impact_snapshots`）均在释放 `Mutex<CoreStore>` 后再执行 `BTreeMap` 差异比较。
  - `git_read/branches.rs` 的 `uncommitted_paths` 显式设置 `.update_index(false)`；修正 `run_manager/tests/existing_project.rs:25` 注释。
- [ ] 中样本原生验收 C-1 复验（配合改用 `git diff-files -p` 的验收脚本）：确认整批拒绝后无需手动点击「刷新 Git」，Git 面板自动刷新且 `.git/index` 原字节不变（原生验收留待用户或后续原生验收轮执行）。

## Scope and verification

范围限定在本票列出的前端 4 步修复、Rust 宿主优化、防御纵深与对应自动化回归测试，不改协议类型与数据库 schema。检查入口按 [docs/agents/testing.md](../../../docs/agents/testing.md) 执行完整 `pnpm check` 与受维护文档检查 `pnpm docs:check`。

## Comments

- 2026-11-30，实现（分支 `swarm/fix-140`，起点 `main` `062e77882`）：依据 [票 124](124-index-writer-and-git-panel-refresh-after-restore.md) 的根因诊断与用户批准，完成 4 步修复与问题 1 防御纵深：
  - 前端：`apps/desktop/src/watchCoalesce.ts`（新增 75ms 防抖＋单飞合流器）、`apps/desktop/src/reviewRestore.ts`（新增恢复后磁盘变动判定与执行封装）、`apps/desktop/src/gitTreeView.ts`（拆分 `session`／`cleared` 并复用 `WATCH_COALESCE_MS`）、`apps/desktop/src/App.tsx`、`apps/desktop/src/ReviewPanel.tsx`、`apps/desktop/src/VerificationPanel.tsx`。新增回归测试：`gitTreeView.test.ts`（+2 用例，先 RED 后 GREEN）、`watchCoalesce.test.ts`（7 用例）、`reviewRestore.test.ts`（3 用例）。
  - 宿主：`apps/desktop/src-tauri/src/verification.rs`（无证据／确认时跳过 `manifest`，`task_results` 按 `RegisteredRoot` 缓存复用单次 `manifest` 且跳过进行中任务，`view` 锁外执行改动影响 diff）、`apps/desktop/src-tauri/src/review.rs`（`read_batch_snapshot`／`diff_batch_snapshot` 拆分，`settled` 释放 `Mutex<CoreStore>` 后再 diff）、`apps/desktop/src-tauri/src/git_read/branches.rs`（显式 `.update_index(false)`＋单测）、`apps/desktop/src-tauri/src/run_manager/tests/existing_project.rs`（修正 `:25` 注释）。新增 Rust 回归测试：`verification::tests::unverified_plans_skip_manifest_walks_while_verified_plans_still_detect_drift`、`verification::tests::verification_view_releases_core_store_lock_before_impact_diffing`、`review::tests::settled_releases_core_store_lock_before_in_memory_checkpoint_diffing`、`git_read::branches::tests::switch_blockers_never_rewrites_git_index_after_atomic_file_replace`。
  - 未验证项：中样本原生 UI 复验 C-1 尚未在本分支运行。未推送、未写 GitHub。
- 2026-11-30，用户接受并本地合入 `main`：用户回复「接受合入 main，顺带 gc，然后直接按波次推进 #142–#149」，接受 `int/wave2-20261130`（`c0c0d80ce`，完整 `pnpm check` exit 0）并快进 `main`（`062e77882` → `c0c0d80ce`）。本地状态置为 `closed`／`completed`；中样本原生验收 C-1 复验条目保持未勾选，留待后续原生验收轮复核。未推送、未写 GitHub。
