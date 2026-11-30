# 143：侧栏项目列表、`#` 快速切换、置顶归档与按项目标签隔离

ID: 143
Type: task
Status: ready-for-agent
State: closed
Resolution: completed（2026-11-30 用户接受）
Assignee: none
Blocked by: 142
Parent: 141
Stage: P2
GitHub: none
GitHub last known: not-created
Sync: pending（2026-11-30 用户接受、本地 closed／completed 并快进合入 main；远端恢复并获授权后创建真实映射并回读）
Updated: 2026-11-30（用户接受并快进合入 main）

父规格：[141：多项目与多 Workspace 底座](141-multi-project-and-multi-workspace.md)。沿用其已确认范围、领域契约、测试接缝与授权边界；编号为本地编号。

**What to build:** 在桌面端工作台落地多项目导航与切换体验：侧栏项目列表（置顶优先＋最近活动排序、打开／重命名／置顶／归档操作）、已归档项目与会话视图、QuickOpen（`⌘P`）的 `#` 项目模式、窗口标题同步与去除内部 UUID 暴露，以及按 `project_id` 隔离并持久化的编辑器标签与草稿恢复。

**Blocked by:** [142](142-project-workspace-schema-and-multi-project-host.md)（Core Store Schema 与多项目宿主 API）。

## Acceptance criteria

- [x] 侧栏列出全部活动项目（`archived_at IS NULL`），置顶项目排在顶部、其余按 `last_opened_at DESC` 排序；支持 `+` 打开文件夹、重命名、置顶／取消置顶、归档（「从列表里移除」）。
- [x] 归档前若宿主报告该项目存在进行中／暂停 Run、运行中终端或后台作业，界面先展示具体活跃资源清单并说明「归档不会停止这些执行，可在监督入口／已归档视图继续查看与停止」，用户确认后再执行归档（Q6）；归档当前项目后自动切至最近活动项目，无活动项目时回到欢迎态。
- [x] 提供「已归档的项目与会话」入口，可只读查看已归档项目历史并一键「恢复」回到活动列表；通过打开文件夹命中已归档项目时展示「已从归档恢复项目 `<项目名>`」提示（Q2）。
- [x] QuickOpen（`⌘P`）支持键入 `#` 进入项目模式，列出全部活动项目并展示：项目名、Workspace 路径摘要（单根路径或「`<首目录名>` 等 N 个工作目录」）、主 Workspace 分支名（异步非阻塞读取）、上次打开时间、置顶标记与 `目录不可用`／`权限不足` 徽标；选中后切换项目；`#` 模式与普通文件名模式切换互不污染。
- [x] 切换项目时同步更新 macOS 窗口标题为 `<项目名> — durio`（无项目时为 `durio`）；移除工作台卡片暴露给用户的内部 UUID（`projectId`／`workspace.id`）。
- [x] 编辑器按 `project_id` 隔离并经 `save_project_tabs`／`project_tabs` 持久化标签集合：在项目 A 留有未保存脏标签时切至项目 B 编辑再切回项目 A，不弹出保存拦截框，项目 A 的标签顺序、激活标签、未保存状态与 `buffer_draft` 修订全部完整恢复（含崩溃后草稿恢复）。

## Scope and verification

对应父规格第 1.3 节（Track A2）。主要变更范围：`apps/desktop/src/App.tsx`、`projectView.ts`（新）、`workspaceView.ts`、`searchView.ts`、`FilesPanel.tsx`（QuickOpen `#` 切换）、`EditorPanel.tsx`、`editorView.ts`。

本票不修改 `ProjectPage.tsx`（归[票 144](144-project-identification-and-project-page.md)），也不实现多根文件树或全项目全文搜索（归[票 146](146-multi-root-watch-editor-tree-and-search.md)）。

验证沿用[父规格的 Testing Decisions](141-multi-project-and-multi-workspace.md#testing-decisions)：接缝 ① 与 ③（`projectView.test.ts`、`editorView.test.ts`、`searchView.test.ts`）。本票通过只证明 Track A2 切片。

## Comments

- 2026-11-30：从[父规格 141](141-multi-project-and-multi-workspace.md)拆出，`Status: ready-for-agent`，`State: open`，尚未批准实施。
- 2026-11-30，实现与核验（分支 `ticket/143-project-sidebar-tabs` @ `e8f4306da`，合并 `67ca587b4` ＋ Wave-2 集成接线 `6475b6c46`，Wave 2，已集成于 `int/p2-multi-workspace-141`，待用户接受）：完成侧栏活动项目列表（置顶优先＋最近活动）、归档确认与已归档项目只读检查／恢复视图、QuickOpen `#` 项目模式、窗口标题同步（`6475b6c46` 在 `capabilities/default.json` 启用 `core:window:allow-set-title`）、去除主界面内部 UUID 暴露，以及按 `project_id` 隔离持久化标签与 `buffer_draft` 恢复。独立核验通过：`verifier-ts`（#86，复核 `e8f4306da` 修复全部 #78 评审项，`@durio/desktop` `typecheck`、Biome `lint:ts` 235 文件 0/0、`prettier --check`、desktop TS 708/708 与 `build` 全部通过）。保持 `State: open（已实现于 int/p2-multi-workspace-141，待用户接受）`；未推送、未写 GitHub。
- 2026-11-30，用户接受并本地合入 `main`：`int/p2-multi-workspace-141` 完成双轴 `code-review` 修复（`934e28684`、`d1aa8a4ee`），独立复审获准（`review-spec` 0 findings #166、`review-standards` 0 hard violations #172），完整 `pnpm check` exit 0（986 JS／TS ＋ 1,508 Rust）。按用户授权（「没问题就合入」），`main` 从 `da6290dab` 快进至 `d1aa8a4ee`；本地状态置为 `closed`／`completed`；未推送、未写 GitHub。
