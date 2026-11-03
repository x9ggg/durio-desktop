# 49：打开目录进入工作台

ID: 49
Type: task
Status: ready-for-agent
State: closed
Resolution: completed（用户接受整合候选 f97abc15 下的本票交付；已披露边界与未验证项保留）
Assignee: none
Blocked by: none
Parent: 47
Stage: P1
GitHub: none
GitHub last known: not-created
Implementation commits: 674af331, 02e14940, a69479f1, ee449c18, b253772b, 0b602a0b, 1d6897fa（首轮代码候选）；review-1 修复 882fde21, 942dc938, 4417b07c, 84d2288e, ff1ca78e；review-2 修复 a6698771, 70b35333（最终代码候选）；记录另行提交
Sync: pending（本地接受与关闭；恢复后同步完整实施、复审、兼容接受及 Closeout record，再以 completed 关闭并回读）
Updated: 2026-11-03（用户明确接受整合候选 f97abc15；本地 completed 关闭，认领已清除）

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
| 命令与面板                    | `open_workspace` 经 rfd 0.17 在主窗口上以 sheet 显示 NSOpenPanel（标题「打开文件夹」，可新建文件夹，只选目录）；`current_workspace` 在阻塞线程池中读目录。页面没有对话框能力（capabilities 仍只有 `core:default`）。未用 `tauri-plugin-dialog`：它会向页面注入覆盖 `alert`／`confirm` 的初始化脚本并注册页面可调用的对话框命令，而面板只需宿主调用；`register_workspace`／`list_workspaces` 命令删除，Workbench 由 `Host` 装配持有                                                                                                |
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

