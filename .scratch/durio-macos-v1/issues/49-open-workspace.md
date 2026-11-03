# 49：打开目录进入工作台

ID: 49
Type: task
Status: ready-for-agent
State: open（实现与验证已本地提交，待独立复审与用户验收；未关闭）
Assignee: Claude Code 本地会话（2026-11-03 起实施，分支 codex/p1-49-open-workspace，基线 4baa8241）
Blocked by: none
Parent: 47
Stage: P1
GitHub: none
GitHub last known: not-created
Implementation commits: 674af331, 02e14940, a69479f1, ee449c18, b253772b, 0b602a0b, 1d6897fa（最终代码候选）；记录另行提交
Sync: pending（本地认领实施；恢复后按真实映射同步正文、父子及阻塞关系与实施记录）
Updated: 2026-11-03（实现完成，待独立复审与用户验收）

父规格：[47：P1 创建并运行](47-p1-create-and-run.md)。沿用其已确认范围、领域契约、验证规则与授权边界；编号为本地编号。

**What to build:** 选择有效项目目录，呈现 Workspace；明确拒绝禁区并处理目录不可用、TCC 拒绝。

**Blocked by:** None（无前置；具备后续认领条件，本次不启动实施）。

## Acceptance criteria

- [ ] 用户经系统目录选择流程打开非 Git 空目录或普通项目目录，规范化后登记并选中正确 Workspace，工作台清楚展示当前根目录与空／非空状态。
- [ ] 取消选择不创建虚假 Workspace；重复打开同一已登记目录复用既有身份，失败不切换到错误目录或保留误导性的成功状态。
- [ ] 主目录、系统禁区、无访问权限、目录消失或不可用按既定规则拒绝／提示；TCC 拒绝保留可诊断状态，不借其他路径绕过。
- [ ] 打开流程贯穿原生选择、宿主登记与窗口状态，必要记录失败不呈现已受理；基础历史登记仍能查询。
- [ ] 自动验证接受／拒绝／取消及目录变化，系统面板和 TCC 以实际 macOS 桌面行为确认。

## Scope and verification

交付单 Workspace 的进入路径；多项目／多 Workspace 管理仍属 P2。

