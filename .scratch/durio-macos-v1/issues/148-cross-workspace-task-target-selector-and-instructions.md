# 148：跨 Workspace Task 续作、目标 Workspace 选择片与目标独占说明文件

ID: 148
Type: task
Status: ready-for-agent
State: closed
Resolution: completed（2026-11-30 用户接受）
Assignee: none
Blocked by: 146, 147
Parent: 141
Stage: P2
GitHub: none
GitHub last known: not-created
Sync: pending（2026-11-30 用户接受、本地 closed／completed 并快进合入 main；远端恢复并获授权后创建真实映射并回读）
Updated: 2026-11-30（用户接受并快进合入 main）

父规格：[141：多项目与多 Workspace 底座](141-multi-project-and-multi-workspace.md)。沿用其已确认范围、领域契约、测试接缝与授权边界；编号为本地编号。

**What to build:** 打通单项目多 Workspace 下的 Agent 执行与验证闭环：解锁同 Project 跨 Workspace 续作同一 Task、升级项目级 Run 分页与筛选、在 Composer 提供目标 Workspace 选择片、支持跨同项目 Workspace 附件与精准未保存门控（Q5），并落实按 Workspace 开关与目标独占的 `AGENTS.md`／`CLAUDE.md` 说明文件作用域以及跨根 Verification 视图对齐。

**Blocked by:** [146](146-multi-root-watch-editor-tree-and-search.md)（多根编辑器、文件与草稿模型）、[147](147-per-workspace-terminals-git-read-and-review-scopes.md)（按 Workspace 终端、Git 读取与跨根 Session 审阅）。

## Acceptance criteria

- [x] 同 Project 跨 Workspace 续作 Task：
  - `store/turns.rs` 的 `task_session()` 改为核对 `task.project_id == target_workspace.project_id` 且目标 Workspace `removed_at IS NULL`；同项目内 Turn 1 选仓库 A、Turn 2 选仓库 B 续作同一 Task 成功，各 Run 保持不可变的 `(project_id, workspace_id, workspace_root)` 归属；跨 Project 续作仍返回 `AcceptError::TaskElsewhere`；
  - `list_runs` 增加 `project_id` 键集分页与按「全部工作目录 / 单个 Workspace」筛选（复用票 142 的 `run_project` 索引，保持异步不在主线程执行）；多 Workspace 项目中 Run 列表项展示目标 Workspace 标签（所属 Workspace 已移除时标「已移除」）。
- [x] Composer 工作目录选择片与跨根附件门控（**Q5 裁定**）：
  - 单 Workspace 项目隐藏选择片；多 Workspace 项目展示目标 Workspace 选择片，切换仅影响**下一条 Run**，绝不改动或中断在途 Run；
  - `AttachmentRequest::File`／`Selection` 增加可选 `workspace_id`（缺省为目标 Workspace），允许附加同项目内其他可用 Workspace 的文件，在 `turn_context` 与 Trace 中记录来源 `workspace_id` 与相对路径；
  - 发送前未保存缓冲门控**仅检查目标 Workspace 与已附加文件**的脏缓冲，无关 Workspace 的未保存草稿不阻塞发送；Run 的实际写权限与执行边界仍严格限于本次目标 Workspace。
- [x] 目标独占 `AGENTS.md`／`CLAUDE.md` 说明文件作用域与按 Workspace 开关：
  - 新增宿主命令 `set_workspace_instructions_enabled(workspace_id, enabled)` 持久化 `workspace.instructions_disabled`；
  - `turn_context::prepare()` 只对本次 Run 的**目标 Workspace** 加载说明文件（沿用 `AGENTS.md` 优先、`CLAUDE.md` 兼容与 32 KiB 截断）；若目标 Workspace 已关闭开关，记录 `ContextOutcome::NotLoaded("已按 Workspace 关闭说明文件加载")` 且不注入；
  - 若 Project 含多个活动 Workspace，对同项目内**其他非目标 Workspace** 的 `AGENTS.md`／`CLAUDE.md` 绝不注入，并在 `turn_context` 与 Trace 显式记为 `ContextOutcome::NotLoaded("非本次目标工作目录，需要时读取")`（含来源 `workspace_id`）；外部修改在下一条 Run 自动重读、在途 Run 不换。
