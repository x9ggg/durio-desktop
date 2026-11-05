# 72：崩溃后核对活动并明确恢复

ID: 72
Type: task
Status: ready-for-agent
State: open
Assignee: Claude Code 本地会话（2026-11-06 起由 P1 剩余票协调者派发 implementer 子 agent；分支 codex/p1-72-crash-reconciliation，自集成分支 codex/p1-remaining 认领提交起）
Blocked by: 66, 71
Parent: 47
Stage: P1
GitHub: none
GitHub last known: not-created
Sync: pending（仅本地发布；恢复后按真实映射同步正文、父子及阻塞关系）
Updated: 2026-11-06（实施完成，待协调者整合核对）
Implementation commits: bc170bf2, 133309bc；记录见本票最后一个 docs 提交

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
