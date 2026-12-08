# 174：单作业专属监督器拓扑、任务级停止、上限与进程组挂起收束

ID: 174
Type: task
Status: ready-for-agent
State: closed
Resolution: completed（2026-12-08 用户接受）
Assignee: none
Blocked by: 171, 173
Parent: 170
Stage: P2
GitHub: none
GitHub last known: not-created
Sync: pending（2026-12-08 用户接受、本地 closed／completed 并快进合入 main；远端恢复并获授权后创建真实映射并回读）
Implementation baseline: 983f7b1a5
Updated: 2026-12-08（用户接受并快进合入 main）

父规格：[170：执行生命周期全量闭环与跨模块接管（P2）](170-p2-execution-lifecycle-closing.md)（Wave 3，Blocked by [171](171-disk-full-gate-and-storage-errors.md)、[173](173-run-queue-concurrency-and-followup-turns.md)；**Schema `v60 → v61`**，**Wire `PROTOCOL_VERSION 16 → 17`**）。依据：[票 10 Answer](10-execution-lifecycle.md#answer)（Q2、Q4、Q11）、[票 08 Answer](08-security-boundaries.md#answer)、[票 25 Answer](25-isolation-route.md#answer)、[CODING_STANDARDS.md](../../../CODING_STANDARDS.md) 与 [GLOSSARY.md](../../../GLOSSARY.md)。

## What to build

在实现任务级停止、数量上限与进程组挂起的同时，**提前确立独立作业的专属单实例监督器拓扑（消除跨监督器迁移活进程不可行问题）**：① 所有可保留为独立 Background Job 的实例（Run 归属 `dev_server` 与用户受管长命令）从启动之初即运行在各自专属的单实例 supervisor 进程中（独立运行时目录，不随 Run 临时目录清理），接管前遵守原归属停止语义，接管后零迁移完成归属与独立授权交接；对非专属监督器内的普通 Run 一次性 `bash` 命令绝不伪称原地后台化；② 落地 `background_job → 历次 terminal_instance` 一对多稳定关联与真实独立授权事实源（按启动 Seatbelt profile 等价性核实 `read_only_verified`，不可证明一律按可写），解除重启限制允许按作业授权显式重启；③ 落地 `stop_task` 逐项报告与「停止任务及全部关联后台资源」、以及计入 `预约 + 运行 + 挂起 + 收束未决` 四态的 20/10 上限；④ 落地进程组 `SIGSTOP`/`SIGCONT` 挂起／继续及 POSIX 正确的「挂起后停止」双路径收束策略。

## Blocked by

- [171：磁盘满门禁、`statfs` 多卷预检与停止／撤权保活](171-disk-full-gate-and-storage-errors.md)
- [173：原子队列调度、并发上限与 Pi `followUp()` 身份协议](173-run-queue-concurrency-and-followup-turns.md)

## Scope & Implementation Contracts

- **Core Store 前向迁移（`v60 → v61`，含 1:N 历史关系与真实授权外键，P0-6、P0-7、硬化 #3）**：
  - 演进 `background_job` 表（`STRICT`）：
    - 允许 `source_run_id` 为 `NULL`（支持用户受管长命令转作业），同步更新 `InstanceOwner::Job` 与前端回读逻辑；
    - 建立 **`background_job` → 历次 `terminal_instance` 的一对多稳定关系**（新增 `terminal_instance.background_job_id` 外键或独立映射表，保留 `background_job.current_instance_id` 指向当前活跃实例；重启时保留旧实例历史记录、不因移动当前指针丢旧进程事实，且对旧实例一律拒绝输入与控制）；
    - 新增持久化独立作业授权表（或关联真实授权记录 `grant_id`）及 `workspace_id`、`command_json`、`cwd`、`write_scope_json`、`read_only_verified INTEGER NOT NULL DEFAULT 0`、`grant_expires_at INTEGER`（明确目标与撤销处置规则；旧 v60 历史行迁移时 `read_only_verified = 0` 保守按可写处理）。
  - 在 `terminal_instance` 表新增可空列 `suspended_at INTEGER` 记录进程组挂起时间。
  - 同步更新 `store/project_erasure.rs`（preview/count、leaf-first 删除顺序与活跃作业阻塞者）、Workspace 移除与完整备份清单；更新旧库逆向升级与非空 v60 → v61 迁移测试（含 `PRAGMA foreign_key_check`）。
- **单作业专属监督器拓扑（P0-6）**：
  - `run_manager/services.rs`（`dev_server`）与用户受管长命令终端**从启动即拉起各自专属的单实例 supervisor**（而非复用共享 Run supervisor 的 `Running` 表）：
    - 专属实例拥有独立运行时目录（不随 `supervisor.rs:579–588,1145` 来源 Run 临时目录被清理）；本票维持默认 `kill_on_drop` 与控制通道 EOF 停止语义（`#176` 再在其上增加崩溃存续模式）；
    - 接管前按原 Run／用户归属收束；接管为独立 Background Job 时仅切换宿主归属与独立授权记录，进程句柄、PTY／管道输出与 stop 路由完全保留；
    - 对不在专属监督器内运行的既有普通 Run 一次性 `bash` 命令，明确拒绝原地转后台（或提示用户按授权收束后新建受管长命令），绝不伪称原进程可脱离存续。
- **独立授权事实源与 `read_only_verified` 硬证明（P0-7）**：
  - 明确区分 `ExecutionGrant`（启动 profile 形状）与持久化独立作业授权记录：接管前核验启动 Seatbelt profile 等价性、全部附加可写路径、目录身份（`DirectoryIdentity`）与共享 Git 资源、以及审批／Workspace 规则有效性与期限。
  - 仅当真实启动 profile 可证明对目标 Workspace 只读（或写入范围完全不重叠）时，`read_only_verified = true` 才放行并行写入；`dev server` 名称、暂时无输出或排除检查点均绝不作为只读证明。
  - **用户终端转可写作业的原子占锁**：用户受管终端初始未持有 Run `WriteSlot`；转为可写 Background Job 前，必须先原子取得对应 `WriteScope` 占用（或先收束旧进程再持锁按作业授权重启），绝不收购已与其他活跃 writer 重叠的运行权。
  - 解除 `terminal.rs:1149` 拒绝限制：新增 `restart_background_job(job_id)`，须先核实旧实例已收束且外部效果已处理（仍未收束时拒绝），重验目录、环境与独立授权有效后在新的专属监督器中创建新 `terminal_instance`（不复用旧实例 ID、不自动建 Agent Run）。
- **任务级停止（`stop_task`）**：
  - 宿主命令 `stop_task(task_id, include_background_jobs: bool)` 精确覆盖当前 Task 的全部活跃 Run、暂停 Run 与 `run_queue` 排队项（预留 P3 派生子任务挂钩，严格排除 Session Fork 与同项目其他 Task），逐项取消／停止并返回结构化逐项报告（`stopped` / `stopping` / `cancelledQueued` / `pendingUnsettled` / `skipped` / `failed` 及原因）；`include_background_jobs = false` 单列关联作业清单，`true` 一并停止；授权撤销连带停止无条件覆盖关联作业。
- **数量上限（四态原子计入，硬化 #4）**：
  - 单处常量定义 `MAX_ACTIVE_TERMINALS = 20`、`MAX_ACTIVE_BACKGROUND_JOBS = 10`；在锁内同时计入 **`预约 + 运行 + 挂起 + 收束未决`** 四态，超限明确拒绝并报告当前计数与上限；运行中终端原地转为作业仅新增作业名额、不重复计终端名额；覆盖并发 20→21、10→11 与重启抢位负对照。
- **进程组挂起／继续与「挂起后停止」POSIX 双策略（`PROTOCOL_VERSION 16 → 17`，硬化 #4）**：
  - `crates/platform/src/lib.rs` & `group.rs`：`GroupSignal` 增加 `Suspend`（`SIGSTOP`）与 `Resume`（`SIGCONT`），仅对经 `(pid, started_micros)` 核实的已声明进程组发信号。
  - `crates/protocol/src/supervisor.rs`：新增 `SupervisorCommand::{Suspend { exec_id }, Resume { exec_id }}` 与 `SupervisorFrame::{Suspended { exec_id }, Resumed { exec_id }}`；同步 `pnpm protocol:gen`（与前端 DTO 同步）。
  - **修正 `group.rs:121–158` 挂起态停止**：被 `SIGSTOP` 冻结的进程不会响应 `SIGTERM`，因此挂起、继续与停止走同一 `exec` 状态机并定义两种有界收束策略：
    1. **可安全协作退出的非写保护挂起进程**：在同一 stop 控制代次核身后，发 `SIGTERM` 并仅为收束附发 `SIGCONT`，宽限到期升级 `SIGKILL`；
    2. **必须阻止 writer 继续推进的挂起写入进程**：在同一 stop 控制代次核身后，**直接发 `SIGKILL` 强制收束**并如实标 `forced: true`（绝不先 `SIGCONT` 放任继续写盘）。
  - ACK 仅反映观察事实（发信号成功不等于全部后代已暂停或已收束）；挂起期间**始终保留既有资源与 `WriteLease`**（阻断冲突写入与文件恢复），PTY session/PGID 差异与身份换代沿用既有 `group.rs:90–105,294–314` 收束核验。
- **前端界面（`ChatTurnControls` / `ProcessTab` / `TerminalPanel`）**：
  - 提供任务级停止及「停止任务及全部关联后台资源」入口并展示逐项报告；`TerminalPanel` 提供「转为后台作业」「挂起进程组 / 继续进程组」「按作业授权重启」按钮（带可读中文 `aria-label`），明确区分进程挂起（保写锁、不承诺冻结脱离组后代）与 Agent 暂停。

## Acceptance Criteria

- [ ] 非空 v60 核心库前向迁移到 v61 保真、`PRAGMA foreign_key_check` 零异常；旧作业默认 `read_only_verified = 0`；重启作业保留旧 `terminal_instance` 历史记录且拒绝向旧实例发送输入／控制。
- [ ] 单作业专属监督器测试证明：`dev_server` 与受管长命令各自在独立 supervisor 运行，来源 Run 结束或临时目录清理不影响已接管作业的监督通道与输出；非专属普通 `bash` 命令请求原地转后台被明确拒绝。
- [ ] 任务级停止测试证明：`stop_task(taskA, false)` 逐项停止 Task A 活跃／暂停 Run 并取消其排队 Run，不触碰 Task B 与 Session Fork 且单列关联作业；`stop_task(taskA, true)` 一并收束该作业。
- [ ] 并发上限测试覆盖 20→21 终端、10→11 作业与重启抢位（含预约／挂起／未决计入）；权限与写入占用测试证明：可写作业持有 `WriteLease`、用户终端在已有他 writer 重叠时禁止直接收购可写作业、`read_only_verified` 仅在真实只读 profile 成立。
- [ ] 进程组挂起与**挂起后停止**真实进程测试覆盖：
  1. `Suspend` 发 `SIGSTOP` 且期间保持 `WriteLease` 阻断文件恢复，`Resume` 发 `SIGCONT` 恢复；
  2. 挂起态非写进程停止经 `SIGTERM + SIGCONT` 协作收束（宽限满升 `SIGKILL`）；
  3. 挂起态写入进程停止直接核身 `SIGKILL` 且标 `forced: true`，零额外写盘；
  4. 挂起／停止并发竞态走同一 `exec` 状态机无误判。
- [ ] 完整 `pnpm check` exit 0（含 `protocol:check`），既有测试零回退。

## Comments

- 2026-12-05：从[父规格 170](170-p2-execution-lifecycle-closing.md)拆出（Wave 3，Blocked by `171, 173`，Schema `v60 → v61`），`Status: ready-for-agent`、`State: open`、`Sync: pending`，尚未批准实施。
- 2026-12-05：经 Codex 只读源码复审（P0-6、P0-7 与重要硬化 #3、#4）修订：Wire 调整为 `PROTOCOL_VERSION 16 → 17`；将单作业专属监督器拓扑与 1:N `terminal_instance` 历史关系前移至本票；明确独立授权事实源与 `read_only_verified` 严格基于启动 Seatbelt profile 等价性；补齐 POSIX「挂起后停止」双策略与四态并发上限抢位负对照。未修改产品代码、未提交、未推送、未写 GitHub。
- 2026-12-05：Wave 3 实现分支 `feat/174-task-stop-caps-managed-jobs-suspend`（`764541cfd`）已 `--no-ff` 并入集成分支 `int/p2-execution-lifecycle-170`（产品合并提交 `7ac5c3c55`，`main` 保持在 `95674f638` 未改动）。主 checkout 真实 `.githooks/pre-commit`（`scripts/agent-checks/heavy.sh pnpm check`）全量通过（exit 0，0 失败，**2,903 通过／26 ignored**：`@durio/desktop` 986、`@durio/gateway` 72、`test:fixtures` 155、`durio-desktop` 1,542／22 ignored、`durio-platform` 102／4 ignored、`durio-protocol` 5、`durio-supervisor` 41；`SCHEMA_VERSION = 61`、`PROTOCOL_VERSION = 17`，`pnpm protocol:check` 通过）。实现与度量证据目录（RED/GREEN、CC ≤ 15、74/74 变异 `KILLED`）：`/Users/nineofour/.gemini/antigravity-cli/brain/177d4ea5-b08d-4668-af4e-00084ef3e655/scratch/evidence/174/`。保持 `State: open`，未改 `docs/acceptance/stages/p2.md`，未推送、未写 GitHub。
- 2026-12-08，用户接受并本地合入 `main`：用户显式确认接受规格 `170` 及子票 `171`–`177`（最终产品提交 `fbeb75f3b`，完整 `pnpm check` **2,979/0/27**，原生验收 S3 全项 PASS，详见[交付报告](../deliveries/170-p2-execution-lifecycle/README.md)与[原生验收报告](../deliveries/170-p2-execution-lifecycle/native-20261208/README.md)）。`main` 从 `95674f638` 快进至 `int/p2-execution-lifecycle-170`，本票本地置为 `closed`／`completed`；未推送、未写 GitHub。
