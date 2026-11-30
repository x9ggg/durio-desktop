# 146：多根 FileWatch、编辑器、文件树与带来源搜索／快速打开

ID: 146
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

**What to build:** 将文件监听、编辑器读写、文件树、快速打开（文件模式）与项目搜索全面升级为显式 `workspace_id` 多根模型：同时监听当前项目全部可用 Workspace、允许读写项目内任意活动根并记录 `file_save.workspace_id`、单根保持扁平／多根分层展示文件树，并支持「当前工作目录 / 整个项目」范围切换与逐条来源 Workspace 标注。

**Blocked by:** [145](145-multi-workspace-host-and-provider-private-dirs.md)（多 Workspace 宿主管理与多根 `Workbench` 原语）。

## Acceptance criteria

- [x] `FileWatch` 内部升级为 `HashMap<WorkspaceId, Active>` 并新增 `watch_project(project_id)`／`follow_project(workspaces)`：同时递归监听当前 Project 内全部 `Available` 且未移除 Workspace 及其外部 Git 元数据根；单个 Workspace 监听失败或丢事件（`MustScanSubDirs`）仅影响该根状态与重扫，不拖垮同项目其他根；全部监听事件携带准确 `workspace_id`；共享 `.git`（同一仓库多 worktree）卸载单根时不误伤另一根的元数据监听。
- [x] `open_file`、`save_file`（`SaveFile`）、`save_file_as`（`SaveAs`）、`list_directory`、`perform_file_operation` 全部显式接收 `workspace_id`，经 `Workbench::root_of(workspace_id)` 与 `begin_publication_for(workspace_id, writes)` 执行；打开与保存同项目非当前根的文件正常可写（不再误判为 `ReadOnly::OutsideWorkspace`）；`Editor::save`／`save_as` 在 `file_save` 表写入 `workspace_id`。
- [x] 绝对路径不在当前 Project 任何活动 Workspace 内时保持 `ReadOnly::OutsideWorkspace`（「不在工作目录内」），只读打开、不建草稿，提供「在外部应用中打开」与「加入为工作目录」（调用[票 145](145-multi-workspace-host-and-provider-private-dirs.md) 的 `add_workspace`）；落在禁区（应用数据区／凭证库）仍拒绝打开。
- [x] 多根文件树（`FilesPanel.tsx`／`fileTreeView.ts`）：
  - 单 Workspace 项目保持现有扁平单根，不增加多余层级；
  - 多 Workspace 项目以各活动 Workspace 为顶层根节点，展示 `<目录名> · <分支名或"不是 git 仓库">` 及不可用标记；以 `(workspaceId, relativePath)` 为唯一键维护独立懒加载 `listings`、`expanded`、`busy` 与 `git` 状态，避免同名相对路径冲突；新建／重命名／删除／右键操作携带所在根 `workspaceId`。
- [x] 多根快速打开（`⌘P` 文件模式）与全局搜索（`search_project`）：
  - `SearchScope` 支持 `CurrentWorkspace { workspace_id }`（默认）与 `WholeProject { project_id }`；
  - `list_files(scope)` 返回项含 `{ workspace_id, workspace_label, path }`，`search_project(query)` 的 `FileMatches` 与 `UnreadablePath` 均含 `workspace_id` 与 `workspace_label`；
  - 多 Workspace 项目下每条快速打开结果与搜索分组头显式标注来源 Workspace，点击携带 `(workspaceId, path)` 打开正确根的文件；总上限（10,000 处匹配／2,000 文件／30 秒／100,000 文件）跨根累加，不可用 Workspace 记入诚实跳过清单而非静默忽略。

## Scope and verification

对应父规格第 2.2 节（Track B2）。主要变更范围：`apps/desktop/src-tauri/src/file_watch.rs`、`editor.rs`、`project_files.rs`、`project_files/search.rs`、`main.rs`、`crates/protocol/src/app.rs`、`apps/desktop/src/FilesPanel.tsx`、`fileTreeView.ts`、`searchView.ts`、`EditorPanel.tsx`、`editorView.ts`。

本票与 Wave 3 兄弟票 [147](147-per-workspace-terminals-git-read-and-review-scopes.md) 无产品文件强冲突（仅 `main.rs`／协议增补命令及 `file_watch` 按 `workspace_id` 刷新入口），不含 Git 读取解耦与审阅面板（归票 147），不含跨根附件发送与 Run 编排（归[票 148](148-cross-workspace-task-target-selector-and-instructions.md)）。

验证沿用[父规格的 Testing Decisions](141-multi-project-and-multi-workspace.md#testing-decisions)：接缝 ①（双根同步监听事件、非当前根读写与 `file_save.workspace_id`、全项目搜索含不可用根诚实跳过）与 ③（单／多根树切换、搜索范围切换与来源标注、点击跳转携带 `workspaceId`）。本票通过只证明 Track B2 切片。

## Comments

- 2026-11-30：从[父规格 141](141-multi-project-and-multi-workspace.md)拆出，`Status: ready-for-agent`，`State: open`，尚未批准实施。
- 2026-11-30，实现与核验（分支 `ticket/146-multi-root-files-editor-search` @ `3bc6ea528`，合并 `1dbd5ef76` ＋ Wave-3 集成接线 `b84bddf73`，Wave 3，已集成于 `int/p2-multi-workspace-141`，待用户接受）：完成多根 `FileWatch`（`HashMap<WorkspaceId, Active>`、单根失败／重扫隔离与共享 `.git` worktree 安全卸载）、显式 `workspace_id` 编辑器与文件操作（含 `file_save.workspace_id` 与工作目录外只读＋加入为工作目录）、单／多根文件树与 `SearchScope`（`CurrentWorkspace`/`WholeProject`、来源标注、跨根上限累加与不可用根跳过清单），并经 `b84bddf73` 与票 147 接通 `FileWatch::refresh_git_metadata_for` 及主界面接线。双路独立核验通过：`verifier-ts`（#114，复核 `3bc6ea528` 全部 #106 修复，Biome `lint:ts` 240 文件 0/0、desktop TS 733/733 与 `build` 通过）与 `verifier-rust`（#118，复核 `3bc6ea528` 全部 #107 修复，clippy 0 警告、`file_watch::`／`editor::`／`project_files::`／`buffers::` 103/103 含 4 ignored 通过）。保持 `State: open（已实现于 int/p2-multi-workspace-141，待用户接受）`；未推送、未写 GitHub。
- 2026-11-30，用户接受并本地合入 `main`：`int/p2-multi-workspace-141` 完成双轴 `code-review` 修复（`934e28684`、`d1aa8a4ee`，含活动工作目录切换入口接线），独立复审获准（`review-spec` 0 findings #166、`review-standards` 0 hard violations #172），完整 `pnpm check` exit 0（986 JS／TS ＋ 1,508 Rust）。按用户授权（「没问题就合入」），`main` 从 `da6290dab` 快进至 `d1aa8a4ee`；本地状态置为 `closed`／`completed`；未推送、未写 GitHub。
