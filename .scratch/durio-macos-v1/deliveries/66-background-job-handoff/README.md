# 交付 66：将服务接管为 Background Job

分支 `codex/p1-66-background-job-handoff`，基线 `f6fe8e5c`。实施者：Claude Code implementer 子 agent。没有调用真实模型，没有读写 Keychain，没有改动 TCC、证书或签名；没有推送，没有写 GitHub。

## 设计

- **入口**：Tauri 命令 `keep_service(instanceId)`，由 `RunManager::keep_service` 处理。它在派发锁内调用 `still_running`，核对来源 Run 仍在 `live` 中，而且没有停止请求，也没有缺口。核对通过后调用 `Terminals::hand_over`。Run 结束时，同样先在这把锁内把 Run 移出 `live`，所以接管与 Run 结束互斥：接管先发生，Run 结束时就不再收束这个实例；结束先发生，接管就被拒绝，服务按原 Run 收束。界面上的按钮是「保留为后台作业」，只对仍在运行、尚未请求停止、归属 Run 的实例显示。
- **登记**：在实例表的锁内（与停止互斥）读回实例，确认没有停止请求后，向 `background_job` 写入一行，内容如下：
  - 被接管的实例（`UNIQUE`）和来源 Run；
  - 作业自己的授权 `execution_grant`，等于实例启动时的实际边界（票 25 第 146 行）；
  - `access_sources`：来源 Run 的批准改写为 `AccessSource::Job`，Workspace 规则仍记为规则。

  写入成功后才改动内存中的监督归属：`Live.run_id` 置空，`approvals` 清空，规则依赖保留。之后 `end_run`、撤销那次 Run 的批准、Agent 的 `dev_server stop/status` 都不再作用于它；删除它所依赖的规则会停止它。
- **记录失败**：写不下作业记录时接管不成立，实例仍归属原 Run，随该 Run 收束。**Run 结束时，停止请求即使记不下也照样停止，并报告缺口**（`Unrecorded::StopAnyway`，依据票 10 第 137 行）。用户停止、重启、撤销与 Agent 停止仍先记下停止请求才生效。
- **重复接管**：已是作业时返回原作业。用户启动的终端、已结束的实例、已请求停止的实例都被拒绝。
- **读取**：`InstanceOwner::Job { jobId, sourceRunId, handedOverAt, access }` 由 `LEFT JOIN background_job` 读出，实例记录本身不改写。作业不在工作台重启。
- **写入归属**：作业继续持有来源 Run 的写入归属，直到进程组确认收束（票 10 第 78 行）。因此在作业停止之前，来源 Run 的 Change Batch 没有结果；原生观察 `66-02` 中显示为「尚未记录」。见 `design-question.md` 的 Q2。
- **待重启**：顺带修正了票 65 的一个缺陷。Run 或作业的实例按该 Run 的身份形成此刻的授权（临时目录是 Run 的）再比较；此前用的是实例身份，结果总是 `restartPending: true`（`checks/red-jobs-3-restart-pending`）。
- 不提供：通用队列、作业重启、「Background Job ≤ 10」的预算、窗口关闭以外的退出协调（票 73），以及重启核对（票 72：重启后作业实例照旧记为丢失，作业行保留）。

## 证据索引（`checks/`）

| 目录或文件 | 内容 |
| --- | --- |
| `red-run-end-unrecorded` → `green-run-end-unrecorded` | 用触发器让停止请求写不进去后，Run 结束时它的服务仍存活（RED，真实失败）→ 改为照样停止 |
| `red-jobs` | 接管桩返回「尚未实现」。其中 `a_takeover_that_cannot_be_recorded…` 的失败来自夹具：表尚不存在，注入触发器时报错，**不是有效 RED**，保留原样 |
| `red-jobs-2` | 加迁移之后、接管仍是桩时重取：5 个接管用例都在断言处失败（有效 RED） |
| `red-jobs-3-restart-pending` | 修正用例夹具后，剩下的唯一失败是真实缺陷：作业一开始就被显示为待重启 |
| `green-jobs`、`green-jobs-all` | 接管实现后通过（`green-jobs-all` 含 8 个用例，作为手工变异的基线） |
| `red-ui-jobs` → `green-ui-jobs`（失败）→ `green-ui-jobs-2` | 前端：桩 RED → 第一次 GREEN 时既有的控件用例因新增的 `keep` 字段失败（原样保留）→ 补上字段后通过 |
| `pre-commit-1`、`pre-commit-2` | 两次产品提交（`a8c11147`、`44f9f942`）的 pre-commit `pnpm check`，输入为暂存树，即提交内容；均 PASS |
| `crapper-rust-1`、`crapper-ts-1/2`、`dryer-1/2` | 质量工具原始输出 |
| `mutator-66/` | 修正口径的 mutator（见下）；`scripts/mutator-66.sh`、`scripts/t-run.pl` 是所用脚本 |
| `mutant-m66-*`、`compare-m66-*.json`、`manual-mutants/` | 手工变异 7 个，全部 KILLED。`compare-m66-approvals-kept.json` 因诊断串选错，判为 INVALID，保留；`-2` 为改正后的比较 |