- [x] 对齐 `store/verification.rs`、`verification.rs` 与 `VerificationPanel.tsx` 的项目／跨 Workspace Task 查询，使跨根 Task 的验证计划、证据与结果率完整准确展示，不遗漏或错配目标 Workspace。

## Scope and verification

对应父规格第 2.4 节（Track B4）。主要变更范围：`apps/desktop/src-tauri/src/store/turns.rs`、`store/runs.rs`、`store/verification.rs`、`turn_context.rs`、`run_manager.rs`、`verification.rs`、`main.rs`、`crates/protocol/src/app.rs`、`apps/desktop/src/RunsPanel.tsx`、`VerificationPanel.tsx`、`turnContextView.ts`、`App.tsx`（`useNextTurn` 附件状态）。

本票不修改 `ProjectPage.tsx`（说明文件开关在项目页工作目录行上的最终整合归[票 149](149-workspace-removal-and-project-erasure.md)，本票在 `TurnContext` 区域与宿主命令层先完整闭环）；不含全局指令与 `.durio/rules/*.md` 规则文件（属票 22 Track C，Out of Scope）。

验证沿用[父规格的 Testing Decisions](141-multi-project-and-multi-workspace.md#testing-decisions)：接缝 ①（跨根续作与跨项目拒绝、项目分页筛选、Q5 脏缓冲门控范围、开关关闭不注入、跨根 Verification）、接缝 ②（真实双仓库 Project 跑两轮 Run，回读模型中继录下的真实 `ModelRequest` 载荷，证明 Turn 1 仅含仓库 A 的 `AGENTS.md`、Turn 2 仅含仓库 B 的 `AGENTS.md`，且写边界限于目标根）与接缝 ③（Composer 选择片显隐、跨根附件与未加载提示）。本票通过只证明 Track B4 切片。

## Comments

- 2026-11-30：从[父规格 141](141-multi-project-and-multi-workspace.md)拆出，`Status: ready-for-agent`，`State: open`，尚未批准实施。
- 2026-11-30，实现与核验（分支 `ticket/148-cross-workspace-task-instructions` @ `6196261b7`，Wave 4，线性快进集成于 `int/p2-multi-workspace-141`，待用户接受）：完成 Schema v54（`turn_context.workspace_id` 及降级钩子）、同 Project 跨 Workspace 续作 Task（`AcceptError::{WorkspaceRemoved, TaskElsewhere}`）、走 `run_project` 索引的异步项目级 `list_runs` 分页与筛选、Composer 目标 Workspace 选择片与 Q5 跨根附件及精准脏缓冲门控、按 Workspace 开关与目标独占 `AGENTS.md`／`CLAUDE.md` 注入（含接缝 ② 真实双仓中继回读 E2E 测试，确认 Turn 1／Turn 2 仅注入各自目标根说明且写权限严限目标根），以及跨 Workspace Verification 对齐。双路独立核验通过：`verifier-ts`（#136，复核 `6196261b7` 全部 #132 修复，Biome `lint:ts` 240 文件 0/0、desktop TS 744/744 与 `build` 通过）与 `verifier-rust`（#137，复核 `6196261b7` 修复 #133 `fx.shutdown().await`，clippy 0 警告、targeted Rust 94/94 及接缝 ② 双仓 E2E 1/1 通过）。保持 `State: open（已实现于 int/p2-multi-workspace-141，待用户接受）`；未推送、未写 GitHub。
- 2026-11-30，用户接受并本地合入 `main`：`int/p2-multi-workspace-141` 完成双轴 `code-review` 修复（`934e28684`、`d1aa8a4ee`，含全项目 `RunScope` 计数／清理／清除／导出对齐），独立复审获准（`review-spec` 0 findings #166、`review-standards` 0 hard violations #172），完整 `pnpm check` exit 0（986 JS／TS ＋ 1,508 Rust）。按用户授权（「没问题就合入」），`main` 从 `da6290dab` 快进至 `d1aa8a4ee`；本地状态置为 `closed`／`completed`；未推送、未写 GitHub。
