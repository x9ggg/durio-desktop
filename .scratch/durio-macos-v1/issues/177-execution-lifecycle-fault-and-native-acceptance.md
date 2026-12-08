# 177：执行生命周期故障注入与 P2 双行双轨验收

ID: 177
Type: task
Status: ready-for-agent
State: closed
Resolution: completed（2026-12-08 用户接受）
Assignee: none
Blocked by: 171, 172, 173, 174, 175, 176
Parent: 170
Stage: P2
GitHub: none
GitHub last known: not-created
Sync: pending（2026-12-08 用户接受、本地 closed／completed 并快进合入 main；远端恢复并获授权后创建真实映射并回读）
Implementation baseline: 983f7b1a5
Updated: 2026-12-08（用户接受并快进合入 main）

父规格：[170：执行生命周期全量闭环与跨模块接管（P2）](170-p2-execution-lifecycle-closing.md)（Wave 6，最终故障注入、WebKit 回归与原生／手动双轨验收闭环；**无 Schema／无 Protocol 变更**）。依据：[P2 阶段清单](../../../docs/acceptance/stages/p2.md)、[票 10 Answer](10-execution-lifecycle.md#answer)、[票 09 Answer](09-file-git-recovery.md#answer)（G5）、[票 23 Answer](23-quality-and-acceptance.md#answer)、[测试约定](../../../docs/agents/testing.md)、[子代理编排](../../../docs/agents/orchestration.md) 与 [本地环境](../../../docs/agents/environment.md)。

## What to build

在全部执行生命周期实现票（`171`–`176`）集成并通过独立双轴 `code-review` 后，按 **17 条[票 10 验收场景](10-execution-lifecycle.md#验收场景) + 票 09 G5 + P2 两道门槛行**建立完整证据矩阵并闭环全部缺陷：① 执行真实 OS 级多故障注入自动化验收（多卷 `hdiutil` 磁盘满、`SIGSTOP` 冻结与旧派发拦截、进程组挂起后停止、`SIGKILL` 宿主强杀重连＋二次崩溃轮换＋自然退出补录＋PID 复用负对照＋长 `HOME` `sun_path` 校验）；② 扩展并跑通 Playwright WebKit 新交互面布局与无障碍回归；③ 在 cmux 中针对真实构建的 macOS `.app` bundle 执行原生验收，并在用户在场下完成真实整机休眠／唤醒手动确认；④ 产出严格分栏的交付验收报告，待用户显式接受后再登记 [P2 阶段清单](../../../docs/acceptance/stages/p2.md)两道门槛行通过。

## Blocked by

- [171：磁盘满门禁、`statfs` 多卷预检与停止／撤权保活](171-disk-full-gate-and-storage-errors.md)
- [172：派发屏障、Gateway 步边界暂停与写入占用交接](172-pause-boundary-and-write-lease-handover.md)
- [173：原子队列调度、并发上限与 Pi `followUp()` 身份协议](173-run-queue-concurrency-and-followup-turns.md)
- [174：单作业专属监督器拓扑、任务级停止、上限与挂起收束](174-task-stop-caps-managed-jobs-and-suspend.md)
- [175：高优控制／心跳失联观测与 macOS 休眠／唤醒 5s 核对恢复](175-heartbeat-disconnect-and-macos-sleep-wake.md)
- [176：崩溃脱离监督器、两段式轮换重连与启动先全量占锁](176-detached-background-job-crash-reattach.md)

## Scope & Implementation Contracts

- **结构化证据表硬要求（按 17 个 #10 场景 + G5 + 两道 P2 行逐项映射，次要澄清 #2）**：
  - 交付报告每行必须记录：**候选产品 SHA**、**真实入口触发与可观察事实**、**双向顺序／负对照结果**与**证据位置（回执或产物 SHA-256）**；严禁仅以 UI 标签、信号调用成功或测试总条数冒充生命周期语义证明。
- **轨道 A — 真实 OS 故障注入与高风险竞态自动化验证**：
  - **多卷真实 `hdiutil` 小卷磁盘满**：分别构造并填满①应用数据区卷、②Workspace 卷与③外部完整备份目标卷（至少一例先穿过或绕过 `statfs` 预检再在真实写入瞬间耗尽空间），验证 `StorageFullGate`、满盘期间停止与撤权仍可收束、满盘异常重启绝不误报损坏、腾空解封不自动重放，收尾卸载清理全部镜像。
  - **`SIGSTOP` 控制进程冻结与旧派发拦截**：冻结真实 Gateway／Supervisor 触发 5s×3 心跳失联观测态，在失联期间构造堆积旧 `epoch` 派发并 `SIGCONT`，证明旧派发被拒绝、核对后才恢复（缺序号记 `TraceGap`）。
  - **进程组挂起后停止**：分别对挂起态非写保护进程与挂起态写入进程执行停止，核验协作（`SIGTERM + SIGCONT`）与强杀（直接 `SIGKILL` 且 `forced: true`、零额外写盘）双路径。
  - **`SIGKILL` 宿主强杀、二次崩溃与负对照**：在短路径隔离 `HOME` 强杀真实 `.app`／宿主夹具，逐项实测：
    - 活 Background Job 重连与写锁先占（含 `source_run_id = NULL`）；
    - token 轮换 `prepare`/`commit` 后二次崩溃幂等恢复；
    - 崩溃期间组长自然退出（leader 消失）经可信 Supervisor 补录真实退出码；
    - 过期／已撤权作业重启走 `stop_only` 通道；
    - 旧 PID 复用与篡改 token 负对照（零信号、不误接管）；
    - 长／多字节 `HOME` 路径下原始 `sun_path` 超限拒接；
    - 干净退出（先 `DisableDetachOnCrash` 再停，零残留）vs 强制退出（保留未决材料）。
  - **跨票综合场景**：暂停释放 `WriteLease`（含批次结算失败持锁负对照与恢复获权／停止双向顺序）＋并发 2 下 3 任务 FIFO 调序取消 ＋ Pi SDK `followUp()` 同文本／带附件三态与票 09 G5 双场景 ＋ 任务级停止含关联后台资源。
- **轨道 B — Playwright WebKit UI 布局与无障碍回归**：
  - 在既有 10 组 WebKit 夹具之上新增生命周期 UI 组，在 `900×640`、`1100×760`、`1280×820` 与 Custard／Husk 双主题下断言：`StorageFullBanner`、失联／唤醒横幅、`FloatingRunBar` 队列与调序／取消按钮、对话流追加三态 meta、任务级停止逐项报告、`TerminalPanel` 挂起／重连／重启控件与 `QuitPanel` 暂停／排队分项均零横滚、零异常换行、零遮挡、无障碍标签完整且 0 console/page error。
- **轨道 C — cmux 原生 `.app` 验收 + 用户在场真机休眠手动确认**：
  - 遵循 `docs/agents/orchestration.md` 与 `docs/agents/environment.md`（独立原生验收执行者、短路径隔离 `HOME`、产物落 `~/Durio-artifacts/` 并留 SHA-256 清单、单文件 ≤ 10 MiB）；
  - 在真实 `.app` 中验证 `native_power.rs` 休眠前先关闸、唤醒后核对恢复；
  - **用户在场真机休眠手动确认（满足 `p2.md:9,19` 两行「自动＋手动」证据要求）**：
    - 休眠前构造 3 项并存状态：① 允许推进的活跃流式 Run、② 已手动暂停的 Run（`Paused`）、③ 存活的独立 Background Job；
    - 由用户执行真实整机休眠（合盖或睡眠）≥ 30 秒后唤醒解锁；
    - 实机核对并记录回读证据：活跃 Run 不被唤醒误杀且核对后恢复／正常收尾、手动暂停 Run 严格保持 `Paused` 绝不自动继续、Background Job 仍存活受监督且可停止。
- **交付报告与最终门禁**：
  - 交付报告落盘 `.scratch/durio-macos-v1/deliveries/170-p2-execution-lifecycle/README.md`（严格分栏自动测试、真实故障注入、WebKit 桩证据、cmux 原生实测与用户在场手动确认，未测项如实标「未验证」）；
  - 最终候选产品 SHA 通过 `scripts/agent-checks/heavy.sh pnpm check` exit 0（Schema `v62`、Wire `v19`，既有 **2,809 条通过用例**与 `26 ignored` 零删除、零回退）；
  - 仅在用户显式接受后，方可将 `170`–`177` 置为 `closed`/`completed` 并登记 [P2 阶段清单](../../../docs/acceptance/stages/p2.md)「执行生命周期全部（票 10）」与「跨模块：宿主崩溃、休眠、Background Job 接管（票 23）」两行通过。

## Acceptance Criteria

- [ ] 17 条[票 10 验收场景](10-execution-lifecycle.md#验收场景)、票 09 G5 及跨模块「宿主崩溃、休眠、Background Job 接管」在交付报告证据表中 100% 具名映射（含候选 SHA、真实观察事实、双向／负对照与回执路径）。
- [ ] 多卷 `hdiutil` 磁盘满、`SIGSTOP` 冻结与旧派发拦截、进程组挂起后停止双路径、`SIGKILL` 重连／二次崩溃轮换／自然退出补录／过期只停／PID 复用负对照／长 `HOME` 校验全部实测通过并留存校验和回执。
- [ ] Playwright WebKit 回归全绿（既有 10 组 + 新增执行生命周期 UI 组，0 缺陷、0 console error/warning、0 未处理 IPC）。
- [ ] cmux 原生 `.app` 验收与用户在场真机休眠手动确认完成并独立归档于 `~/Durio-artifacts/`（附 SHA-256 清单）及交付报告，自动与手动证据严格分栏。
- [ ] 最终候选产品 SHA 通过完整 `pnpm check` exit 0，Schema `v62`、Protocol `v19`，既有 **2,809 条通过用例**与 `26 ignored` 零回退。

## Comments

- 2026-12-05：从[父规格 170](170-p2-execution-lifecycle-closing.md)拆出（Wave 6，Blocked by `171`–`176`，无 Schema／无 Protocol 变更），`Status: ready-for-agent`、`State: open`、`Sync: pending`，尚未批准实施。
- 2026-12-05：经 Codex 只读源码复审（重要硬化 #1、#4、#5、#6 与次要澄清 #2）修订：补齐按 17 场景 + G5 + 两道 P2 行的结构化证据表要求、多卷真小卷（含穿过预检写满）、`SIGSTOP` 冻结旧派发拦截、挂起后停止双路径、二次崩溃轮换、组长自然退出、过期只停与长 `HOME` 校验，并同步最终版本号为 Schema `v62`、Protocol `v19`。未修改产品代码、未提交、未推送、未写 GitHub。
- 2026-12-06：Wave 6 轨道 A（真实 OS 故障注入）与轨道 B（Playwright WebKit UI 回归）执行完成，候选产品提交固定为 `int/p2-execution-lifecycle-170` @ `793a84d8236f82652070424c6891e78d258cc2ec`（`SCHEMA_VERSION = 62`、`PROTOCOL_VERSION = 19`、全量 `pnpm check` exit 0：**2,976 通过 / 0 失败 / 27 ignored**；3 卷真实 `hdiutil` 磁盘满含穿过预检写满 3/3 PASS、20 组 OS 故障注入 `check:evidence` 416/0/8 PASS、Playwright WebKit 11/11 PASS 并最小修复 3 处 UI 布局缺陷，全部 93 份外部产物归档于 `~/Durio-artifacts/170-p2-execution-lifecycle/SHA256SUMS.txt` [`sha256: 94d364b4…`] 且零残留）。交付报告已落盘 [deliveries/170-p2-execution-lifecycle/README.md](../deliveries/170-p2-execution-lifecycle/README.md)；cmux 原生 `.app` 实测因当前会话未挂载 `mcp__cmux-cua__*` 诚实标「未验证」，用户在场真机休眠／唤醒手动确认标「待用户在场执行」。本票保持 `State: open`，`docs/acceptance/stages/p2.md` 未改动。
- 2026-12-08：接缝 ④（cmux 原生 `.app` 两轮组合验收）与用户在场真机 142s 休眠／唤醒手动验证全部完成并归档至 [deliveries/170-p2-execution-lifecycle/native-20261208/README.md](../deliveries/170-p2-execution-lifecycle/native-20261208/README.md)（同步更新交付总览 [deliveries/170-p2-execution-lifecycle/README.md](../deliveries/170-p2-execution-lifecycle/README.md)）。最终候选产品提交升级至 `int/p2-execution-lifecycle-170` @ `fbeb75f3b8ddf7706ab0262b6d614d89a70b9503`（合入 `#175` 测试稳定性修复 `4370deecb` 与 `#172` S1.3 漂移重规划修复 `fbeb75f3b`，全量 `heavy.sh pnpm check` **2,979/0/27**）；四份外部校验清单全绿：`SHA256SUMS.txt`（93/93 OK）、`native/evidence-sha256.txt`（65/65 OK）、`native/sleep-manual/sleep-sha256.txt`（19/19 OK）、`native-r2/evidence-sha256.txt`（34/34 OK）。本票保持 `State: open`，`main` 与 `docs/acceptance/stages/p2.md` 未改动，等待用户签收。
- 2026-12-08，用户接受并本地合入 `main`：用户显式确认接受规格 `170` 及子票 `171`–`177`，[P2 阶段清单](../../../docs/acceptance/stages/p2.md)登记「责任：执行生命周期全部（票 10）」与「跨模块：宿主崩溃、休眠、Background Job 接管（票 23）」两道门槛行通过，`main` 从 `95674f638` 快进至 `int/p2-execution-lifecycle-170`，本票本地置为 `closed`／`completed`；未推送、未写 GitHub。
