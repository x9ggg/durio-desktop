# P2 执行生命周期全量闭环（`#170`–`#177`）交付验收报告

> **状态声明（诚实分栏）**：本交付报告汇总候选产品提交 `fbeb75f3b8ddf7706ab0262b6d614d89a70b9503` 的 **接缝 ①（全量 `pnpm check` 自动测试，2,979/0/27）**、**接缝 ②（真实 OS 级多卷 `hdiutil` 与进程／信号故障注入）**、**接缝 ③（Playwright WebKit 11/11 回归）**、**接缝 ④（cmux 原生 `.app` Round 1 + Round 2 组合全通，见 [native-20261208/README.md](./native-20261208/README.md)）**、**用户在场真机休眠／唤醒 142s 手动验证（PASS，与自动／cmux 严格分列）** 及 **独立双轴 `code-review`（0 Blocking）** 的全部可核验回执。按交付治理守则，**`#170`–`#177` 全员维持 `State: open`**，且 **`docs/acceptance/stages/p2.md` 两道门槛行与 `main`（`95674f638`）均未改动**，静待用户最终审阅与显式签收。

## 1. 候选构建与版本基线

| 维度 | 事实 |
| --- | --- |
| 集成分支 | `int/p2-execution-lifecycle-170` |
| 候选产品 SHA（最终） | `fbeb75f3b8ddf7706ab0262b6d614d89a70b9503`（合入 Round 1 后两笔缺陷修复：`4370deecb` `fix/175-pong-test-drain` + `fbeb75f3b` `fix/172-before-tool-call-replan`；前置 Wave 6 Track B 候选为 `793a84d8236f82652070424c6891e78d258cc2ec`） |
| 后端／协议冻结 SHA（Wave 5 终审） | `355166ac5a62ec51d6919264b19966821877f9a2`（`355166ac5..793a84d82` 仅改 6 个前端 UI／WebKit 文件；`7071e2fb6..fbeb75f3b` 仅修复 `#172` `beforeToolCall` 漂移重规划落库与 `#175` `supervisor` 测试抖动，`relay.rs`／Schema／Protocol 零修改） |
| `main` 基线（未改动） | `95674f638484390606c099350dee138ebaa4b16b` |
| 核心库 Schema 版本 | `SCHEMA_VERSION = 62`（由 `v58` 单调前向演进：`#172`→`v59`、`#173`→`v60`、`#174`→`v61`、`#176`→`v62`） |
| 控制协议版本 | `PROTOCOL_VERSION = 19`（由 `v14` 单调演进：`#172`→`v15`、`#173`→`v16`、`#174`→`v17`、`#175`→`v18`、`#176`→`v19`；`pnpm protocol:check` exit 0） |
| 全量 `pnpm check`（`@fbeb75f3b`，真实 `.githooks/pre-commit` + 合后全检） | **exit 0**：**2,979 通过 / 0 失败 / 27 ignored**（较基线 2,809 通过 **+170**，含 `#172` 新增 Gateway 与 Rust 实测回归；既有 26 条子进程辅助 `ignored` + `#176` 1 条子进程辅助 `ignored`，零删除、零回退） |
| `pnpm check` 分项明细（`@fbeb75f3b`） | `@durio/desktop`: 991；`@durio/gateway`: 77；`test:fixtures`: 155；`durio-desktop` (Rust): 1,594 (23 ignored)；`durio-platform`: 104 (4 ignored)；`durio-protocol`: 5；`durio-supervisor`: 53 |
| 外部产物归档目录与 4 份独立校验清单 | `/Users/nineofour/Durio-artifacts/170-p2-execution-lifecycle/`：① `SHA256SUMS.txt`（Track A/B **93/93 OK**，`sha256: 94d364b4…`）；② `native/evidence-sha256.txt`（Round 1 cmux **65/65 OK**，`sha256: 502b338a…`）；③ `native/sleep-manual/sleep-sha256.txt`（用户在场真机休眠 **19/19 OK**，`sha256: 9bbbda5d…`）；④ `native-r2/evidence-sha256.txt`（Round 2 定向复验 **34/34 OK**，`sha256: cdf5d752…`） |
| 原生与休眠专项归档 | [native-20261208/README.md](./native-20261208/README.md) |

> **SHA 透明说明**：Track A 的 3 卷真实 `hdiutil` 磁盘满验证与 20 组 `pnpm check:evidence` OS 故障注入回执运行于 `355166ac5a62ec51d6919264b19966821877f9a2`；Playwright WebKit 11/11 回归运行于 `793a84d8236f82652070424c6891e78d258cc2ec`；Round 1 cmux 全量验收与用户在场真机休眠运行于 `7071e2fb6f7f044b3c255b96888fd8848b07c1c6`（产品提交 `793a84d82`）；Round 1 发现的 S1.3 `#172` 缺陷与 `#175` 测试抖动已在 `4370deecb` + `fbeb75f3b` 修复，经独立双轴复审（0 Blocking）、真实 `.githooks/pre-commit`、合后全量 `scripts/agent-checks/heavy.sh pnpm check`（2,979/0/27）及 Round 2 cmux 定向复验（6/6 PASS）闭环确认。

---

## 2. 结构化验收证据矩阵（17 条票 10 场景 + 票 09 G5 + P2 两道门槛行）

