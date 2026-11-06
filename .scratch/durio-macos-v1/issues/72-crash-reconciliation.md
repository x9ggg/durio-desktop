# 72：崩溃后核对活动并明确恢复

ID: 72
Type: task
Status: ready-for-agent
State: closed
Resolution: completed
Assignee: none
Blocked by: 66, 71
Parent: 47
Stage: P1
GitHub: none
GitHub last known: not-created
Sync: pending（同步72／72-A实现、独立整合与本地关闭；远端未写入）
Updated: 2026-11-06（前置、原六条验收及72-A独立核对通过，本地关闭）
Implementation commits: bc170bf2, 133309bc；原实施记录 f8ecb20c；续做纯文档／证据 e6d48b95；重复重启修复与既有合并 b6386e56

父规格：[47：P1 创建并运行](47-p1-create-and-run.md)。沿用其已确认范围、领域契约、验证规则与授权边界；编号为本地编号。

**What to build:** 核对已接受操作、进程、授权和未知效果；先落实停止意图，重建须用户明确继续，不自动重放副作用。

**Blocked by:** [66：将服务接管为 Background Job](66-background-job-handoff.md)、[71：重开后查询历史与完整 Trace](71-history-and-trace.md)。

## Acceptance criteria

- [ ] Gateway 崩溃或断开时阻止新调度并收束可控活动，按既定退避规则重启控制服务；连接恢复不等于原执行已经恢复。
- [ ] 应用／Provider 重启先恢复持久记录，再核对 Accepted 操作、实际进程、文件版本、授权、审批及未知副作用，缺段与无法核实的事实保持未决。
- [ ] 已记录的停止、撤销与停用意图优先落实，旧审批失效，旧快照不能复活已撤权访问。
- [ ] 只有能够核实同一活执行时才重连；需要重建则由用户明确继续并创建新 Run，不自动重放工具、恢复旧批准或启动服务器。
- [ ] Background Job 与普通 Run 分别核对身份、占用和监督状态，PID 复用／孤儿／身份不明不会被误接管或误杀。
- [ ] 自动＋实际强杀／重启验证已提交记录保留、未知效果展示、旧批准失效与明确恢复；产品进程崩溃证据不夸大为断电一致性。

## Scope and verification

只落实 P1 进程与执行恢复，不扩展跨主机、远程或完整备份产品。

