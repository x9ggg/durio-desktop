# 176：崩溃脱离监督器、两段式轮换重连与启动先全量占锁

ID: 176
Type: task
Status: ready-for-agent
State: closed
Resolution: completed（2026-12-08 用户接受）
Assignee: none
Blocked by: 174, 175
Parent: 170
Stage: P2
GitHub: none
GitHub last known: not-created
Sync: pending（2026-12-08 用户接受、本地 closed／completed 并快进合入 main；远端恢复并获授权后创建真实映射并回读）
Implementation baseline: 983f7b1a5
Updated: 2026-12-08（用户接受并快进合入 main）

父规格：[170：执行生命周期全量闭环与跨模块接管（P2）](170-p2-execution-lifecycle-closing.md)（Wave 5，Blocked by [174](174-task-stop-caps-managed-jobs-and-suspend.md)、[175](175-heartbeat-disconnect-and-macos-sleep-wake.md)；**Schema `v61 → v62`**，**Wire `PROTOCOL_VERSION 18 → 19`**）。依据：[票 10 Answer](10-execution-lifecycle.md#answer)（Q2、Q5、Q6）、[票 19 Answer](19-storage.md#answer)（Q12 完整备份不含凭证）、[票 21 Answer](21-macos-deployment.md#answer)、[票 23 Answer](23-quality-and-acceptance.md#answer)、[票 25 Answer](25-isolation-route.md#answer) 与 [CODING_STANDARDS.md](../../../CODING_STANDARDS.md)。

## What to build

在 [174](174-task-stop-caps-managed-jobs-and-suspend.md) 已落地的单作业专属监督器之上，闭环 P2 跨模块门槛行「宿主崩溃、休眠、Background Job 接管」的崩溃存续与可重启安全重连协议：① 为经确认的独立 Background Job 启用 `staged → armed` 崩溃脱离存续（内置离线授权到期自停上限；普通 Run 工具仍随 EOF 停，主动退出前先持久化退出意图并 `DisableDetachOnCrash` 再停止）；② 落地带 `generation` 与 `tx_id` 的 `prepare / commit / finalize` 双 token 轮换事务（运行时 `jobs/` 排除完整备份与 Time Machine，`core.db` 绝不含明文 token），消除二次崩溃凭证失配窗口；③ 落地**先验 Supervisor 身份再查组长状态**的重连协议（支持组长自然退出时安全补录真实退出码与收束，旧 PID 复用零信号拒接，已撤权／过期走只停止通道）；④ 重构启动恢复为**先全量占锁再开放写入入口**（覆盖 `source_run_id = NULL`、无旧批次及多作业共享批次，独立实例支持人工释放），并落地完整备份运行态剥离、活作业全局恢复 blocker 及旧协议活作业升级兼容只停止通道。

## Blocked by

- [174：单作业专属监督器拓扑、任务级停止、上限与挂起收束](174-task-stop-caps-managed-jobs-and-suspend.md)
- [175：高优控制／心跳失联观测与 macOS 休眠／唤醒 5s 核对恢复](175-heartbeat-disconnect-and-macos-sleep-wake.md)

## Scope & Implementation Contracts

- **Core Store 前向迁移（`v61 → v62`，P0-9、硬化 #6）**：
  - 在 `background_job` 表新增列：`detach_stage TEXT NOT NULL DEFAULT 'none'`（`none | staged | armed | quit_disarmed`）、`detached_socket TEXT`（相对应用数据区短路径 `jobs/<16-hex>.sock`）、`reattach_token_sha256 TEXT`、`pending_token_sha256 TEXT`、`token_generation INTEGER NOT NULL DEFAULT 0`、`pending_tx_id TEXT`、`supervisor_pid INTEGER`、`supervisor_started_micros INTEGER`、`boot_id TEXT`、`reattached_at INTEGER`（**严禁在 `core.db` 存明文 token**）。
  - 在 `apps/desktop/src-tauri/src/data_area.rs` 创建 `jobs/` 私有运行时目录（`0700`、标注 Time Machine 排除，沿用 `data_area.rs:413–415`、原子安全文件打开）；`full_backup.rs` 显式排除 `jobs/` 且**完整备份导入／恢复时主动剥离或清零历史快照中的运行时重连字段**（`detach_stage`/`detached_socket`/`supervisor_pid`/`*_token_sha256`），确保旧备份快照绝不会成为活进程控制依据。
  - 新增本地轻量运行时活作业注册表（位于 `jobs/live-registry.json`，不依赖核心库可用性）：当存在存活脱离作业时，阻止在未收束前执行「从完整备份恢复」或「新建空库」（沿用 `host.rs:1097–1190` 全局 blocker，覆盖核心库损坏启动恢复壳层场景）。
  - 更新旧库逆向升级与非空 v61 → v62 迁移测试（含 `PRAGMA foreign_key_check`）。
- **Wire Protocol 与专属脱离监督器（`PROTOCOL_VERSION 18 → 19`，P0-7、P0-9、硬化 #6）**：
  - `crates/protocol/src/supervisor.rs` 新增：
    - `SupervisorCommand::EnableDetachOnCrash { job_id: String, listen_socket: String, token_sha256: String, generation: u64, grant_expires_at_ms: Option<u64> }`；
    - `SupervisorCommand::DisableDetachOnCrash { job_id: String }`（主动退出前先撤销脱离）；
    - `SupervisorCommand::Reattach { job_id: String, token: String, next_token_sha256: String, next_generation: u64, tx_id: String, stop_only: bool }`；
    - `SupervisorCommand::CommitTokenRotation { job_id: String, tx_id: String }`；
    - `SupervisorFrame::DetachReady { job_id: String, supervisor_pid: u32, supervisor_started_micros: Option<u64>, protocol_version: u32 }`；
    - `SupervisorFrame::Reattached { job_id: String, exec_id: u64, leader: u32, started_micros: Option<u64>, alive: bool, suspended: bool, exit: Option<ExecExit>, collection: Option<ProcessCollection>, buffered_output: Vec<BufferedChunk>, dropped_bytes: u64, tx_id: String }`；
  - **路径字节校验与安全边界**：
    - 校验解析后的原始 `sun_path` 字节长度含 `\0` 终止符严格 `< 104` 字节（覆盖多字节与长 `HOME` 路径），禁止启动时沿用共享路径盲目 `unlink` 存活 socket（`supervisor.rs:571–576`）；
    - 未 `armed` 的普通 Run 监督器与未接管实例仍维持 EOF `stop_all()` 与 `kill_on_drop`；仅收到 `EnableDetachOnCrash` 且返回 `DetachReady` 后解除 `kill_on_drop` 并监听 `jobs/<16-hex>.sock`（`0600`）；
    - **离线授权期限自停（P0-7）**：监督器内持有宿主下发的 `grant_expires_at_ms`，宿主离线期间到达绝对截止时间时由监督器自主收束作业进程组并保留退出事实，绝不因宿主未重启而无限延长限时授权。
  - **升级兼容只停止通道（硬化 #6）**：不同于普通监督器严格协议版本等号（`supervisor.rs:728–749`），宿主面对旧协议版本的存活脱离作业监督器时，识别兼容只停止握手（先验身份＋token 后下发受控停止并回收结果），禁止因版本升级失去对活作业的控制权。
- **两段式接管与可重启 Token 轮换事务（P0-9）**：
  - **接管 `staged → armed`**：先写入 `detach_stage = 'staged'` 与初始 `.token` 文件（原子写＋目录 `fsync`）→ 发 `EnableDetachOnCrash` → 收到 `DetachReady` 后提交 `detach_stage = 'armed'` 与监督器身份；崩溃在 `staged` 时按未脱离核对收束。
  - **轮换 `prepare / commit / finalize`**：
    1. `prepare`：宿主生成候选新 token（`next_generation`、`tx_id`），原子写并 `fsync` 目录同时保存「当前 + 候选」双 token 文件（`jobs/<job_id>.token` 与 `.next.token`）并在 `core.db` 写 `pending_token_sha256`、`pending_tx_id`；
    2. `commit`：连至已验真监督器发幂等 `Reattach { token, next_token_sha256, next_generation, tx_id }`（监督器记录接受旧／新双摘要直至收到 `CommitTokenRotation`，允许二次崩溃后宿主重试同一 `tx_id`）；
    3. `finalize`：宿主将新 token 提升为当前、`core.db` 推进 `reattach_token_sha256` 并清空 `pending_*`，向监督器发 `CommitTokenRotation` 退役旧摘要后删除旧 token 文件。
- **先验 Supervisor 再查组长状态 + 启动先全量占锁再开写入入口（P0-9）**：
  - **先验 Supervisor，再查组长**：启动恢复先核对 socket 对端身份与记录的 `supervisor_pid`/`supervisor_started_micros`（及 `boot_id`/`job_id`/instance/exec 绑定），常量时间校验 token 后查询 `Reattached`：
    - `alive == true` 且授权有效（未被 `#171` 满盘撤权隔离标记封禁）：标记已重连（含保留 `suspended` 态），回放缓冲输出与 `dropped_bytes` 缺口；
    - `alive == true` 但授权已过期或被撤销（含 `#171` 撤权隔离标记）：通过已验真监督器走 `stop_only: true` 通道安全停止作业，不放行继续运行；
    - `alive == false`（组长在崩溃期间已自然退出）：**认证通过后照常取回真实退出码／信号与收束结果**，若 `collection` 为 `Collected` 则清理 `.sock`/`.token` 并释放锁，若 `collection` 仍 `Pending` 则继续持锁直至收束；
    - `supervisor` 身份不符／旧 PID 复用／token 缺失或失败：拒绝握手、**绝不向任何未知 PID 发信号**，落 `lost` + `Pending` 持锁并保留按原授权「重启作业」入口。
  - **启动先全量占锁再开放写入入口**：重构 `store/recovery.rs` 与 `run_manager/recovery.rs:90–159`，启动恢复在开放任何新 Run／文件恢复／队列出队入口**之前**，统一扫描全部未决进程、未结算批次与可重连作业（完整覆盖 `source_run_id = NULL`、无旧批次及多作业共享旧批次，对同一 writer 与其旧批次去重登记单一冲突范围避免自互锁），全部登记至 `WriteCoordinator` 后再解锁写入入口；独立实例支持绑定自身 `instance_id` 的人工释放（且重启作业前仍核实旧实例与外部效果已处理）。
- **主动退出先禁用脱离再停止**：
  - `host/quit.rs` 确认退出时先持久化 `detach_stage = 'quit_disarmed'` 并对全部存活作业发送 `DisableDetachOnCrash`，再发 `Stop` 等待收束并清理 `.sock`/`.token`；若退出途中宿主崩溃，因已撤脱离不再复活；强制退出保留未决材料与状态。
- **前端展示（`TerminalPanel.tsx` / `terminalView.ts` / `RecoveryPanel.tsx`）**：
  - 已重连作业清晰展示「已重连（崩溃前保留）」、输出截断缺口及停止／挂起控制；独立实例未决支持人工释放与按原授权重启。

## Acceptance Criteria

- [ ] 非空 v61 核心库前向迁移到 v62 保真、`PRAGMA foreign_key_check` 零异常；完整备份归档不含 `jobs/*` 且 `core.db` 不含明文 token；从备份导入快照时剥离历史运行时重连字段，存在活作业时阻塞恢复备份／新建空库。
- [ ] 真实进程崩溃重连与二次崩溃事务测试覆盖：
  1. 普通 Run 命令在宿主 EOF 时仍立即 `stop_all()`；
  2. 已 `armed` 独立 Background Job 在宿主 `SIGKILL` 后存活，重启先验 Supervisor 身份＋token 轮换重连成功、旧 token 立即失效、可写作业在写入入口开放前即占住 `WriteCoordinator`（含 `source_run_id = NULL` 与无旧批次作业，无与旧批次自互锁）；
  3. **轮换二次崩溃**：分别在 `prepare` 后与 `commit` 后模拟宿主二次崩溃，再次重启均可幂等完成轮换并接管，不丢控制权；
  4. **崩溃期间组长自然退出**：组长已退出但监督器可验真时，重启成功补录真实退出码与收束（`Pending` 时保持持锁）；
  5. **主动退出 vs 强退**：`QuitPanel` 确认退出先 `DisableDetachOnCrash` 再停止，干净退出零残留 `.sock`/`.token` 与进程；强退保留未决记录。
- [ ] 安全与边界负对照测试覆盖：
  1. 旧 `supervisor_pid` 复用／篡改 `.token` → 拒绝重连、绝不向未知 PID 发信号、保持 `lost`/`Pending` 写锁；
  2. 离线到达 `grant_expires_at_ms` → 监督器自主停止作业；
  3. `#171` 撤权隔离标记或授权已过期 → 重启后经 `stop_only` 通道安全停止；
  4. 长／多字节 `HOME` 路径下原始 `sun_path` 字节长度（含 `\0`）超 104B 明确拒绝而非截断误绑；旧协议活作业走兼容只停止通道收束。
- [ ] 完整 `pnpm check` exit 0（含 `protocol:check`），既有测试零回退。

## Comments

- 2026-12-05：从[父规格 170](170-p2-execution-lifecycle-closing.md)拆出（Wave 5，Blocked by `174, 175`，Schema `v61 → v62`），`Status: ready-for-agent`、`State: open`、`Sync: pending`，尚未批准实施。
- 2026-12-05：经 Codex 只读源码复审（P0-6、P0-7、P0-9 与重要硬化 #6）修订：Wire 调整为 `PROTOCOL_VERSION 18 → 19`；确立 `staged → armed` 接管、`prepare/commit/finalize` 双 token 轮换事务、离线授权到期自停边界、先验 Supervisor 身份再查组长状态（修复自然退出不可达）、启动先全量占锁再开写入入口（覆盖 `source_run_id = NULL` 与多作业防自互锁）、备份导入剥离运行态＋活作业全局 blocker、原始 `sun_path` 字节核对及旧协议活作业兼容只停止通道。未修改产品代码、未提交、未推送、未写 GitHub。
- 2026-12-05：Wave 5 实现分支 `feat/176-detached-job-crash-reattach`（`eea2f73bd`）已 `--no-ff` 并入集成分支 `int/p2-execution-lifecycle-170`（产品合并提交 `eaed0ba18`，`main` 保持在 `95674f638` 未改动）。主 checkout 真实 `.githooks/pre-commit`（`scripts/agent-checks/heavy.sh pnpm check`）全量通过（exit 0，0 失败，**2,955 通过／27 ignored**：`@durio/desktop` 991、`@durio/gateway` 75、`test:fixtures` 155、`durio-desktop` 1,576／23 ignored [新增 1 项为真实 SIGKILL 子进程辅助 `sigkill_host_with_armed_detached_job_child`，由父测试拉起，零既有测试被新忽略]、`durio-platform` 104／4 ignored、`durio-protocol` 5、`durio-supervisor` 49；`SCHEMA_VERSION = 62`、`PROTOCOL_VERSION = 19`，`pnpm protocol:check` 通过）。实现与度量证据目录（3 组 RED→GREEN、CC ≤ 12、变异报告）：`/Users/nineofour/.gemini/antigravity-cli/brain/9da7d915-037a-4dcd-aca8-02e9d81f6482/scratch/evidence/176/`。保持 `State: open`，未改 `docs/acceptance/stages/p2.md`，未推送、未写 GitHub。
- 2026-12-08，用户接受并本地合入 `main`：用户显式确认接受规格 `170` 及子票 `171`–`177`（最终产品提交 `fbeb75f3b`，完整 `pnpm check` **2,979/0/27**，原生验收 S4 精确 `kill -9` 崩溃脱离／双 token 轮换重连与 S5 干净撤防全绿，详见[交付报告](../deliveries/170-p2-execution-lifecycle/README.md)与[原生验收报告](../deliveries/170-p2-execution-lifecycle/native-20261208/README.md)）。`main` 从 `95674f638` 快进至 `int/p2-execution-lifecycle-170`，本票本地置为 `closed`／`completed`；未推送、未写 GitHub。
