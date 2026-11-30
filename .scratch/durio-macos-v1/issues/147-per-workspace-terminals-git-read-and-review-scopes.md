# 147：按 Workspace 终端、Git 读取解耦与两种审阅范围归属

ID: 147
Type: task
Status: ready-for-agent
State: closed
Resolution: completed（2026-11-30 用户接受）
Assignee: none
Blocked by: 145
Parent: 141
Stage: P2
GitHub: none
GitHub last known: not-created
Sync: pending（2026-11-30 用户接受、本地 closed／completed 并快进合入 main；远端恢复并获授权后创建真实映射并回读）
Updated: 2026-11-30（用户接受并快进合入 main）

父规格：[141：多项目与多 Workspace 底座](141-multi-project-and-multi-workspace.md)。沿用其已确认范围、领域契约、测试接缝与授权边界；编号为本地编号。

**What to build:** 让终端、Git 读取与改动审阅完整支持单项目多 Workspace：按显式 `workspace_id` 启动并分组列出项目终端与后台作业，解除 `git_read.rs` 对单例 `current_workspace` 的校验限制以允许并发读取项目内全部根的 Git 状态，并在审阅面板准确落地带 Workspace 归属与 Q3 重新定位保护的两种审阅范围。

**Blocked by:** [145](145-multi-workspace-host-and-provider-private-dirs.md)（多 Workspace 宿主管理与重新定位目录对象身份连续性）。

## Acceptance criteria

- [x] 终端与后台作业按 Workspace 归属：
  - `StartTerminal` 显式携带 `workspace_id`（宿主核对存在、未移除且目录可用）；
  - `list_terminals(project_id, workspace_id: Option<String>)` 返回项目内全部终端与后台作业，`TerminalView` 携带 `workspace_id` 及所属 Workspace 名称／已移除状态；
  - `TerminalPanel.tsx`／`terminalView.ts` 按 Workspace 分组展示（历史已移除 Workspace 标「Workspace 已移除」），切换选定 Workspace 或 Project 不丢失活跃终端的可见性与停止入口。
- [x] `git_read.rs`（含 `branches.rs`、`history.rs`、`git_panel.rs`）解除单例 `current_workspace` 硬校验：
  - `current_root()`／`current_registered_root()` 替换为按显式 `workspace_id` 校验 `removed_at IS NULL`＋`directory_state == Available`；
  - `refresh_workspace(workspace_id)` 仅刷新该 `workspace_id` 对应的外部 Git 元数据监听，不覆盖同项目其他根的监听；
  - 同 Project 含 2 个 Git 仓库＋1 个非 Git 目录时，并发读取 `git_tree_status`、分支与历史均成功且互不报错。
- [x] 审阅面板严格落实两种审阅范围（票 22 Q24／票 41）及来源归属：
  - **本会话批次改动（ChangeList）**：新增 `review_batches_for_session(session_id)`（及项目级聚合读取），覆盖当前 Session／Task 在同 Project 内各 Workspace 的全部批次；`BatchReview` 携带 `workspace_id`、`workspace_label`、`workspace_removed`；多 Workspace 项目下每批与每文件行显式展示来源 Workspace 名称；
  - 已移除 Workspace 的历史批次标「Workspace 已移除」并禁用恢复写入；重新定位前的历史批次落实 **Q3 裁定**（修复 `store/review.rs` 按旧 `root_path` 连接丢卷身份的缺陷：同目录对象身份 `(root_volume, root_object)` 移动可按新路径继续预检恢复，不同对象身份仅保留只读审阅并禁用写回恢复且说明原因）；
  - **仓库未提交改动**＋`GitCommitBox`／`GitBranchPicker`／`CheckpointList`／`GitHistoryPanel`：明确作用于当前选定 Workspace，顶部显式展示 `<Workspace 名称> · <分支>`；暂存／提交／切分支严格限于当前选定 Workspace 的 Repository，绝不跨仓库合并提交；非 Git Workspace 隐藏「仓库未提交改动」，显示「不是 git 仓库」与显式「初始化 Git…」按钮。