勘误（review-1，2026-11-03）：上列第 1、3 条判断不成立，原文保留，更正见下方 [Review-1 fixes](#review-1-fixes2026-11-03本地提交未推送待复审) 的勘误。

### 与票 48 并行的整合注意

本分支与票 48 修复分支都从 `4baa8241` 出发。可能需要整合的共享文件：`store.rs`（新增迁移 8 `current_workspace`，`MIGRATIONS` 长度变为 8；`register_workspace`／`workspaces` 改为测试专用——票 48 的 `startup/tests.rs` 仍可调用）、`host.rs`（`Host` 新增 `workbench` 字段、去掉无读取者的 `store` 字段，`Host::start` 中建 Workbench）、`main.rs`（命令替换，`setup` 未改）、`run_manager.rs`／`run_manager/tests.rs`、`gateway.rs`（测试替身补 4 个平台方法）、`crates/platform`、`crates/protocol` 与生成的 `packages/protocol/src/index.ts`（整合后重新生成）、`App.tsx`（根组件拆分）、`RunsPanel.tsx`、`runView.ts`、`Cargo.toml`／`Cargo.lock`（新增 `rfd`）。README／SYNC 中本票的更新是本分支记录，整合时须保留票 48 的并发更新。没有依赖票 48 尚未确定的接口。

## Review-1 fixes（2026-11-03，本地提交、未推送；待复审）

协调者对 `4baa8241 → edae5e18`（代码 `1d6897fa`）安排的独立 Standards／Spec 复审结论为 3 项 P2、1 项 P3（F1／F2／F3／F4），本票据此保持 open。报告、候选身份、两位评审的探针源码与原始输出原样归档在 [review-1/materials](../deliveries/49-open-workspace/review-1/materials/)，`SOURCES.sha256.txt` 逐一记录来源路径并核对与源文件一致；评审探针是复现依据，不是本轮实施期的 TDD RED。

实施者：Claude Code 本地会话（`implement`＋`ub-mode`），同一 worktree 与分支，固定起点 `edae5e18`。提交：`0d615c0d`（归档复审材料）、`882fde21`（F1）、`942dc938`（F2）、`4417b07c`（F3）、`84d2288e`（平台身份测试补充同创建时间情形）、`ff1ca78e`（协议注释）及本记录提交；最终代码候选 `ff1ca78e`。只用临时数据区、合成目录与临时 exFAT 磁盘镜像；未访问真实应用数据库、凭证或 Keychain，未 source 服务 env，未调用模型；未推送、合并、发布或写 GitHub。父票 47 原字节不变（SHA-256 `30f281b1…f564`）。本节不表示票 49 已通过复审或验收。

| 发现                                           | 复审触发                                                                                                                   | 修复                                                                                                                                                                                                                                                                                                                                                                                                          | 闭合证据（`review-1/checks/`）                                                                                                                                                                                                                                                                                                                                                      |
| ---------------------------------------------- | -------------------------------------------------------------------------------------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | ----------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| F1／P2：同路径的新目录继承旧身份               | 打开 A → 移走 A → 原路径新建不同 inode 的 B：`current()` 恢复「可用」仍带 A 的身份；重开 B 返回 `reused=true`、身份仍是 A  | 平台接缝 `directory_identity`（inode＋创建时间）。迁移 9 让 `workspace` 保存登记时的目录身份，`UNIQUE(root_path)` 改为 `UNIQUE(root_path, root_inode, root_born_ns)`。当前项查询、重开复用与宿主受理 Run 共用 `still_registered`：路径上换成另一个目录为 `Replaced`，记录没有身份为 `Unverified`，都显示「目录不可用」、阻止新 Run；重开 B 登记新的 Project／Workspace，A 的记录与 Run 不变。界面说明两种情形 | RED：`red-platform-identity-2`（桩恒等）、`red-f1-identity`（宿主 3 项：同路径替换、旧记录、Run 受理）、`red-ts-identity`；GREEN：`green-platform-identity`、`green-f1-identity`、`green-ts-identity`。`a_different_folder_at_the_same_path_does_not_inherit_the_workspace` 覆盖 current、重启后读取、重开与 Run 历史归属；既有的链接／另一种写法复用、重启保留身份测试仍通过       |
| F2／P2：基础历史登记失去生产查询入口           | `workspaces()` 改为测试专用、`list_workspaces` 删除；P0 登记、无 Run、目录已不存在且升级后没有当前项时，生产接口查不到登记 | `Workbench::registrations` 只读列出全部 Workspace／Project／登记路径／登记时间（最近登记在前），不读目录、不要求是当前项或有 Run、不切换当前项；宿主命令 `list_workspaces` 返回它。不加管理界面                                                                                                                                                                                                               | RED `red-f2-registrations`（桩返回空）→ GREEN `green-f2-registrations`：版本 7 合成库升级、无当前项、无 Run、两个目录都不存在时经 Workbench 列出两条登记，查询前后 `project`／`workspace`／`current_workspace`／`run` 行数不变；F1 测试同时核对替换后原登记与新登记并列、原登记未被覆盖                                                                                             |
| F3／P2：核对完成、写库之前目录失效仍登记为成功 | 真实 `Workbench::open` 的阻塞核对完成后、写库前移走目录：写入当前项并返回 Opened／Available，随即查询为 Missing            | `Workbench::save` 取得核心库后、写入前按与查询相同的 `still_registered` 再确认路径上仍是核对过的目录：移走为 `Missing`、替换为 `Replaced`，不写任何记录、保留原当前项。保证只到这次确认为止：文件系统与 SQLite 没有共同事务，提交之后的变化由下一次读取反映                                                                                                                                                   | RED `red-f3-check-to-save` → GREEN `green-f3-check-to-save`（同时回归正常打开、取消、复用、写入失败回滚、旧库升级与 Run 拒绝，共 67 项）。测试沿用评审探针的确定性交错：占住唯一阻塞线程，第一次 poll 停在真实核对上，核对完成唤醒后、future 恢复前移走／替换目录；另在本机重复 30 次均通过（未存档，不作为证据）。打开完成后再移走仍按既有用例显示目录不可用，不改写那次打开的结果 |
| F4／P3：主题入口称 49 未认领                   | 主题 README「使用方式」段仍写「49–76 未认领、未实施」                                                                      | 同步为票 49 已认领实施、复审修复待复审；票 48 的已有文字不变                                                                                                                                                                                                                                                                                                                                                  | 文档检查                                                                                                                                                                                                                                                                                                                                                                            |

**目录身份方案。** 身份为文件系统对象编号（`st_ino`）与创建时间（`st_birthtime`，纳秒）的组合，只存在应用数据区的核心库里，不向项目目录写任何文件、不 `git init`。不含设备号：外接卷每次挂载的设备号可能不同。临时 exFAT 镜像探针（`checks/probe-exfat-inode.txt`）：同一目录的编号跨卸载重挂保持不变；删除目录后新建的目录拿到了此前被删目录的编号（6），创建时间不同——因此需要创建时间；反过来，保留原创建时间的新目录（备份恢复等）仍凭编号区分（平台测试 `a_directory_keeps_its_identity_when_moved_and_a_new_one_at_the_same_path_has_another`）。限制：exFAT 等创建时间精度较粗的卷上，若在同一时间单位内删除并于同一位置新建、恰好复用编号，无法区分；把原目录移到别处后在新位置打开会登记为新的 Workspace（票 22 的重新定位须用户确认，仍属后续）。

**旧记录缺少身份。** 迁移 9 不按升级时路径上的目录补造身份，旧行两列保持 NULL。这样的记录显示 `Unverified`（目录不可用、新 Run 被阻止），重开同一路径时不沿用它，而是登记新的 Workspace；旧记录及其 Run 保留，可经 `list_workspaces` 查询。只影响本修复之前建立的数据区（P0 版本 7 及本分支版本 8 的开发数据区）。这是对验收第 2 条「重复打开同一已登记目录复用既有身份」的取舍：无法确认是同一目录时不复用；若需要让用户确认后接回旧记录，属重新定位功能。

**迁移兼容。** 迁移 9 在启动器既有的单事务（外键开启）中执行：延迟外键检查，复制原表（保留 rowid，即登记顺序）、删除、按新结构重建并写回，提交时核对 `task`／`run`／`current_workspace` 的全部引用；不改写旧迁移、不清库。版本 1、2（含 Run 链）、7、8 的升级测试通过。

**勘误。** 上方 Delivery record 的以下判断保留原文，按复审反例更正：

- 「核对通过到写库之间若目录被移走……（时间窗极短，未处理）」：复审以确定性交错复现了错误登记与误导性的成功结果；窗口长短不是不处理的理由。由 F3 修复。
- 「身份以真实路径为键……票 22 的『原路径出现新目录时不自动复用』与重新定位属后续多 Workspace 工作，本票未做」：现行票 22、票 03 的规则对单 Workspace 同样适用，不属后续工作。由 F1 修复；重新定位仍属后续。
- 实现表「核心库」「命令与面板」所写 `workspaces` 改为测试专用、`list_workspaces` 命令删除：删除使基础历史登记失去生产查询入口。由 F2 恢复只读的 `list_workspaces`；`register_workspace` 仍为测试专用。

**ub-mode 工具（隔离副本：`4417b07c` 工作树的 APFS 克隆，无 `.git`／`target`）。** crapper（`crapper-4417b07c.txt`）：本轮新增或改动的函数均低于 10，最高 `problemText` 9.0（CC 9，逐项说明的 switch）、`CoreStore::open_workspace` 与 `Workbench::open` 8.0、`still_registered` 7.0；超标的 `on_run_event`、`setup`、`forward_status` 本轮未改动，`start_run` 9.2 未变。dryer（0.8，含测试文件，`dryer-4417b07c.txt`）：唯一候选是票 45 时期 `run_manager/tests.rs:2080–2090` 两条调用同一辅助函数的单行测试，不属本轮，未处理。mutator（`--no-coverage --timeout-factor 3`）：`workspace.rs` 7/7、`store.rs` 本轮行 4/4 KILLED。mutator 在平台 `directory_identity`、迁移 SQL、复用查询与 TS 新文案上没有变异点，改用手工变异（`checks/manual-mutants/`，驱动脚本与日志同目录，还原后逐文件核对并 `touch`）：mm1 复用只按路径、mm2 无身份记录视为同一目录、mm3 写库前不再确认、mm4 写库前只确认路径存在、mm5 Run 受理忽略替换、mm6 迁移丢失登记顺序、mm7 身份去掉编号、mm9「被替换」显示成「无法确认」——8 个均 `compare` KILLED，分别由预期用例杀死（mm5 只运行 Run 受理用例，证明宿主受理独立发现）。mm8 身份去掉创建时间 **SURVIVED**：测试卷是 APFS，对象编号不复用，套件内无法诚实复现；保留创建时间的依据是 exFAT 探针，未为它写依赖磁盘镜像的测试。`84d2288e` 的测试补充来自变异前的检查：编号、创建时间各自都能让原平台测试通过，原测试分不出去掉编号的变异。补充没有 RED（钉住既有行为），由 mm7 证明有效。工具结果适用于最终代码 `ff1ca78e`：手工变异所用副本已含 `84d2288e` 的测试，此后只改了协议注释。

**检查。** `pnpm check`（`checks/pnpm-check-ff1ca78e`，最终代码 `ff1ca78e`，工作区只有未暂存的本票记录与主题 README／SYNC）：PASS；宿主 175（另 1 项 ignored）、平台 1＋7＋9（另 1 项 ignored）、协议 3、监督器 6、前端 49、Gateway 24、脚本 36。此前 `1d6897fa` 的 304 项结果被本轮改动覆盖的路径已由此次重跑取代；各修复提交的 pre-commit hook 也都运行 `pnpm check` 并通过（未另存档）。第一次平台 RED 因 `cargo` 不在 PATH 得到 `RUNNER_ERROR`（`red-platform-identity`），原样保留，不算 RED。

**原生面板／TCC。** 本轮没有新的原生观察，没有重新构建 bundle、重开应用或改动系统权限。交付目录 12 张截图仍只证明 `1d6897fa` 时的界面呈现（面板选择／取消、拒绝提示、重启保留、目录不可用、TCC 拒绝与重新选择）；本轮新增的「被替换」「无法确认」提示与写库前确认只有自动测试证据，未实机截图。

**剩余与整合注意（本轮新增）。**

- 与票 48 整合时新增的共享改动：`store.rs`（迁移 9 重建 `workspace`，`MIGRATIONS` 共 9 条；`workspaces()` 恢复为生产方法；`current_workspace()`／`workspace_root()` 同时返回登记时的目录身份）、`crates/platform`（`Platform` 新增 `directory_identity`，任何实现或测试替身都要补上）、`crates/protocol`（`DirectoryProblem` 新增 `Replaced`／`Unverified`，整合后重新生成 TS）、`main.rs`（重新注册 `list_workspaces`）、`gateway.rs` 测试替身、`workspace.rs`、`run_manager.rs`／`run_manager/tests.rs`、`workspaceView.ts`。若票 48 新增了迁移，或有断言 schema 版本为 8 的测试，整合时须重排迁移编号并重算。此前的 merge-tree 结果不代表当前两票已集成通过。
- 仍未覆盖：文件监听（票 51）；P0 时期禁区内的旧 Workspace 在受理 Run 时不复核禁区；`/System/Volumes/Data/…` 保守拒绝；TCC 只测了桌面文件夹与 ad-hoc debug 构建。均沿用上方记录，本轮未处理。

## Review-2 fixes（2026-11-03，本地提交、未推送；待复审）

协调者对 `edae5e18 → 065b043b`（代码 `ff1ca78e`）安排的 review-2 结论：3 项 P2（R1／R2／R3）；F2 只读登记查询、F4 文档修正已闭合，本轮不重做。另有旧记录的 AC2 兼容例外待用户明确接受（见下）。复审报告、候选身份、两位评审与协调者跨卷实验的探针源码和原始输出原样归档在 [review-2/materials](../deliveries/49-open-workspace/review-2/materials/)：`SOURCES.sha256.txt` 逐一记录来源路径，复制后已复核；`NOT-COPIED.sha256.txt` 列出只记哈希的文件，包括与 `ff1ca78e`／`065b043b` 逐字节相同的冻结副本、cargo target 缓存和两份 64 MiB exFAT 镜像。评审探针是复现依据，不是本轮实施期的 TDD RED。

实施者：Claude Code 本地会话（`implement`＋`ub-mode`），同一 worktree 与分支，固定起点 `065b043b`。提交：`2b5dbcb4`（归档复审材料）、`a6698771`（R3）、`70b35333`（R1／R2）及本记录提交（质量工具、手工变异与最终检查的结果随记录提交）；最终代码候选 `70b35333`。只用合成目录、临时数据区和本轮自建或复制的磁盘镜像（挂到本轮独有的挂载点，均已卸载）；评审原镜像只复制，复制前后哈希一致，原件未挂载、未改动。未访问真实应用数据库、凭证或 Keychain，未 source 服务 env，未调用模型，未重置 TCC；未推送、合并、发布或写 GitHub。父票 47 原字节不变（SHA-256 `30f281b1…f564`）。本节不表示票 49 已通过复审或验收。

**用户裁定（2026-11-03，本轮）。** 不提供持久对象编号的卷（exFAT、FAT 等；SMB／NFS 未测，按同类处理）上，目录身份无法可靠确认。这类卷上的目录在打开时拒绝（选项「拒绝打开（推荐）」）。这是产品支持范围的收窄：初版不支持 exFAT／FAT 外接盘和网络卷上的项目；APFS 与 Mac OS 扩展（HFS+）卷不受影响，包括外接卷的卷根。

| 发现                                                 | 复审触发                                                                                                                                                                              | 根因                                                                                                  | 修复                                                                                                                                                                                                                                                                                 | 闭合证据（`review-2/checks/`）                                                                                                                                                                                                                                                                                                                                                                                                                                                                 |
| ---------------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | ----------------------------------------------------------------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------ | ---------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| R1／P2：同一目录只改时间即被认成替换                 | `touch -t 202001010000 <A>`：持有的 fd 与路径的 inode、设备号都没变，macOS 回拨了创建时间；`current()` 返回 `Replaced`，重开得到 `reused=false` 并新建 Workspace／Project             | 身份含创建时间，而创建时间是可改的元数据                                                              | 身份改为「卷 UUID＋卷内对象编号」，不含创建时间；current、写库前确认与 Run 受理都经 `usable`／`still_registered` 判断                                                                                                                                                                | RED `red-r1-times-only`（宿主：只改时间后 current 为 `Replaced`；Run 受理以 `Replaced` 拒绝）、`red-r1-platform-times-only`（`born_ns` 被回拨）→ GREEN `green-r1-r2-identity`、`green-platform-identity`：只改时间后，当前项、重启读取与重开（`reused=true`，同一 Workspace）均为同一目录，Run 被受理并完成                                                                                                                                                                                    |
| R2／P2：同一挂载路径换成另一个卷，仍沿用旧 Workspace | 两份 VolumeUUID 不同的 exFAT 镜像先后挂到同一路径，卷根都是 inode=5、born_ns=0；B 的 current 为 `Available`，`open(B)` 得到 `reused=true`                                             | 身份不含卷；设备号是挂载期的瞬态值，先后挂载的卷可能拿到同一个；exFAT／FAT 的对象编号由目录项位置合成 | 平台从卷根读卷 UUID（`getattrlist` `ATTR_VOL_UUID`），并核对三次读取的设备号一致，确认读到的是同一个已挂载的卷。只在 APFS／HFS+ 上给出身份，其他卷返回 `Unidentifiable`，打开时以 `UnidentifiableVolume { file_system }` 拒绝（用户裁定）。迁移 10 新增 `root_volume`／`root_object` | RED `red-r2-volumes`（真实 hdiutil 镜像：两个 APFS 卷根编号同为 2，再把创建时间改到同一时刻，B 显示 `Available`；exFAT 上的目录被打开）、`red-ts-unidentifiable-volume`（提示为 `undefined`）→ GREEN `green-r2-volumes`：B 显示 `Replaced`，重开 B 登记新的 Project／Workspace；重新挂载 A 后 `reused=true`，回到 A 原来的 Workspace；exFAT、FAT 的卷根与子目录都被拒绝，什么都不登记，当前项不变。`green-platform-identity` 用 `df`＋`diskutil` 对照卷 UUID；`green-ts-unidentifiable-volume` |
| R3／P2：写库前目录已不可读，仍登记成功               | 真实 `Workbench::open` 核对完成后、写库前 `chmod 000`（`read_dir` 已是 EACCES，身份不变）：返回 `Opened`／`Available`，新增登记并切换当前项，紧接着 `current()` 为 `PermissionDenied` | 写库前只确认身份，没有重新读取；呈现的空／非空沿用核对时的结果                                        | `save` 在取得核心库后、写入前，按与查询相同的 `usable` 规则确认：仍是登记的那个目录且可读。失败则不写、不切换；成功时呈现这次读到的空／非空。`WorkspaceRoot` 不再携带过期的 `empty`                                                                                                  | RED `red-r3-unreadable-before-save-2`（不可读仍 `Opened`；核对后加入文件仍显示 `empty: true`）→ GREEN `green-r3-unreadable-before-save`（69 项）。沿用 F3 的确定性交错（占住唯一的阻塞线程，核对完成唤醒后、future 恢复前施加变化），移走、替换、不可读三种都回归：不新增 Project／Workspace，不切换原当前项。第一次 RED 运行 `red-r3-unreadable-before-save` 零命中（测试编辑尚未生效），`INCOMPLETE` 原样保留，不算 RED                                                                      |

**目录身份方案（替代 Review-1 的「编号＋创建时间」）。**

- **身份构成。** `DirectoryIdentity { volume, object }`，即卷 UUID（16 字节）加卷内对象编号（`st_ino`），只保存在应用数据区的核心库里；不向项目目录写任何文件，不 `git init`。
- **读取顺序。** `stat` → `statfs`（`f_fsid` 的设备号须与 `stat` 相同）→ 对 `statfs` 给出的卷根调用 `getattrlist`，同时取 `ATTR_CMN_DEVID` 与 `ATTR_VOL_UUID`，设备号须仍相同。设备号只用来确认三次读取落在同一个已挂载的卷上，不进入身份。设备号不一致时报「卷发生了变化」，目录不可用，不当作同一目录。
- **只在两种卷上给出身份。** 给出身份的卷格式只有 `apfs`、`hfs`，依据是格式文档写明的编号分配方式（`checks/volume-facts/`）：
  - APFS：编号取自卷超级块的 `apfs_next_obj_id`，即「下一个将分配给文件系统对象的标识」（Apple File System Reference 2020-06-22）。
  - HFS+：目录编号（CNID）按 `nextCatalogID` 递增分配，32 位用尽回绕后才复用（TN1150）。
  - 其他格式，以及没有卷 UUID 的卷，都是 `Unidentifiable`。
- **本机实测（本轮自有镜像）。** 所有卷都能读到卷 UUID。`touch -t` 在 APFS／HFS+ 上回拨创建时间，所有卷的编号都不变。删除后在同一路径新建：APFS、HFS+、exFAT 都得到新编号；FAT32 的编号（2）与创建时间（1 秒精度）都与原目录相同，旧方案在 FAT 上本来就无法区分。
- **能保证的。** 同一目录改名、在卷内移动、只改时间等元数据、所在卷卸载后重新挂载（设备号可能改变），身份都不变。同一路径上换成新目录（新编号），或同一挂载路径上换成另一个卷（UUID 不同），都显示 `Replaced`、阻止新 Run；重开时登记新的 Project／Workspace，原记录与历史保留。
- **失败方式与剩余风险（未处理）。**
  - 逐字节复制的卷（`dd`、`asr`、复制磁盘镜像）与原卷共享 UUID 和对象编号：挂到同一路径时被认成同一目录。不向目录写标识就无法区分。
  - HFS+ 在 CNID 回绕之后可能复用编号。
  - APFS 文档描述了编号的分配方式，但不像事务号、文档号那样逐字写明「不得复用」；本方案依赖已文档化的分配方式。
  - 三次读取之间若卷被卸载，又有另一个卷以同一设备号挂上（微秒级窗口），无法发现。
  - 原目录移到别处后从新位置打开，会登记为新的 Workspace（重新定位仍属后续）。
  - 身份要读取卷根的属性（`statfs` 给出的挂载点）。卷根不可访问时，目录显示为不可用、打开被拒绝。外接 APFS／HFS+ 卷在 TCC「可移动卷」保护下能否读取卷属性，本轮没有实机验证（票 74 的签名构建矩阵）。
- **只能保守拒绝的情形。** 卷不提供身份时，打开即拒绝；已登记的记录在确认时若遇到这样的卷（例如原 APFS 卷的挂载点上换成了 exFAT 卷），按 `Replaced` 处理。

**旧记录兼容。**

- **版本 7／8 的记录。** 行为不变：没有身份，显示 `Unverified`、阻止新 Run，重开时登记新的 Workspace，原历史经 `list_workspaces` 只读可查。
- **新增兼容影响：版本 9 的记录。** 这些记录保存了编号与创建时间，但没有卷，升级后同样为 `Unverified`。哪怕目录实际未变，重开也会登记新的 Workspace；原有两列原值保留，不按升级时路径上的目录补造卷。版本 9 只存在于本分支 review-1 代码建立的开发数据区，从未发布。
- **待用户决定。** 「v7／v8（现在加上 v9）旧记录重开必建新 Workspace，目前没有接回入口」仍是 AC2 的兼容例外，尚未获用户明确接受。本轮保留这一已披露的行为，不把它写成用户已接受或 AC2 已全部通过，也没有为它扩建重新定位功能。

**迁移 10。** 只用 `ALTER TABLE … ADD COLUMN` 新增 `root_volume BLOB`（为 NULL 或长度 16）和 `root_object INTEGER`（两列同为 NULL 或同时有值），并建唯一索引 `(root_path, root_volume, root_object)`；不重建表。行、rowid（登记顺序）以及 `task`／`run`／`current_workspace` 的引用都不变；迁移 1–9 不改写，不清库。迁移沿用启动器既有的单事务与失败整体回滚。新测试 `upgrading_a_version_9_core_store_keeps_its_records_and_confirms_none_of_them` 用合成的版本 9 库验证：登记顺序、当前项与 task 引用保留，原两列的值不变，新列为 NULL，记录显示 `Unverified`，重开不复用，schema 版本为 10。这项测试在迁移写好之后才补，没有 RED，由手工变异证明有效（见下）。版本 1、2、3、4、7、8 的既有升级测试仍然通过。

**R3 的保证边界。** 最终确认在 `save` 里进行：持有核心库锁之后、执行 SQL 写入之前，确认路径仍解析到它自己、对象身份相同、目录可读（读取第一个条目），打开结果呈现的就是这次读取的结果。确认之后到提交，以及提交之后，目录的变化都由下一次读取反映。文件系统与 SQLite 没有共同事务，这不是文件监听（票 51）。这次读取在持有核心库锁的异步线程上执行。同一目录刚在阻塞线程里核对过；如果恰在这期间 TCC 被重置为「未决定」，这次读取理论上可能停在授权窗上。这一点未验证，记为剩余。

**ub-mode 工具（隔离副本：`70b35333` 工作树的 APFS 克隆，无 `.git`／`target`；`review-2/checks/`）。**

- **crapper**（`crapper-70b35333.txt`）：本轮新增或改动的函数均低于 10。最高是 `workspace::check` 9.6（CC 9；弱身份卷那一支只由 ignored 的镜像用例覆盖，不计入覆盖率），其次 `problemText` 9.0、`open_workspace` 与 `Workbench::open` 8.0、`directory_identity` 与 `still_registered` 7.0，新增的 `statfs`／`same_volume`／`volume_uuid` 不超过 3。
- **dryer**（0.8，含测试文件，`dryer-70b35333.txt`）：唯一候选仍是票 45 时期 `run_manager/tests.rs` 两条调用同一辅助函数的单行测试（行号因本轮插入后移），不属本轮，未处理。
- **mutator**（`--no-coverage --timeout-factor 3`，测试命令不含 ignored 镜像用例）：
  - `workspace.rs` 7/7、`store.rs` 本轮行 2/2、平台 `macos.rs` 本轮行 18/18 KILLED。
  - `workspaceView.ts` 20/23：3 个存活都在首轮 `a69479f1` 的 `workbenchPanel`（`?? ''`／`??` 改 `||`），首轮交付记录已判为等价变异，不属本轮。
- **手工变异**（`checks/manual-mutants/`，驱动 `plans/manual-mutants/manual_mutants.py`，每次运行后从 worktree 还原、`touch` 并逐字节核对）：mutator 没有覆盖身份构成、可靠卷格式名单、迁移 SQL、复用查询与 Run 受理的身份传递，改用手工变异 mr1–mr8，均 `compare` KILLED，且由预期用例杀死：
  - mr1 身份去掉卷：被 APFS 双卷镜像用例杀死。
  - mr2 身份去掉对象编号：被同路径新目录用例杀死。
  - mr3 任何卷格式都当作可靠：被 exFAT／FAT 镜像用例杀死。
  - mr4 身份重新混入创建时间：被只改时间的宿主用例与 Run 用例杀死。
  - mr5 写库前只确认身份：被不可读用例杀死。
  - mr6 迁移 10 按版本 9 的编号补造新列：被版本 9 升级用例杀死。第一次比较声明的诊断写错，结果 `INVALID`，原样保留；`compare-2` 以实际失败的断言（`Replaced` 而非 `Unverified`）重新比较。
  - mr7 重开仍按版本 9 的两列匹配：被版本 9 升级用例杀死。
  - mr8 Run 受理不带登记的身份：被只改时间的 Run 用例杀死。
- **未覆盖的变异。** 删掉「三次读取设备号一致」的核对、删掉「UUID 非零」的核对：这两种情形在测试中无法诚实触发（卷在读取间被换掉；APFS／HFS+ 卷没有 UUID）。mutator 把两处 `==` 改成 `!=` 的变异已被杀死，但「整条核对删掉」的变异会存活。
- **既有统计。** review-1 的 mm8 存活与其他记录、本轮的无效运行都原样保留，未改写旧统计；不沿用票 43 的指标例外。

**检查。** `pnpm check`（`checks/pnpm-check-70b35333`，最终代码 `70b35333`，工作区只有未提交的记录与证据）：PASS。宿主 180（另 3 项 ignored：原有子进程用例 1 项，本轮镜像用例 2 项），平台 1＋7＋11（另 1 项 ignored），协议 3、监督器 6、前端 49、Gateway 24、脚本 36，共 317 项通过。`ff1ca78e` 的 310 项结果中被本轮改动覆盖的路径，已由这次重跑取代。两项镜像用例不在 `pnpm check` 里，由 `green-r2-volumes` 与手工变异的 `volumes-baseline` 单独运行并通过。`a6698771`、`70b35333` 的 pre-commit hook 也都运行了 `pnpm check` 并通过（未另存档）。

**勘误（Review-1 fixes 的以下判断保留原文，按 review-2 反例更正）。**

- 「目录身份方案。身份为文件系统对象编号（`st_ino`）与创建时间……不含设备号……」：创建时间可以修改（R1），身份不含卷（R2）。目录身份不足以区分同一目录与另一目录，由上方新方案取代。
- 同段「限制：exFAT 等创建时间精度较粗的卷上……无法区分」：低估了问题。exFAT 卷根的身份恒为编号 5、创建时间 0，不同卷之间就会冲突；FAT 上删除后新建，编号与创建时间完全相同。这类卷现在打开时就拒绝。
- F3 行「闭合证据」与「保证只到这次确认为止」：那次确认只覆盖对象身份，没有覆盖可读性，所以 F3 没有全部闭合。由 R3 补足，保证边界见上。
- mm8（身份去掉创建时间）SURVIVED 的说明「保留创建时间的依据是 exFAT 探针」：创建时间已不再进入身份。弱身份卷的风险改由拒绝打开处理；mm8 的存活记录原样保留。
- Delivery record「外接卷根（`/Volumes/<名>`）允许登记」：现在只允许 APFS／HFS+ 卷。

**原生面板／TCC。** 本轮没有新的原生 UI 或 TCC 观察，没有重新构建 bundle、重开应用或改动系统权限。新的「无法可靠识别」拒绝提示、`Replaced`／`Unverified` 的新文案，以及写库前的可读性确认，都只有自动测试证据。交付目录的 12 张截图仍只属于 `1d6897fa`。

**整合注意（本轮新增）。**

- 与票 48 整合时新增的共享改动：
  - `store.rs`：迁移 10，`MIGRATIONS` 共 10 条，身份列改为 `root_volume`／`root_object`。
  - `crates/platform`：`Platform::directory_identity(dir, metadata) -> io::Result<Identified>`，新增 `Identified`；`DirectoryIdentity` 改为 `{ volume, object }`。任何实现或测试替身都要相应修改。
  - `crates/protocol`：`NotOpenedReason::UnidentifiableVolume { file_system }`，整合后重新生成 TS。
  - `gateway.rs` 测试替身。
  - `workspace.rs`／`workspace/tests.rs`：新增两项 `#[ignore]` 用例，经 `hdiutil` 建立并挂载磁盘镜像，由 `check:evidence` 显式运行，不在 `pnpm check` 内。
  - `run_manager/tests.rs`、`workspaceView.ts`。
- 若票 48 新增了迁移，整合时须重排编号；断言 schema 版本为 10 的测试要随之更新。

## Review-3 closeout

2026-11-03。用户在独立复审后明确接受旧记录兼容例外，并要求「直接帮我收尾吧」。本轮为记录回写、证据归档与本地提交，起点 `386451bf51392d6c52b0e8239f6ba6a76090a4ab`，最终产品代码仍为 `70b3533336dd2b21c97081b9fd0302945bc0d6e6`。没有新增产品修复或整合票 48。

**独立复审。** 固定范围 `065b043b37c7e63af068e06289a5b0e5f1f55d1c → 386451bf51392d6c52b0e8239f6ba6a76090a4ab`，R1–R3 均闭合，新增产品缺陷与未授权扩围均为 0。Standards 保留 1 项已披露、非阻塞的 P3：迁移 10 的版本 9 升级测试在实现后补写、没有事前 RED；最终 GREEN 与 mr6／mr7 有效，但不追认此前 RED，也不为补造历史而返工。Spec 原先列出 1 项 P2 兼容未决，随后由下述用户决定处理。

**用户明确接受。** 用户于本轮选择「接受 v7／v8／v9 兼容例外，保留当前实现（推荐）」。接受范围为：旧记录缺少卷身份时保留全部历史与引用，显示 `Unverified`、不受理新 Run；重开建立新的 Project／Workspace，目前没有接回旧身份的入口。不按当前路径补造旧卷信息。此为 AC2 的明确兼容例外，不将原规格写成无例外满足；此前 Review-1／Review-2 与独立报告的「待接受」文字保留为历史事实。本决定不等于整票用户验收、其他剩余风险接受、关票、合并或发布授权。

**归档与检查。** [review-3 交付目录](../deliveries/49-open-workspace/review-3/README.md)保存协调汇总、独立 Standards／Spec 报告、候选与差异、两路证据审计、SDK 依据和用户接受记录，共 16 份原始材料；[SOURCE-SHA256.json](../deliveries/49-open-workspace/review-3/SOURCE-SHA256.json)逐项记录源路径、归档路径、大小与 SHA-256，复制前后逐字节一致。原评审报告与失败证据未覆盖、删改或格式化。

最终代码的 `pnpm check` 317 项通过及 2 项显式镜像 GREEN 继续复用；复审已核对 101／49 个输入及原始产物哈希。旧 R3 单独 GREEN 对应较早代码，其相关行为由最终检查覆盖。本轮仅做文档与差异检查，不重跑产品测试、质量工具、镜像或原生桌面流程；代码、依赖与构建配置无变化。文档检查与归档核对结果随本轮提交保存。

**仍保留的边界。** 克隆卷的 UUID／对象号碰撞、HFS+ 编号回绕、APFS 文档承诺限度及读取期间设备号复用风险；文件系统最终读取与 SQLite 无共同事务；外接卷 TCC 属性读取、持锁期间授权窗的响应性仍未实机验证。12 张旧截图仍只属于 `1d6897fa`。本次旧记录兼容接受不覆盖这些限制，也不宣告 AC5 或 P1 验收完成。

**状态与授权。** 本票保持 `State: open`，待整票用户验收；不修改父票 47（SHA-256 `30f281b1bbdc715968c1c439879cf7b6e97aa7ef0daae547941f8da3a758f564`）、票 48 或主工作区。只追加本地记录提交，不推送、不合并、不发布、不写 GitHub；整合仍须保留两张票的并行记录。

## 48／49 integration acceptance preparation

2026-11-03。用户明确要求用 implement 在独立 worktree 完成 48／49 本地整合、验证与本票验收准备；允许本地提交，不推送、不合并主线、不启动票 50，完成后交用户验收。

整合分支 `codex/p1-48-49-integration`，工作区 `/Users/nineofour/.codex/worktrees/durio-p1-48-49-integration/Durio-desktop`，固定来源 `1450807e`（票 48 已接受关闭）与 `6b505dc5`（本票复审／兼容接受记录）。整合代码为 `495c27f0c1381e58febd4f5a1426d4178891d503`；仅 README/SYNC 发生文本冲突，双方历史完整保留。唯一额外源码变化是票 48 启动测试的事务与损坏版本夹具适配，原失败、RED、一次中间失败和最终 GREEN 全部保留，产品逻辑未额外修改。

项目 hook 原始结果 331 项通过，2 项 ignored 镜像另行显式通过；完整检查 receipt 因 git commit 改变 HEAD 仍为 SOURCE_CHANGED，补充审计与独立 Standards／Spec 均核对 98 个输入和原始产物，确认适用于该组合候选。两轴均无新增发现；没有改写原 receipt 或重跑纯记录阶段产品检查。

[整合记录及证据](../integrations/48-49-2026-11-03/README.md)包含构建、独立评审与本轮原生观察；[验收说明](../integrations/48-49-2026-11-03/acceptance/README.md)与[启动入口](../integrations/48-49-2026-11-03/acceptance/启动验收.command)已备好。原生冒烟观察空目录打开、取消、重开复用、根卷拒绝、正常退出与重启；6 张截图／AX 与合成库回读绑定当前 bundle。用户验收数据区与冒烟区独立，模型未配置，未调用模型、读真实应用库或凭证，也未重置 TCC。

本票仍 open。v7／v8／v9 兼容接受沿用；TCC、克隆卷、编号复用、非共同事务及稳定签名边界不因此消除或接受。本轮只准备验收，不替用户完成整票接受；父票 47、票 50 与源工作区不变。

## Closeout record

2026-11-03。用户明确指示：「接受整合候选 f97abc15，按已披露的边界完成票 49 的本地收尾和关闭。允许本地提交，不推送、不合并主线、不启动票 50。」接受绑定完整候选 `f97abc15e5da99888b39c47c2acbd944107b7d06`，产品代码为 `495c27f0c1381e58febd4f5a1426d4178891d503`，分支 `codex/p1-48-49-integration`。本票据此本地 `closed／completed`、`Assignee: none`；[明确接受记录](../integrations/48-49-2026-11-03/closeout/acceptance.json)保存授权范围。

**接受依据。** R1–R3 与先前修复均已闭合；整合候选独立 Standards／Spec 无新增发现。复用原始全量检查 331 passed、98 个输入及原始产物哈希核对、2 项显式镜像 GREEN 与 6 张当前构建原生截图及 AX／合成库回读。完整检查 receipt 的 SOURCE_CHANGED 原判继续保留，Git 提交导致的 HEAD 变化与源码输入适用性由补充及两路独立审计说明，不改写为 PASS。首次 6 项失败、中间 19／1 及最终 GREEN、历史评审与证据缺口均保留。本轮只更新记录和核对文档、差异，不重跑产品检查、镜像、质量工具或桌面流程。

**按边界接受。** v7／v8／v9 旧记录的兼容例外沿用既有明确接受。TCC 可移动卷属性读取、持锁期间授权窗响应性、稳定签名等仍为未验证；克隆卷 UUID／对象号碰撞、HFS+ 编号回绕、APFS 文档承诺限度及文件系统与 SQLite 非共同事务等限制仍按前文保留。原生冒烟不是用户操作的替代记录，本次完成依据是用户现在明确接受已披露边界下的本票交付；不把未验证项或历史流程偏差写成通过，不宣告票 74、P1 阶段或整个 macOS V1 通过。

**状态与后续。** 关闭只发生在本地整合分支；`GitHub: none`、`GitHub last known: not-created`、`Sync: pending` 不变。票 48 的既有接受与关闭不改；父票 47、票 50、两个来源工作区、产品代码、验收构建和原始证据不变。不推送、不合并主线、不启动票 50或其他后续票。远端恢复且获同步授权后发布完整历史与本次接受，再以 completed 关闭并回读。

## Comments

- 2026-11-03：用户确认 29 张纵向切片后，本票作为 47 的子票在本地发布；标题、范围与直接依赖沿用已确认方案。未认领、未实施、未提交、未推送或写 GitHub，父票 47 保持不变。
- 2026-11-03：Claude Code 本地会话认领并在独立 worktree 实施（分支 `codex/p1-49-open-workspace`，起点 `4baa8241`），实现与验证本地提交（最终代码候选 `1d6897fa`），系统面板与 TCC 由用户配合实机确认；交回独立复审与用户验收，未关闭本票，父票 47 未改，未推送、未合并、未写 GitHub。
- 2026-11-03：独立复审（候选 `edae5e18`）提出 F1–F3（P2）与 F4（P3）。同一会话按授权在原 worktree 修复并本地提交（`0d615c0d`、`882fde21`、`942dc938`、`4417b07c`、`84d2288e`、`ff1ca78e` 及记录提交，最终代码候选 `ff1ca78e`），详见 Review-1 fixes；交回复审，本票保持 open，父票 47 未改，未推送、未合并、未写 GitHub。
- 2026-11-03：review-2（候选 `065b043b`，代码 `ff1ca78e`）提出 R1–R3（P2）。同一会话按授权在原 worktree 修复并本地提交（`2b5dbcb4`、`a6698771`、`70b35333` 及记录提交，最终代码候选 `70b35333`）。用户裁定：不提供持久对象编号的卷（exFAT、FAT 等）上的目录在打开时拒绝。旧记录（v7／v8，以及新增的 v9）重开必建新 Workspace 的 AC2 兼容例外仍待用户接受。详见 Review-2 fixes；交回复审，本票保持 open，父票 47 未改，未推送、未合并、未写 GitHub。
- 2026-11-03：review-3 独立复审确认 R1–R3 闭合，无新增产品缺陷；用户明确接受 v7／v8／v9 的 AC2 兼容例外并要求直接收尾。已归档原始评审与接受记录、回写本票和索引；Standards 的非阻塞 P3 保留，产品代码仍为 `70b35333`，本票保持 open，待整票用户验收。
- 2026-11-03：按明确授权在独立 worktree 整合票 48／49，代码候选 `495c27f0`；完成检查、独立双轴复审与验收入口准备，交用户验收。本票保持 open，未推送、未合并主线、未启动票 50。
- 2026-11-03：用户明确接受 `f97abc15`（产品 `495c27f0`），按已披露边界完成本票本地收尾；设为 closed/completed、清除认领。仅记录提交，未推送、未合并主线、未启动票 50。
