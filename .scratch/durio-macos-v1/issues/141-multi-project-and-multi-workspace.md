# 多项目与多 Workspace 底座

ID: 141
Type: task
Status: ready-for-agent
State: closed
Resolution: completed（2026-11-30 用户接受）
Assignee: none
Blocked by: none
Parent: 01
Stage: P2
GitHub: none
GitHub last known: not-created
Sync: pending（2026-11-30 用户接受、本地 closed／completed 并快进合入 main；远端恢复并获授权后创建真实映射并回读）
Implementation baseline: 062e77882
Updated: 2026-11-30（用户接受并快进合入 main）

地图：[durio macOS 初版](../map.md)。本票是 [P2 阶段清单](../../../docs/acceptance/stages/p2.md)中「工作台 P2（票 22，Split A+B）」以及「持久化 P2（票 19）」内 Workspace 移除与项目彻底清除部分的实施规格，使用实现票分诊角色。范围与依据来自 [P2 缺口盘点](../p2-gap-audit-2026-11-26.md)、[票 03](03-domain-identities.md#answer)、[票 19](19-storage.md#answer)、[票 22](22-project-workbench.md#answer)、[票 41](41-git-operations-surface.md#answer)、[ADR 0001](../../../docs/adr/0001-single-core-store-and-blob-store.md)、[规格 125 数据生命周期](125-data-lifecycle.md)，以及 2026-11-30 用户确认的 Q1–Q7 裁定（见 Comments）。前置决策票均已解决，本票无阻塞。

## Question

将 [P2 阶段清单](../../../docs/acceptance/stages/p2.md)中的工作台多项目／多 Workspace 能力与持久化 P2 交接底座合成一份可实施、可分波次并行验证的父规格：

- **Track A（多项目骨架）**：Core Store Schema 与零损迁移、多项目管理、侧栏项目列表与 `#` 快速切换、置顶／归档／恢复、按项目隔离编辑器标签与草稿、共享 TS/JS 项目识别引擎与项目页。
- **Track B（单项目多 Workspace）**：多 Workspace 添加／重新定位／按 Workspace 隔离 `providers.noindex/` 并排除 Time Machine、多根文件监听／编辑器／文件树／搜索、按 Workspace 终端、Git 读取解耦与两种审阅范围归属、同项目跨 Workspace 续作 Task 与目标独占 `AGENTS.md` 作用域、Workspace 移除与项目彻底清除（含 `ProjectErasure` 账本重放）。
- **持久化 P2 交接契约**：直接闭环 Workspace 移除与项目彻底清除，为后续紧凑收尾规格（完整备份恢复、核心库损坏移旁、FTS5）提供清洁前置。

## Answer

本规格只落实前置决策票与 2026-11-30 用户确认的 Q1–Q7 推荐默认裁定。`ready-for-agent` 表示规格与拆出的 8 张实现子票（[142](142-project-workspace-schema-and-multi-project-host.md)–[149](149-workspace-removal-and-project-erasure.md)）已明确可供排期与实施，**不表示已批准开始实施或相关 P2 行已通过**。来源适用顺序为：用户后续明确指示 → 本票 Comments 记录的 2026-11-30 Q1–Q7 裁定 → 票 03／19／22／41 的现行 Answer（以[票 40 收口](40-scope-and-acceptance-consolidation.md#answer)为准）→ 本规格正文。

## Problem Statement

现有实现虽在核心库表结构上区分了 `project` 与 `workspace` 两张表，但在 **Core Store Schema、Rust 宿主命令／服务、前端 React 状态与视图控制器** 三层中，全部写死了「一个目录 = 一个 Project」「全局唯一 `current_workspace`」的单工作目录假设（基线 `062e77882`，`SCHEMA_VERSION = 51`）。这同时阻塞了 P2 阶段清单里的「工作台 P2（票 22）」与「持久化 P2（票 19）」两块核心门槛。

### 当前单 Workspace 瓶颈地图

#### 1. Core Store Schema 与存储层

| 位置                                                                                                         | 现状硬编码假设                                                                                                                                                                                                                                | 阻塞的能力                                                                                                              |
| ------------------------------------------------------------------------------------------------------------ | --------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | ----------------------------------------------------------------------------------------------------------------------- |
| `apps/desktop/src-tauri/src/store.rs`（`project` 表）                                                        | 仅有 `(id, created_at)`，缺少 `name`、`pinned_at`、`archived_at`、`last_opened_at` 与 `active_workspace_id`                                                                                                                                   | 多项目展示、重命名、置顶、最近排序、归档与恢复                                                                          |
| `apps/desktop/src-tauri/src/store.rs`（`workspace` 表与唯一索引）                                            | 无 `removed_at`、无说明文件加载开关；唯一索引 `workspace_root_object ON workspace(root_path, root_volume, root_object)` 不是部分索引                                                                                                          | Workspace 软移除保留历史的同时再次登记同一目录会触发 `UNIQUE` 冲突；无法按 Workspace 关闭 `AGENTS.md` 加载              |
| `apps/desktop/src-tauri/src/store.rs`（`current_workspace` 与 `open_workspace`／`insert_workspace`）         | 单例表只存单个 `workspace_id`；每次打开新目录一律新建一行 `project`＋一行 `workspace`                                                                                                                                                         | 无法把目录加入既有 Project；无「当前 Project」与「项目内当前选定 Workspace」的分离概念                                  |
| `apps/desktop/src-tauri/src/store.rs` 与 `store/turns.rs`                                                    | `task` 表强绑定单个 `workspace_id`；`task_session()` 若 `task.workspace_id != submission.workspace_id` 直接返回 `AcceptError::TaskElsewhere`                                                                                                  | 违反票 03：同 Project 内多仓库（如前后端）无法在同一 Task／Session 中切换目标 Workspace 继续推进                        |
| `apps/desktop/src-tauri/src/store.rs`（`file_save`、`history_gap`）                                          | `file_save` 无 `workspace_id`；`history_gap` 仅存 `workspace_id`，无 `project_id`                                                                                                                                                             | 项目彻底清除时无法按关系精确删除某 Project 的用户保存记录与跨 Workspace 历史缺口                                        |
| `apps/desktop/src-tauri/src/store/runs.rs`、`store/review.rs`、`store/terminals.rs`、`store/verification.rs` | `run_page`、`selected_runs`、`review_batches`、`terminals`、`latest_run_in`、`workspace_tasks` 全按单个 `workspace_id` 过滤；无 `run(project_id)` 索引；`review_batches` 按 `w.root_path = base.root_path` 连接在重新定位后会丢失卷与对象身份 | 无法按 Project／Session 汇总 Run、审阅批次、终端与验证；重新定位后旧批次 `RegisteredRoot::open()` 会退化为 `Unverified` |
| `apps/desktop/src-tauri/src/data_area.rs`、`gateway.rs`、`packages/gateway/src/piRuns.ts`                    | Provider 私有状态写死为全局单一目录 `providers/gateway-home`（`pi-agent`），未使用 `.noindex` 后缀，也未设置 macOS Time Machine 排除                                                                                                          | 阻塞票 19 Q2／Q17：移除单个 Workspace 或彻底清除单个 Project 时，无法定向删除对应 Provider 私有目录                     |
| `apps/desktop/src-tauri/src/ledger.rs`                                                                       | `ledger::Entry` 仅有 `ContentCleanup` 与 Run 级 `Erasure`，无 `ProjectErasure` 条目与重放分支                                                                                                                                                 | 备份恢复或快照恢复后无法阻止已彻底清除的 Project 复活                                                                   |

#### 2. Rust 宿主命令与服务层

| 位置                                                                                       | 现状硬编码假设                                                                                                                                                                                                                       | 阻塞的能力                                                                                         |
| ------------------------------------------------------------------------------------------ | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------ | -------------------------------------------------------------------------------------------------- |
| `apps/desktop/src-tauri/src/workspace.rs`                                                  | `Workbench` 仅提供 `open()`、`registrations()`、`current()`、`root()`、`begin_publication()`；无 Project 管理与 Workspace 增／重定位／移除接口                                                                                       | Track A 与 Track B 全部核心操作                                                                    |
| `apps/desktop/src-tauri/src/main.rs`                                                       | 无 Project 命令；`open_file`、`save_file`、`save_file_as`、`watch_workspace`、`list_directory`、`perform_file_operation`、`list_files`、`search_project`、`start_terminal`、`list_terminals` 均不接收 `workspace_id` 或 `project_id` | 多 Workspace 下无法操作非当前根的目录树、编辑器、搜索、监听与终端                                  |
| `apps/desktop/src-tauri/src/editor.rs`、`project_files.rs`、`project_files/search.rs`      | 仅经单例 `self.workbench.root()` 解析当前根，非当前根文件被标 `ReadOnly::OutsideWorkspace`；`ListFiles` 与 `FileMatches` 无来源 Workspace 字段                                                                                       | 多根项目中打开或保存第二个 Workspace 的文件会被误拒；搜索与快速打开无法标注来源 Workspace          |
| `apps/desktop/src-tauri/src/file_watch.rs`                                                 | 仅持有一个 `active: Mutex<Option<Active>>` 监听器，`follow()` 切换即销毁旧监听                                                                                                                                                       | 多 Workspace 项目无法同时监听全部活动根                                                            |
| `apps/desktop/src-tauri/src/git_read.rs`（及 `branches.rs`、`history.rs`、`git_panel.rs`） | `current_root()` 与 `current_registered_root()` 强制校验 `current.workspace.id == workspace_id`；`refresh_workspace()` 直接重写单根 `FileWatch`                                                                                      | 多根文件树无法同时读取多个 Workspace 的分支与 Git 状态；切换选中 Workspace 时并发 Git 读取互相报错 |
| `apps/desktop/src-tauri/src/terminal.rs` 与 `crates/protocol/src/terminal.rs`              | `StartTerminal` 无 `workspace_id`；`Terminals::list()` 按单例 `current()` 过滤                                                                                                                                                       | 无法向指定 Workspace 启动终端或按 Workspace 分组列出项目全部终端                                   |
| `apps/desktop/src-tauri/src/turn_context.rs`、`run_manager.rs`、`verification.rs`          | `turn_context::prepare()` 只读单根，无按 Workspace 关闭开关，不感知同项目非目标 Workspace；`AttachmentRequest` 无 `workspace_id`；`Verification` 假设 Task 永不跨 Workspace                                                          | 无法落实目标独占 `AGENTS.md` 注入、跨 Workspace 附件来源标注与跨根验证视图                         |

#### 3. 前端状态与 UI 层

| 位置                                                                                                                                         | 现状硬编码假设                                                                                                 | 阻塞的能力                                                                                |
| -------------------------------------------------------------------------------------------------------------------------------------------- | -------------------------------------------------------------------------------------------------------------- | ----------------------------------------------------------------------------------------- |
| `apps/desktop/src/App.tsx` 与 `workspaceView.ts`                                                                                             | 仅维护单个 `state.current`；无侧栏项目列表、置顶／归档／项目页；窗口标题未同步项目名；UI 直接暴露内部 UUID     | 无多项目入口与切换；违反票 03／22「UI 不显示内部编号」                                    |
| `apps/desktop/src/FilesPanel.tsx`、`fileTreeView.ts`、`searchView.ts`                                                                        | 绑定单一 `workspace`；目录缓存仅以相对路径作键；QuickOpen 无 `#` 项目模式；搜索无范围切换与来源 Workspace 标注 | 无法渲染多根文件树、无法切「整个项目」搜索、无法快速切换项目                              |
| `apps/desktop/src/EditorPanel.tsx` 与 `editorView.ts`                                                                                        | 扁平单一 `tabs` 数组，切换时既不按 Project 隔离恢复标签，也只恢复单个 `workspaceId` 的草稿                     | 切换项目再切回无法恢复专属标签与未保存缓冲                                                |
| `apps/desktop/src/RunsPanel.tsx`、`turnContextView.ts`、`TerminalPanel.tsx`、`ReviewPanel.tsx`、`gitChangesView.ts`、`VerificationPanel.tsx` | Run 列表、Composer、附件门控、终端列表、审阅批次、Git 提交／分支与验证面板全部绑定单一 `workspaceId`           | 无法按项目查看与筛选执行、选择目标 Workspace、按 Workspace 分组管理终端及区分两种审阅范围 |

## Solution

将工作台和持久化底座拆为两条并行轨道、5 个依赖波次共 **8 张垂直实现子票**（[142](142-project-workspace-schema-and-multi-project-host.md)–[149](149-workspace-removal-and-project-erasure.md)）：

- **Track A（多项目骨架，票 142–144）**：
  - 一次性前向迁移扩展 `project`、`workspace`、`current_project`、`project_tab_layout`、`file_save`、`history_gap` 与索引，并交付多项目宿主命令与路径匹配规则（既有单目录项目保持独立不合并，打开已归档项目目录时自动取消归档并提示）。
  - 交付侧栏项目列表（置顶优先＋最近排序）、QuickOpen `#` 项目模式、归档与恢复视图、窗口标题同步、去除内部 UUID 暴露，以及按 Project 隔离持久化的编辑器标签与草稿恢复。
  - 新建与 `turn_context.rs`、`verification/plan.rs` 共用解析逻辑的 `identification.rs`（TS/JS 生态识别，非 TS/JS 显式「未识别」，永不写入项目记忆）与项目页 `ProjectPage`。
- **Track B（单项目多 Workspace 与持久化 P2 桥接，票 145–149）**：
  - 交付多 Workspace 宿主管理（添加、带目录对象身份核对的重新定位）与按 Workspace 隔离的 `providers.noindex/<adapter>/<workspace-id>/`（含 macOS Time Machine 排除与 Gateway `agentDir` 注入）。
  - 升级多根 `FileWatch`、显式 `workspace_id` 的编辑器与文件树操作、多根文件树（1 根保持扁平，≥ 2 根分层带分支）以及「当前工作目录 / 整个项目」范围切换与来源标注。
  - 交付按 Workspace 启动与分组展示的终端／后台作业，解除 `git_read.rs` 单例限制，在审阅面板并列展示「本会话批次改动」（跨根带来源标注与重新定位恢复保护）与「仓库未提交改动」（严格限于当前选定 Workspace）。
  - 解锁同 Project 跨 Workspace 续作 Task，增加 Composer 目标 Workspace 选择片、跨同项目 Workspace 附件与精准未保存门控，实现按 Workspace 开关与目标独占的 `AGENTS.md`/`CLAUDE.md` 注入（非目标根显式记为未加载）。
  - 完成 Workspace 移除（软移除保留历史、活跃执行拒绝、清理草稿与派生目录）与项目彻底清除（`storage_usage`、活跃执行拒绝、全表叶到根删除、`Entry::ProjectErasure` 账本写入与幂等重放、共享 Blob 自动保留、项目页工作目录与危险区 UI）。

## User Stories

1. As a 用户，I want 在侧栏和 `⌘P` `#` 列表里看到全部活动项目、置顶常用项目、重命名并一键切换，so that 我可以在多个开发项目间流畅往返，且窗口标题与编辑器标签自动跟着项目走。
2. As a 用户，I want 把暂时不做的项目归档（并在存在运行中终端或 Run 时先看到明确提示），需要时再从归档视图只读查看或恢复，so that 侧栏保持清爽，且不会误杀在途工作或丢失历史。
3. As a 用户，I want 在项目页一眼看到 durio 识别出的语言占比、TS/JS 框架、包管理器与 Git 远端及各自来源文件，so that 我能核对 Agent 安装依赖的默认判断，且非 TS/JS 项目不会被乱猜。
4. As a 用户，I want 把前后端等多个仓库作为多个 Workspace 加入同一个 Project，在多根文件树里同时看各自 Git 状态、在「整个项目」范围搜索并打开任意根的文件，so that 跨仓库协作不用在多个项目间反复跳转。
5. As a 用户，I want 在多 Workspace 项目的同一 Task 里通过工作目录选择片切换下一个 Run 的目标 Workspace，并附带同项目其他仓库的文件，同时让 Agent 只加载目标 Workspace 的 `AGENTS.md`，so that 跨仓推进任务不断裂，也不会发生指令污染或越界写入。
6. As a 用户，I want 清楚区分按 Workspace 分组的终端、「本会话批次改动」（跨根带来源标注）与「仓库未提交改动」（仅对当前选定仓库提交与切分支），so that 审阅和 Git 提交绝不串仓。
7. As a 用户，I want 在目录被移动后经确认重新定位 Workspace 延续原身份（同目录移动保留恢复能力，拷贝目录仅保留只读审阅），或在不再需要时从项目移除 Workspace、甚至彻底清除整个项目的应用内数据，so that 数据生命周期清晰可控、磁盘文件绝不被误删、已清除项目也不会在快照或备份恢复后复活。

## Implementation Decisions

### 共同不变量

沿用[票 03](03-domain-identities.md#answer)、[票 19](19-storage.md#answer)、[票 22](22-project-workbench.md#answer)、[ADR 0001](../../../docs/adr/0001-single-core-store-and-blob-store.md)与 [CODING_STANDARDS.md](../../../CODING_STANDARDS.md)：

- **目录内不写任何 durio 标识文件**：Project／Workspace 身份与设置全部保存在应用数据区 `core.db`。
- **单一事实与决定来源**：目录可用性只由 `workspace::directory_state()` 判定；包管理器与项目清单解析由 `identification.rs` 与 `turn_context.rs`、`verification/plan.rs` 共用；不可移除／不可清除的活跃执行判定与票 130／137 的 `store::erasure::standing()`／`UNSETTLED_WRITERS` 共用。
- **Project 组织关系不扩大执行授权**：将多个 Workspace 编入同一 Project，只改变工作台组织、会话归属与检索范围；每次 Run 的写权限仍严格限于其目标 Workspace（票 03、票 25）。
- **在途执行不受界面切换影响**：切换 Project、切换选中 Workspace 或归档 Project 绝不改写或隐式中断在途 Run、终端或后台作业。
- **单窗口、无占位 UI**：沿用票 22「初版单窗口」；不在 P2 保留已移出初版的 `@` 符号模式或无数据源的 P3 受管临时副本空壳界面（Q7）。

### 1. Track A — 多项目骨架

#### 1.1 核心库 Schema 演进与零损迁移（票 142）

在 `SCHEMA_VERSION = 51` 之上新增前向迁移（单事务原子升级，迁移前沿用自动 `VACUUM INTO backups/`）：

1. **`project` 表扩展**（`ALTER TABLE` 加列，保留既有 `id` 与 `created_at`）：
   - `name TEXT NOT NULL DEFAULT ''`：可读名称；迁移时对既有行以其首个 `workspace.root_path` 的末级目录名回填（无法提取时用 `"未命名项目"`），绝不伪造路径外信息。UI 不再暴露内部 UUID。
   - `pinned_at INTEGER`：`NULL` 未置顶；非空为置顶时刻（UTC ms）。
   - `archived_at INTEGER`：`NULL` 活动项目；非空为归档时刻。归档不删任何记录、记忆、用量、审计或磁盘文件。
   - `last_opened_at INTEGER NOT NULL DEFAULT 0`：迁移时回填为 `coalesce((SELECT opened_at FROM current_workspace WHERE workspace_id IN (SELECT id FROM workspace WHERE project_id = project.id)), created_at)`；打开或切换该 Project 时更新。
   - `active_workspace_id TEXT REFERENCES workspace(id)`：该项目最近选中的活动 Workspace（迁移时对既有单 Workspace 项目回填为其唯一 Workspace ID；该 Workspace 被移除时切至同项目下一个可用未移除 Workspace 或 `NULL`）。
2. **`workspace` 表扩展与部分唯一索引**：
   - 新增 `removed_at INTEGER`（`NULL` 为在用，非空为软移除时刻）与 `instructions_disabled INTEGER NOT NULL DEFAULT 0`。
   - 将唯一索引 `workspace_root_object` 重建为部分唯一索引 `ON workspace(root_path, root_volume, root_object) WHERE removed_at IS NULL`，确保软移除保留历史的同时重新登记同一目录不撞 `UNIQUE` 且分配新 `workspace.id`。
3. **`current_project` 单例表**：
   - `id INTEGER PRIMARY KEY CHECK (id = 1), project_id TEXT NOT NULL REFERENCES project(id), opened_at INTEGER NOT NULL`。
   - 迁移时从 `current_workspace JOIN workspace` 回填 `project_id` 与 `opened_at`；若旧库 `current_workspace` 为空则保持空（沿用票 49「不猜造打开事实」不变量）。
   - 将工作台当前状态权威收敛至 `current_project`＋`project.active_workspace_id`，避免双写漂移，同时保留 `CoreStore::current_workspace()` 兼容读取辅助以复用既有测试夹具。
4. **`project_tab_layout` 表**：
   - `project_id TEXT PRIMARY KEY REFERENCES project(id), tabs_json TEXT NOT NULL CHECK (json_valid(tabs_json)), active_key TEXT, updated_at INTEGER NOT NULL`。
   - 仅存打开路径列表、所属 `workspace_id` 与激活标签键；未保存内容本身仍由 `buffer_draft`（按 `(workspace_id, target)` 存 SHA-256 核对）负责。
5. **归属与索引补齐**：
   - `ALTER TABLE file_save ADD COLUMN workspace_id TEXT REFERENCES workspace(id)`（旧行保持 `NULL`，新保存必写）。
   - `ALTER TABLE history_gap ADD COLUMN project_id TEXT REFERENCES project(id)`（迁移时按 `workspace.project_id` 精确回填）。
   - 新增 `CREATE INDEX run_project ON run(project_id)` 支撑项目级 Run 分页。

#### 1.2 打开文件夹、身份映射与切换规则（票 142）

统一入口：欢迎屏按钮、侧栏 `+`、QuickOpen `#` 内的「打开文件夹…」、拖入文件夹、系统 Open 事件（`open_requested_workspace`）。

- 仍先经 `workspace::check()`：解析 symlink 真实路径；拒绝根卷、主目录及其上级、系统目录、应用数据区／凭证库、不可识别卷（非 APFS/HFS+）、选中的文件、不可读／TCC 拒绝目录（不创建半个项目）。
- **匹配顺序**（按真实路径＋`(root_volume, root_object)`，仅匹配 `removed_at IS NULL` 的登记行）：
  1. 命中**活动 Project** 下的已登记 Workspace → 直接切换到该 Project 并选中该 Workspace，不新建；若原处于另一 Project，提示「已切换到所属项目 `<项目名>`」。
  2. 命中**已归档 Project** 下的已登记 Workspace（**Q2 裁定**）→ 自动取消归档并切换到该 Project，顶部提示「已从归档恢复项目 `<项目名>`」，确保同一物理目录不产生重复 Project。
  3. 未登记（或旧记录无卷身份 `Unverified`、或原路径已被另一目录 `Replaced`）→ 新建 Project（默认名称取目录名，可重命名）＋登记首个 Workspace，并切换为 `current_project`。
- **不合并既有历史项目（Q1 裁定）**：升级后既有的「一目录一项目」历史记录全部原样保留为独立 Project，不提供自动合并或原地合并向导，不改写历史 `project_id`；用户如需把两个目录编入同一项目，可归档或移除旧项目中的工作目录后，在目标项目中执行「添加工作目录」。

#### 1.3 最近项目、置顶、归档、QuickOpen `#` 与按项目标签隔离（票 143）

- **侧栏项目列表**：仅列出 `archived_at IS NULL` 的活动项目；排序为**置顶优先**（`pinned_at IS NOT NULL`，按置顶时间排序），其余按 `last_opened_at DESC`（最近活动在前）。支持 `+` 打开文件夹、重命名、置顶／取消置顶、归档（「从列表里移除」）。
- **QuickOpen `#` 项目模式**：在 `⌘P` 输入框键入 `#`（或经项目切换入口打开）进入项目模式；列出全部活动项目，展示项目名、Workspace 路径摘要（单根显示路径，多根显示「`<首目录名>` 等 N 个工作目录」）、主 Workspace 分支名（异步非阻塞读取）、上次打开时间、置顶标记与 `目录不可用`／`权限不足` 徽标；选中后调用 `switch_project(project_id)`。与普通文件名模式切换互不污染。
- **归档与恢复**：
  - 归档前宿主核查该项目下是否存在进行中／暂停的 Run、运行中终端或后台作业；若存在，界面先逐项提示活跃资源并明确说明「归档不会停止这些执行，可在监督入口／已归档视图继续查看与停止」，用户确认后执行 `archive_project(project_id)`（**Q6 裁定**）。
  - 归档当前项目时自动切换到最近活动项目（无活动项目时回到欢迎态）。
  - 提供「已归档的项目与会话」视图，支持只读查看历史与一键「恢复」（`unarchive_project`）。
- **窗口标题与标签／草稿隔离**：
  - 切换项目时同步 macOS 窗口标题为 `<项目名> — durio`（无项目时为 `durio`）；移除主工作台卡片暴露给用户的内部 UUID。
  - 编辑器按 `project_id` 持久化与恢复标签布局（`save_project_tabs`／`project_tabs`），切换项目不触发脏缓冲保存弹窗，切回后立即恢复该项目全部可用 Workspace 的标签与 `buffer_draft`（含崩溃恢复）。

#### 1.4 共享项目识别引擎与项目页（票 144）

- **单一决定来源**：新建 `apps/desktop/src-tauri/src/identification.rs`，将 `package.json` 读取与 `LOCKFILES`/`manager()` 判定抽为共用模块，供 `identification.rs`、`turn_context.rs` 与 `verification/plan.rs` 共同调用，杜绝第二份包管理器解析。
- **识别范围（票 22 Q4）**：
  - **TS／JS 生态**：`package.json`（项目名、`scripts`、`dependencies`/`devDependencies` 映射到已知框架名清单如 React/Next/Vite/Vue/Nuxt/Svelte/Astro/Express/Nest/Fastify/Electron/Tauri）、锁文件／`packageManager` → 包管理器、`tsconfig.json`／`jsconfig.json`、`package.json#engines`／`.nvmrc`、Git 远端（经 `git2` 只读配置，不运行 `git` 进程）、按扩展名统计的语言占比（沿用 `project_files::walker`，遵守忽略规则，排除 `.git` 与 `node_modules`，预算上限 **≤ 20,000 文件、≤ 5 秒**，超限时诚实标注「已截断扫描」）。
  - **非 TS／JS 生态**：仅报告语言占比与 Git 远端；框架与包管理器明确显示「未识别」，绝不猜测。
- **事实 provenance、只读安全与刷新**：每项识别结果带 `{ value, sourceFile, identifiedAt }` 或失败原因（如 `package.json` 非法 JSON）；绝不执行任何项目脚本；清单文件经 `FileWatch` 变更后自动重新识别；识别结果仅为可重建派生视图，**永不写入 Project Memory**。
- **项目页（`ProjectPage.tsx`）**：呈现项目名编辑、项目识别摘要（明确注明「识别出的包管理器将作为 Agent 安装依赖的默认选择」）、验证命令分节入口（复用既有 Verification 面板）、监听状态（`监听中 / 正在重新同步 / 不可用原因`），并为多 Workspace 管理与危险区预留结构分节（由票 149 整合落位）。

### 2. Track B — 单项目多 Workspace

#### 2.1 多 Workspace 宿主管理与按 Workspace 的 Provider 私有目录（票 145）

1. **添加工作目录（`add_workspace(project_id)`）**：
   - 系统目录面板选择目录 → `workspace::check()` 核对。
   - 若真实路径＋目录身份已登记在**其他活动 Project** → 按票 22 Q1／Q7 拒绝重复登记，提示所属项目并提供「切换到该项目」动作。
   - 若命中**已归档 Project** 的未移除登记 → 明确提示归属该已归档项目并提供恢复切换，不悄悄产生重复归属。
   - 若已属于**当前 Project** → 直接聚焦该 Workspace 并提示已在项目中。
   - 否则在当前 `project_id` 下插入新 `workspace` 行（分配新 `workspace.id`），若该项目原无 `active_workspace_id` 则设为当前。
2. **重新定位不可用工作目录（`relocate_workspace(workspace_id)`）**：
   - 仅当原目录处于 `Unavailable`（缺失、移动、卷未挂载、被替换或旧记录无身份）时可用。
   - 用户选择新目录 → `workspace::check()` 核对通过且未登记在其他活动 Workspace → 展示确认信息（原路径 → 新真实路径、目录对象身份 `(root_volume, root_object)` 是否与原记录一致，并明确说明「确认后延续原 Workspace 身份、会话历史与权限规则」）。
   - 确认后单事务更新 `workspace.root_path`、`root_volume`、`root_object`，保留 `workspace.id` 不变；记录本次重新定位的目录身份连续性事实供批次恢复核对使用。
   - **安全不变量与 Q3 裁定**：原路径上出现新目录（`Replaced`）时绝不自动复用旧身份。重新定位后，定位前捕获的历史 Change Batch 按目录对象身份区分：若新路径的 `(root_volume, root_object)` 与原登记一致（同一目录被 `mv` 移动），历史批次可按新路径继续审阅与预检恢复；若对象身份不同（拷贝的新目录），历史批次仅保留只读审阅、禁止自动写回恢复并明确说明原因。
3. **多 Workspace 宿主解析原语**：
   - `Workbench` 提供 `root_of(workspace_id)`、`begin_publication_for(workspace_id, writes)`、`list_project_workspaces(project_id)` 等按显式 `workspace_id` 工作的入口，为票 146–149 解除单例 `current_workspace` 依赖。
4. **Per-Workspace Provider 私有目录与 Time Machine 排除（票 19 Q2 与 2026-11-01 修订）**：
   - 目录规范：`AppDataArea::provider_dir(adapter, workspace_id)` → `<app_data_dir>/providers.noindex/<adapter>/<workspace-id>/`。
   - 新增平台接缝 `durio_platform::Platform::exclude_from_backup(&path)`，在 macOS 上调用 `CSBackupSetItemExcluded(..., true)` 排除 Time Machine，并借助 `.noindex` 排除 Spotlight。
   - Gateway 进程自身使用 `<app_data_dir>/providers.noindex/gateway-home` 作进程 `HOME`（不含用户配置，同样设 Time Machine 排除）；`HostFrame::StartRun` 携带 `provider_state_dir: String`（指向 `providers.noindex/pi-sdk/<workspace-id>/`），`packages/gateway/src/piRuns.ts` 将 `agentDir` 指向该目录。
   - 升级后遗留的旧 `providers/gateway-home` 由启动或维护作业一次性安全清理／迁移，不将私有状态作为事实来源。

#### 2.2 多根文件监听、编辑器、文件树、快速打开与多根搜索（票 146）

1. **多根 `FileWatch`（`file_watch.rs`）**：
   - 内部状态改为 `watchers: Mutex<HashMap<String, Active>>`（以 `workspace_id` 为键），新增 `watch_project(project_id)`／`follow_project(workspaces)`。
   - 同时递归监听当前 Project 内全部 `Available` 且未移除的 Workspace 及其外部 Git 元数据根（`git_read::metadata_paths`）；单个 Workspace 监听失败或丢事件（`MustScanSubDirs`）只影响该 Workspace 的状态与重扫，不拖垮同项目其他 Workspace；所有事件携带准确的 `workspace_id`。
2. **显式 `workspace_id` 的编辑器与文件树命令**：
   - `open_file(workspace_id, path, as_text)`、`save_file(request)`（`SaveFile` 含 `workspace_id`）、`save_file_as(request)`（`SaveAs` 含 `workspace_id`）、`list_directory(workspace_id, path)`、`perform_file_operation(workspace_id, operation)` 全部经 `Workbench::root_of(workspace_id)` 与 `begin_publication_for(workspace_id, writes)` 工作。
   - `Editor::save`／`save_as` 在 `file_save` 表写入 `workspace_id`。
   - **Workspace 外文件**：绝对路径不在当前 Project 任何活动 Workspace 内时，标 `ReadOnly::OutsideWorkspace`（「不在工作目录内」），只读打开、不建草稿，提供「在外部应用中打开」「加入为工作目录」；落在禁区（应用数据区／凭证库）仍拒绝打开。
3. **多根文件树（`FilesPanel.tsx`／`fileTreeView.ts`）**：
   - **单 Workspace 项目**：保持现有扁平单根，不增加多余层级。
   - **多 Workspace 项目**：以各活动 Workspace 为顶层根节点（显示 `<目录名> · <分支名或"不是 git 仓库">` 及不可用标记）；每个根维护独立的懒加载 `listings`、`expanded`、`busy` 与 `git` 状态，以 `(workspaceId, relativePath)` 为键避免多根同名路径冲突；新建／重命名／删除／右键菜单均携带所在根的 `workspaceId`。
4. **多根快速打开（`⌘P` 文件模式）与全局搜索（`search_project`）**：
   - `SearchScope`：`CurrentWorkspace { workspace_id }`（默认）或 `WholeProject { project_id }`。
   - `list_files(scope)` 返回项包含 `{ workspace_id, workspace_label, path }`；`search_project(query)` 的 `FileMatches` 与 `UnreadablePath` 均携带 `workspace_id` 与 `workspace_label`。
   - 多 Workspace 项目下，每条搜索分组头与快速打开行显式展示来源 Workspace 标签（如 `[backend] src/api.ts`）；点击导航携带 `(workspaceId, path)` 打开到对应 Workspace 标签。总量上限（10,000 处匹配／2,000 文件／30 秒／100,000 文件）跨根累加；不可用 Workspace 记入诚实跳过清单，不静默忽略。

#### 2.3 按 Workspace 终端、Git 读取解耦与两种审阅范围（票 147）

1. **按 Workspace 归属的终端与后台作业**：
   - `StartTerminal` 增加 `workspace_id: String`（核对存在、未移除且目录可用）。
   - `list_terminals(project_id, workspace_id: Option<String>)` 返回项目内全部终端与后台作业，每条 `TerminalView` 携带 `workspace_id` 及所属 Workspace 名称／已移除状态；前端按 Workspace 分组展示（若所属 Workspace 已移除，标「Workspace 已移除」），切换 Workspace 或 Project 不丢失活跃终端的可见性与停止入口。
2. **解除 `git_read.rs` 单例 `current_workspace` 限制**：
   - 将 `git_read::current_root`／`current_registered_root` 替换为按显式 `workspace_id` 从 `CoreStore` 读取并核对 `removed_at IS NULL`＋`directory_state == Available`，不再校验 `current.workspace.id == workspace_id`。
   - `refresh_workspace` 仅同步该 `workspace_id` 对应的外部 Git 元数据监听，不覆盖同项目其他 Workspace 的监听。同一 Project 内多个 Git 仓库与非 Git 目录可并发读取状态与分支而不互相报错。
3. **两种审阅范围（票 22 Q24／票 41）**：
   - **本会话批次改动（ChangeList）**：新增 `review_batches_for_session(session_id)`（及项目级查询支持），聚合当前 Session／Task 在本项目内触及的全部 Workspace 批次；单个 `Change Batch` 始终只属于一个 Workspace，`BatchReview` 携带 `workspace_id`、`workspace_label`、`workspace_removed: bool` 与目录身份连续性状态。多 Workspace 项目中，每个批次与文件行显式标注来源 Workspace 名称；若所属 Workspace 已移除，标「Workspace 已移除」并禁用恢复写入；若属于不同目录对象身份重新定位前的历史批次（**Q3 裁定**），仅保留只读审阅并禁用写回恢复且说明原因。
   - **仓库未提交改动＋CommitBox／BranchPicker／CheckpointList／GitHistoryPanel**：明确作用于当前选定 Workspace，顶部显式展示 `<Workspace 名称> · <分支>`；暂存、取消暂存、放弃更改、CommitBox 提交与 BranchPicker 切分支严格限于当前选定 Workspace 的 Repository，绝不跨仓合并提交；非 Git Workspace 仅显示「本会话批次改动」与「不是 git 仓库」＋显式「初始化 Git…」按钮。

#### 2.4 跨 Workspace Task 续作、目标 Workspace 选择片与目标独占 `AGENTS.md`（票 148）

1. **同 Project 跨 Workspace 续作 Task**：
   - 修改 `store/turns.rs` 的 `task_session()`：改为核对 `task.project_id == target_workspace.project_id` 且目标 Workspace `removed_at IS NULL`；跨 Project 续作仍返回 `AcceptError::TaskElsewhere`。
   - `run` 表继续记录不可变的 `(project_id, workspace_id, workspace_root)`；历史回读始终以执行发生时的归属为准，绝不用项目当前选择倒推（票 03）。
   - `list_runs` 扩展 `project_id` 分页维度（利用票 142 建立的 `run_project` 索引）并支持按「全部工作目录」或单个 Workspace 过滤；多 Workspace 项目中每条 Run 标明目标 Workspace（若已移除，标「已移除」）。
   - 对齐 `verification.rs` 与 `VerificationPanel.tsx` 的项目／跨 Workspace Task 查询，确保跨根 Task 的验证计划、证据与结果率不遗漏或错配。
2. **Composer 目标 Workspace 选择片与跨根附件门控（Q5 裁定）**：
   - **工作目录选择片**：单 Workspace 项目隐藏；多 Workspace 项目显示选择片，仅决定**下一条 Run** 的目标 Workspace，已开始的 Run 不受影响。
   - **跨 Workspace 附件与未保存门控（Q5 裁定）**：`AttachmentRequest::File`／`Selection` 增加可选 `workspace_id`（缺省为本次目标 Workspace），允许附加同项目内其他可用 Workspace 的文件，在 `turn_context` 与 Trace 中记录来源 `workspace_id` 与相对路径；发送前未保存缓冲门控**只检查目标 Workspace 及其已附加文件**的脏缓冲，不因无关仓库的未保存草稿阻塞发送；本次 Run 的执行写权限仍严格限于目标 Workspace。
3. **目标独占 `AGENTS.md`／`CLAUDE.md` 作用域与按 Workspace 开关**：
   - 新增宿主命令 `set_workspace_instructions_enabled(workspace_id, enabled)` 更新 `workspace.instructions_disabled`。
   - `turn_context::prepare()` 读取本次 Run **目标 Workspace** 的配置与说明文件：
     - 目标 Workspace 已关闭说明文件加载 → 记录 `ContextOutcome::NotLoaded("已按 Workspace 关闭说明文件加载")`，不注入模型上下文。
     - 目标 Workspace 开启 → 沿用既有 `AGENTS.md` 优先、`CLAUDE.md` 兼容与 32 KiB 截断规则。
     - 当 Project 含多个活动 Workspace 时，对同项目内**其他非目标 Workspace** 存在的 `AGENTS.md`／`CLAUDE.md` **不注入**，在 `turn_context` 与 Trace 中显式记录 `ContextOutcome::NotLoaded("非本次目标工作目录，需要时读取")`（含来源 `workspace_id`），彻底防止多仓库指令污染。
   - 说明文件外部修改在下一条 Run 自动重读；在途 Run 不换。

#### 2.5 Workspace 移除与项目彻底清除（票 149，Q4／Q6 裁定）

1. **从项目移除工作目录（`remove_workspace(workspace_id)`）**：
   - **活跃执行拦截（Q6 裁定）**：复用票 130／137 同源谓词（`store::erasure::standing()`／`UNSETTLED_WRITERS`），若该 Workspace 存在未结束／暂停 Run、运行中终端或后台作业、在途 Git 面板操作或未确认收束进程，拒绝移除并逐项列出阻塞资源及原因。
   - **核心库事务**：设置 `workspace.removed_at = now`；删除该 Workspace 的 `buffer_draft`；若为所属 Project 的 `active_workspace_id` 则切至项目内下一个可用未移除 Workspace（无则置 `NULL`）。**保留** `workspace` 行及全部历史 Run／Session／Task／Change Batch／Code Checkpoint／Verification 记录，读回时带 `removed: true` 并展示「Workspace 已移除」。
   - **派生目录清理（提交后）**：从 `FileWatch` 卸载；删除 `providers.noindex/*/<workspace-id>/`、`index.noindex/<workspace-id>/`（若存在）与 `copies/<workspace-id>/`（若存在）；**绝不触碰磁盘上的 Workspace 文件**。
2. **项目数据占用与项目彻底清除（`storage_usage`、`preview_project_erasure`、`erase_project`）**：
   - `storage_usage(project_id)`：统计并展示项目与全局应用数据区占用（核心库估算／行数、独占 vs 共享 Blob 字节、`providers.noindex/`、`backups/`、`replaced/`）。
   - **活跃执行拦截（Q6 裁定）**：若该项目下任意 Workspace 存在未结束／暂停 Run、运行中终端或后台作业、在途 Git 面板操作或未确认收束进程，拒绝清除并逐项列出阻塞对象，绝不产生部分删除。
   - **账本与全表原子删除**：
     - 扩展 `ledger::Entry::ProjectErasure { at, project_id }` 与幂等 `ledger::replay()`（覆盖快照恢复及后续完整备份恢复）。
     - 沿用票 129／130 两段耐久语义：提交前先追加账本落盘，随后在单 SQLite 事务内按严格外键叶到根顺序删除该项目及旗下全部 Workspace 在核心库中的全部记录（借助 `file_save.workspace_id` 与 `history_gap.project_id` 精确归属），彻底清除后核心库中对该 `project_id` 及其所有 `workspace_id` 的残余行数为 0。
     - 共享 Blob 靠 `CoreStore::release_blob` 自动保留（不被误删）；全局设置、模型服务配置、价格簿、工具链登记、其他 Project 及磁盘上的项目文件完全不动。
     - 提交后从 `FileWatch` 卸载、删除全部子 Workspace 的 `providers.noindex/*/<ws-id>/`、`index.noindex/<ws-id>/`、`copies/<ws-id>/`，以及用户在确认框中显式勾选的应用内副本（晚于该项目最早记录的迁移前快照、`.db.partial` 与 `replaced/`；默认不勾选）。
3. **项目页工作目录管理与危险区 UI（`ProjectPage.tsx`）**：
   - 将票 145 的添加／重新定位、票 148 的说明文件开关与本票的移除操作整合进 `ProjectPage` 的「工作目录」分节，列出各未移除 Workspace 的路径、可用性／TCC 状态、Git 仓库／分支摘要、监听状态与说明文件开关。
   - 交付 `ProjectPage` 的「危险区」分节：展示项目存储占用与「彻底清除项目应用内数据」确认框（列清删除范围、不删除范围、共享附件提示、应用内副本逐份勾选框且默认不勾选，并如实说明外部导出副本与 Time Machine 不受应用控制、文件删除非安全擦除）。

### 3. 持久化 P2 交接契约（解锁票 19 剩余 5 项）

[P2 阶段清单](../../../docs/acceptance/stages/p2.md)中「持久化 P2（票 19）」在规格 125 后尚余 5 项未通过。本规格直接交付前 2 项，并为余下 3 项提供清晰前置：

| 持久化 P2 剩余项                                                          | 本规格提供的底座与交付归属                                                                                                                                                                                                                                                                                                     | 后续收尾方式                                                                                                                                 |
| ------------------------------------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------ | -------------------------------------------------------------------------------------------------------------------------------------------- |
| **1. Workspace 移除**（票 19 Q17／Q22）                                   | [142](142-project-workspace-schema-and-multi-project-host.md) 提供 `removed_at` 与部分唯一索引；[145](145-multi-workspace-host-and-provider-private-dirs.md) 提供 `providers.noindex/<adapter>/<workspace-id>/` 与 Time Machine 排除；[149](149-workspace-removal-and-project-erasure.md) 交付 `remove_workspace` 全链路与验收 | **本规格内完成验收**                                                                                                                         |
| **2. 项目彻底清除**（票 19 Q17／Q22、票 22 Q8）                           | [142](142-project-workspace-schema-and-multi-project-host.md) 补齐 `file_save.workspace_id` 与 `history_gap.project_id`；[149](149-workspace-removal-and-project-erasure.md) 交付 `storage_usage`、`preview_project_erasure`、`erase_project`、`Entry::ProjectErasure` 账本重放与危险区 UI                                     | **本规格内完成验收**                                                                                                                         |
| **3. 完整备份、从备份恢复与账本重放**（票 19 Q12／Q22）                   | [145](145-multi-workspace-host-and-provider-private-dirs.md) 隔离 `providers.noindex/`（天然排除于备份外）；[149](149-workspace-removal-and-project-erasure.md) 将 `ledger::Entry` 扩展至 `ProjectErasure` 并保持 `ledger/` 独立于核心库与备份集合                                                                             | 后续紧凑收尾规格「持久化 P2 备份、损坏与 FTS」（2–3 票）：`create_full_backup`、`restore_full_backup`、重启自动重放全部账本与停用规则        |
| **4. 核心库损坏：停机、移旁、恢复或新建，绝不自动重建**（票 19 Q13／Q22） | [142](142-project-workspace-schema-and-multi-project-host.md)／[143](143-project-sidebar-quickopen-archive-and-tab-isolation.md) 提供完整无项目欢迎态与空库冷启动体验；复用 `snapshot_restore.rs` 的原子移旁原语                                                                                                               | 同后续紧凑收尾规格：扩展 `BlockedStartup` 对 `Damaged \| Unreadable \| VersionUnreadable` 提供「从备份／快照恢复」与「新建空库」两项显式动作 |
| **5. FTS5 全文检索与已清理内容无命中**（票 19 Q19／Q22）                  | `rusqlite` `bundled` 已内置 FTS5；[142](142-project-workspace-schema-and-multi-project-host.md) 与 [149](149-workspace-removal-and-project-erasure.md) 提供 `project.name` 与统一清除事务钩子                                                                                                                                  | 同后续紧凑收尾规格：新增 `fts_text` FTS5（`trigram`）并在内容清理／Run 清除／Project 清除同事务同步删除，保证已清理内容零命中                |

### 4. 子票拆解与 5 波次依赖图（142–149）

全部 8 张子票 `Parent: 141`、`Stage: P2`、`Status: ready-for-agent`、`State: open`，**尚未批准实施**：

```mermaid
flowchart LR
    T142["142 (A1): Core Store Schema 与多项目宿主 API"]
    T143["143 (A2): 侧栏项目列表、# 切换器、置顶归档与标签隔离"]
    T144["144 (A3): 共享 TS/JS 项目识别与 ProjectPage"]
    T145["145 (B1): 多 Workspace 宿主管理与按 WS providers.noindex"]
    T146["146 (B2): 多根 FileWatch、编辑器、文件树与来源搜索"]
    T147["147 (B3): 按 WS 终端、Git 读取解耦与两种审阅范围"]
    T148["148 (B4): 跨 WS 续作 Task、目标选择片与目标独占 AGENTS.md"]
    T149["149 (B5): Workspace 移除与项目彻底清除（账本重放）"]

    T142 --> T143
    T142 --> T144
    T142 --> T145
    T145 --> T146
    T145 --> T147
    T146 --> T148
    T147 --> T148
    T144 --> T149
    T148 --> T149
```

| 波次   | 子票                                                                                                                                 | 轨道 | Blocked by                                                                                                                 | 核心交付                                                                                                                                                                                                                            |
| ------ | ------------------------------------------------------------------------------------------------------------------------------------ | ---- | -------------------------------------------------------------------------------------------------------------------------- | ----------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Wave 1 | [142：Core Store Schema、迁移与多项目宿主管理](142-project-workspace-schema-and-multi-project-host.md)                               | A1   | none                                                                                                                       | Schema 迁移（`project`、`workspace`、`current_project`、`project_tab_layout`、`file_save`、`history_gap`、`run_project`）、多项目宿主命令、打开目录身份匹配（Q1／Q2）                                                               |
| Wave 2 | [143：侧栏项目列表、`#` 快速切换、置顶归档与按项目标签隔离](143-project-sidebar-quickopen-archive-and-tab-isolation.md)              | A2   | [142](142-project-workspace-schema-and-multi-project-host.md)                                                              | 侧栏项目列表、QuickOpen `#` 模式、归档确认与恢复视图、窗口标题同步、去除 UUID 暴露、按项目标签与草稿隔离                                                                                                                            |
| Wave 2 | [144：共享 TS/JS 项目识别引擎与 ProjectPage](144-project-identification-and-project-page.md)                                         | A3   | [142](142-project-workspace-schema-and-multi-project-host.md)                                                              | `identification.rs`（与 `turn_context`／`verification/plan` 共用包管理器解析）、TS/JS 识别与非 TS/JS 诚实「未识别」、`ProjectPage.tsx`                                                                                              |
| Wave 2 | [145：多 Workspace 宿主管理与按 Workspace 的 Provider 私有目录](145-multi-workspace-host-and-provider-private-dirs.md)               | B1   | [142](142-project-workspace-schema-and-multi-project-host.md)                                                              | `add_workspace`／`relocate_workspace`（Q3 目录对象身份连续性）、多 Workspace `Workbench` 解析原语、`providers.noindex/<adapter>/<ws-id>/`、macOS Time Machine 排除与 Gateway `agentDir` 注入                                        |
| Wave 3 | [146：多根 FileWatch、编辑器、文件树与带来源搜索／快速打开](146-multi-root-watch-editor-tree-and-search.md)                          | B2   | [145](145-multi-workspace-host-and-provider-private-dirs.md)                                                               | 多根 `FileWatch`、显式 `workspace_id` 读写与 `file_save.workspace_id`、单／多根文件树、`CurrentWorkspace`／`WholeProject` 搜索与快速打开来源标注                                                                                    |
| Wave 3 | [147：按 Workspace 终端、Git 读取解耦与两种审阅范围归属](147-per-workspace-terminals-git-read-and-review-scopes.md)                  | B3   | [145](145-multi-workspace-host-and-provider-private-dirs.md)                                                               | 按 Workspace 启动与分组列终端、`git_read.rs` 解除单例限制、「本会话批次改动」（跨根归属＋Q3 恢复保护）与「仓库未提交改动」（严格限于选定根）                                                                                        |
| Wave 4 | [148：跨 Workspace Task 续作、目标 Workspace 选择片与目标独占说明文件](148-cross-workspace-task-target-selector-and-instructions.md) | B4   | [146](146-multi-root-watch-editor-tree-and-search.md)、[147](147-per-workspace-terminals-git-read-and-review-scopes.md)    | 同项目跨 Workspace 续作 Task、`list_runs` 项目分页与筛选、Composer 目标 Workspace 选择片、跨根附件与精准脏缓冲门控（Q5）、按 Workspace 开关与目标独占 `AGENTS.md`、跨根 Verification 对齐                                           |
| Wave 5 | [149：Workspace 移除与项目彻底清除（ProjectErasure 账本重放）](149-workspace-removal-and-project-erasure.md)                         | B5   | [144](144-project-identification-and-project-page.md)、[148](148-cross-workspace-task-target-selector-and-instructions.md) | `remove_workspace`（Q6 活跃拒绝、软移除、派生目录清理）、`storage_usage`、`preview_project_erasure`／`erase_project`（Q4／Q6、叶到根删全表、`Entry::ProjectErasure` 与幂等重放、共享 Blob 保留）、`ProjectPage` 工作目录与危险区 UI |

## Testing Decisions

### 好测试的标准

只验证外部可观察行为：核心库迁移前后数据与表结构、数据区 `providers.noindex/`／`ledger/`／`blobs/` 目录状态、宿主模块与命令返回、中继录下的真实模型请求载荷、前端纯视图函数输出。每个测试对应一种独立失效方式；行为变更遵循有效 RED 与变异验证约定（见[测试约定](../../../docs/agents/testing.md)）。

### 共用测试接缝

沿用规格 114／125 的三处接缝，不新增重型夹具：

1. **接缝 ①（宿主模块接口）**：临时 `AppDataArea`＋真实 SQLite `CoreStore`＋真实临时目录／Git 仓库，直接调用迁移、`Workbench`、`ProjectFiles`、`Editor`、`FileWatch`、`GitRead`／`GitPanel`、`Terminals`、`Review`、`Identification`、`Verification`、移除／清除与账本重放。
2. **接缝 ②（Run 编排端到端夹具）**：真实 Gateway、Pi SDK、宿主中继、本机假上游与执行监督器，验证真实发往模型的 `instructions`、按 Workspace 落位的 `providers.noindex/pi-sdk/<ws-id>/`、同项目跨 Workspace 写入边界与移除／清除联动。
3. **接缝 ③（前端纯视图函数）**：Node 原生 test runner 测试 `projectView.ts`、`workspaceView.ts`、`workspaceManagementView.ts`、`projectIdentificationView.ts`、`fileTreeView.ts`、`searchView.ts`、`editorView.ts`、`terminalView.ts`、`gitChangesView.ts`、`reviewView.ts`、`turnContextView.ts`、`projectErasureView.ts`。

### 场景落点

| 模块／行             | 场景                                                         | 接缝 | 要证明的                                                                                                                                                                |
| -------------------- | ------------------------------------------------------------ | ---- | ----------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| 工作台 P2            | Schema 迁移与不合并既有项目（Q1）                            | ①    | v1／v7／v9／v51 夹具零损迁移；默认项目名回填正确；空库不猜造当前项目；历史单目录项目保持独立                                                                            |
| 工作台 P2            | 打开目录匹配与已归档自动恢复（Q2）                           | ①③   | 活动项目二次打开切换不新建；已归档项目目录打开自动取消归档并提示；禁区／不可识别卷仍拒绝                                                                                |
| 工作台 P2            | 侧栏排序、QuickOpen `#`、归档提示、标签隔离                  | ①③   | 置顶优先＋最近排序；`#` 模式不污染文件名模式；归档含运行中资源先提示且归档不中断执行；跨项目切换无损恢复标签与脏草稿                                                    |
| 工作台 P2            | 共享 TS/JS 项目识别与项目页                                  | ①③   | `identification` 与 `turn_context`／`verification/plan` 包管理器结论一致；非 TS/JS 显式「未识别」；损坏清单与超预算诚实标注；不执行脚本、不写项目记忆                   |
| 工作台 P2／持久化 P2 | 多 Workspace 添加、重新定位（Q3）与按 WS 私有目录            | ①②③  | 跨项目重复目录拒绝并提示切换；`Replaced` 不复用旧身份；同对象移动可预检恢复，不同对象仅只读审阅；`providers.noindex/pi-sdk/<ws-id>/` 独立落盘且设 Time Machine 排除     |
| 工作台 P2            | 多根监听、编辑器、文件树、多根搜索与快速打开                 | ①③   | 双根同时触发带准确 `workspace_id` 的文件事件；读写非当前根成功并写 `file_save.workspace_id`；单／多根树切换；全项目搜索标来源且诚实跳过不可用根                         |
| 工作台 P2            | 按 Workspace 终端、Git 读取解耦与两种审阅范围                | ①③   | 同项目双 Git 仓＋非 Git 目录并发读 Git 状态互不报错；终端按 Workspace 启动与分组展示；本会话批次跨根标来源，仓库未提交改动与提交严格限于选定根                          |
| 工作台 P2            | 跨 Workspace 续作 Task、跨根附件（Q5）与目标独占 `AGENTS.md` | ①②③  | 同项目两根续作同一 Task 成功，跨项目仍报 `TaskElsewhere`；中继回读证明 Turn 1 仅含 A 根说明、Turn 2 仅含 B 根说明；关闭开关不注入；门控仅拦目标根与已附加脏缓冲         |
| 持久化 P2            | Workspace 移除（Q6）                                         | ①②③  | 活跃 Run／终端／后台作业／Git 操作拦截移除；空闲软移除保留历史并标「已移除」；草稿与 `providers.noindex/*/<ws-id>/` 等派生目录删除；重新登记不撞 `UNIQUE`；磁盘文件完好 |
| 持久化 P2            | 项目彻底清除与 `ProjectErasure` 账本重放（Q4／Q6）           | ①③   | 活跃执行拒绝清除；清除后核心库目标 `project_id` 及所有 `workspace_id` 残余为 0；他项目、全局配置、共享 Blob 与磁盘文件 100% 完好；快照恢复重启重放后项目不复活          |

### 原生界面验收（自动证据全绿后在 cmux 执行）

1. **双项目与归档切换**：打开两个真实目录形成两个 Project → 重命名、置顶、通过 `⌘P` `#` 切换 → 项目 A 留脏标签切至 B 再切回 A 验证脏标签完好 → 归档项目 A（含运行中终端时先看到警告与监督入口）→ 在归档视图恢复。
2. **双仓库多 Workspace 闭环**：将前端（TS/JS Git 仓库）与后端（非 JS 或另一 Git 仓库）加入同一 Project → 验证项目识别页（TS/JS 识框架与包管理器，非 JS 标「未识别」）→ 文件树双根＋各自 Git 分支 → 全项目搜索命中双根并标来源 → Composer 切换目标 Workspace 在同一 Task 跑两轮并核对 Trace 中仅注入目标根 `AGENTS.md` → 改动页签核对「本会话批次改动」（带来源 Workspace）与「仓库未提交改动」（仅提交选定根）。
3. **重新定位、移除与项目彻底清除**：移走一个 Workspace 目录观察「目录不可用」→ 重新定位恢复历史 → 移除 Workspace 验证历史留「已移除」且磁盘不动 → 彻底清除测试项目并观察确认框范围与数据清空。

### 工程检查

按实际改动运行既有的 `pnpm check`（含 `protocol:check`、`format:check`、`docs:check`、`typecheck`、`build:check`、`lint:rust`、`test`）；核心库迁移沿用从旧版本升级后数据仍在的夹具核对。

## Out of Scope

- **票 22 其余拆分块**：Track C（全局指令、`.durio/rules/*.md` 规则文件与路径匹配注入）、Track D（全局替换与撤销替换、文件树拖放移动与多选批量操作、QuickOpen `>` 工作台命令）、Track E（系统 `git clone` 克隆仓库）。
- **已移出初版的 Codebase Intelligence**：`@` 符号搜索、代码索引库写入（仅在移除／清除路径保留 `index.noindex/<ws-id>/` 清理钩子）。
- **P3 范围**：受管临时副本（子 Agent worktree，票 14）、跨文件已解析跳转。
- **`p2.md` 清单收口（Q7 裁定）**：从 [P2 阶段清单](../../../docs/acceptance/stages/p2.md)删去已移出初版的 `@` 符号模式，并将「受管临时副本列表」移入 P3（随 P2 清单收口／结果登记一并落盘，不在本规格发布提交中直接改动 `docs/acceptance/stages/p2.md`）。
- **持久化 P2 余下 3 项**：完整备份／恢复、核心库损坏移旁／新建空库、FTS5 全文检索，按第 3 节交接契约在后续紧凑收尾规格中闭环。
- **执行生命周期其余项（票 10）**：多终端上限 20、Run 队列与并发上限、休眠／心跳。

## Further Notes

### 实施时需要核实的事实

- 核心库现有引用 `project(id)` 与 `workspace(id)` 的完整外键表清单，确保票 149 叶到根删除顺序覆盖全部表（含规格 125 新增的 `history_gap`、`checkpoint_restore` 与票 142 新增的 `project_tab_layout`）。
- `CoreStore` 测试夹具中逆向拆解迁移的函数链（如 `revert_trace_erasure_for_test`），票 142 新增迁移须同步挂载逆向辅助避免破坏旧版本升级测试。
- `git_read::metadata_paths` 在多根 `FileWatch` 下对共享 `.git`（同一仓库两个 worktree）的监听去重或独立卸载行为，防止移除其中一个 worktree 误卸另一 worktree 的元数据监听。
- `CSBackupSetItemExcluded` 在 macOS CoreServices 中的 FFI 绑定方式及无副作用测试断言（读取 `CSBackupIsItemExcluded` 核实标记真实生效）。
- `packages/gateway/src/piRuns.ts` 读取 `provider_state_dir` 的协议字段版本与兼容性，以及既有 `providers/gateway-home` 迁移清理的幂等性。

### P2 结果登记

全部子票完成并经用户接受后，在 [P2 阶段清单](../../../docs/acceptance/stages/p2.md)同步：

- 按 **Q7 裁定**从 `p2.md` 删去 `@` 符号模式并将「受管临时副本列表」移至 P3。
- 登记「工作台 P2」中 Track A＋B 覆盖条目（Track C／D／E 仍待后续规格）。
- 在「持久化 P2」行补充 Workspace 移除与项目彻底清除已有证据（完整备份恢复、核心库损坏、FTS5 完成前该行仍不登记为整行通过）。

### 按需读取入口

- 领域身份：[票 03 Answer](03-domain-identities.md#answer)、[GLOSSARY.md](../../../GLOSSARY.md)
- 工作台契约：[票 22 Answer](22-project-workbench.md#answer)
- 持久化与拓扑：[票 19 Answer](19-storage.md#answer)、[ADR 0001](../../../docs/adr/0001-single-core-store-and-blob-store.md)、[规格 125](125-data-lifecycle.md)
- Git 审阅面：[票 41 Answer](41-git-operations-surface.md#answer)
- 阶段缺口与编码标准：[P2 阶段清单](../../../docs/acceptance/stages/p2.md)、[P2 缺口盘点](../p2-gap-audit-2026-11-26.md)、[CODING_STANDARDS.md](../../../CODING_STANDARDS.md)

## Comments

- 2026-11-30：用户对 Q1–Q7 最小裁定清单回复「全按推荐推进」，七项推荐默认值全部正式采纳并写入本规格正文：
  - **Q1（既有单目录历史项目）**：采用推荐 A——不支持自动或原地合并；升级后既有一目录一项目原样保留并以首目录名回填默认名称，用户可按需归档或移除旧工作目录后在目标项目「添加工作目录」。
  - **Q2（打开目录命中已归档项目）**：采用推荐 A——自动取消归档并切换到该 Project，顶部提示「已从归档恢复项目 `<项目名>`」，保持同一真实目录不产生重复 Project。
  - **Q3（重新定位前的历史 Change Batch 恢复策略）**：采用推荐 A——按目录对象身份 `(root_volume, root_object)` 区分；同对象移动可按新路径继续审阅与预检恢复，不同对象（拷贝目录）仅保留只读审阅并禁止自动写回恢复。
  - **Q4（项目彻底清除归属）**：采用推荐 A——在本规格内一并交付 Workspace 移除与项目彻底清除（[票 149](149-workspace-removal-and-project-erasure.md)），闭环项目页危险区并把持久化 P2 剩余 5 项压减为 3 项。
  - **Q5（跨 Workspace 附件与未保存门控）**：采用推荐 A——允许附加同项目内其他可用 Workspace 的文件（Trace 标注来源 Workspace），发送前未保存门控仅检查目标 Workspace 与已附加文件；Run 写权限仍严格限于目标 Workspace。
  - **Q6（移除／清除遇活跃执行）**：采用推荐 A——与票 130 同源，存在未结束 Run、运行中终端／后台作业、在途 Git 操作或未确认收束进程时拒绝移除／清除并逐项列出阻塞资源；归档仍保持提示后允许、不停止执行并保留监督入口。
  - **Q7（`p2.md` 的 `@` 与受管临时副本列表收口）**：采用推荐 A——从 `p2.md` 删去已移出初版的 `@` 符号模式，并将「受管临时副本列表」移入 P3 与子 Agent worktree（票 14）一并落地。
- 2026-11-30：正式发布父规格 `141` 及 8 张子实现票 [142](142-project-workspace-schema-and-multi-project-host.md)–[149](149-workspace-removal-and-project-erasure.md)（`Parent: 141`、`Stage: P2`、`Status: ready-for-agent`、`State: open`，按 5 波次 DAG 组织，尚未批准实施）。未实现产品、未推送、未写 GitHub。
- 2026-11-30，五波次集成（`int/p2-multi-workspace-141`，基于 `main` `da6290dab`，产品提交止于 `ff1168a79`，待用户接受）：按用户批准推进全部 8 张子票 [142](142-project-workspace-schema-and-multi-project-host.md)–[149](149-workspace-removal-and-project-erasure.md) 的 5 波次实施、独立核验（Rust／Protocol 与 TS／React／Gateway 双路核验）与集成接线，并在本分支执行最终完整 `pnpm check` 门禁：
  - Wave 1：[142](142-project-workspace-schema-and-multi-project-host.md)（`ticket/142-multi-project-schema-host` @ `3efaa57d1`，`verifier-rust` #70）。
  - Wave 2：[143](143-project-sidebar-quickopen-archive-and-tab-isolation.md)（`ticket/143-project-sidebar-tabs` @ `e8f4306da`，合并 `67ca587b4`，`verifier-ts` #86）、[144](144-project-identification-and-project-page.md)（`ticket/144-project-identification` @ `f9249ee57`，合并 `7ef9957ed`，`verifier-rust` #80 ＋ `verifier-ts` #82）＋ Wave-2 集成接线 `6475b6c46`；[145](145-multi-workspace-host-and-provider-private-dirs.md)（`ticket/145-multi-workspace-host` @ `71024c537`，合并 `d38e77732`，`verifier-ts` #89 ＋ `verifier-rust` #94）。
  - Wave 3：[146](146-multi-root-watch-editor-tree-and-search.md)（`ticket/146-multi-root-files-editor-search` @ `3bc6ea528`，合并 `1dbd5ef76`，`verifier-ts` #114 ＋ `verifier-rust` #118）、[147](147-per-workspace-terminals-git-read-and-review-scopes.md)（`ticket/147-multi-ws-terminals-git-review` @ `039c49ec6`，合并 `654507d97`，`verifier-ts` #119 ＋ `verifier-rust` #121）＋ Wave-3 集成接线 `b84bddf73`。
  - Wave 4：[148](148-cross-workspace-task-target-selector-and-instructions.md)（`ticket/148-cross-workspace-task-instructions` @ `6196261b7`，线性快进，`verifier-ts` #136 ＋ `verifier-rust` #137）。
  - Wave 5：[149](149-workspace-removal-and-project-erasure.md)（`ticket/149-workspace-removal-project-erasure` @ `ff1168a79`，线性快进，`verifier-ts` #147 ＋ `verifier-rust` #148）。
  - 当前状态：父规格 `141` 保持 `State: open`，子票 `142`–`149` 均保持 `Status: ready-for-agent`、`State: open（已实现于 int/p2-multi-workspace-141，待用户接受）`（均未关闭）。原生界面验收尚未执行；[P2 阶段清单](../../../docs/acceptance/stages/p2.md)的 Q7 收口与结果登记留待用户接受后执行；`main` 保持在 `da6290dab` 未改动；未推送、未写 GitHub。
- 2026-11-30，双轴独立代码评审通过、用户接受并快进合入 `main`：在 `int/p2-multi-workspace-141` 完成双轴 `code-review` 修复提交 `934e28684` 与 `d1aa8a4ee`（完整 SHA `d1aa8a4eecd043ba23381536d39f09f9c39f455c`），经独立复审通过：`review-spec` 0 项问题（#166）、`review-standards` 0 项硬违规（#172）；完整 `pnpm check` exit 0（JS／TS 986 通过、Rust 1,508 通过／0 失败／26 ignored）。按用户授权（「没问题就合入」），`main` 从 `da6290dab` 以 `git merge --ff-only` 快进至 `d1aa8a4ee`（来源分支 `int/p2-multi-workspace-141` 保留），父规格 `141` 与全部子票 `142`–`149` 正式置为本地 `closed`／`completed`（原生界面验收与 P2 结果表登记留待后续验收轮；未推送、未写 GitHub）。