## Scope and verification

对应父规格第 2.3 节（Track B3）。主要变更范围：`apps/desktop/src-tauri/src/terminal.rs`、`store/terminals.rs`、`crates/protocol/src/terminal.rs`、`git_read.rs`、`git_read/{branches.rs,history.rs}`、`git_panel.rs`、`store/review.rs`、`review.rs`、`main.rs`、`crates/protocol/src/app.rs`、`apps/desktop/src/TerminalPanel.tsx`、`terminalView.ts`、`ReviewPanel.tsx`、`gitChangesView.ts`、`reviewView.ts`、`GitCommitBox.tsx`、`GitBranchPicker.tsx`。

本票不含多根文件树／编辑器／全文搜索（归 Wave 3 兄弟票 [146](146-multi-root-watch-editor-tree-and-search.md)），也不含跨 Workspace 续作 Task 与 `AGENTS.md` 注入（归[票 148](148-cross-workspace-task-target-selector-and-instructions.md)）。

验证沿用[父规格的 Testing Decisions](141-multi-project-and-multi-workspace.md#testing-decisions)：接缝 ①（双 Git 仓＋非 Git 目录并发读、按指定 `workspace_id` 启停与列表分组、跨根 Session 批次聚合、Q3 同对象 vs 不同对象恢复预检、仓库 A 提交不影响仓库 B）与 ③（`terminalView.test.ts`、`gitChangesView.test.ts`、`reviewView.test.ts`）。本票通过只证明 Track B3 切片。

## Comments

- 2026-11-30：从[父规格 141](141-multi-project-and-multi-workspace.md)拆出，`Status: ready-for-agent`，`State: open`，尚未批准实施。
- 2026-11-30，实现与核验（分支 `ticket/147-multi-ws-terminals-git-review` @ `039c49ec6`，合并 `654507d97` ＋ Wave-3 集成接线 `b84bddf73`，Wave 3，已集成于 `int/p2-multi-workspace-141`，待用户接受）：完成显式 `workspace_id` 终端启停／项目分组列表与重启前工作目录校验、解除 `git_read`／`git_panel` 单例限制（双 Git 仓＋非 Git 并发读取互不报错，`b84bddf73` 接通 `FileWatch::refresh_git_metadata_for` 与 `App.tsx` 的 `TerminalPanel`/`ReviewPanel` props），以及两种审阅范围（`review_batches_for_session`／`review_batches_for_project` 跨根聚合、`w.id = b.workspace_id` 连接与 Q3 恢复保护、仓库未提交改动与提交／切分支严格限于选定根）。双路独立核验通过：`verifier-ts`（#119，复核 `039c49ec6` 全部 #110 修复，Biome `lint:ts` 240 文件 0/0、desktop TS 726/726 与 `build` 通过）与 `verifier-rust`（#121，复核 `039c49ec6` 全部 #109 修复，clippy 0 警告、`git_read::`／`store::terminals::`／`review::`／Q3 `restore::` 96/96 及 supervisor 隔离测试 3/3 通过）。保持 `State: open（已实现于 int/p2-multi-workspace-141，待用户接受）`；未推送、未写 GitHub。
- 2026-11-30，用户接受并本地合入 `main`：`int/p2-multi-workspace-141` 完成双轴 `code-review` 修复（`934e28684`、`d1aa8a4ee`，含 `select_workspace` 切换当前工作目录），独立复审获准（`review-spec` 0 findings #166、`review-standards` 0 hard violations #172），完整 `pnpm check` exit 0（986 JS／TS ＋ 1,508 Rust）。按用户授权（「没问题就合入」），`main` 从 `da6290dab` 快进至 `d1aa8a4ee`；本地状态置为 `closed`／`completed`；未推送、未写 GitHub。