验证沿用[父规格的 Testing Decisions](47-p1-create-and-run.md#testing-decisions)与[18 行验收映射](47-p1-create-and-run.md#18-行验收映射)；本票通过只证明本切片，不自动宣告整个 P1 通过。领域依据：[票 22](22-project-workbench.md)、[票 21](21-macos-deployment.md)、[票 8](08-security-boundaries.md)。以现行决议为准，原型与旧记录不覆盖父规格的收口顺序。

## Delivery record（2026-11-03，本地提交、未推送；待独立复审与用户验收）

实施者：Claude Code 本地会话（`implement`＋`ub-mode`），独立 worktree `/Users/nineofour/.codex/worktrees/durio-p1-49-open-workspace/Durio-desktop`，分支 `codex/p1-49-open-workspace`，固定起点 `4baa8241`（含票 48 待修复的实现，本票未修复也未宣称其问题已通过），最终代码候选 `1d6897fa`。只用临时应用数据区、合成项目目录与合成的不可达模型配置；未读取或改动真实应用数据区内容，未读凭证／Keychain，未 source 服务 env，未调用模型；未推送、合并、发布或写 GitHub。交付材料：[deliveries/49-open-workspace](../deliveries/49-open-workspace/README.md)。本记录不表示票 49 已验收，也不宣告 P1 任何阶段行通过；父票 47 原字节不变（SHA-256 `30f281b1…f564`）。

**提交：** `674af331`（平台接缝）、`02e14940`（打开流程纵向切片）、`a69479f1`（宿主装配 Workbench，胶水与组件去分支）、`ee449c18`（根组件拆分）、`b253772b`（主目录字段判空单测）、`0b602a0b`（拒绝提示的路径前缀）、`1d6897fa`（钉住先判禁区后读取）；本记录另行提交。

### 实现

| 部分                          | 内容                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                              |
| ----------------------------- | --------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| 平台接缝（`crates/platform`） | `user_home` 取账户记录（`getpwuid_r`），不受 `HOME` 覆盖；`credential_store`＝`~/Library/Keychains`；`system_location`：根卷（`/`、`/System/Volumes/Data`）、只属于系统的目录树（`/System`、`/Library`、`/bin`、`/sbin`、`/usr` 除 `/usr/local` 以下、`/dev`、`/private/etc`）及系统目录本身（`/Applications`、`/Users`、`/Volumes`、`/private`、`/private/var`、`/private/tmp`、`/private/var/folders`、`/opt`、`/cores`、`/usr/local`）；`access_failure`：ENOENT／ENOTDIR→缺失，EPERM→系统策略拒绝，EACCES→文件权限，其余→其他 |
| 宿主核对（`workspace.rs`）    | `check`：须为绝对路径 → 解析链接得真实路径 → **先按路径判禁区**（根卷、系统目录、主目录及其上级、与应用数据区或凭证库互相包含）→ 再读目录（是否为目录、是否为空）。只读，不写入。`directory_state` 读已登记根目录：缺失、被换成指向别处的链接（Moved）、不是目录、EPERM（`OsDenied`）、EACCES（`PermissionDenied`）、其他                                                                                                                                                                                                         |
| 打开流程（`Workbench`）       | 单面板守卫（面板未关时再请求返回 `Busy`）→ 等面板（`None` 为取消）→ 阻塞线程池中核对 → 一个事务内登记或沿用同一真实路径的记录并设为当前 Workspace。取消、面板失败、拒绝、写库失败都不改变核心库与当前 Workspace；结果为 `Cancelled`／`Opened{view, reused}`／`NotOpened{selected, resolved, reason}`                                                                                                                                                                                                                              |
| 核心库                        | 迁移 8 新增 `current_workspace`（`id = 1` 单行，外键到 `workspace`）；旧库升级后为空，不按登记时间猜造。`open_workspace` 在一个事务里写 Project、Workspace 与当前项；`register_workspace`／`workspaces` 改为测试专用                                                                                                                                                                                                                                                                                                              |
| Run 受理                      | `RunManager::start_run` 在受理前读取该 Workspace 的目录，不可用即拒绝且不登记任何记录，不依赖界面禁用                                                                                                                                                                                                                                                                                                                                                                                                                             |
| 命令与面板                    | `open_workspace` 经 rfd 0.17 在主窗口上以 sheet 显示 NSOpenPanel（标题「打开文件夹」，可新建文件夹，只选目录）；`current_workspace` 在阻塞线程池中读目录。页面没有对话框能力（capabilities 仍只有 `core:default`）；`register_workspace`／`list_workspaces` 命令删除，Workbench 由 `Host` 装配持有                                                                                                                                                                                                                                |
| 协议                          | `WorkspaceView`、`DirectoryState`、`DirectoryProblem`、`OpenWorkspace`、`NotOpenedReason`；TS 由 `pnpm protocol:gen` 生成                                                                                                                                                                                                                                                                                                                                                                                                         |
| 界面                          | 工作台：「打开文件夹…」、当前根目录（真实路径）、可用／空或非空、目录不可用与「权限不足」的原因及原始错误、Workspace／Project／登记时间；发送目标改为当前 Workspace，被拒后重新读取目录；回到窗口时重新读取。判断都在已测试的纯函数（`followWorkbench`、`workbenchPanel`、`currentView`、`openNotice`、`describeDirectory`、`composerTarget`、`canSend`），组件只渲染                                                                                                                                                             |

### 验收逐项

| 验收条目                                                                                                                                     | 结果                                                    | 证据                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                              |
| -------------------------------------------------------------------------------------------------------------------------------------------- | ------------------------------------------------------- | --------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| 1 经系统目录选择打开非 Git 空目录或普通目录；规范化后登记并选中；显示根目录与空／非空                                                        | 已实现，实机确认                                        | `an_empty_folder_opens_as_the_current_workspace_at_its_real_path_and_shows_it_is_empty`、`a_folder_with_files_opens_and_shows_it_is_not_empty`、`a_folder_chosen_through_a_link_is_registered_at_its_real_path`、`the_current_workspace_and_its_identity_survive_a_restart`；前端 `an opened folder becomes the current workspace…`、`the current-workspace area shows…`；截图 49-03、49-04、49-08                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                |
| 2 取消不建记录、不改选择；重复打开复用身份，链接按真实路径；失败不切换、不残留成功提示                                                       | 已实现，实机确认                                        | `cancelling_the_panel_records_nothing_and_keeps_the_current_workspace`、`reopening_the_same_folder_by_another_spelling_or_through_a_link_reuses_its_identity`、`a_chosen_file_is_refused_and_the_current_workspace_stays`、`a_folder_removed_after_it_was_chosen_is_refused_as_missing`、`a_panel_that_fails_changes_nothing`、`a_second_open_while_the_panel_is_up_is_turned_away`；前端 `cancelling keeps…`、`a refusal keeps…`、`a read started before an open never replaces…`、`a second open is not started…`；截图 49-02、49-05、49-06、49-07                                                                                                                                                                                                                                                                                                                                                                                                                              |
| 3 拒绝主目录、根卷、系统禁区、不可访问目录；目录消失／不可用明确提示，历史可查，新 Run 被阻止；TCC 拒绝可诊断、不绕过；POSIX 失败不冒充 TCC  | 已实现；TCC 拒绝与恢复实机确认                          | `the_home_folder_and_the_folders_above_it_are_refused`、`the_account_home_of_this_user_is_refused`、`the_root_volume_and_system_directories_are_refused`、`control_data_and_the_folders_that_contain_it_are_refused`、`a_link_does_not_get_around_a_refusal`、`a_refused_location_is_judged_by_its_path_without_being_read`、`an_unreadable_folder_is_refused_as_a_permission_failure_not_a_privacy_denial`、`a_folder_that_disappears_shows_unavailable_and_its_history_stays`、`a_folder_replaced_by_a_link_to_somewhere_else_shows_where_it_now_leads`、`a_folder_that_becomes_unreadable_shows_the_permission_failure`、`run_manager::…a_run_in_a_workspace_whose_folder_became_unavailable_is_refused_by_the_host`、`host::…the_host_workbench_refuses_its_own_data_area_and_the_account_home`、平台 `workspace_roots` 9 项；前端 `a macOS refusal points to the privacy settings while a file permission failure is not called one`；截图 49-06、49-07、49-09、49-11、49-12 |
| 4 原生选择、宿主登记、持久化与窗口一致；必要记录失败不呈现已受理、不留半个 Project／Workspace；身份只在应用数据区；不写项目目录、不 git init | 已实现，实机回读                                        | `a_failed_save_leaves_no_project_or_workspace_behind_and_keeps_the_current_one`（新目录与复用两种写入失败）、`opening_writes_nothing_into_the_folder_and_does_not_initialise_git`、`the_current_workspace_is_a_single_row_naming_a_registered_workspace`、`upgrading_a_version_7_core_store_keeps_its_workspaces_and_makes_none_current`；实机核心库回读与合成目录哈希对比（交付 README「同场回读」）                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                             |
| 5 自动验证接受／拒绝／取消／重复／目录变化；系统面板与 TCC 以实际 macOS 桌面确认                                                             | 自动验证完成；系统面板选择／取消与 TCC 拒绝已在本机实测 | 上列测试；实机 12 张截图。面板内选择、取消与授权窗中的「不允许」由用户按提示手动操作，其余由 cmux-cua 驱动并截图；构建为 debug（ad-hoc），不代表 Tier A 稳定签名构建                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                              |

**TCC 实测事实（本机 macOS 27.2，debug bundle）：** 经面板选择桌面子目录即可访问，没有授权窗；换一个 ad-hoc 身份（重签后 cdhash 改变）启动时读取该目录触发「桌面」授权窗，「不允许」后读取得 EPERM（os error 1），界面显示「权限不足」及原始错误；之后经面板重新选择同一目录又可访问，没有新的授权窗。durio 没有尝试别名、其他路径或扩大权限；仅凭 EPERM 不断言为 TCC，文案为「macOS 未允许…」并给出条件式引导。

### RED→GREEN

- 平台 7 项 RED（`checks/red-platform`）→ GREEN 8 项；`concrete_project_directories_inside_shared_locations_are_not_system_locations` 在桩上即通过（反例），不计 RED。
- 宿主 22 项 RED（`red-workspace`）、Run 拒绝 1 项 RED（`red-run-refusal`）→ GREEN。
- 前端 12 项 RED：第一次（`red-ts`）有 6 项是桩不调用宿主时测试替身里的 TypeError，原样保留；替身先断言宿主被调用后的第二次（`red-ts-2`）12 项均为断言失败 → GREEN。
- 质量工具引出的 RED：组件判断移入纯函数 3 项（`red-ts-3-humble`）、主目录字段判空 1 项（`red-platform-home-field`）、拒绝提示路径前缀 1 项（`red-ts-4-paths`）。
- 实现后补写、没有 RED 的用例：核心库 `the_current_workspace_is_a_single_row…`、`upgrading_a_version_7_core_store…`（后者由手工变异 m6 证明有效）；宿主装配测试 `the_host_workbench_refuses_its_own_data_area_and_the_account_home`（首次写成时因新数据区尚无 `blobs/` 而失败，属测试本身的错误，改用 `run/` 后通过，未保存为 RED）；`a_refused_location_is_judged_by_its_path_without_being_read`（钉住既有行为，由手工变异 m9 证明有效）。
- 最终 GREEN（`1d6897fa`）：`green-rust-final` 27 项、`green-platform-final` 9 项、`green-ts-final` 34 项。

### ub-mode 工具结果（`checks/`）

- crapper：`02e14940` 上本票的 `pick_folder`（CC 3、无覆盖，12）、改动过的 `setup`（CC 4→5，30）及新组件（`Workbench` 30、`CurrentWorkspace` 12、`Composer` 20）与 `reasonText`（10.0）超标。处理：`setup` 恢复为基线原样，Workbench 改由 `Host` 装配；`pick_folder` 拆成两段（各 CC 2）；组件判断移入已测试的纯函数；`reasonText` 只对带参数的原因分支。改了一行的根组件 `App`（基线 CC 6、42）按票 43 的约定在修改时拆分（`ee449c18`，CC 2）。最终 Rust 本票函数最高 `start_run` 9.2（原 CC 8，加一次目录核对）、`open_workspace` 与 `Workbench::open` 8.0；TS 最高 `openNotice` 8.0；Tauri 胶水与组件均为 CC ≤ 2（无覆盖时 ≤ 6）。未改动的 `on_run_event`（20）、`forward_status`（12）、`GatewayPanel`（12）不属本票，未处理。
- dryer（0.8，含测试文件）：`a69479f1` 与最终代码均无候选。
- mutator（隔离副本，`--no-coverage --timeout-factor 3`）：宿主 `workspace.rs` 6/6、`store.rs` 本票行 1/1 KILLED；平台本票行 8/9，存活的 `found.is_null() || entry.pw_dir.is_null()`→`&&` 引出 `b253772b`，最终代码复跑 8/8；TS 30 点中 24 KILLED，存活 `openNotice` 3 点引出 `0b602a0b` 后 6/6，其余 4 点为等价变异（`?? ''`／`?? 'ok'`／`??` 改 `||`，取值只可能是非空字符串或 undefined）。
- 手工变异 11/11 `compare` KILLED，均由预期用例杀死：错误码归类对调、去掉单面板守卫、当前项写在事务外、去掉受理前目录核对、迁移按登记时间猜造当前项、主目录规则不含上级、先读目录再判禁区；前端打开时不清旧提示、打开结果绕过读取顺序、「权限不足」标签、文件权限冒充 macOS 拒绝。

### 检查与实机

- `pnpm check`（最终代码 `1d6897fa`，`checks/pnpm-check-1d6897fa`）：PASS；宿主 171、平台 1＋7＋8、协议 3、监督器 6、前端 48、Gateway 24、脚本 36。每个提交的 pre-commit hook 都运行了 `pnpm check` 并通过。
- 实机：debug＋`custom-protocol` 与 debug bundle，隔离 `HOME`；场景与截图见交付目录 README。

### 剩余问题与未覆盖

- 核对通过到写库之间若目录被移走，打开结果仍按核对时刻显示「可用」，下一次读取才显示目录不可用（时间窗极短，未处理）。
- 「目录不可用」只在查询当前 Workspace（启动、打开后、回到窗口、发送被拒）与受理 Run 时读取，没有文件监听（属票 51）。
- 身份以真实路径为键：目录被删除后在同一路径新建的目录会沿用原身份；票 22 的「原路径出现新目录时不自动复用」与重新定位属后续多 Workspace 工作，本票未做。
- 经 `/System/Volumes/Data/…` 访问的项目目录按系统目录拒绝（需从常规路径打开）；外接卷根（`/Volumes/<名>`）允许登记。系统目录清单为本票的实现选择，可在复审中调整。
- P0 时期已登记、位于现规则禁区内的 Workspace 不会成为当前项（只有经面板打开才设当前），但 `start_run` 只核对目录可用性、不复核禁区。
- 「空文件夹」按任何条目判断，包括 `.DS_Store`。
- TCC 只测了桌面文件夹与 ad-hoc debug 构建；文稿、下载、iCloud 云盘、外接／网络卷与 Tier A 稳定签名构建的行为未验证（票 74）。系统设置里可能留有两个临时 ad-hoc 身份的记录，未重置 TCC 数据库。

### 与票 48 并行的整合注意

本分支与票 48 修复分支都从 `4baa8241` 出发。可能需要整合的共享文件：`store.rs`（新增迁移 8 `current_workspace`，`MIGRATIONS` 长度变为 8；`register_workspace`／`workspaces` 改为测试专用——票 48 的 `startup/tests.rs` 仍可调用）、`host.rs`（`Host` 新增 `workbench` 字段、去掉无读取者的 `store` 字段，`Host::start` 中建 Workbench）、`main.rs`（命令替换，`setup` 未改）、`run_manager.rs`／`run_manager/tests.rs`、`gateway.rs`（测试替身补 4 个平台方法）、`crates/platform`、`crates/protocol` 与生成的 `packages/protocol/src/index.ts`（整合后重新生成）、`App.tsx`（根组件拆分）、`RunsPanel.tsx`、`runView.ts`、`Cargo.toml`／`Cargo.lock`（新增 `rfd`）。README／SYNC 中本票的更新是本分支记录，整合时须保留票 48 的并发更新。没有依赖票 48 尚未确定的接口。

## Comments

- 2026-11-03：用户确认 29 张纵向切片后，本票作为 47 的子票在本地发布；标题、范围与直接依赖沿用已确认方案。未认领、未实施、未提交、未推送或写 GitHub，父票 47 保持不变。
- 2026-11-03：Claude Code 本地会话认领并在独立 worktree 实施（分支 `codex/p1-49-open-workspace`，起点 `4baa8241`），实现与验证本地提交（最终代码候选 `1d6897fa`），系统面板与 TCC 由用户配合实机确认；交回独立复审与用户验收，未关闭本票，父票 47 未改，未推送、未合并、未写 GitHub。