> 下表按 [票 177](../issues/177-execution-lifecycle-fault-and-native-acceptance.md) 硬要求，对 17 条[票 10 验收场景](../issues/10-execution-lifecycle.md#验收场景)、[票 09 G5](../issues/09-file-git-recovery.md#验收场景) 双子场景及 [P2 阶段清单](../../../docs/acceptance/stages/p2.md) 两道门槛行 100% 具名映射，并严格分栏。全部产物相对路径均位于 `/Users/nineofour/Durio-artifacts/170-p2-execution-lifecycle/`。

| 编号 | 验收场景／门槛行 | 候选 SHA | 真实入口触发与可观察事实 | 双向顺序／负对照结果 | 自动化／真实 OS 故障注入／WebKit 证据（接缝 ①②③） | 原生 `.app`（cmux）实测结论 | 用户在场真机休眠／唤醒手动确认 |
| --- | --- | --- | --- | --- | --- | --- | --- |
| **T10-01** | 模型流与写文件工具在途时暂停 | `fbeb75f3b` / `793a84d82` | 经 `RunManager::pause_run` → Gateway `HostFrame::PauseRun { pause_id, epoch }` → 真实 Pi SDK 1.4.0 与假上游：纯模型流与在途命令期间保持 `RunPause::Pausing`，不发新步骤、不用 HTTP 错误杀原 Run，待自然边界回发 `PausedAtBoundary` 且本地门禁 `Parked` 后才落库 `Paused`。 | **双向**：暂停落在最后等待后但派发前扣住命令（`a_pause_landing_after_the_last_wait_but_before_dispatch_keeps_the_command_back`）；在途暂停中调用恢复直接抬起暂停继续执行（`a_resume_while_still_pausing_lifts_the_pause_and_the_run_carries_on`）。 | **PASS** — `receipts/13-composite-172-pause/receipt.json`（22/22，sha256 `640b095f…`）；`receipts/03-fault-gateway-node/receipt.json`（51/51，sha256 `f1a0f92c…`）；`@fbeb75f3b` `pnpm check` 2,979/0/27；WebKit Group 11（sha256 `846fad28…`） | **PASS（R1 S1.1 + R2 S1.1）** — `native-20261208/README.md`；在途流点击「暂停」呈 `正在暂停`，放行边界后落 `Paused` 且 `Change Batch #1` 结算 | 不适用（真机休眠暂停保态见 T10-09） |
| **T10-02** | 暂停达到边界后另一 Run 取得同目录写入权 | `fbeb75f3b` / `793a84d82` | Run 1 写文件后暂停到达边界，原子执行「冻结 `dispatch_epoch` → 封存并持久结算开放 `ChangeBatch` → 释放裸 `WriteLease`（落盘 `lease_released_at`）」；同目录 Run 2 随即获权修改磁盘；Run 1 恢复重新排队获权后重验磁盘与上下文并开启新 `ChangeBatch`。 | **双向 + 负对照**：① 批次结算失败（含非满盘与满盘）严格持锁并持久化 `hold_reason` 绝不释锁；② 恢复预约与 `stop`/`revoke` 在获权前与获权同拍两种顺序均退让；③ 磁盘变更使暂停前批准与旧命令失效，且 `fbeb75f3b` 修复 `beforeToolCall` 单／多工具漂移拦截经宿主留痕 `NotStarted(replanNote)` + 重规划新写入惰性升级 `ChangeBatch #2`。 | **PASS** — `receipts/13-composite-172-pause/receipt.json`（22/22）；`receipts/14-composite-172-files/receipt.json`（29/29）；`@fbeb75f3b` 新增 `pause.rs` 与 `piRuns.test.ts` 双端回归全绿（2,979/0/27） | **PASS（R2 S1.3 + R2 S1.3b）** — R1 S1.3 捕获缺陷并于 `fbeb75f3b` 修复；R2 单工具（`ws-a` `SYNTHETIC_GATED_WRITE_DONE`，0 HTTP 503／0 `trace_gap`）与多工具 `[write, edit, bash]` 重规划（`ws-b` `SYNTHETIC_MULTI_REPLAN_DONE`，惰性开 `Change Batch #2`）均 100% 通过 | 不适用 |
| **T10-03** | 后台 writer、挂起进程或未确认退出的后代仍存在 | `fbeb75f3b` / `793a84d82` | 活跃 `dev_server`、未核实只读的可写后台作业、挂起态进程组或 `ProcessCollection::Pending` 遗留后代均保持 `WriteScope` 写锁；父 Run 结束、视图关闭或尝试暂停释锁均不释放受影响 Workspace 占用，也不允许冲突恢复。 | **双向 + 负对照**：① 挂起态写入进程停止直接走 `SIGKILL` 且 `forced: true` 零额外写盘 vs 非写保护进程走 `SIGTERM + SIGCONT` 协作路径；② 重叠附加可写路径阻断暂停交接；③ 组长退出但后代仍活保持 `Pending` 持锁。 | **PASS** — `receipts/04-fault-platform-pgroup/receipt.json`（104/104）；`receipts/06-fault-terminal-managed-jobs/receipt.json`（6/6）；`receipts/08-fault-sigkill-detached-jobs/receipt.json`（17/17）；`receipts/18-composite-stop-bounded/receipt.json`（24/24） | **PASS（R1 S3）** — 实测 `dev_server` 持写锁（同目录新任务自动排队）、挂起进程组（`suspended_at` 置位、`curl` 超时）与继续恢复 `200 OK` | **PASS（142s 真机休眠）** — `sleep-manual/SLEEP-RESULT.md`（后台作业跨休眠原 PID `14183`/`14184` 存活并持锁，`⌘Q` 干净收束） |
| **T10-04** | 开发服务器转为 Background Job 后来源 Run 结束 | `fbeb75f3b` / `793a84d82` | `dev_server` 自启动起运行在单作业专属 supervisor（独立 `tmp/<instance_id>` 与 `GIT_CONFIG_GLOBAL`），经用户批准/接管在来源 Run 结束前完成独立授权与监督登记；来源 Run 结束并清理 `tmp/<run_id>` 后作业持续提供服务、输出完整、可见可停且支持按作业授权 1:N 历次实例重启。 | **负对照**：① 接管写库失败时绝不事后追认权限，交回来源 Run 收束；② 普通 Run 一次性 `bash` 命令明确拒绝原地转后台；③ `live_registry` 写入失败自动回滚 `arm`；④ 规则撤销连带收束已独立作业。 | **PASS** — `receipts/06-fault-terminal-managed-jobs/receipt.json`（6/6）；`receipts/07-fault-task-stop/receipt.json`（2/2）；`@fbeb75f3b` `pnpm check` 全绿；WebKit Group 11 | **PASS（R1 S3）** — `agent-keeps-dev-server` 批准接管后来源 Run 结束而 `18771` 持续 `200 OK`、`detach_stage='armed'`、`jobs/live-registry.json` 落盘，并实测 1:N「按作业授权重启」零二次审批 | **PASS（142s 真机休眠）** — `sleep-manual/SLEEP-RESULT.md`（来源 Run 结束后独立 `serve.pl` 跨 142s 休眠持续应答 `200 OK`） |
| **T10-05** | 任务级停止含多个子任务与一个独立作业 | `fbeb75f3b` / `793a84d82` | 经 `RunManager::stop_task(task_id, include_background_jobs)` 逐项停止目标 Task 的活跃／暂停 Run 并取消其排队 Run，返回逐项 `TaskStopItem` 报告与关联后台作业清单（标注 `已核实只读` vs `可写（持写锁）`）。 | **双向 + 负对照**：① `include_background_jobs = false` 保留关联独立作业运行并单列清单 vs `true` 一并收束；② 同 Project 其他 Task 与 Session Fork 均完全不受影响；③ 授权撤销无条件覆盖挂起态关联作业；④ 终端 ≤20 / 作业 ≤10 四态上限无重复计数。 | **PASS** — `receipts/07-fault-task-stop/receipt.json`（2/2）；`receipts/06-fault-terminal-managed-jobs/receipt.json`（6/6）；WebKit Group 11 | **PASS（R1 S3）** — 实测 `stop_task(false)` 取消排队并单列 `关联后台作业清单（1）· 可写（持写锁）` 且服务存活，`stop_task(true)` 协调停止并清空 `jobs/` | 不适用 |
| **T10-06** | 关闭窗口、主动退出、强制退出分别发生 | `fbeb75f3b` / `793a84d82` | ① 关闭视图不终止受管终端／后台运行，重连读取同一实例；② `QuitPanel` 确认干净退出先冻结队列、持久记录退出意图、对活作业下发 `DisableDetachOnCrash` 再协调停止（零残留）；③ 强制退出保留未决材料与异常退出依据（不伪标干净停止）。 | **双向 + 负对照**：① 干净退出 vs 强制退出双路径对照；② 退出前 vs 退出后派发双向顺序；③ 取消退出不复活旧请求。 | **PASS** — `receipts/08-fault-sigkill-detached-jobs/receipt.json`（17/17）；`receipts/17-composite-quit/receipt.json`（9/9）；`receipts/20-composite-terminal-quit/receipt.json`（2/2）；`receipts/15-composite-173-queue/receipt.json`（7/7）；WebKit Group 11 | **PASS（R1 S1.2/S5 + R2 S1.2/S5）** — `QuitPanel` 显式展示 `已暂停` Run 与活后台作业，取消保活；确认 `⌘Q` 先撤防后收束，`host.log` `"event":"shutdown","forced":false,"problems":[]`，0 残留 | 不适用（另在真机休眠收尾实测 `⌘Q` 撤防零残留） |
| **T10-07** | 崩溃后仅有历史／checkpoint，没有可信活执行 | `fbeb75f3b` / `793a84d82` | 宿主强杀重启后先恢复事实记录并全量占锁；确认未交出的 `queued` 条目默认停留待用户明确确认或取消（绝不自动启动），交出未知的 `claiming`/`starting` 标 `reconcile_needed`；崩溃期间已自然退出的脱离作业经可信 Supervisor 补录真实退出码、回放离线输出并清理文件。 | **负对照**：① `staged` 崩溃按未脱离核对收束；② 恢复无法继续原执行时要求用户新建 Run 重建，不自动重放工具；③ 离线退出后 DB 提交失败保持 Supervisor 存活、重试不丢退出码与输出。 | **PASS** — `receipts/08-fault-sigkill-detached-jobs/receipt.json`（17/17）；`receipts/15-composite-173-queue/receipt.json`（7/7）；`receipts/13-composite-172-pause/receipt.json`（22/22）；`@fbeb75f3b` `pnpm check` 全绿 | 接缝 ①② 覆盖（R1 S4 另在原生 `.app` 核实 `previousExit: abnormal` 与 `store.integrity: passed`） | 不适用 |
| **T10-08** | 崩溃后发现可信活执行／旧 PID 已被复用 | `fbeb75f3b` / `793a84d82` | 短路径隔离目录内真实 `SIGKILL` 强杀宿主子进程（含 PID-1 过继）：新启动宿主先全量占写锁（含 `source_run_id = NULL` 与共享批次无自互锁），再经短路径 socket (`sun_path < 104B`) + `LOCAL_PEERPID` + `prepare/commit/finalize` 双 token 轮换重连活 Background Job 并恢复输出／停止控制。 | **双向 + 负对照**：① 三类二次崩溃幂等恢复且旧 token 退役；② 旧 PID 复用与篡改 `.token` 零信号拒接、跨重启持锁并支持人工释放与按原授权重启；③ 过期／撤权／旧协议走 `stop_only`；④ 长 `HOME` `sun_path >= 104B` 显式拒绝；⑤ 活作业存在时阻断完整备份还原。 | **PASS** — `receipts/08-fault-sigkill-detached-jobs/receipt.json`（17/17 + 1 child helper）；`receipts/09-fault-full-backup/receipt.json`（17/17）；`receipts/05-fault-supervisor-pgroup/receipt.json`（53/53）；WebKit Group 11 | **PASS（R1 S4）** — 真机 `kill -9 47484` 强杀宿主后专属监督器 `87844`（过继 `PPID=1`）与 `serve.pl 87845` 持续 `200 OK`，重启新宿主呈现 **`已重连（崩溃前保留）`**、`token_generation=2`，点击「停止」彻底收束 | 不适用（原生真实 `SIGKILL` 已在 R1 S4 实机验证） |
| **T10-09** | 休眠前已手动暂停／停止，唤醒后连接恢复 | `fbeb75f3b` / `793a84d82` | 经 `handle_power_event(WillSleep / DidWake)` 驱动真实 Gateway 与 RunManager：`WillSleep` 先关派发闸并停心跳计分，`DidWake` 进 5s `Rechecking` 核对窗；唤醒核对通过后，手动暂停 Run 严格保持 `Paused` 绝不自动继续，已受理停止即使收到迟到 `Started` 仍保持停止，挂起作业保持 `Suspended`。 | **双向 + 负对照**：① 核对窗期间 `stop` / `revoke` / `quit` 立即抢占胜出；② 漏收 `WillSleep` 直接 `DidWake` 与核对期二次休眠竞态均保住正确 `power_epoch`。 | **PASS** — `receipts/01-fault-sigstop-power-rust/receipt.json`（8/8）；`receipts/02-fault-execution-gate-rust/receipt.json`（2/2）；`receipts/03-fault-gateway-node/receipt.json`（51/51）；WebKit Group 11 | **PASS（R1/R2 S0）** — `native_power` 主线程观察者安装 0 报错（不由 cmux 调用 `pmset sleepnow`） | **PASS（142s 真机休眠）** — `sleep-manual/SLEEP-RESULT.md`（`ws-b` 手动暂停 Run 跨 142s 休眠唤醒及释流严格保持 `Paused`，`model_request_count = 1` 零新增） |
| **T10-10** | 休眠／短断线后原执行可核实且授权仍有效 | `fbeb75f3b` / `793a84d82` | 对真实 Gateway 进程发 `SIGSTOP` 触发 3 次心跳未应答进入 `ObservingDisconnected`（不 drain fail 活 Run、保留并发槽位、阻断新派发／队列出队／Relay 409），`SIGCONT` 恢复后匹配 `connection_epoch` 的 `Pong` 核对 `run_event_high_water` 一致方切回 `Connected` 并恢复原活 Run 与排队项；正常休眠唤醒核对全通自动恢复原调度。 | **双向 + 负对照**：① 失联前旧 `disconnect_epoch` Relay 请求恢复后仍拒发；② `Pong` 缺序号记 `TraceGap` 且持续阻断误清；③ 仅监督器唤醒失败不污染 Gateway `disconnect_epoch`；④ 唤醒后墙钟过期审批与作业转失效。 | **PASS** — `receipts/01-fault-sigstop-power-rust/receipt.json`（8/8）；`receipts/02-fault-execution-gate-rust/receipt.json`（2/2）；`receipts/03-fault-gateway-node/receipt.json`（51/51） | **PASS（R1/R2 S0）** — `native_power` 主线程观察者安装 0 报错（不由 cmux 调用 `pmset sleepnow`） | **PASS（142s 真机休眠）** — `sleep-manual/SLEEP-RESULT.md`（`Sleeping(1) → Rechecking(2,3) → Connected` 0 panic／0 `run_event_gap`，State ① 唤醒 136s 后仍存活，296.5s 静默流触发 undici `bodyTimeout` 诚实报错零丢记录） |
| **T10-11** | 审批与暂停、取消、重启或参数变化竞争 | `fbeb75f3b` / `793a84d82` | 审批严格绑定活 ToolCall、Run／Binding、目录身份与参数；暂停期间批准到达只更新审批状态绝不自动解除暂停；取消、到期、目录替换、参数变更或 Run 重建均使旧审批失效且不授权新动作。 | **双向 + 负对照**：① 取消先于批准 vs 批准先于取消派发前；② 暂停期批准不解暂停；③ 同 `call_id` 改参数与目标目录替换均零执行；`@fbeb75f3b` 另证 `beforeToolCall` 暂停漂移不提前登记审批。 | **PASS** — `receipts/19-composite-approvals/receipt.json`（23/23）；`receipts/13-composite-172-pause/receipt.json`（22/22）；`receipts/18-composite-stop-bounded/receipt.json`（24/24）；`@fbeb75f3b` `pnpm check` 全绿 | 接缝 ①② 覆盖（R1 S3 另实测 `dev_server` 与 `keep` 两步原生审批卡） | 不适用 |
| **T10-12** | 已取消请求迟到成功、输出和 usage | `fbeb75f3b` / `793a84d82` | 中继与工具派发在最终决策点前后分别留痕：停止前已决定的发送与已派发命令保留真实结果、退出码、输出和 usage；已停止 Run 收到迟到结果按原操作幂等摄取，绝不篡改新 Run 状态或把已停止 Run 改回成功。 | **双向 + 负对照**：① 停止早于派发点零发送／零执行；② 派发早于停止保留真实退出与记录；③ 迟到结果不影响其他 Run。 | **PASS** — `receipts/18-composite-stop-bounded/receipt.json`（24/24）；`receipts/17-composite-quit/receipt.json`（9/9） | 接缝 ①② 覆盖（真机休眠中另观察到迟到 `attempt` 记 `200 / usage 5+3=8` 而不改写 `failed` Run 状态） | 不适用 |
| **T10-13** | 命令超时、协作取消无响应、强制终止也未确认 | `fbeb75f3b` / `793a84d82` | 经 `durio-platform` 进程组监督与 `RunManager::stop_run` 有界升级：协作 `SIGTERM` 宽限期满对忽略信号成员升级 `SIGKILL`，无响应监督器／Provider 宽限后由宿主收尾；仍无法确认进程组消失时标 `Pending` 未决并继续保持 Workspace 写锁，绝不自动后台化或重跑。 | **负对照**：① 忽略 `SIGTERM` 进程组宽限满强杀；② `SIGKILL` 后仍存活或权限受限探测留 `Pending` 不伪称已收束。 | **PASS** — `receipts/04-fault-platform-pgroup/receipt.json`（104/104）；`receipts/05-fault-supervisor-pgroup/receipt.json`（53/53）；`receipts/18-composite-stop-bounded/receipt.json`（24/24） | 接缝 ①② 覆盖 | 不适用 |
| **T10-14** | PTY detach、输出截断、旧 stdin 在重启后到达 | `fbeb75f3b` / `793a84d82` | PTY 与非交互管道严格区分；离开视图不终止进程、重连读回同一实例；输出超限截断最旧块并精确计数 `dropped_bytes`（不冒充完整输出）；重启建立新实例，指向旧实例的 stdin / resize / stop 请求一律拒绝绝不误投新进程。 | **负对照**：① 离开视图与重连；② 截断计数；③ 重启后旧实例控制全部拒收；④ WebKit Group 11 验证 `TerminalPanel` `droppedBytes: 4096` 截断提示与 1:N 重启 UI。 | **PASS** — `@fbeb75f3b` `terminal::tests::*` 全绿；`receipts/06-fault-terminal-managed-jobs/receipt.json`（6/6）；WebKit Group 11 | 接缝 ①②③ 覆盖（R1 S3/S4 另实测终端抽屉 1:N 实例 `#1/#2/#3` 展示与控制） | 不适用 |
| **T10-15** | 追加输入、改目标与暂停／停止请求同时到达 | `fbeb75f3b` / `793a84d82` | 默认并发 2（可调 1–4），3 个无关目录第 3 条入 `run_queue` FIFO（带等待原因、零上游请求），支持调序与取消，目录 A 写锁阻塞时无关目录 B 跳过直接运行；同目标运行中追加经 Pi SDK 1.4.0 严格 one-at-a-time `followUp()` 携带附件与 `.durio/rules/*.md` 在安全边界采纳；改目标 Workspace 返回 `RequiresChoice` 绝不改写原 Run 绑定；暂停／停止优先于普通追加，未消费追加显式回报 `FollowUpUnconsumed`。 | **双向 + 负对照**：① 排队取消 vs 原子认领双向竞争；② 同文本两条追问不混并、幂等键去重、暂停／停止优先、全生命周期内容清理 + FTS5 + 彻底清除 + 导出联动；③ `FollowUpAdopted` 写库失败阻断 ACK 与下一轮 Relay 发送；④ 调低并发不杀在途 Run，已释锁 `Paused` 回收名额且恢复优先同目录排队项。 | **PASS** — `receipts/15-composite-173-queue/receipt.json`（7/7）；`receipts/16-composite-173-followup/receipt.json`（4/4）；`receipts/03-fault-gateway-node/receipt.json`（51/51）；WebKit Group 11 | **PASS（R1 S2.1 + S2.2）** — 实测并发 `2/2` 队列 FIFO 上移／取消／自动出队，以及 Pi `followUp()` 3 态（`已接受 · 等安全边界再生效` → `已加入执行`、`未消费`）与 `.durio/rules/demo.md` 命中 | 不适用 |
| **T10-16** | 磁盘满或结果记录失败，但外部动作可能已生效 | `fbeb75f3b` / `793a84d82` | **3 个真实挂载 `hdiutil` HFS+ 磁盘镜像（无任何模拟探针）**：AppData / Workspace / ExternalBackup 三卷全覆盖 `statfs` 预检、动作点预检与穿过预检后真核 `ENOSPC (errno=28)` / `SQLITE_FULL (code 13)`、`StorageFullGate` 与 `StoreCorruptionGate` 严格互斥、0 B 下撤权／停止仍杀子进程、满盘异常重启归 `StorageUnavailable(DiskFull)`、腾空 `recheck()` 零自动重放。 | **负对照**：① 3 卷腾空 `recheck()` 全部 0 自动重放；② `SQLITE_IOERR_WRITE + ENOSPC` vs `+ EIO` 严格分流；③ `Settle::record` 满盘保基线与写锁；④ 满盘拒 `Enable`；⑤ `confirm_process_release` 满盘拒放手。 | **PASS** — `hdiutil-enospc/receipt.json`（3/3，sha256 `13cb27d8…`）；`receipts/10-composite-171-storage-full/receipt.json`（7/7）；`receipts/11-composite-171-store-startup/receipt.json`（27/27）；`receipts/12-composite-171-storage-gate/receipt.json`（2/2）；WebKit Group 11 | 接缝 ①②③ 覆盖（真实 OS `hdiutil` 小卷已实测） | 不适用 |
| **T10-17** | 最终回复已返回，但验证未通过或后台资源未收束 | `fbeb75f3b` / `793a84d82` | Run 状态（`Completed`）、Verification 证据结论（失败／缺口／陈旧）、改动审阅状态与后台作业／未决进程收束严格分列：Provider 最终回复或 `exit 0` 无摘要绝不等于目标验证通过，也不覆盖仍存活的 Background Job 或未收束进程占用。 | **负对照**：① `exit 0` 无测试摘要标缺口；② 校验后修改或恢复文件使旧证据陈旧；③ 来源 Run `Completed` 后独立 Background Job 仍独立列示运行与写锁。 | **PASS** — `@fbeb75f3b` `verification::*` & `jobs::*` 全绿；`receipts/07-fault-task-stop/receipt.json`（2/2）；WebKit Group 11 | 接缝 ①②③ 覆盖（R1 S3 另实测来源 Run `Completed` 后独立后台作业持续单列运行与写锁） | 不适用 |
| **T09-G5** | **票 09 G5**：一个 Run 多个追加 Turn；一条输入影响多个执行批次 | `fbeb75f3b` / `793a84d82` | 真实 Host → Gateway → Pi SDK 1.4.0 → Relay → FakeUpstream 端到端双场景验证：① **G5-a**：首轮写 `g5-trace.txt`（`STEP_1`），运行中按序提交追问追加 `STEP_2`/`STEP_3` 并复用开放批次；② **G5-b**：单条输入在暂停边界结算批次 #1 后恢复再写，跨越两个独立开放 `ChangeBatch`。 | **负对照**：① 追问采纳前不提前创建伪检查点；② 两个批次各自独立绑定真实基线与结果版本，互不覆盖。 | **PASS** — `receipts/16-composite-173-followup/receipt.json`（4/4）；`@fbeb75f3b` `pause.rs` 新增多工具重规划跨批次回归全绿 | **PASS（R1 S2.2 + R2 S1.3b）** — R1 S2.2 实测 `g5-trace.txt` 追问有序追加；R2 S1.3b 实测单输入暂停漂移重规划跨越 `Change Batch #1` 与 `Change Batch #2` | 不适用 |
| **P2-Row-1** | **跨模块（票 23，`p2.md:9`）**：宿主崩溃、休眠、Background Job 接管 | `fbeb75f3b` / `793a84d82` | 汇总 T10-03、T10-04、T10-07、T10-08、T10-09、T10-10：真实 `SIGKILL` 宿主崩溃后活 Background Job 跨 PID-1 过继重连、两段式双 token 轮换、PID 复用／篡改拒接、启动先全量占锁；真实 `SIGSTOP`/`SIGCONT` 失联核对与 `WillSleep/DidWake/Rechecking` 电源状态机。 | 涵盖全部崩溃／休眠／PID 复用／过期只停／备份防活作业篡改负对照。 | **PASS** — `receipts/01,02,03,05,06,08,09` + WebKit Group 11 + `@fbeb75f3b` `pnpm check` 2,979/0/27 | **PASS（R1 S0/S3/S4/S5 + R2 S0/S5）** — 见 [native-20261208/README.md](./native-20261208/README.md) | **PASS（142s 真机休眠，待用户签收 `p2.md`）** — 见 `sleep-manual/SLEEP-RESULT.md`（19/19 OK）；`p2.md` 暂未改写 |
| **P2-Row-2** | **责任票（票 10，`p2.md:19`）**：执行生命周期全部（磁盘满、失联、休眠、崩溃与重建、写入占用交接、多终端与后台作业、队列 FIFO 与调整） | `fbeb75f3b` / `793a84d82` | 汇总 T10-01 至 T10-17 全部 17 场景 + T09-G5 + 3 卷真实 `hdiutil` 磁盘满 + 20 组 OS 故障注入回执 + 11/11 WebKit UI 回归 + 两轮原生 `.app` + 142s 真机休眠。 | 全部 17 场景的双向顺序与负对照均具真实入口自动、OS 注入或原生 `.app` 证据。 | **PASS** — `hdiutil-enospc`（3/3）+ `receipts/summary.json`（20/20，416 passed）+ WebKit（11/11）+ `@fbeb75f3b` `pnpm check` 2,979/0/27 | **PASS（R1 + R2 组合 S0–S5 全通）** — 见 [native-20261208/README.md](./native-20261208/README.md)（R1 65/65 OK + R2 34/34 OK） | **PASS（142s 真机休眠，待用户签收 `p2.md`）** — 见 `sleep-manual/SLEEP-RESULT.md`（19/19 OK）；`p2.md` 暂未改写 |

---

## 3. 接缝 ②：多卷真实 `hdiutil` 磁盘满与 4 类 OS 故障注入明细

### 3.1 多卷真实 `hdiutil` 小卷磁盘满（3 卷全部实测通过，零模拟探针）

通过独立隔离 `git archive 355166ac5a62ec51d6919264b19966821877f9a2`（仓库外 `/private/tmp/durio-177-harness`，零改动主仓）挂载 3 枚一次性 HFS+ 稀疏磁盘镜像，驱动 Durio 真实 `SystemVolumeSpace`（`libc::statfs`）、`AppDataArea`、`CoreStore`、`BlobStore`、`StorageFullGate`、`RunManager`、Gateway + Pi SDK 1.4.0、`durio-supervisor` 与 `full_backup::create_backup_with_storage_gate`：

1. **Volume A — AppData 卷**（`Durio177App`，320 MiB HFS+，真实 `volume_id: "01000015:00000019"`，初始可用 `327,634,944 B` ≥ 256 MiB）：
   - 正常启动活跃 Run (`shell_pid=51152`) 穿过预检后，写入 `326,324,224 B` 压舱文件直至内核返回 `ENOSPC (errno=28)`，`statfs` 可用 `0 B`；
   - `BlobStore::put` 命中真实 `os error 28` → `StorageFullGate(Enospc)` 激活并列出真实 AppData 卷；
   - `CoreStore::save_model_settings` 命中真实 SQLite `DiskFull (extended_code=13, "database or disk is full")` → 归类 `DiskFull` / `StorageFullSource::SqliteFull`，**`!store.is_corrupt_halted()`**；
   - 新 `start_run` 拒绝（`磁盘空间不足`，0 新增 Run 行）；
   - 0 B 满盘下 `ModelServiceChange::Revoke` 立即经 `RevocationQuarantine` 内存封禁并杀死 `shell_pid=51152`，诚实记下 `trace_gap`；另启 Run 复填至 0 B 后显式 `stop_run` 同样成功杀死 `shell_pid=61244`；
   - 异常重启测试：v61 库在紧满盘（`avail=16,384 B`）上 `PRAGMA quick_check` 通过后 `VACUUM INTO` 命中真 `SQLITE_FULL` → 返回 **`StoreStartup::StorageUnavailable { kind: DiskFull, integrity: Passed }`**（绝非 `Damaged` 或 `SnapshotFailed`，`core.db` 字节零改动）；腾空后正常升级至 v62；
   - 腾空 + `gate.recheck()` 解封（`gen 1 → 31`），确认 **0 自动重放**。
2. **Volume B — Workspace 卷**（`Durio177Ws`，320 MiB HFS+，真实 `volume_id: "01000017:00000019"`，初始可用 `327,634,944 B`）：
   - **B1（低空间 `statfs` 预检）**：填至可用 `33,554,432 B`（< 256 MiB）→ `start_run` 拒接并列出 `Workspace` 卷、0 Run 行，腾空 `recheck()` 零重放；
   - **B2（开 `ChangeBatch` 动作点预检）**：`start_run` 穿过预检后在模型保持期填满至 `0 B (errno=28)` → 打开 `ChangeBatch` 前动作点预检拦截、`ToolCallState::NotStarted`、文件未改动；
   - **B3（穿过预检后写盘瞬间真 `ENOSPC`）**：`start_run` 与 `begin_file_capture` 预检均通过后，在 `file_baseline_captured` 钩子内填满至 `0 B (errno=28)` → 真实 `durio-supervisor` 写 `app/greet.js` 失败（`exit_code: 73`）、零伪成功，后续 `start_run` 触发 `StorageFullGate(Workspace)` 拒接，腾空 `recheck()` 零重放。
3. **Volume C — ExternalBackup 目标卷**（`Durio177Bkp`，280 MiB HFS+，真实 `volume_id: "01000019:00000019"`，初始可用 `286,674,944 B` ≈ 273 MiB ≥ 256 MiB）：
   - **C1（低空间 `statfs` 预检）**：填至可用 `209,715,200 B`（< 256 MiB）→ `create_backup_with_storage_gate` 拒接并列出 `ExternalBackup` 卷，目标目录零 `.partial`／备份目录，腾空 `recheck()` 零重放；
   - **C2（纯穿过预检的写盘瞬间真核 `ENOSPC`）**：目标卷可用 `286,674,944 B`（≥ 256 MiB，真实通过全部 3 处 `statfs` 预检），源库含 12×25 MiB = 300 MiB 引用 Blob → 备份写 Blob 中途命中真实内核 `No space left on device (os error 28)` → 触发 `StorageFullGate { source: Enospc }` 列出 `ExternalBackup` 卷、自动清理 `.partial`（`leftover=[]`）、零损坏或半成品备份提交，`recheck()` 清门禁且零自动重放。
4. **卸载清理验证**：`hdiutil-enospc/mount-after.txt` 与 `zero-residue-audit.txt` 确认 3 枚镜像全部 `hdiutil detach` 并删除，`/tmp/durio-177-*` 与 `/private/tmp/durio-177-harness` 零残留，`hdiutil info` 零 Durio 挂载。

### 3.2 4 类 OS 故障与跨票综合 `check:evidence` 回执汇总（20/20 PASS，416 通过 / 0 失败 / 8 子进程辅助 ignored）

| 序号 | 回执目录 | 覆盖范围 | 通过 / 失败 / 忽略 | `receipt.json` SHA-256 |
| --- | --- | --- | --- | --- |
| 01 | `receipts/01-fault-sigstop-power-rust` | 真实 Gateway `SIGSTOP`/`SIGCONT`、旧 `epoch` 拒发、`TraceGap`、电源边竞态 | 8 / 0 / 0 | `50f086c5ffb7fe9a975de4e021c4f7a5c99218bcfc0949b1b5a3e7235b0a7dbb` |
| 02 | `receipts/02-fault-execution-gate-rust` | `ExecutionGate` 三重代次状态机 | 2 / 0 / 0 | `48b1ba84b6b578c36e6a766b37900707460e9c59133b9eaa6d4a22778d598f8e` |
| 03 | `receipts/03-fault-gateway-node` | Gateway TS `piRuns` / `runEvents` / `control`（单调时钟、心跳、串行 `followUp`） | 51 / 0 / 0 | `f1a0f92c5bbeca80f376bd1e704a5bd3c1b21751a224ade3b483906639c51051` |
| 04 | `receipts/04-fault-platform-pgroup` | `durio-platform` 进程组 `SIGSTOP`/`SIGCONT`、挂起后停止双路径、对端凭证与 `sun_path` | 104 / 0 / 4 | `792e7853cf1f0e56a674e817f6c0164fee7f338ef1ee614726123bcbf29b52ef` |
| 05 | `receipts/05-fault-supervisor-pgroup` | `durio-supervisor` Seatbelt、专属监督器与崩溃脱离协议 | 53 / 0 / 0 | `866ea509ac7a31c16e63f060f7879fa0d925e149e3e866c26c38e6a8f4009ce8` |
| 06 | `receipts/06-fault-terminal-managed-jobs` | 20/10 四态上限、受管终端升作业、只读核验、1:N 重启、挂起后停止双策略 | 6 / 0 / 0 | `aae586df3085b9ec22eaac0f66a195332c526cdecf9b560582374a5060e2869a` |
| 07 | `receipts/07-fault-task-stop` | 专属监督器 `tmpdir` 存活、普通 `bash` 拒转后台、`stop_task` 逐项范围控制 | 2 / 0 / 0 | `6a175b2a882661beff07ec44fefc678a59c18ce048be43827c4a09a44c8dc69b` |
| 08 | `receipts/08-fault-sigkill-detached-jobs` | 真实 `SIGKILL` 重连、三类二次崩溃轮换、自然退出补录、PID 复用／篡改拒接、长 `HOME`、`stop_only`、干净 vs 强退 | 17 / 0 / 1 | `66ab22451cea6a0eeaec97d0c9c57aa2df373026781021639c712972662e66b3` |
| 09 | `receipts/09-fault-full-backup` | 完整备份多卷预检、`jobs/` 排除、运行态字段剥离、活脱离作业阻断恢复 | 17 / 0 / 0 | `0716bfd04d66edce18e1ae84d0da569bc6825d5875d2f9fc3a6b0ff924a1ae83` |
| 10 | `receipts/10-composite-171-storage-full` | `#171` 多卷预检、`SQLITE_FULL`/`IOERR_WRITE+ENOSPC`、`Settle::record`、撤权隔离、`settle_left` | 7 / 0 / 0 | `ea235dd748deea13acb5e687829f79be586a0d814c39b9b6b964c520e6074d38` |
| 11 | `receipts/11-composite-171-store-startup` | `#171` 异常重启 I/O 错归 `StorageUnavailable`、`verify_snapshot` 保留 `DiskFull`、迁移强杀恢复 | 27 / 0 / 2 | `f4a73aa60689f50e2c870517b5526055036a8f290b6c07db50108d9b7e428c52` |
| 12 | `receipts/12-composite-171-storage-gate` | 错误互斥分类器与多卷门禁代次／恢复解封 | 2 / 0 / 0 | `4d2cab76fe5fa363534b49c4bbfff6cb44b6d758b0d68c31d05ba8a8ffe0c03e` |
| 13 | `receipts/13-composite-172-pause` | `#172` 纯模型流暂停边界、释锁交接、结算失败持锁、恢复与停止／撤权双竞态 | 22 / 0 / 0 | `640b095f79fcd8f67eb8a025f2bb21855bad05860de5e78fbd538dbe3a1dfa90` |
| 14 | `receipts/14-composite-172-files` | 文件工具写入门控、未保存缓冲、暂停回滚与新批次捕获 | 29 / 0 / 0 | `34d63d6da43f6ea123c971b65ac6899495fb1b572a0d7f74bdfd2b1a561340eb` |
| 15 | `receipts/15-composite-173-queue` | `#173` 并发上限 2、3 任务 FIFO、调序取消、取消 vs 认领竞态、崩溃不自动重放、QuitPanel 冻结 | 7 / 0 / 0 | `033f38df99c0198c11ff82c0991854d4a85cb52308cf2133dd47875a76aa9e01` |
| 16 | `receipts/16-composite-173-followup` | `#173` Pi SDK 1.4.0 同文本串行 `followUp()` + 附件 + 规则 + 票 09 G5 双场景 + 清理／FTS5／导出 | 4 / 0 / 0 | `b0c539e06c296a84965b58245c064b46e45baed303aedccd666c5b2f9677d2f3` |
| 17 | `receipts/17-composite-quit` | 退出前／后派发竞态、强制退出无 panic、取消退出不复活旧请求 | 9 / 0 / 0 | `6038030a6d8309b1804c86b0caf87aff4a36030b4c94cac19d46ea5cd1e31abb` |
| 18 | `receipts/18-composite-stop-bounded` | 有界停止升级、迟到结果去重、满盘撤权停止、无响应监督器／Provider 收尾 | 24 / 0 / 1 | `501abb2087291fe3827e580cdd4f3a82778e1dfddeed9d5b1eab5eb27782f417` |
| 19 | `receipts/19-composite-approvals` | 审批与取消／暂停／目录替换／参数变化竞态 | 23 / 0 / 0 | `f0ccc8a7fe184e40960a5d01746f646fc8c7872500a5c3d9a8360d71124b4bdf` |
| 20 | `receipts/20-composite-terminal-quit` | 终端主动退出收束与残留保护 | 2 / 0 / 0 | `abe667374cb6590e0b9888f5c38bd997edb05ea0e9528da01154b13350f0ca3f` |

---

## 4. 接缝 ③：Playwright WebKit UI 布局与无障碍回归（Track B，桩证据）

- **测试引擎与范围**：真实 Playwright WebKit (`webkit-2359`) 驱动 `apps/desktop` 生产构建（Schema `v62` / Protocol `v19` 合成 IPC 桩），覆盖既有 10 组 + 新增第 11 组（执行生命周期 UI `#171`–`#176`），在 `900×640`、`1100×760`、`1280×820` × `Custard`（浅色）／`Husk`（深色）双主题下全部 **11/11 PASS**。
- **零缺陷核验**：`0` 水平溢出、`0` 异常换行／裁切／遮挡、`0` 无标签可见按钮／纯色状态点、`0` `pageErrors`、`0` `consoleErrors`、`0` `consoleWarnings`、`0` `unhandledTauriCommands`。
- **实测发现并最小修复的 3 项真实 UI 布局缺陷（已合入 `793a84d82`）**：
  1. `apps/desktop/src/chat/FloatingRunBar.tsx`：`<RunControls>` 与 `<StopButton>` 共享重复 sibling React key `{run.id}`，导致前序标签增加后重渲染泄露重复 `暂停` 按钮并将 `.du-dock` 撑高至 481px；修复为独立 key `controls:${run.id}` / `stop:${run.id}` 并同步更新单测回归保护；
  2. `apps/desktop/src/chat/FloatingRunBar.tsx`：`QueuedRunsList` 透明底渲染于 `.du-runbar-row` 外导致对话文字透出重叠；修复为不透明抬升卡片（`bg-raised border-line shadow-composer max-h-36 overflow-y-auto`）；
  3. `apps/desktop/src/TerminalPanel.tsx`：独立 `InstanceRecoveryPanel` 在 280px 限高终端抽屉中使用 `shrink-0` 致确认 `alertdialog` 提交按钮被底边裁切；修复为 `min-h-0 max-h-[75%] shrink overflow-y-auto`。
- **归档回执**（`/Users/nineofour/Durio-artifacts/170-p2-execution-lifecycle/webkit/`）：
  - `webkit/webkit-final-receipt/receipt.json`：`846fad280aeb25beb71fa3cff55906a0c655864a6a8414ef21cd3130bad563e0`
  - `webkit/webkit-final-artifacts/measurements.json`：`39e850ebc03c4651361bed05a02c6581a8b867217b2d60163e8de5f5e811c16b`
  - `webkit/webkit-final-artifacts/console-and-errors.log`：`b7be89d67de5ea9e42f6b0a54a7ef138d063ff7fa508cf7192acb4024c3bc74e`
  - `webkit/webkit-final-artifacts/sha256.txt`（含 49 张 PNG 截图在内的 51 份产物）：`db2def4c91e8c50bc10eff0872eebb5ee76e13253f8aa2f85aaaf64454753789`
  - `webkit/summary.md`：`c17e2d61c3519513b899d1e7efb4b4a7318c9b2c55b6212961e62cf6ed11ea8a`

---

## 5. 独立双轴 `code-review` 终审签收记录

| 阶段 | 审查范围 | Axis 1（编码标准／并发安全／边界） | Axis 2（规格与契约合规） | 遗留项（非阻塞） |
| --- | --- | --- | --- | --- |
| **Wave 2 终审**（board `#54` / `#45`） | `#171` + `#172` + `#173`（Schema `v60` / Wire `v16`，复审收尾 `@1edee8b91` / `@04b3c1e59`） | **PASS — 0 Blocking**（`#37` B1–B15 + R1 全部闭环，锁顺序 `pauses → live → store` 与并发不死锁回归验证） | **PASS — 0 Blocking**（`#36` #1–#8 全部闭环） | 3 + 3 条非阻塞 Optional 建议（均已记录于审查回执） |
| **Wave 5 终审**（board `#156` / `#155`） | `#174` + `#175` + `#176` 全链集成（Schema `v62` / Wire `v19`，终审 `@355166ac5`） | **PASS — 0 Blocking**（`#117` B1–B8 含 Residual B2 `UnresolvedGap` 全部闭环，零死锁／零锁逆序／零回归） | **PASS — 0 Blocking**（契约 A/B/C、P0-1–P0-9 与跨波次集成全部合规） | 2 + 2 条非阻塞 Optional 建议（均已记录于审查回执） |
| **Wave 6 Track B 增补复审**（board `#172`） | `355166ac5...793a84d82`（仅 6 个前端 UI 修复与 WebKit 测试文件，独立只读复审员 `rev-w6-ui`） | **PASS — 0 Blocking**（确认零 Rust/Gateway/Schema/Protocol 触碰、React key/CSS/overflow 修复与 WebKit 6/6 输入哈希一致） | **PASS — 0 Blocking**（3 视口 × 2 主题 48 项断言与 0 error/warning 均真实覆盖 `#177` Track B 要求） | 4 条非阻塞 Optional 建议（2 Axis 1 + 2 Axis 2，已记录于 `#172`） |
| **Round 1 后缺陷修复复审**（`@4370deecb` + `@fbeb75f3b`） | `fix/175-pong-test-drain`（`crates/supervisor/tests/supervisor.rs`）与 `fix/172-before-tool-call-replan`（9 文件，`SCHEMA_VERSION = 62`、`PROTOCOL_VERSION = 19`、`relay.rs` 未触碰） | **PASS — 0 Blocking**（锁序守恒、双端单／多工具回归、零并发死锁或未记录工具调用泄漏） | **PASS — 0 Blocking**（完全满足 `#172` 暂停恢复磁盘漂移重规划与 `#175` 测试稳定性契约，全量 `pnpm check` 2,979/0/27） | 0 Blocking 遗留 |

---

## 6. 接缝 ④：cmux 原生 `.app` 实测与用户在场真机休眠／唤醒手动确认

> **完整逐项实测记录、二进制摘要表、两轮对照与原始日志校验清单见专项归档：[native-20261208/README.md](./native-20261208/README.md)**。

### 6.1 cmux 原生 `.app` 实测结论（Round 1 + Round 2 组合全通）

- **组合结论**：**通过（PASS）** — 两轮均在隔离短路径 `HOME` 下的 ad-hoc deep-sealed debug `durio.app` 上通过 `cmux-cua` 真实驱动桌面界面（非 Tier A Apple Development 签名）：
  1. **Round 1**（`7071e2fb6`／产品 `793a84d82`，`~/Durio-artifacts/170-p2-execution-lifecycle/native/`，`evidence-sha256.txt` **65/65 OK**）：S0、S1.1、S1.2、S2.1、S2.2、S3、S4、S5 全部通过；S1.3 捕获 1 项真实 `#172` 缺陷（`beforeToolCall` 暂停漂移本地阻断未向宿主落库 `ToolCall`，触发 Relay HTTP 503 `BeginError::UnrecordedToolResult`）。
  2. **修复与门禁**：`4370deecb` + `fbeb75f3b` 完成修复、独立双轴审查（0 Blocking）与全量 `heavy.sh pnpm check`（**2,979/0/27**）。
  3. **Round 2 定向复验**（`fbeb75f3b`，`~/Durio-artifacts/170-p2-execution-lifecycle/native-r2/`，`evidence-sha256.txt` **34/34 OK**）：重新打包并 deep-seal 后跑完 `R2-S0`、`R2-S1.1`、`R2-S1.2`、`R2-S1.3`（单工具暂停漂移恢复，0 HTTP 503／0 `trace_gap`）、`R2-S1.3b`（多工具并行 `[write, edit, bash]` 暂停漂移全部 `notStarted` + 重规划写入惰性升级 `ChangeBatch #2`）与 `R2-S5`（干净退出零残留），**6/6 全部通过**，且复核 Round 1 两份清单全部完好。

### 6.2 用户在场真机休眠／唤醒手动确认实测结果（独立于自动／cmux，满足 `p2.md:9,19`「自动＋手动」门槛）

> **安全边界**：本流程由用户在场亲自操作真实 macOS 整机休眠，Agent 未调用 `pmset sleepnow`、未触碰用户真实目录；完整快照、硬件电源日志与原始日志备份归档于 `~/Durio-artifacts/170-p2-execution-lifecycle/native/sleep-manual/`（`SLEEP-RESULT.md`，`sleep-sha256.txt` **19/19 OK**）。

- [x] **观测横幅与核对窗**：`pmset-sleep-log.txt` 记录 `2026-12-08 01:26:03 +0800` 至 `01:28:25 +0800` 共 **142 秒（129 秒深度休眠）**真实硬件休眠；`sleep-manual/logs/stderr.log` 精确捕获 `Connected → Sleeping(power_epoch: 1) → Rechecking(power_epoch: 2, connection_epoch: 3) → Connected`，0 次 `ObservingDisconnected`、0 条 `run_event_gap`、0 panic；
- [x] **状态 ①（活跃推进 Run · `ws-c` `01a25188-b107…`）**：唤醒 136 秒后（`snapshot-after-wake`）仍处于 `running` 未被误杀；唤醒 163 秒后（总活跃静默 `296.5s ≈ 300s`，早于 `/__fake/release` 38.5s）命中 Node undici 300s 默认 `bodyTimeout` 如实记 `failed / model / terminated` 并保留部分输出 `SYNTHETIC_PURE_TEXT_` 与完整 `attempt`（`200 / usage 5+3=8`），零静默丢记录；
- [x] **状态 ②（手动暂停 Run · `ws-b` `01a25183-9ff8…`）**：跨休眠、唤醒与释流严格保持 `Paused`（`paused_at = 1796664072473`），**`model_request_count = 1` 零新增**；
- [x] **状态 ③（独立 Background Job · `ws-a` `01a25183-44f4…`）**：原 PID `14183` / `14184` 跨休眠全程存活且 `127.0.0.1:18771` 持续 `HTTP/1.0 200 OK / ok`；
- [x] **收尾清理**：用户经 `⌘Q` 确认干净退出后宿主先撤防再以 `SIGTERM(15)` 停止后台作业（`host.log` `"event":"shutdown","forced":false,"problems":[]`），`exit.marker` 为 0 字节，`run/`、`jobs/` 与 `pgrep` 全部零残留。

---

## 7. 零残留审计与归档校验和

- **Track A/B 零残留审计与总校验清单**：
  - `~/Durio-artifacts/170-p2-execution-lifecycle/zero-residue-audit.txt`（sha256 `cc56810fcaf4b7d610e6d9a0a726a21adb4a0aee27a5d30fc6af9aff756dfd53`）：0 枚残留 `hdiutil` 镜像、0 残留测试进程、0 残留 `/tmp` socket。
  - `~/Durio-artifacts/170-p2-execution-lifecycle/SHA256SUMS.txt`：**93/93 OK**（清单 SHA-256：`94d364b486bc29fefd4261bb89ca12a80ff509a3def091f5f2d43f815e9688ac`）。
- **原生 `.app` 与真机休眠校验清单（全部只读复核 `shasum -a 256 -c` exit 0）**：
  - Round 1 cmux：`~/Durio-artifacts/170-p2-execution-lifecycle/native/evidence-sha256.txt` — **65/65 OK**（`502b338ae3668e37889cfc5b6877cdf4a1eb786356c741e126811a7077ab0fc7`）
  - 用户真机休眠：`~/Durio-artifacts/170-p2-execution-lifecycle/native/sleep-manual/sleep-sha256.txt` — **19/19 OK**（`9bbbda5dd7de224c1db32b47a4cee0e18d40f13c922117a29f72f48ca1495757`）
  - Round 2 定向复验：`~/Durio-artifacts/170-p2-execution-lifecycle/native-r2/evidence-sha256.txt` — **34/34 OK**（`cdf5d752176001d7f2b5af8e9d35870f297694654604a006edde5047d99a4c9b`）
- **仓内治理守恒**：候选产品提交 `fbeb75f3b8ddf7706ab0262b6d614d89a70b9503`（`int/p2-execution-lifecycle-170`），`main` 未改动（`95674f638484390606c099350dee138ebaa4b16b`），`docs/acceptance/stages/p2.md` 未改动，`#170`–`#177` 维持 `State: open` 等待用户最终签收。
