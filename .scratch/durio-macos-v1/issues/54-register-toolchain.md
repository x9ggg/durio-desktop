# 54：登记项目工具链

ID: 54
Type: task
Status: ready-for-agent
State: closed
Resolution: completed（工具链边界补测整合后再次本地关闭）
Assignee: none
Blocked by: 48, 49
Parent: 47
Stage: P1
GitHub: none
GitHub last known: not-created
Sync: pending（同步既有关闭、重开和再次关闭记录）
Updated: 2026-11-06（修正口径重开后再次关闭）
Implementation commits: be9c1279, 5f823f3a, fda4e8d0, 81edd161；记录 3ad5c9fa；合并树检查记录 35a005ae（集成分支 codex/p1-remaining 快进至此）；重开补覆盖 e9ddcdf9

父规格：[47：P1 创建并运行](47-p1-create-and-run.md)。沿用其已确认范围、领域契约、验证规则与授权边界；编号为本地编号。

**What to build:** 发现、确认、保存并核对 Node／包管理器；缺失时给出明确诊断，不自动代装。

**Blocked by:** [48：升级数据前自动快照](48-upgrade-snapshot.md)、[49：打开目录进入工作台](49-open-workspace.md)。

## Acceptance criteria

- [ ] 用户可查看一次性发现的项目工具链候选，明确确认后登记 Node／包管理器及所需资源；选择持久化，并显示其用途、身份和核对状态。
- [ ] 启动或使用前核对所选路径与资源身份，缺失、变化或不可用明确提示；旧可用状态不掩盖当前工具缺失。
- [ ] 随包 Gateway Node 与项目工具链分开，不自动将随包运行时当作用户项目 Node；缺工具提供安装指引，durio 不代装。
- [ ] 为后续受限执行提供明确的只读执行资源与环境依据，沿用已定 CLT、包管理器锁目录及平台服务例外，不扩大到整个 HOME 或临时目录。
- [ ] 验证发现、确认、重开后读取、路径变化和缺工具诊断；尚未执行的功能核对不显示成已成功运行。

## Scope and verification

先交付工具链登记与诊断；真正项目命令的环境构造和 Seatbelt 执行由 55 接入。

