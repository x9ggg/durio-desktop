# 145：多 Workspace 宿主管理与按 Workspace 的 Provider 私有目录

ID: 145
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

**What to build:** 在宿主层落地单项目多 Workspace 管理（添加、带目录对象身份核对的重新定位、按显式 `workspace_id` 解析根与发布租约的 `Workbench` 原语），并落地按 Workspace 隔离的 `providers.noindex/<adapter>/<workspace-id>/` 目录规范、macOS Time Machine 排除接缝与 Gateway `agentDir` 注入。

**Blocked by:** [142](142-project-workspace-schema-and-multi-project-host.md)（Core Store Schema 与多项目宿主 API）。

## Acceptance criteria

- [x] 宿主命令 `add_workspace(project_id)`：经 `workspace::check()` 校验目录后，将多个真实目录（含不同 Git 仓库与非 Git 目录）加入同一 Project；若目录已登记在其他活动 Project 则拒绝重复登记并返回所属项目信息以供切换；若命中已归档 Project 则如实提示归属不静默重复登记；若已在当前 Project 则直接聚焦并返回提示；新加入目录在项目原无 `active_workspace_id` 时自动设为活动 Workspace。
- [x] 宿主命令 `relocate_workspace(workspace_id)`：仅在原目录处于 `Unavailable` 时可用；新目录经 `workspace::check()` 通过且未登记在其他活动 Workspace 后，返回确认预演信息（原路径 → 新真实路径、目录对象身份 `(root_volume, root_object)` 是否与原记录一致）；确认后在单事务内更新路径与卷／对象身份并保留 `workspace.id` 与全部历史不变；原路径出现新目录（`Replaced`）时绝不自动复用旧身份。
- [x] 记录并暴露重新定位后的目录对象身份连续性事实，落实 **Q3 裁定**：同一 `(root_volume, root_object)` 移动时，定位前历史 Change Batch 保持可核对恢复；不同对象身份（拷贝目录）时标记为只读审阅、禁止自动写回恢复（审阅与恢复侧消费在[票 147](147-per-workspace-terminals-git-read-and-review-scopes.md)完成）。
- [x] `Workbench` 提供按显式 `workspace_id` 工作的多根解析原语（`list_project_workspaces`、`root_of(workspace_id)`、`begin_publication_for(workspace_id, writes)`），解除后续模块对单例 `current_workspace` 的耦合。
- [x] 在 `crates/platform` 新增 `Platform::exclude_from_backup(&path)`，在 macOS 上调用 `CSBackupSetItemExcluded(..., true)` 并有测试经 `CSBackupIsItemExcluded` 核实生效；`AppDataArea::provider_dir(adapter, workspace_id)` 落位于 `<app_data_dir>/providers.noindex/<adapter>/<workspace-id>/` 并同时应用 `.noindex` 与 Time Machine 排除。
- [x] Gateway 进程自身 `HOME` 迁至 `<app_data_dir>/providers.noindex/gateway-home`（设 Time Machine 排除）；`HostFrame::StartRun` 携带 `provider_state_dir`，`packages/gateway/src/piRuns.ts` 将 `agentDir` 指向 `providers.noindex/pi-sdk/<workspace-id>/`；对升级遗留的旧 `providers/gateway-home` 做一次性安全清理／迁移。
- [x] 提供纯视图模块 `workspaceManagementView.ts` 覆盖添加／重复项目切换／重新定位确认（含同对象 vs 不同对象恢复提示）的文案与状态模型。

## Scope and verification

对应父规格第 2.1 节（Track B1）。主要变更范围：`apps/desktop/src-tauri/src/workspace.rs`、`store/projects.rs`、`data_area.rs`、`crates/platform/src/{lib.rs,macos.rs}`、`gateway.rs`、`run_manager.rs`、`main.rs`、`crates/protocol/src/{app.rs,control.rs}`、`packages/gateway/src/piRuns.ts`、`apps/desktop/src/workspaceManagementView.ts`（新）。

为保持 Wave 2 并行无冲突，本票不修改 `ProjectPage.tsx`（由[票 144](144-project-identification-and-project-page.md)新建，[票 149](149-workspace-removal-and-project-erasure.md)统一挂载工作目录增／重定位／移除与危险区界面）。Workspace 移除操作（`remove_workspace`）及其派生目录删除验收归[票 149](149-workspace-removal-and-project-erasure.md)。

验证沿用[父规格的 Testing Decisions](141-multi-project-and-multi-workspace.md#testing-decisions)：接缝 ①（添加、重复拒绝、不可用与 `Replaced`、重新定位同对象 vs 不同对象、Time Machine 排除核验）、接缝 ②（双 Workspace 各自执行真实 Run，核实 Pi 私有状态分别写入各自 `providers.noindex/pi-sdk/<ws-id>/`）与接缝 ③（`workspaceManagementView.test.ts`）。本票通过只证明 Track B1 切片。

## Comments

- 2026-11-30：从[父规格 141](141-multi-project-and-multi-workspace.md)拆出，`Status: ready-for-agent`，`State: open`，尚未批准实施。
- 2026-11-30，实现与核验（分支 `ticket/145-multi-workspace-host` @ `71024c537`，合并 `d38e77732`，Wave 2，已集成于 `int/p2-multi-workspace-141`，待用户接受）：交付 `add_workspace`、两段式 TOCTOU 保护 `relocate_workspace` 与 Schema v53 Q3 目录对象连续性列、`Workbench` 多根解析原语、`Platform::exclude_from_backup`（实测 `CSBackupIsItemExcluded`）、`providers.noindex/<adapter>/<ws-id>/` 与符号链接安全旧目录清理、Gateway 协议 v13 `provider_state_dir`／`piRuns.ts` 路由（含接缝 ② 双 Workspace 真实 Run 隔离测试）及 `workspaceManagementView.ts`。双路独立核验通过：`verifier-ts`（#89，核验 `49d8e4840` TS／Gateway／Protocol-TS，Biome 234 文件 0/0、desktop TS 694/694、gateway 63/63、bundle 4/4 通过，后续 `71024c537` 仅改 Rust 故结转通过）与 `verifier-rust`（#94，复核 `71024c537` 修复 #90 `data_area.rs` 父目录 symlink 边界，clippy 全工作区 0 警告、`durio-platform` 84/84、projects／workspace 49/49、接缝 ② 双 Workspace 隔离 5/5 全部通过）。保持 `State: open（已实现于 int/p2-multi-workspace-141，待用户接受）`；未推送、未写 GitHub。
- 2026-11-30，用户接受并本地合入 `main`：`int/p2-multi-workspace-141` 完成双轴 `code-review` 修复（`934e28684`、`d1aa8a4ee`），独立复审获准（`review-spec` 0 findings #166、`review-standards` 0 hard violations #172），完整 `pnpm check` exit 0（986 JS／TS ＋ 1,508 Rust）。按用户授权（「没问题就合入」），`main` 从 `da6290dab` 快进至 `d1aa8a4ee`；本地状态置为 `closed`／`completed`；未推送、未写 GitHub。
