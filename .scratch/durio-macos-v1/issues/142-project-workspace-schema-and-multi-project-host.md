# 142：Core Store Schema、迁移与多项目宿主管理

ID: 142
Type: task
Status: ready-for-agent
State: closed
Resolution: completed（2026-11-30 用户接受）
Assignee: none
Blocked by: none
Parent: 141
Stage: P2
GitHub: none
GitHub last known: not-created
Sync: pending（2026-11-30 用户接受、本地 closed／completed 并快进合入 main；远端恢复并获授权后创建真实映射并回读）
Updated: 2026-11-30（用户接受并快进合入 main）

父规格：[141：多项目与多 Workspace 底座](141-multi-project-and-multi-workspace.md)。沿用其已确认范围、领域契约、测试接缝与授权边界；编号为本地编号。

**What to build:** 为核心库增加零损前向迁移以支撑多项目与多 Workspace 底座（`project` 元数据与活动 Workspace、`workspace` 软移除与说明文件开关及部分唯一索引、`current_project`、`project_tab_layout`、`file_save.workspace_id`、`history_gap.project_id` 与 `run_project` 索引），并交付多项目宿主 API 及升级后的 `open_workspace` 目录身份匹配规则。

**Blocked by:** None（Wave 1，可率先开始）。

## Acceptance criteria

- [x] 新增前向迁移（单事务原子升级，迁移前沿用自动 `VACUUM INTO backups/`）：
  - `project` 表新增 `name`（默认回填首个 `workspace.root_path` 末级目录名，无法提取时 `"未命名项目"`）、`pinned_at`、`archived_at`、`last_opened_at`、`active_workspace_id`；
  - `workspace` 表新增 `removed_at`、`instructions_disabled`（默认 `0`），并将唯一索引 `workspace_root_object` 重建为部分唯一索引 `WHERE removed_at IS NULL`；
  - 新增 `current_project` 单例表，将工作台当前状态权威收敛至 `current_project`＋`project.active_workspace_id`（保留 `CoreStore::current_workspace()` 兼容读取辅助），旧库无打开记录时不猜造当前项目；
  - 新增 `project_tab_layout` 表保存按项目隔离的标签列表与激活标签键；
  - 为 `file_save` 新增可空 `workspace_id`、为 `history_gap` 新增 `project_id`（按 `workspace.project_id` 回填），并建立 `run_project ON run(project_id)` 索引。
- [x] 从 v1／v7／v9／v51 旧库夹具迁移后，既有 `project`、`workspace`、`run`、`history_gap` 等记录零丢失；历史单目录项目全部保持独立 Project，绝不按名称或远端自动合并，也不提供原地合并（Q1）。
- [x] 交付多项目宿主命令与协议类型：`list_projects`、`current_project`、`switch_project`、`rename_project`、`pin_project`、`archive_project`、`unarchive_project`、`save_project_tabs`、`project_tabs`。
- [x] 升级 `open_workspace` 路径匹配（经 `workspace::check()`，继续拒绝根卷／主目录及其上级／系统目录／禁区／不可识别卷／不可读与 TCC 拒绝目录）：
  - 命中活动 Project 的未移除 Workspace → 切换至该 Project 并选中该 Workspace，不新建，返回原项目切换提示；
  - 命中已归档 Project 的未移除 Workspace → 自动取消归档并切换至该 Project，返回「已从归档恢复项目 `<项目名>`」提示（Q2）；
  - 未登记、旧记录 `Unverified` 或原路径已被替换 `Replaced` → 新建 Project＋首个 Workspace 并设为 `current_project`；
  - 软移除后再次登记同一真实路径不触发 `UNIQUE` 冲突，且分配新 `workspace.id`。
- [x] `archive_project` 在归档前核查该项目下是否存在进行中／暂停 Run、运行中终端或后台作业，返回活跃资源清单；用户确认归档后写入 `archived_at` 且不中断在途执行，归档当前项目时自动切至最近活动项目（无则回到空状态）；`unarchive_project` 将其恢复至活动列表。

## Scope and verification

对应父规格第 1.1、1.2 节（Track A1）。主要变更范围：`apps/desktop/src-tauri/src/store.rs`、`store/projects.rs`（新）、`workspace.rs`、`main.rs`、`crates/protocol/src/app.rs`（及 `pnpm protocol:gen` 生成物）。同步更新核心库旧版本降级测试辅助链，确保既有迁移测试全部通过。

本票仅交付 Schema、核心存储与宿主命令层，不含侧栏 UI、QuickOpen `#` 或前端标签切换（归[票 143](143-project-sidebar-quickopen-archive-and-tab-isolation.md)），不含项目识别（归[票 144](144-project-identification-and-project-page.md)），也不含多 Workspace 添加／重新定位／移除与 Provider 私有目录（归[票 145](145-multi-workspace-host-and-provider-private-dirs.md)、[票 149](149-workspace-removal-and-project-erasure.md)）。

验证沿用[父规格的 Testing Decisions](141-multi-project-and-multi-workspace.md#testing-decisions)：接缝 ①（真实临时数据区与 v1／v7／v9／v51 升级夹具）。本票通过只证明 Track A1 切片。

## Comments

- 2026-11-30：从[父规格 141](141-multi-project-and-multi-workspace.md)拆出，`Status: ready-for-agent`，`State: open`，尚未批准实施。
- 2026-11-30，实现与核验（分支 `ticket/142-multi-project-schema-host` @ `3efaa57d1`，Wave 1，已集成于 `int/p2-multi-workspace-141`，待用户接受）：完成 SQLite v52 原子前向迁移（含 `revert_multi_project_for_test` 降级链与 v1／v7／v9／v51 升级测试）、`store/projects.rs` 多项目存储与 Q1／Q2／Q6 契约、升级后 `open_workspace` 路径身份匹配与全部 9 项 `off_main` 多项目宿主命令及协议生成物。独立核验通过：`verifier-rust`（#70，`cargo fmt --check`、`protocol:check`、desktop `typecheck`、Biome `lint:ts` 232 文件 0 问题、desktop TS 688/688、targeted Rust 174/174 含 5 ignored 全部通过）。保持 `State: open（已实现于 int/p2-multi-workspace-141，待用户接受）`；未推送、未写 GitHub。
- 2026-11-30，用户接受并本地合入 `main`：`int/p2-multi-workspace-141` 完成双轴 `code-review` 修复（`934e28684`、`d1aa8a4ee`），独立复审获准（`review-spec` 0 findings #166、`review-standards` 0 hard violations #172），完整 `pnpm check` exit 0（986 JS／TS ＋ 1,508 Rust）。按用户授权（「没问题就合入」），`main` 从 `da6290dab` 快进至 `d1aa8a4ee`；本地状态置为 `closed`／`completed`；未推送、未写 GitHub。