## 指标

- **crapper**：本票改动或新增的函数都低于 10。
  - Rust 最高为 `claim` 7、`hand_over` 7、`owner` 7；store 的 `instance` 是 9，未改。
  - TS 最高为 `terminalControls` 9、`jobStatus` 6.3；组件 `JobLine`、`KeepButton` 为 6。
  - 表中达到或超过 10 的 `on_run_event`、`into_event`、`forward_status` 不是本票改动。
- **dryer**：`dryer-1` 报告的 `jobSource`／`sourceText` 重复（1.00）已在第二次提交中消除（`dryer-2`）。剩下的 `main.rs:242-245`／`267-270` 是票 54/69 的既有代码。
- **mutator**：修正口径为共享 `CARGO_TARGET_DIR=target/mutator-target`、`--timeout-factor 60`、`--max-workers 1`、`--no-coverage --mutate-all`，变异行为本票提交的改动行，测试命令外包 600 s。
  - `terminal.rs` 的改动行上 mutator 没有找到变异点；`store/terminals.rs` 只在测试辅助函数上找到 2 个，均 KILLED。
  - `run_manager.rs` 有 6 个：`still_running` 的两处 `&&→||` SURVIVED，已由新用例杀死（手工变异 compare 判 KILLED）。
  - 两处 `delete !` 报 KILLED。`true→false`、`false→true` 两处报 KILLED，但它们改的是 `match` 分支模式，运行 2 s 即以 101 退出，与编译失败相符，按无效变异体处理。`runs.log` 没能把每次运行对应到具体变异行（工作副本不是 git 仓库），这一点如实记录。
- **手工变异**（`check:evidence compare`，全部 KILLED）：
  - `still_running` 的两处 `||`；
  - `claim` 不清除 Run 归属；
  - `claim` 保留 Run 的批准依赖；
  - `job_access` 不改写批准来源；
  - `end_run` 改回 `Refuse`；
  - 「待重启」比较改回实例身份。

## 原生观察（`native/`）

使用真实 Tauri WebView 和隔离数据区 `scratchpad/t66native`。合成项目 `scratchpad/t66project` 中只有 `serve.pl`。假上游场景 `kept-dev-server`：服务就绪后停在下一次模型调用上，放行后以一次 shell 调用结束 Run。工具链经界面「发现／确认登记」登记 Homebrew node 26.8.2／npm。

构建在 `a8c11147` 之上，工作区另含第二次提交的 TS 去重改动（只改了文案来源）。

| 文件 | 观察 |
| --- | --- |
| `66-01-run-server-keep-offered.png` | 批准监听例外后，Run 仍在执行；终端行显示「由 Run … 的 Agent 启动，Run 结束且未被接管时随之收束」，并出现「保留为后台作业」按钮 |
| `66-02-job-after-run-completed.png` | 点击保留、放行假上游后 Run **completed**（回复 `SYNTHETIC_DEV_SERVER_KEPT`）。终端行仍是「运行中」，监听例外改为由后台作业自己的授权放行；作业行显示接管自哪个 Run、独立授权和占用。Change Batch #1 显示「批次结果 尚未记录」（Q2） |
| `66-03-job-output-view.png` | 打开作业的输出视图，可见 `listening on 127.0.0.1:54591` 和请求记录。之后关闭视图，端口仍应答 200 |
| `66-05-job-stopped-collected.png` | 停止作业后显示「被信号 15 终止 · 停止请求：用户请求停止」「已收束，占用已释放」；批次随即有了结果 |
| `66-04-core-store-readback.txt` | 核心库回读：`background_job` 一行，`access_sources` 的来源为 `job`，`listen [54591]`；实例的启动来源仍是那次批准，`stop_reason` 为「用户请求停止」，`collected`；批次 `released` 且有结果行；端口此刻无人服务 |

退出应用时按 PID 结束了本次启动的应用进程（只有这一个）；假上游由其后台任务停止。

## 未覆盖与人工缺口

- 原生未观察的项：接管记录失败、重复接管、撤销规则、收束未决。它们都有自动用例，真实进程，经产品入口。
- 应用退出时作业的处理（票 73）、重启后的核对（票 72）都不在本票。