验证沿用[父规格的 Testing Decisions](47-p1-create-and-run.md#testing-decisions)与[18 行验收映射](47-p1-create-and-run.md#18-行验收映射)；本票通过只证明本切片，不自动宣告整个 P1 通过。领域依据：[票 10](10-execution-lifecycle.md)、[票 19](19-storage.md)、[票 21](21-macos-deployment.md)、[票 8](08-security-boundaries.md)、[票 7](07-agent-gateway.md)。以现行决议为准，原型与旧记录不覆盖父规格的收口顺序。

## Comments

- 2026-11-03：用户确认 29 张纵向切片后，本票作为 47 的子票在本地发布；标题、范围与直接依赖沿用已确认方案。未认领、未实施、未提交、未推送或写 GitHub，父票 47 保持不变。
- 2026-11-03：票 56 交接（协调者登记）：当前一个 Gateway 只有一条控制连接，进程级断线重连未实现；宿主事件循环 `select!` 可能先处理断开、后处理同一连接上已收到的帧（这些事件只记录不生效），建议断开时先排空帧通道；强杀后未结束的 Run／ToolCall 在核心库仍为 `running`，重启核对由本票承接。
- 2026-11-04：票 58 交接（协调者登记）：继续核对不通过时宿主答复 `needsRebuild`，不建新 Run、不交出结果；以新 Run 重建的入口由本票承接。宿主崩溃时未结束的暂停在重启后由 `a_pause_left_open_when_the_app_last_stopped…` 核对，但 Run 仍显示「运行中」，属本票重启核对。
- 2026-11-04：票 59 交接（协调者登记）：监督器丢失前没收到 `Started` 的命令身份不明，当前永久保持 Workspace 占用，须由本票在重启后核对。
- 2026-11-04：票 64 交接（协调者登记）：宿主重启后终端实例记为丢失（实例丢失原因为「应用退出，终端实例的执行监督器已关闭」），其进程实际存活与否须由本票重启核对，不得自动重启终端进程。
- 2026-11-06：票 65／66／71 交接（协调者登记）：65——应用退出时 Run 的一次性 bash 命令存活 5 s 以上（`close_supervisors` 只关不等，退出协调属 73，重启后核对属本票）；Run 的服务实例 `terminal_instance.run_id`。66——Background Job（`background_job` 表，迁移第 30 条）持有作业授权与写入归属，作业依赖的 keep 批准只在内存、作业表未记批准 id，重启后作业实例记为丢失；作业重启沿用作业授权未实施。71——启动时遗留 `inFlight` Attempt 已记为未记录（`attempt.abandoned_at`，迁移第 32 条），重开后 Run 仍显示「运行中」由本票核对。
- 2026-11-06：前置已关闭，认领实施；本票分支 `codex/p1-72-crash-reconciliation`。未推送、未写 GitHub。

- 2026-11-06：独立整合复核连续发现并隔离了两类已确认缺陷。重复重开丢失实际写锁已在票树修复，Gateway的非回收等待已适配；最终merger又以真实Host/Review复现 Pending Job仍持锁但旧结果可展示并接受，首RED为 `checks/final-merge-20261106-1/prior-result-review-red`。新修复在票树 `5ef5c92b` 继续，必须保留历史结果并对当前接受/恢复门控使用持久未决事实。候选未FF，72和73仍开放／阻塞，用户A/B决议不受本缺陷处理替代。

## 实施记录（2026-11-06，implementer）

分支 `codex/p1-72-crash-reconciliation`，基线 `056f99be`。交付目录 `deliveries/72-crash-reconciliation/`（下称 D），检查记录在 `D/checks/`，计划在 `D/plans/`。

### 做了什么

- **Gateway 崩溃重启（`gateway.rs`）**：曾连上的 Gateway 断开或被杀后按票 21 退避 1、2、4、8 s 以新实例重启，5 分钟内第 6 次崩溃停止重启并降级为 `Failed { RestartsExhausted }`；首次启动没连上不在这里重试（启动诊断属票 74）。等待期间发布新状态 `Restarting { detail, attempt, delayMs }`，期间宿主拒绝新 Run（`route` 只认 Connected）；发给旧实例而未写出的帧丢弃；断开原因写成实际退出状态。界面（`gatewayView.ts`）说明「断开时执行中的 Run 已结束，重启后不会恢复」。
- **断开前的帧先生效（票 56 交接）**：事件循环看到非 Connected 状态时先排空帧通道再处理断开；写给 Gateway 失败后把连接里余下的帧读完（`read_rest`）。
- **重启核对，统一在一处**：`RunManager::start` 先调 `CoreStore::reconcile_last_run`（`store/recovery.rs`，一个事务），再做原有的审批过时（57）、Attempt 记为未记录（71）、暂停结束（58）；终端实例的「丢失」从 `Terminals::new` 移到这里。宿主建好后 `RunManager::recover`（`run_manager/recovery.rs`）核对遗留进程：
  - 未结束的 Run：有停止请求的按停止结束（aborted，带原因），其余为 Gateway 阶段失败，记 `run.reconciled_at`；不重连、不重放、不恢复旧批准、不启动服务器。界面（`recoveryView.ts`／`RunsPanel`）在该 Run 上说明原执行已不在，继续须在该任务中发送（创建新 Run）。
  - 执行中的 ToolCall：按事实分类——交出前新写 `handed_over_at`（暂停没交出时清除）、监督器回报启动即写组长与启动时刻（`process_leader`／`process_started`，新的 `Supervisor::exec_observed`）。既无交出也无组长→未执行（notStarted）；否则结局未知（unknown）、收束未确认；其步骤随之结束。升级前仍在执行的旧 ToolCall 按交出处理（迁移回填），读作未知、身份不明，不读作未执行。
  - 未结束的终端实例记为丢失、收束未确认；终端实例也记启动时刻。
  - 遗留进程：组长 pid 与启动时刻都对上（原进程）才按 `collect_orphan` 收束（与监督器不在时同一规则，票 59）；pid 已被复用（启动时刻不符）时不发信号，只观察到组内无运行成员；身份不明一直未确认。
  - 写入归属：遗留写入者（Run 的命令、Run 的开发服务器、Background Job 的来源 Run）的批次在启动时就申请归属（`WriteCoordinator::acquire` 改为调用即排队），收束确认前保持，之后记下批次结果并释放。用户自己的终端不占用写入归属。
- **迁移**：新增 1 条（`-- 票 72：…`）：`tool_call.process_started`、`tool_call.handed_over_at`（并回填升级时仍在执行的旧 ToolCall）、`terminal_instance.process_started`、`run.reconciled_at`。
- **协议**：`GatewayStatus::Restarting`、`GatewayFailure::RestartsExhausted`、`RunSummary.reconciledAt`（应用视图类型，`pnpm protocol:gen` 生成）；控制帧未变，`PROTOCOL_VERSION` 仍为 11。

### 验收项

1. Gateway 崩溃／断开：**已证明**。`gateway::tests` 的退避表、窗口、以新实例重启、达上限降级且不再拉起、退避中关机、从未连上不重试、**SIGKILL 真实 Gateway 后重启**（RED `D/checks/red-gateway-restart`，green `green-gateway-restart-2`；首次 green 因 shell 未加载 cargo 为 RUNNER_ERROR，保留在 `green-gateway-restart`）。连接恢复不等于执行恢复：`run_manager::tests::recovery::a_run_cut_off_by_a_gateway_crash_stays_failed_after_the_restart_and_new_runs_use_the_new_instance`（`red-gateway-crash-runs` 中它已通过，属守护用例，不是 RED）。断开前的帧：见下「首次失败与偏差」。界面：`red-gateway-view-after-impl`／`green-gateway-view`。
2. 先恢复记录再核对：**已证明（P1 进程与执行范围）**。`store::recovery::tests`（RED `red-store-reconcile`，green `green-store-reconcile`）覆盖 Run、ToolCall／步骤、终端实例、批次与旧库；文件版本以遗留写入者收束后记下批次结果体现；审批过时、未记录 Attempt、暂停沿用 57／71／58 并与本票同处执行。
3. 意图优先、旧审批失效、不复活撤权：**部分**。停止意图先落实（`unfinished_runs_end_on_restart_a_recorded_stop_first…`，手工变异 m1 KILLED）；旧审批过时沿用 57 的 `host::tests::an_approval_still_pending…`；撤销的批准、删除的规则、模型服务停用／撤权本来就是持久事实，本票不改写它们，Run 结束后其批准不再授权任何命令。P1 没有「从快照恢复」的入口，「旧快照不能复活」无可测入口，未单独证明。
4. 只在能核实同一活执行时重连：**已证明（不重连）**。Gateway 随宿主退出（既有 `real_gateway_exits_when_its_host_process_is_killed`），P1 中原执行无法核实为同一活执行，故一律结束、不重连；重建由用户在该任务中发送（新 Run），界面说明（`red-rebuild-note`／`green-rebuild-note`）。没有新增「一键重建」按钮：选中该 Run 后发送框即继续其 Task（票 60 既有）。
5. Run 与 Background Job 分别核对：**已证明**。`run_manager::tests::recovery` 的 PID 复用（不发信号、占用保持到该进程自行结束）与身份不明（一直未确认、占用保持），store 层区分 Run 命令、Run 的开发服务器、作业（来源 Run）与用户终端（RED `red-host-restart`，green `green-host-restart`）。
6. 自动＋实际强杀／重启：**部分**。自动且实际 SIGKILL：子进程跑真实 Pi＋假上游交出命令后 SIGKILL 执行监督器与宿主，父进程在同一数据区重开宿主：已受理记录保留、Run 按重启结束、ToolCall 未知且身份已记、孤儿按身份收束、收束后才释放写入归属并记下批次结果（`a_host_killed_mid_command_reopens…`）；Gateway 的 SIGKILL 重启见第 1 条。**未做**原生 Tauri 应用的强杀／重开观察（见缺口）。证据只说明产品进程崩溃，不涉及断电一致性。

### 检查与指标

- 提交 hook：`D/checks/pre-commit-1`（bc170bf2，PASS）、`pre-commit-2-failed`（clippy：未用导入、复杂类型）、`pre-commit-3-failed`（rustfmt）、`pre-commit-4`（133309bc，`pnpm check` PASS）。
- crapper：TS（全部前端测试的 c8）`reconciledNote` 3、`viewGateway` 6、`describeFailure` 8、`RebuildNote` 6（`crapper-ts-1.txt`）。Rust（llvm-cov，`llvm-cov-4.txt` 所列用例）改动函数均 < 10：`launch_once` 首测 12、`end_calls` 11、`end_instances` 10，拆出 `prepare`／`left_processes` 后为 9／5／3（`crapper-rust-2.txt` → `crapper-rust-4.txt`）；`-1-invalid-wrong-cwd` 因在 src 目录运行、覆盖路径不匹配，保留。
- dryer（`dryer-1.txt` → `dryer-2.txt`）：新增的两处进程身份写入（1.00）已合并为 `write_process`；剩余 `settle_terminal_collection`／`settle_tool_collection`（1.00）为票 59／64 既有代码，未动；`mark_tool_handed_over` 与既有 `set_service_ready`（0.93）同为单条 UPDATE 包装，形状相同、语义与表不同，未合并。
- 手工变异（`check:evidence compare`）：m1 停止意图（首个 compare 因诊断文本选错为 INVALID，`-2` 为 KILLED）、m2 迁移回填、m3 交出事实、m4 重启上限、m5 申请即排队、m6 按身份收束孤儿、m7 身份不明保持占用，均 KILLED（`D/checks/compare-m*.json`）。
- mutator（口径：共享 `CARGO_TARGET_DIR=<worktree>/target`、`--timeout-factor 60`、`--max-workers 1`、`--no-coverage`、按文件限定测试命令；KILLED 已由上面的手工变异抽样复核）：`gateway.rs` 新增函数所在行 12 个变异 11 KILLED、1 SURVIVED（`launch_once` 末尾日志等待 1 s→0 s，是从旧 `supervise` 原样搬来的既有常量，测试不观察日志写完的时机，未处理），其中一个变异使 `gateway::tests` 卡住 26 分钟，按 PID 结束该测试进程后被记为 KILLED，未查明是哪一个，不作为有效杀死（`mutator-rust-gateway.txt`）；`store/recovery.rs` 与 `run_manager/recovery.rs` 7/7 KILLED（`mutator-rust-recovery.txt`；SQL 文本里的条件 mutator 找不到变异点，由手工变异 m1–m3 覆盖）；TS `recoveryView.ts`／`gatewayView.ts` 6/6 KILLED（`mutator-ts-1.txt`；`reconciledNote` 的 `selected` 两支由用例分别断言，mutator 未生成该处变异）。

### 首次失败与偏差

- 断开前排空帧：原 RED（`red-gateway-crash-runs` 的 round 2）后来查明至少部分来自测试自身的竞态——上一轮结束时状态仍是将要退出的旧实例，在其上受理的 Run 随它断开而失败（宿主行为正确）；`llvm-cov-1-drain-failure.txt`、`llvm-cov-3.txt` 的失败同因，另促成了写失败后读完余帧（`read_rest`）与断开原因写明（EOF／读失败／写失败）。修正测试（每轮等新实例）后：现行实现 18/18 通过，删去排空的手工变异 9/18 失败（`manual-drain-stress.txt`，计数为转录）。
- TDD 偏差：`gatewayView.ts` 先写了实现，RED 是把文件换回提交版本后取得的（`red-gateway-view-after-impl`）；`read_rest` 单元测试与旧库回填用例写在实现之后（后者由手工变异 m2 补证）。
- 暂停而没交出时清除交出记录（`RunManager::dispatch` 的 `Err(Paused)` 分支）没有专门用例；若失效，重开后该命令会被保守地读作「结局未知」而非「未执行」。

### 缺口与继续条件

- **待裁定**：身份不明的遗留进程永久占用 Workspace，是否提供用户确认后解除的入口——`D/design-question.md`（推荐选项 1）。裁定前未实现。
- **人工／原生缺口**：未在原生 Tauri 应用上做「强杀应用→重开→看到 Run 结束说明与重建提示、终端未确认」的观察（需 GUI 锁、构建与隔离数据区；可用票 50 的 `desktop-check.sh` 预置后 `kill -9` 应用 pid 再启动）。
- 票 65 的「退出时一次性 bash 存活 5 s 以上」与退出协调属票 73；本票只在重开后核对其进程。
- 作业重启沿用作业授权仍未实施（票 66 交接），本票不自动重启作业。

## 续做补证（2026-11-06，Codex）

来源仍为本票 `f8ecb20c86a952441f12d9086d426b230f5d8861`。本轮只新增本票文档、实验脚本与证据，未改产品实现、迁移、协议、总览或 SYNC；没有推送、主线合并、远端操作或虚构合作者。身份不明的解除入口仍待裁定，未实现或预设选项；本票保持 open。

**需要告知用户的实验偏差：** UI 工具在退出后取状态时自动重开未加守卫的本地 bundle，丢失隔离 HOME，导致真实默认开发数据区从 v7 迁移至本分支 v33 并生成其迁移前快照。发现后立即告知协调者，按身份复核并以单 PID TERM 结束；已知本轮 PID 均已退出。没有模型输入、Keychain 操作、签名身份或 TCC 操作。真实默认库未再读取、枚举或复原；完整影响与后续兼容性未知。v33 属于本分支票 72，不能与并行票 75／整合后的迁移序号混同。现象、已知／未知影响与禁止自行恢复的边界见 [incident](../deliveries/72-crash-reconciliation/native-1/incident.md)。不把该非预期启动算作验收证据。

### 新证据与当前验收映射

详细步骤、来源、限制及每次启动／强杀身份见 [native-1/README](../deliveries/72-crash-reconciliation/native-1/README.md)。本轮后续原生观察使用专属 identifier 和在数据区 acquire 前验证 Tauri 实际 data/cache 的前置守卫，bundle 唯一自动入口固定合成环境，缺 marker／路径越界／链接逃逸均拒绝；守卫补丁、源码 hash、负例与空环境入口证据均保留。该壳与原产品候选有明确构建差异，只证明受保护的 debug Tauri 进程，不冒充 Tier A。

| 验收项                                             | 补证后的结论                                                                                                                                                                                                        | 新证据                                                                                                                                                                     |
| -------------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | -------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| ① Gateway 崩溃阻新、收束与退避                     | 沿用原证明；新复核不追认旧强停变异                                                                                                                                                                                  | `checks/mutator-rust-gateway-recheck-1.txt` 与下节                                                                                                                         |
| ② 先恢复记录再核对事实                             | 已补原生：Run／ToolCall／批次保留，未知不补造，终端实例结果未知                                                                                                                                                     | `native-1/04-*`、`05-*`、`07-*`；受控库 `native-final.db`                                                                                                                  |
| ③ 停止／撤销／停用优先、旧审批失效、不复活失效访问 | 已补当期可测的禁止复活路径：含旧有效规则的合成快照仍在，较新的规则删除经强杀重开保留，新命令仍待审批且未派发；旧待批审批经强杀重开失效。停止意图与模型发送边界沿用原自动证据与票 70；未提供／未测试完整备份恢复产品 | `native-1/before-crash-3.json`、`after-reopen-4-before-crash-5.json`、`08-*`、`10-*`、`native-final-readback.json`；旧快照 hash 不变，`written.log` 不存在，执行计数仍一次 |
| ④ 同一执行才重连、明确继续建新 Run                 | 已补原生：原执行结束；明确发送后新 Run 与旧 Run 不同、Task 相同                                                                                                                                                     | `native-1/05-*`、`10-*`、`11-*`、`native-final-readback.json`                                                                                                              |
| ⑤ 身份与占用核对                                   | 原自动证明保留；原生观察到原 ToolCall 结果未知、收束后才释放批次归属、用户终端结果未知且没有自动重启                                                                                                                | `native-1/05-*`、`07-*`；身份不明解除入口仍待用户决定                                                                                                                      |
| ⑥ 自动＋实际强杀／重开                             | 已补三次真实 Tauri debug app 的单 PID SIGKILL／同区重开（每次先核对 executable、启动时刻与 hash）；无自动重放，旧审批失效，明确继续产生新 Run                                                                       | `native-1/identity-3..6.json`、`kill-3..5.json`、`exit-3..6.json`、`04-*` 至 `11-*`；不是 Tier A、OS 崩溃或断电证据                                                        |

上轮“P1 无快照恢复入口，故不复活撤权无从单独测试”的表述过宽：没有恢复入口不妨碍验证正常启动不会把已有旧快照回写，且当前失效事实在最终授权边界仍被拒。本轮给出这一实际可测路径，没有新增备份产品。

### 验证、失败与继续边界

- 原生观察实际工具为 `mcp__cua_repl`。控制脚本仅强杀自身启动并再次核对身份的 app；已知 app、Gateway、监督器与命令 PID 最终均不存在，假上游正常退出，GUI 锁释放，bundle marker 禁用。未动身份不明孤儿或 `durio-probe.sh`。
- 新增迁移 0 条、协议／共享接口改动 0。产品源码与既有实现相同，原最终产品提交 `133309bc` 的 `pnpm check` 继续适用；本轮提交按纯记录做文档检查，不用全量重跑来覆盖实验事实。
- `checks/native-launcher-continued-check` PASS；`checks/native-guard-continued-green` 3/3 PASS。实验守卫与负例初次运行即通过，未留有效 RED，不作为产品 TDD 的 RED→GREEN 证据；原实施的 TDD 偏差仍保留。
- 两次只读观察 SQL 使用过时列名，失败及后续回读的时间边界保留在 `native-1/invalid-query-before-crash-4.txt`、`invalid-final-readback-query.txt`；没有回填强杀前事实。
- 必须继续的产品工作仍只有待裁定的身份不明解除选择；用户未裁定前保持现状。受保护 debug 壳的证据与后续真实 Tier A／签名／TCC／模型验收分开，后者交票 74／76 的独立授权。

### Gateway 变异补查结论

原 26 分钟强停的变异仍按无效保留，身份无法从历史反推。新一轮对同 12 个点逐点 `--verbose --mutate-all`，以 8 个精确 Gateway 用例、单 worker／timeout-factor 60／共享本树 target 运行，全部自然结束，没有人工终止或超时；11 KILLED、1 日志等待常量 SURVIVED。手工 `:220 false→true` 的同一目标捕获到真实失败，`gateway-220-continued-compare-2.json` 为 KILLED；首个 compare 因选择了未到达的后续断言诊断而为 INVALID，保留。恢复副本源码后 PASS，产品源码未改。范围、原始输出与局限见 [continued-validation](../deliveries/72-crash-reconciliation/continued-validation.md)。

旧全体 `gateway::tests` 卡住的根因没有定位，本轮不把精确用例范围全部自然结束说成修复了历史全套卡顿。当前无归属本树的 PPID=1 孤儿（`checks/continued-orphan-audit.json`），未发清理信号。

本轮证据提交 `e6d48b95` 的 pre-commit 为 PASS／documents only，原输出在 `checks/pre-commit-continued-evidence.txt`；受维护票据格式检查通过。随后仅归档该检查输出并登记提交来源，不新增产品变更。

## 重复重启契约续修（2026-11-06，Codex fresh implementer）

本轮接续本票原树的 in-progress merge：HEAD `084229309cff95746755e0ede323e79fe64674ef`、MERGE_HEAD `8810cc9bb2a304d3d4acfd815a26a357221e28e9`。保留此前解决并暂存的 5 处冲突、两条有效 RED 和检测 helper 调整；未重置、stash 或覆盖既有内容。当前写入者为 Codex，没有添加不实 coauthor；仅本票本地提交，由后续独立 merger 吸收更新整合分支。

本轮修复与身份不明解除入口 A/B 无关的必需契约：已结束的 Run／ToolCall、已记 Lost 或实际退出的终端实例仍可能有独立的 Pending 收束事实。前次恢复不能让它们从下次进程核对与 Workspace 写入归属中消失，已有批次结果也不是已收束的证明。

- `store/recovery.rs` 在只结束仍 running／unended 的记录后，每次都返回全部持久 Pending 进程，保留已记的真实 exit、输出、实例结局与 ended_at。Run 的实例、Background Job 的来源 Run 与用户终端分别保持原归属。
- 恢复批次与结果捕获共用“未收束写入者”的 SQL 事实：已交出仍 running 的命令、未结束实例、任何持久 Pending。即使旧版本已提前捕获过结果，未决写入者仍重建实际写锁；`review::record_result` 在捕获前拒绝未收束写入者，避免正常退出时 HeldBatch 析构把未知过程写成最终结果。
- 身份不明仍不发信号、不重放；可核对的进程按既有身份规则收束。已证实组空时记下收束并释放写锁、捕获结果，后续重开继续可写。没有实现用户手动解除或按时间自动释放，A/B 仍待用户，State 保持 open。

三种事实分开记：正常受管运行的结果捕获由既有 review／实际 Pi 夹具核对；崩溃路径用真实监督器执行 exit 5 的代理边界故障与 SIGKILL 子进程后同区重开；正常 `Host::shutdown` 后退出整个运行时再重开的合成未决实例，仍 Pending 且不会因析构产生新结果。正常退出标记不等于进程已收束，也不替代票 73 的协调退出验收。

当前恢复 `recovery-green-4` 为 20 PASS／2 ignored（两条被父用例显式作为子进程运行的助手）：ToolCall 与真实 exit 5/output/Pending、Run 实例、Job 的 Lost／已退出状态、用户终端、旧结果仍未决均覆盖至少连续两次、实际三次 Host 重开；每次检查真实 `writes.acquire`，不是只核对界面文案。空组正例连续三次可写并保留实际退出与批次结果。两份原 RED 和本轮所有失败／无效记录均保留。

迁移新增 0 条；保留规范 75=v33 原文，72 原 SQL 整体追加为 v34。前 33 条与整合源逐字节一致，CoreStore::open 新增合成 72/v33 fork 入口回归，证明 duplicate process_started 被拒、迁移事务回滚、原 schema／版本／哨兵与迁移前快照保留；没有读取或尝试修复真实默认数据区。协议变化 0。

证据与全部动作日志见 [restart-fix-20261106-1](../deliveries/72-crash-reconciliation/checks/restart-fix-20261106-1/LOG.md)。指标与正常提交 hook 结果在同目录归档。合并注意：本树未改 Gateway；协调者正在独立修复 child.wait／monitor 顺序与 EPERM。62 曾得到 `(OnTerminate, Unconfirmed(PermissionDenied))`、旧断言期待 `AfterKill`；以本树正常 hook 的实际结果为准，失败保留，不反复试到偶然通过。后续整合须采用其已验证观察入口并保留 72 帧排空与退避。

边界：全程仅本树与临时合成测试区；没有 GUI、真实默认应用数据、真实凭证／模型、Keychain、签名、TCC、远端、推送或主线操作。旧原生实验事故及其未知影响仍按原记录保留，不由本轮合成测试追认或消除。

本轮正常提交 hook 已 **PASS**，产品合并提交 `b6386e56f03243a4c5382fe4c3a5fb1e450ef8c8`（父提交 `0842293`、`8810cc9`）。完整 `pnpm check` 包含协议、格式、受维护文档、类型、Clippy、前端／脚本与 Rust；桌面 Rust 733 PASS／18 ignored，其余 workspace 检查通过，真实钥匙串测试保持 ignored。原始输出 `checks/restart-fix-20261106-1/pre-commit-2.txt`，摘要／源码与输出 hash 在 `hook-result.json`；首次 Clippy 失败在 `pre-commit-1.txt`，测试读锁词法块修正后通过。正常 Pi 工具循环与所有恢复正反例也在完整检查中通过。

本轮未命中已知 Gateway EPERM 分歧，不宣称修复它；后续整合仍须吸收已验证观察入口。提交后本票范围的 PPID=1 命令／cwd 审计为空，无清理信号：`orphan-audit-after-hook.json`。最后仅归档检查输出与本段记录，产品源码不再改变，沿用上述确定性检查，不重复全量。

## Gateway 观察契约适配（2026-11-06）

在本票树接续 `dc4d1227`，合入含票 59 Gateway 修复的 `ce9b7fcb`；握手前与通道关闭后的两处等待均改用非回收观察，整组收束后才读取真实 exit。保留 72 的控制通道余帧、宿主断开排空、退避和新实例语义；恢复／写入占用实现与 75=v33、72=v34 的迁移原文原位均未变，新迁移 0。没有实现手动解除或按时释放，72-A/B 仍待用户，State=open 保持。

合并基线两条真实有限后代回归均有效 RED，修复后 GREEN；当前 Gateway／监督器／恢复联合 LLVM 检查 77 PASS、5 个既有 helper／人工入口 ignored。两个调用点各自回退变异均在对应行为断言有效 KILLED；CRAP `launch_once` 8.2、dryer 0.8 无重复候选。来源、原始失败／通过、适用性审计、指标与正常 hook 记录见 [Gateway 适配结果](../deliveries/72-crash-reconciliation/checks/gateway-adaptation-20261106-1/RESULT.md)。本轮不接触真实默认数据区、GUI、模型／凭证、签名或 TCC；未写集成树或远端。最终仍需 merger 合入最新集成候选核对，不替代解除入口裁定或整票关闭。

本轮本地产品 merge 提交 `b153ee689dec0448d45b643dc886a89f5b833810`（两父 `dc4d1227`、`ce9b7fcb`），正常 hook 完整 `pnpm check` PASS：desktop Rust 743 通过、18 ignored，其余 workspace 零失败。提交树／源码一致性与 hook 原始输出见本轮结果；之后仅归档本票证据。未 FF 集成树，72 保持 open。

## 历史结果的未决审阅门禁补修（2026-11-06）

接续最终整合 merge `5ef5c92b` 的真实 RED：正常 Host 重开后，Job 的实际写锁与 Pending 仍在，旧 result 却使 Review 展示文件并接受成功。`review::batch_changes` 现复用既有 `batch_has_unsettled_writers`，使展示、Diff、文件／整批接受一致遵守当前持久未决事实；历史 result 保留，不删改或冒充当前收束。

共享读取变严后，`Restore::selected` 的旧 expect 在无内存 lease 的入口取得另一条真实 panic RED，现安全返回 NotSettled。已有 ToolCall→StopPending、Run／Job 实际锁→WriterActive 的原因与顺序不变，拒绝不写盘、不生成恢复记录；这处交叉变化交票 63 后续合并核对，不改其五个毫秒边界。

5 个新联测与 58 项受影响契约检查通过（另 3 个既有 helper ignored），包含已退出 ToolCall／Run 终端／Job+Pending+旧 result，以及真实空组核实后正常展示、接受和恢复。CRAP 改动函数均小于 10，dryer 0.8 无重复，3 个定向变异有效 KILLED。产品提交 `593148ee4e3ad4715edf36e6ed3f459da1c35937` 经正常 hook 完整 `pnpm check` PASS：desktop Rust 752 PASS／18 ignored，其余 workspace 零失败，提交树与检查前暂存树、源码 hash 一致。详情、首 RED、保留审计与原始 hook 输出见 [review-gate-fix-20261106-1](../deliveries/72-crash-reconciliation/checks/review-gate-fix-20261106-1/RESULT.md)。之后仅归档本票记录，不改产品源码，不重复仍适用的全量检查。

既有 633 份本票交付文件原字节保留；Gateway、store 恢复、75=v33／72=v34 原文原位及协议不变，新迁移 0。没有操作真实默认数据区、GUI、模型／凭证、Keychain、签名、TCC、集成树或远端；未实现解除入口或自动时间释放，A/B 待裁定、State=open 保持，由新 merger 最终核对与 FF。

## 最终独立整合核对（2026-11-06，Codex）

新 merger 从票树 `3492eec6` 吸收集成 `498c764e`，唯一冲突为本票 Markdown；双方历史、首 RED 与旧阻塞说明逐字保留。本轮只解决票据与归档，产品、测试、配置及协议与已检查产品 `593148ee` 完全一致；README／SYNC 保留集成版本，未带入票 63 尚未整合的独立准备。75=v33 的前 33 条迁移与集成逐字节一致，72 原 SQL 保持 v34；没有新增迁移。

独立核对真实 Host 的连续重开／实际写锁，Review 展示、Diff、文件与整批接受的拒绝，Restore 的 StopPending／WriterActive 原因顺序与无内存 lease 时安全 NotSettled，以及空组核实后允许展示、接受和恢复；旧授权不复活沿用双路径守卫 debug 壳的原始记录，不扩大为 Tier A 或备份恢复验收。最终 5 联测与 58 契约的 242 份输入均匹配当前候选，复用 `593148ee` 正常 hook 的完整检查（desktop Rust 752 PASS／18 ignored）；未因进入 merger 重跑全量或全部变异。729 份已有本票交付文件原字节不变，87 份回执的原始产物哈希全部吻合。具体绑定、双轴核对和本轮正常提交 hook 见 [final-review-merge-20261106-1](../deliveries/72-crash-reconciliation/checks/final-review-merge-20261106-1/RESULT.md)。

这只完成现有修复的本地整合，不关闭本票。身份不明解除入口 A/B 仍未裁定，未实现手动或按时释放，73 仍不可启动。真实默认开发数据区此前误从 v7 迁移到旧票 72/v33 的事故、完整影响未知和禁止自行恢复的说明保持；本轮没有读取／枚举／修改该区，没有 GUI、真实模型／Keychain、签名、TCC、推送、主线或 GitHub 操作，也没有回收工作树或 target。

- 2026-11-06：fresh merger 完成最终核对，合并 `abbde65d`，集成 FF 至 `ba1c29bf`。产品／测试／配置／协议与 `593148ee` 相同，复用 752 PASS／18 ignored 完整 hook 与 5／58 项定向契约、3 个有效 KILLED；729 份旧交付原字节保留，87 份 receipt 产物 hash 吻合。新增检查为文档与正常 docs-only merge hook。迁移 75=v33、72=v34，Pending 下的历史结果接受缺口已修复。证据 `checks/final-review-merge-20261106-1/RESULT.md`。A/B 裁定仍待用户，本票继续 open，73 前置不解除。

- 2026-11-06：用户明确选择 72-A。按设计问题的用户裁定段实施针对具体遗留对象的显式确认，保存对象、时间、说明，显示「用户确认、未经核对」，以零信号的记录与释放操作解除占用。此项属于已批准的新增入口。确认与占用释放的持久化、重启、重复/过时请求和并发安全需经真实宿主入口验证；整票仍待71前置与本功能整合后核对，73随后推进。默认实际开发数据区事件继续单独保留，功能授权没有指定该区任何实际记录操作。

## 72-A 用户确认解除入口（2026-11-06，fresh implementer）

本轮落实用户已明确批准的A；该实现授权不是任何真实运行对象的停止确认。新增独立用户事实，持久保存具体Run/ToolCall或实例、原对象binding、时刻与说明，界面显示“用户确认、未经核对”。原Pending/未知exit/output及真实结局不改写；确认不发信号、不重放、不新Run、不复活旧授权，不自动接受改动或产生验证通过。

入口只允许本次启动遗留、已交出且缺少完整PID/启动时刻的目标；当前binding、真实恢复lease就绪、显式勾选与1–1000字说明都必须满足。查询/确认统一held→store锁顺序，同一事务提交用户事实与必要批次结果后才释放本对象Arc。失败保占用；双击/迟到/改目标/已核对/多个对象与重复重启均经真实Host入口验证。已有结果先过未决门禁再成功返回，避免Drop再次捕获/INSERT；恢复登记失败沿原启动Result阻止开放执行。

新迁移仅M36；M1–35每项及75价格M35原字节保持，本票原SQL原字节顺延。app新增四个recovery类型、两个可选userRelease字段与两个Tauri入口；control协议仍11。与历史result的Review/Restore未决门禁、Pending跨重启保持占用和KnownCollected正常放行相容；71/其余前置与最终整票结算由协调者/独立merger核对。

有效RED/GREEN、128次实际执行/108唯一PASS的真实选择偏差、LLVM/CRAP、UI mutation复用及5个新Rust有效KILLED均保留。单名Host信号观测在真实ownPID signal0阳性后清log，确认marker覆盖confirm到实际lease可用，日志零signal；shutdown不在此结论中。原生新短ID/account测试壳完成取消/门控/确认和两次重开：同一确认/原未知事实保留，结果恰1，未新增Run/模型请求/审批/接受/恢复。三次正常退出后marker禁用，空环境入口exit64；默认实际开发数据区、真实凭证/模型/Keychain/签名/TCC均未操作。

原生发现Trace把released批次误说成进程收束/占用释放；本票先保存针对有/无baseline两条错误label的有效RED，再最小改为“批次已结束”/“基线未建立，批次已结束”，定向GREEN。新文字不冒称在旧包观察。所有首次失败和保留偏差有原始证据：旧observer SDK/递归abort、native账户范围遗漏、SUN_LEN启动失败、早期native guard harness覆盖、旧范围重复等均不追认为产品通过。

交付与准确适用范围见[user-release-20261106-1](../deliveries/72-crash-reconciliation/user-release-20261106-1/RESULT.md)、[原生结果](../deliveries/72-crash-reconciliation/user-release-20261106-1/NATIVE-RESULT.md)和[质量范围](../deliveries/72-crash-reconciliation/user-release-20261106-1/QUALITY.md)。当前代码尚未提交；正常完整hook及独立merger仍待完成，72继续open，不由本执行者启动或关闭73。

72-A产品提交 `93e596a949f8928774d907c101f8b15f53918a01`（父a54f5b3a），正常 `normal-hook-2` 完整pnpm check PASS：Node336/48/106、Rust922 PASS／0 FAIL／25 ignored（desktop790／0／21）。检查前暂存树与提交树同为ef4f441c90c9a1380299c4aed3560fa60f5fffef；首hook Clippy失败保留并仅修测试读锁词法块。306个产品条目/source hash、M1–35与M36各原文、完整输出及精确复用边界见交付RESULT与final-product-audit-1.json。此后只归档文档，不重复全量；fresh merger最终核对前置/输入/跨票契约，本票保持open。

## 72／72-A 最终独立整合核对（2026-11-06，fresh merger）

最终来源 `9a569dbeca10dec31ea7865307722a48147fd8fc`、产品 `93e596a949f8928774d907c101f8b15f53918a01`；从来源新建 `codex/p1-merge-72-user-release` 后正常合入最新集成 a54f5b3a，结果 Already up to date，产品／测试／配置／协议无新增变化。306 份产品条目及 normal-hook-2 的原输出／暂存 tree／提交 tree 全部吻合，复用 Node336／48／106 与 Rust922 PASS／0 FAIL／25 ignored。66／71 前置已关闭，原六条 AC 和新增 A 的逐项结论、原生历史强杀与当前代码适用边界见[最终独立结果](../deliveries/72-crash-reconciliation/user-release-20261106-1/checks/final-user-release-merge-20261106-1/RESULT.md)。未机械重跑 full／native。

保留原 742 份旧 tracked 交付及全部源树保护清单。161 receipt 的 483 份 raw 中 481 份哈希吻合；历史无效 RUNNER_ERROR／SIGTERM 的 frontend-coverage-1 两份输出与 receipt 不符，但与固定产品／最终来源及当前 source 原字节一致，原因未定，不用于任何通过结论，不重写旧 receipt／raw。旧 Gateway 常量 survivor、无效强停、TDD／范围／旧 harness 覆盖与默认数据区事故的未知影响继续披露。仅正常文档归档与本地 FF；本票保持 open，关闭由协调者决定，不由 merger 启动 73 或操作真实默认区／模型／Keychain／签名／TCC／远端。

## Closeout record（2026-11-06，本地关闭）

协调者核对前置66／71已关闭，产品 `93e596a949f8928774d907c101f8b15f53918a01`、来源 `9a569dbeca10dec31ea7865307722a48147fd8fc` 经fresh merger整合为 `13692fdb5b58a1ad96d413f181456c77353b8d58`。集成路径保持 `codex/p1-remaining`，工作树干净；306个产品条目与已检查产品一致，M1–35原字节保留、M36追加，control仍11。按本轮用户授权将72本地closed／completed并清除认领，解除73的直接前置；不表示P1阶段已通过或用户接受47／76。

原六条验收及新增72-A的逐项结论、来源与适用边界见[最终独立核对](../deliveries/72-crash-reconciliation/user-release-20261106-1/checks/final-user-release-merge-20261106-1/RESULT.md)与[A验收表](../deliveries/72-crash-reconciliation/user-release-20261106-1/ACCEPTANCE.md)。当前正常完整hook为Node336／48／106、Rust922 PASS／0 FAIL／25 ignored；整合没有产品变化，复用这些结果，仅新跑正常文档hook。真实Host确认、事务失败与真实lease、零信号窗口、五个有效Rust变异及恢复通过；受控原生取消／确认与两次重开保持同一用户事实、原unknown／Pending和结果恰1。协调者另核55个原生工件哈希和五份只读合成DB快照；新Trace标签由既有用例有效RED→GREEN证明，不声称旧原生包展示了新文字。

本票在现行P1进程执行恢复入口内没有剩余必需产品缺口。历史Tauri三次单PID强杀的观察与当前完整检查中的真实Gateway／Host强杀、身份与恢复回归分层复用，不冒称当前构建同一次GUI强杀。P1没有整库快照恢复入口，不外推真实备份恢复、Tier A、断电一致性、真实HOME隔离、真实对象停止确认或真实模型／Keychain／TCC验收。

限制原样保留：旧Gateway日志等待常量SURVIVED、无效人工强停及compare、范围选择和TDD偏差、两份早期native guard harness原字节被重建覆盖。历史无效 `frontend-coverage-1` 的两份raw与receipt哈希失配，原因未定且不支撑任何通过结论；其余481／483原产物吻合，不宣称全部历史原件完整。真实默认开发数据区此前误迁移事故的影响仍未知，本轮没有读取、枚举或修复该区。未推送、未合并主线、未写GitHub。