验证沿用[父规格的 Testing Decisions](47-p1-create-and-run.md#testing-decisions)与[18 行验收映射](47-p1-create-and-run.md#18-行验收映射)；本票通过只证明本切片，不自动宣告整个 P1 通过。领域依据：[票 21](21-macos-deployment.md)、[票 25](25-isolation-route.md)、[票 8](08-security-boundaries.md)。以现行决议为准，原型与旧记录不覆盖父规格的收口顺序。

## Delivery record（2026-11-03，本地提交、未推送；待协调者整合核对）

实施者：Claude Code implementer 子 agent，worktree `/Users/nineofour/.codex/worktrees/durio-p1-t54/Durio-desktop`，分支 `codex/p1-54-register-toolchain`，基线 `8b875156`。测试只用合成主目录、合成 Homebrew／nvm／官方安装目录、假登录 shell 与临时应用数据区；原生观察用隔离 HOME 的数据区。未安装、替换或运行用户的工具链，未读凭证／Keychain，未调用模型，未推送或写 GitHub；父票 47 未改。交付材料：[deliveries/54-register-toolchain](../deliveries/54-register-toolchain/README.md)。

**提交：** `be9c1279`（平台接缝＋宿主工具链＋迁移＋命令＋协议）、`5f823f3a`（工具链面板）、`fda4e8d0`（dryer／crapper 修正，删去不可达的 `ResourceMissing`）、`81edd161`（补杀变异、hang 用例时限）。

### 实现

| 部分                   | 内容                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                               |
| ---------------------- | -------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| 平台接缝               | `login_shell()`、`user_id()`：取账户记录（`getpwuid_r`），不受 `SHELL`／`HOME` 影响；与 `user_home` 共用 `account_field`                                                                                                                                                                                                                                                                                                                                                                                                                           |
| 发现（`toolchain.rs`） | 登录 shell `-l -c` 报告 PATH（清空环境，只给 HOME／SHELL／系统 PATH；10 s 到期整组终止；rc 输出前缀行用标记过滤），加已知安装根 Homebrew `/opt/homebrew`、nvm、fnm（两处）、volta、mise、asdf。逐个 `node`／`npm`／`pnpm` 解析链接、要求可执行普通文件、取实际文件身份（卷 UUID＋对象编号＋大小＋修改时间 ns）；只读资源为安装根（已知根，或最近 `bin` 的上一级）及不在其中的命令目录。随包 Node 安装目录内的一律 `BundledRuntime`；资源是根目录、主目录或其上级、临时目录或其上级、与应用数据区／凭证库互相包含时 `BroadResource`。不运行任何工具 |
| 登记                   | `register`：须恰好一个 Node、至少一个 npm／pnpm、每种至多一个；按此刻重新读取，与界面交回的候选完全一致才在一个事务里整体替换登记，否则 `Changed`／`Unusable`；写库失败 `Store`，原登记不变                                                                                                                                                                                                                                                                                                                                                        |
| 核对                   | `view` 每次按现状核对：`Missing`／`Unreadable`／`NotExecutable`／`Moved{now_at}`／`Replaced`／`Modified`／`ResourceReplaced`；核心库不存「核对通过」。只核对路径与身份，界面写「与登记一致 · 尚未在受限环境中运行」                                                                                                                                                                                                                                                                                                                                |
| 受限执行依据           | `ToolchainView.execution: Option<ExecutionBasis>`，仅在已登记且全部一致时给出：`path`（登记工具命令目录→CLT `usr/bin`→`/usr/bin:/bin:/usr/sbin:/sbin`）、`readOnly`（登记资源＋CLT 根）、`writable`（登记 pnpm 时 `/private/tmp/pnpm-store-operation-locks-<uid>`）、`machServices`（`com.apple.trustd.agent`、`com.apple.FSEvents`）、`env`（有 SDK 时 `SDKROOT`，及执行侧替代 home 下的 `COREPACK_HOME`）。不构造 profile、不改现有监督器环境                                                                                                    |
| 核心库                 | 新增 **1 条迁移**（`-- 票 54：…`，在 `MIGRATIONS` 末尾）：`toolchain_tool`（每种至多一行）与 `toolchain_resource`（外键级联）；旧库升级后为空。原 `upgrading_a_version_9_…` 用例里写死的 `10` 改为 `MIGRATIONS.len()`                                                                                                                                                                                                                                                                                                                              |
| 宿主与命令             | `Host.toolchain`（随包 Node 取自 Gateway 的 `program`，替代 home 取自 `supervisor::substitute_home`）；Tauri 命令 `toolchain_status`、`discover_toolchain`、`register_toolchain`                                                                                                                                                                                                                                                                                                                                                                   |
| 界面                   | 「项目工具链」面板（Gateway 与工作台之间）：汇总、各工具用途／检查结果／命令、实际文件、来源、只读目录、身份、登记时间；CLT 状态；受限执行依据；发现结果（登录 shell 探测、候选勾选每种一个、不能登记的原因、缺失种类的安装指引）；回到窗口重新核对。规则在 `toolchainView.ts`，组件只渲染                                                                                                                                                                                                                                                         |

### 验收逐项

| 验收条目                                                                                      | 结论                                        | 证据                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                           |
| --------------------------------------------------------------------------------------------- | ------------------------------------------- | -------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| 1 查看一次性发现的候选，明确确认后登记 Node／包管理器及资源；持久化；显示用途、身份、核对状态 | 已证明                                      | `discovery_lists_tools_on_the_login_path_and_in_known_install_roots_with_their_real_files`、`a_command_reached_through_a_linked_directory_is_listed_once_at_its_real_directory`、`a_confirmed_selection_is_saved_with_its_identity_and_reads_back_after_a_restart`、`confirming_again_replaces_the_whole_registration`、`a_selection_without_node_or_a_package_manager_or_with_two_of_a_kind_is_refused`、`a_candidate_that_changed_or_vanished_after_discovery_is_refused_and_nothing_changes`、`a_failed_save_keeps_the_previous_registration`；前端 `only one tool of each kind…`、`an incomplete selection…`、`a confirmed selection is sent as discovered…`、`a refused confirmation…`；截图 54-02～54-05 |
| 2 启动或使用前核对路径与资源身份；缺失／变化／不可用明确提示；旧可用状态不掩盖当前缺失        | 已证明（使用前的调用方由票 55 接入）        | `a_registered_tool_that_disappears_shows_missing_although_it_matched_before`、`a_registered_tool_that_can_no_longer_be_read_is_reported_with_the_error`、`a_registered_command_that_now_leads_to_another_file_shows_where`、`a_tool_replaced_at_the_same_path_or_changed_in_place_is_reported`、`a_registered_install_directory_that_was_replaced_is_reported`、`there_is_no_execution_basis_while_nothing_is_registered_or_a_tool_no_longer_matches`；前端 `the summary follows only this readback…`；截图 54-06（启动时读取即核对）                                                                                                                                                                          |
| 3 随包 Node 与项目工具链分开；缺工具给安装指引，不代装                                        | 已证明                                      | `the_bundled_node_and_its_npm_are_never_offered_as_the_project_toolchain`、`kinds_without_a_candidate_are_missing_and_nothing_is_installed`（发现前后合成目录字节不变、无登记）、`the_system_locations_guard_…`；前端 `a missing tool comes with install guidance…`；截图 54-01／54-02（随包 Node 不在候选）                                                                                                                                                                                                                                                                                                                                                                                                   |
| 4 只读执行资源与环境依据；沿用 CLT、pnpm 锁目录、平台服务例外；不扩大到整个 HOME 或临时目录   | 已证明（依据层；profile 与环境构造属票 55） | `the_execution_basis_holds_only_the_registered_resources_command_line_tools_and_the_pnpm_lock`、`without_pnpm_or_command_line_tools_the_basis_grants_neither`、`a_tool_that_would_need_the_whole_home_or_a_temporary_root_is_not_offered`、`command_line_tools_are_reported_present_or_missing`；截图 54-04                                                                                                                                                                                                                                                                                                                                                                                                    |
| 5 验证发现、确认、重开后读取、路径变化、缺工具诊断；未执行的功能核对不显示为已成功运行        | 已证明                                      | 上列用例；登录 shell `the_login_shell_is_asked_for_its_path_as_a_login_shell_without_the_host_environment`、`a_login_shell_that_hangs_is_cut_off_with_its_children_and_known_roots_are_still_searched`、`a_login_shell_that_cannot_start_or_reports_no_path_is_a_diagnosed_failure`；前端 `a registered tool that matches is described by its path and identity, never as having run`；迁移 `store::tests::upgrading_a_store_from_before_the_toolchain_keeps_its_records_and_registers_nothing`；原生 54-01～54-06                                                                                                                                                                                             |

### RED→GREEN、检查与指标

- 平台 3 项 RED（`checks/red-platform-account`，桩返回 `/bin/sh`／0）→ `green-platform-account`。
- 宿主 22 项 RED（`checks/red-toolchain`，四个公开方法为桩）→ `green-toolchain`（30 项）。**偏差**：实现先于 RED 写成，RED 时以同签名桩替换后运行、再还原；其中 12 项在「发现返回空」这一前置步失败，它们自身对登记／核对／依据的断言未单独取得 RED，由后续 mutator 覆盖。RED 计划里的 `the_execution_basis_is_refused_…` 后改名为 `there_is_no_execution_basis_…`（API 由 `execution_basis()` 收为 `view().execution`）。
- 前端：`red-ts` 首次有 6 项是测试替身 TypeError（无效，保留）；`red-ts-2` 15 项断言失败 → `green-ts`。之后新增的 3 项（`candidateFacts`、CLT 文本、发现前选择）和 Rust 的 unreadable、身份 mtime、缺 pnpm 断言是补覆盖／杀变异，未另取 RED。
- `pnpm check`：每个代码提交的 pre-commit 均 PASS（`checks/pre-commit-backend.txt`、`-ui`、`-refactor`、`-mutants`）；`pre-commit-refactor-invalid-no-cargo-env.txt` 为未载入 cargo 环境的无效运行。最终代码提交 `81edd161` 的 hook 即最终一次 `pnpm check`。
- crapper：Rust 新增函数全部 < 10（`tool_row` 11 → 拆分后 9；`checks/crapper-rust-dryer-fix.txt`，首跑因副本缺 Gateway 依赖读成 0% 覆盖，保留为无效）；TS 全部 < 10（`problemText` 11 → 8，`checks/crapper-ts.txt`）。未覆盖：`identify` 的 `UnidentifiableVolume` 分支（需非 APFS／HFS 卷）、`probe_login_path` 读输出失败分支。
- dryer ≥ 0.8：本票文件的 4 组（账户字段读取、测试结果提取、两个通知三元式）已消除（`dryer-5f823f3a.txt` → `dryer-81edd161.txt`）。
- mutator：`toolchain.rs` 全部位点 KILLED；`store/toolchain.rs` 余 112 行 `parse(0→1)` 等价（只改报错列号，kind 有 CHECK）；TS 余 167 行 `?? → ||` 等价；平台余 210 行缓冲区初值等价（沿用票 49 代码）。首轮存活与无效运行均保留（`mutator-*.txt`）。

### 并行与集成提示

- 迁移：1 条，追加于票 49 之后；合入时随集成分支末尾顺延，测试未写死序号。
- 协议（`crates/protocol/src/app.rs`、`lib.rs` 的 `typescript()` 列表、`packages/protocol/src/index.ts`）新增：`ToolKind`、`ToolSource`、`ToolCandidate`、`ToolResource`、`ToolchainDiscovery`、`LoginPathProbe`、`UnusableTool`、`ToolProblem`、`ToolchainView`、`ExecutionBasis`、`RegisteredTool`、`ToolCheck`、`CommandLineTools`、`RegisterToolchain`、`NotRegisteredReason`；未改已有类型。
- 平台 trait 新增两个方法（`gateway.rs` 测试替身已补）；`supervisor.rs` 新增 `substitute_home` 并在 `execution_env` 使用（行为不变）；`host.rs`、`main.rs`、`App.tsx` 有小处接线，与 50／53 可能有文本冲突。
- 给票 55：`Toolchain::view()?.execution` 为 `None` 时不执行，原因在各 `tools[i].check`；`Some(basis)` 即 PATH／只读／可写字面路径／mach 例外／附加环境。

### 未覆盖、人工缺口与继续条件

- 原生观察为 debug（ad-hoc）构建直接运行，不代表 Tier A 签名构建；54-06 的“变化”是改隔离核心库模拟，真实文件变化由自动测试覆盖。
- 实际在 Seatbelt 内运行登记的 Node／pnpm（功能核对）、按当前工具版本验证 trustd／FSEvents 例外与 pnpm 锁目录，以及 Run 启动时因工具链不可用而拒绝，都属票 55。
- 启动诊断面板未新增「⑤ 工具链核对」步骤（核对在工具链面板读取时进行），未改 `StartupReport`；降级模式拒绝新 Run 未接入（P0 Run 仍走系统 PATH）。是否需要由协调者判断。
- 未覆盖分支见上「crapper」。无待授权项。

## Closeout record（2026-11-03，本地关闭）

- 整合：集成分支 `codex/p1-remaining` 由 `8b875156` 快进至 `35a005ae`（无冲突、无合并提交）；合并树（tree `6c0ea0a0`）`pnpm check` exit 0，见 `deliveries/54-register-toolchain/checks/merge-1/pnpm-check.txt`。
- 协调者核对：五项验收均有上表所列测试与原生观察证据，证据路径逐一存在；不存在本票未决的必需条件。
- 交接而非缺口：工具链不可用时拒绝新 Run、Seatbelt 内功能核对与平台服务例外实测 → [票 55](55-authorized-seatbelt-command.md)；启动诊断「工具链核对」步骤 → [票 74](74-tier-a-development-build.md) 的五步启动。已在两票 Comments 登记。
- 保留：TDD 顺序偏差（实现先于 RED、以桩取 RED，12 项未单独取得 RED）、无效运行、等价变异与未覆盖分支按上文原样保留，不追认合规。原生观察为 ad-hoc debug 构建，不代表 Tier A。
- 本次关闭不改父票 47，不代表 P1 阶段或 18 行验收通过；未推送、未写 GitHub。

## Comments

- 2026-11-03：用户确认 29 张纵向切片后，本票作为 47 的子票在本地发布；标题、范围与直接依赖沿用已确认方案。未认领、未实施、未提交、未推送或写 GitHub，父票 47 保持不变。
- 2026-11-03：P1 剩余票 50–76 授权下认领实施；集成分支 `codex/p1-remaining`（基线 `d8b8edea`），本票分支 `codex/p1-54-register-toolchain`。未推送、未写 GitHub，父票 47 不改。
- 2026-11-03：实施完成，代码提交 `be9c1279`..`81edd161`，记录与证据见上 Delivery record；State 保持 open，待协调者整合核对。
- 2026-11-03：协调者整合核对通过，本地 closed／completed，清除认领；见 Closeout record。
- 2026-11-03（协调者，重新打开）：票 55 与协调者扫描发现，本票 crapper TS 仅以 `toolchainView.test.ts` 覆盖测量 `toolchainView.ts`，未纳入组件；按全部前端测试的 c8 覆盖，`ToolchainPanel` CC 7／0% → CRAP 56、`Discovery` CC 3／0% → CRAP 12（`deliveries/p1-coordinator/metrics-sweep-1/crapper-ts.txt`）。Delivery record 中「TS 全部 < 10」与 Closeout record 的核对结论因此不成立。原关闭与证据历史保留；修复后重新核对再关闭。功能验收结论不受影响。
- 2026-11-03（CRAP 修复，分支 `codex/p1-fix-panel-crap`，基线 `f5f9bd17`）：提交 `f5f7d68b`。按全部前端测试的 c8 覆盖、组件纳入测量：`ToolchainPanel` CC 7／0% → 56 降为 CC 2 → 6，`Discovery` CC 3 → 12 降为 CC 2 → 6；判断移入 `toolchainView.toolchainPanel`／`discoveryView`（新增 2 个视图测试）与共用的 `workspaceView.noticeView`，不能登记列表移入 `Unusable`。改动文件全部函数 CRAP ≤ 9；dryer 前后一致；mutator 新增行仅余 `?? → ||` 等价变异，手工 18 个变异全部杀死（首轮 `selection` 透传存活，已补断言）。可见行为、文案与协议不变；原生冒烟截图 `pc-02`～`pc-04`。pre-commit `pnpm check` PASS。证据见 [deliveries/p1-fix-panel-crap](../deliveries/p1-fix-panel-crap/README.md)。State 保持 open，待协调者重新核对。
- 2026-11-03（协调者，再次关闭）：指标修复分支 `codex/p1-fix-panel-crap`（`f5f7d68b`）经合并 `a9e7a76a` 进入集成分支（`acd6ad9c`，合并树 `pnpm check` PASS）；协调者按同一口径复扫（`deliveries/p1-coordinator/metrics-sweep-2/crapper-ts.txt`）：`ToolchainPanel` 6、`Discovery` 6，本票全部函数 < 10。原关闭、重新打开与修复记录均保留；本票再次 closed／completed。

- 2026-11-06：候选 `1d17fb81` 的 toolchain 批次在 155 个实际匹配用例的基线上，将 `toolchain.rs:167` 的两个 starts_with 条件从 OR 改为 AND 后仍全过。这会使只在一个方向包含控制路径的候选安装目录不能被该门控拒绝，原位置应同时拒绝包含控制区及位于控制区内部的授权。当前观察是覆盖缺口；尚未观察未变异产品实际放行。原始结果见独立 sweep 的 `mutator-sweep-1/summary/resume-4/toolchain-progress-1.json` 与该项 JSONL 原始输出；等完整批次一并复核。 原交付与 Closeout 保留。补测通过且整合核对后再关闭。

- 2026-11-06：按已冻结的工具链复核认领修复。`27029387` 的完整 30 位点中有两个存活：控制路径包含检查、子进程 drop 时的收束。见[对应结论](../deliveries/p1-coordinator/mutator-sweep-1/summary/resume-4/README.md)。平台位点另行分清信号失败和有效断言。

## Reopen repair record（2026-11-06，补覆盖，保持 open）

修复分支 `codex/p1-fix-54-sweep`，基线 `a9cc4c5a`，代码提交 `e9ddcdf9`；只补 Toolchain 合成行为测试及证据，三份冻结生产文件与产品候选 `1d17fb81` 逐字一致。详细来源、可复现脚本、首次变异失败及余项见[本轮报告](../deliveries/54-register-toolchain/sweep-repair/report.md)。

| 验收项                                     | 本轮结论与证据                                                                                                                                                                       |
| ------------------------------------------ | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------ |
| 1 查看、明确确认、保存、持久化及身份展示   | 沿用原交付；本轮正常 Homebrew 登记作阳性对照，拒绝越界确认后旧登记不变，见 `installation_resources_inside_or_containing_control_data_are_refused` 与 `sweep-repair/checks/coverage/` |
| 2 使用前核对与缺失／变化诊断               | 沿用原交付；新用例证明确认时重新读取控制资源边界并拒绝，未修改产品核对实现；最终 26 个 Toolchain 合成用例通过                                                                        |
| 3 随包与项目工具链分离、安装指引           | 沿用原交付；生产代码无变化，相关既有用例在 26 项范围及最终 hook 均通过                                                                                                               |
| 4 只读资源及控制区边界                     | 新增覆盖合成应用数据、Keychains 的祖先与后代安装根；167 OR→AND 的 canonical 比较 KILLED，见 `sweep-repair/checks/control-comparison.json`                                            |
| 5 发现、确认、重开、变化、缺失与未执行说明 | 沿用原交付；新增真实 discover future 中止时的单个登录 shell 退出观察，419 `kill_on_drop(false)` 的 canonical 比较 KILLED，见 `sweep-repair/checks/cancel-comparison.json`            |

最终 mutator 为单 worker、60×、本树独占绝对热 target，显式排除危险 fork 风暴用例；26 项基线 PASS，两变异各由预期用例断言失败，无超时／信号／监督器 TERM／BLOCKED。手工比较后简化测试观察 helper，最终 mutator 与 LLVM 覆盖均在最终输入重验。crapper：本轮新增／改动函数为 1／3／5／2，所属生产文件最大 9；dryer ≥0.8 无重复。最终代码提交 `e9ddcdf9` 的 pre-commit 完整 `pnpm check` PASS，原始输出为 `deliveries/54-register-toolchain/sweep-repair/checks/pre-commit-code.txt`。

合并冻结证据后的 44 点分类：41 个实际测试失败、2 个既有等价（存储报错列号、账户缓冲初值）、1 个平台空指针过滤变异 **INVALID（SIGSEGV）**。不把 INVALID 计为 KILLED，也未重跑崩溃变异或故意以无效 C 指针调用宿主。既有有效 K 抽样没有重复。

限制：419 只证明单个 shell 在 future 丢弃时的退出保护；未新增产品取消入口，未声称任意后代组取消已收束，提前 I/O 错误仍未单独注入。无产品行为变更，不新造实现前 RED，原票历史 TDD 偏差保留。无新增迁移、协议或共享接口；未读真实 Keychain、调用真实模型、使用默认数据、签名或改 TCC。本树 mutator 后及最终 PPID 1/cwd 核对无遗留；hook 一度出现的既有 platform `sleep 60` 夹具已自然退出，未发清理信号、未动 `durio-probe.sh`。State 保持 open，Assignee 保留，交协调者整合核对；无新的待授权项。

## Integration verification（2026-11-06，保持 open）

Merger 在票树将集成输入 `0739be73e6ad2529ddca60a852e1d3b84aa316ff` 合入票输入 `250f1f2c3e902bb5571221b602f7dbabfba5df35`，无冲突；合并提交 `c37eb8bc1893f4889cc99cedd4a23e051c408c2a`，正常 pre-commit 完整 `pnpm check` exit 0。新增迁移 0、协议变化 0；主题总览／SYNC 与他票原文保留集成版本。

本轮定向平台 6 项、Toolchain 合成范围 26 项、宿主监督器启动自检 1 项全部通过。59 的进程查询变化已经合并；账户 `account_field/account_path` 与缓冲代码、Toolchain 两份生产文件仍与冻结输入逐字一致。两个存活的 canonical 重比较仍为 KILLED，最终 mutator raw 哈希核对一致。44 点仍按 **41 个实际测试失败、2 个等价、1 个 SIGSEGV INVALID** 记录，未重跑全套变异或崩溃变异。首轮误用 desktop `--lib` 的 COMPILE_ERROR 原样保留，修正入口后另建通过证据。完整接口适用性、原始 hook、进程快照及限制见[本轮合并记录](../deliveries/54-register-toolchain/checks/merge-20261106-sweep/README.md)。

State 保持 open，原 Assignee 与范围限制不变，交协调者验收；本轮未动真实默认数据、Keychain、模型、签名、TCC 或 durio-probe.sh，未发孤儿清理信号，未推送或合入主线。

## Closeout record（2026-11-06，工具链修正口径复核后再次关闭）

补测 `e9ddcdf9` 和交付 `250f1f2c` 经合并 `c37eb8bc` 整合到 `bbcedd68`。生产代码未改；新增公开发现／登记入口的控制目录祖先与后代拒绝用例，以及取消发现时单个已知登录 shell 退出的用例。[修复报告](../deliveries/54-register-toolchain/sweep-repair/report.md)。

- 44 个位点逐项分类为 41 个实际断言失败、2 个有依据的等价变异、1 个 SIGSEGV INVALID；原始无效结果保留。两个本轮修复的存活均由对应断言杀死。提前 I/O 错误未单独注入，单 shell 观察不外推整组取消。
- 合并后平台 macOS／账户 6 项、Toolchain 26 项和宿主自检 1 项均通过，实际合并 hook 的完整 `pnpm check` 通过。针对 59 更新的平台接口核对了账户／缓冲和 Toolchain 输入的适用性。首轮定向命令误加 `--lib` 的编译错误保留。沿用既有原生观察。[合并核对](../deliveries/54-register-toolchain/checks/merge-20261106-sweep/README.md)。
