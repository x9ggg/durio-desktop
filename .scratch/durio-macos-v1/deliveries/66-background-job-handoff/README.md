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

## HITL 裁定实施（2026-11-05，用户裁定见 `design-question.md` 末节）

### 设计

- **Q1 采用 B**：Agent 用 `dev_server keep {instanceId}` 请求保留。
  - **协议**：新增 `ServiceRequest::Keep`、`AccessAction::Keep`；`PROTOCOL_VERSION` 从 8 升到 9。依据是项目惯例：控制帧形状一变就升版本，票 61（6→7）、票 65（7→8）都是这样做的；握手要求两端版本精确相等。
  - **审批资源**：宿主把这个实例声明为 `keep` 资源。`resolved` 写明作业将持有的授权（默认范围加上实例启动时的补充授权）和占用（端口、写入归属），不含命令原文，以免泄露秘密。
  - **永远要审批**：任何授权或规则都不覆盖 `keep`（`approvals::covered`），所以端口已由规则放行时仍要审批；`keep` 也不能保存为规则，宿主会拒绝这样的答复。
  - **不发起审批的情形**：别的 Run 的实例、不存在的实例，直接以未执行结束；已由本 Run 保留过的实例，直接返回原作业。
  - **接管**：批准后在派发点、派发锁内调用同一个 `hand_over`，作业的授权依赖这次批准。因此撤销这次批准就会停止作业，这是作业授权的撤销入口。
  - **不接管的情形**：拒绝、超时、Run 停止、缺口、Gateway 断开，都按票 57 的既有路径给出确定结局（未执行、审批失效），服务按原 Run 收束。
  - **与后续命令隔离**：`keep` 批准不进入本 Run 之后命令的授权（`effective` 过滤掉）。
  - **界面与假上游**：审批卡片标为「保留为后台作业」，不显示「保存为规则」。假上游新增场景 `agent-keeps-dev-server`。
- **Q2 采用 A**：没有改动。原生观察 `66-12` 中批次显示「尚未记录」，与此一致。
- **Q3**：Run 结束、撤销批准、删除规则三条路径合并为同一个 `stop_dependent`，停止请求写不进去时照样停止，并报告缺口。

### 证据

| 目录或文件 | 内容 |
| --- | --- |
| `red-revoke-unrecorded` → `green-revoke-unrecorded` | Q3：用触发器让停止请求写不进去后，删除规则或撤销批准都不能让服务停下（RED）→ 照样停止 |
| `red-gateway-keep` → `green-gateway-keep` | Pi 的 `dev_server` 工具：schema 增加 `keep`，`requestOf` 支持 keep（RED 时 schema 中还没有 keep） |
| `red-keep` → `green-keep` | 宿主 5 个用例。RED 时宿主的 keep 是返回「尚未实现」的桩：其中 4 个用例等不到审批，1 个得到退出码 1 而不是未执行 |
| `red-ui-keep` → `green-ui-keep` | 审批卡片。RED 后修过一处夹具：用例中的 `approval(…, keep)` 展开时把状态覆盖成了 pending，后改为只传 resources；产品文案没有改 |
| `pre-commit-3-failed-flake`、`pre-commit-4`；`pre-commit-5`（`bbd8ce22`）；`pre-commit-6-failed-unformatted-ticket`、`pre-commit-7`（`6979bcff`） | `b8f3f206` 的 pre-commit。第一次因负载下（load 约 50）`toolchain::tests::a_hung_login_shell…` 偶发失败（该用例单独运行通过，与本票无关），原样保留；重试 PASS |
| `crapper-rust-2`、`crapper-ts-3`、`dryer-3`、`mutator-66-hitl/` | 质量工具原始输出 |
| `native/66-11-keep-approval-card.png` | 真实 Pi 经假上游：先批准监听例外；`dev_server keep` 的卡片标为「等你确认 · 保留为后台作业」，写明作业的授权与占用，没有「保存为规则」 |
| `native/66-12-agent-kept-job-after-run-completed.png` | 批准后 Run completed，终端行是后台作业，仍在服务、就绪；批次「尚未记录」（Q2） |
| `native/66-13-keep-core-store-readback.txt` | 回读：两次审批（listen、keep）；作业行的来源为 `job`，`listen [65091]`；停止后 `collected`，批次结果已记录。第一次 Run 的输入因首字符被键入合成吞掉，按默认场景回复，原样记录 |

另外，`jobs::through_real_pi_an_agent_keeps_its_server_after_approval_and_it_serves_after_the_run_completes`（真实 Pi 端到端）是在实现之后补写的用例，没有 RED。

### 指标（裁定实施）

- **crapper**：`crapper-rust-2`（`b8f3f206`）中 `effective` 为 10，`bbd8ce22` 拆出 `approved_access` 后降到 7（`crapper-rust-3-cc`；因当时磁盘写满，只量了圈复杂度）。其余本次函数都低于 10。TS 见 `crapper-ts-3`。
- **dryer**：`dryer-3` 唯一的候选是 `run_manager.rs` 的 `failed()` 与测试辅助函数 `keep()`，两者都是 3 行构造函数，但构造的类型不同，属结构误报。
- **mutator**：输出在 `mutator-66-hitl/`，修正口径。
  - 中断与重跑：第一次运行跑完 `services.rs` 后，全机磁盘写满，`terminal.rs` 的输出保存为 `*-disk-full.txt`。清理本 worktree 的 target 后，用 `scripts/mutator-66-hitl-2.sh` 在 `bbd8ce22` 上重跑其余文件。
  - 结果：共 15 个变异点，14 KILLED、1 SURVIVED。存活的是 `run_manager.rs:2972 &&→||`，已由 `6979bcff` 的断言杀死（`compare-m66h-approved-access-or.json`）。
- **手工变异**：基线为 `green-jobs-hitl`，全部 KILLED。
  - `m66h-approved-access-or`：keep 批准进入之后命令的授权。
  - `m66h-granted-by-ignored`：作业授权不依赖 keep 批准，撤销批准不再停止作业。
  - `m66h-kept-job-refused`：已保留的实例再 keep 被拒。
  - `m66h-revocation-refuses-unrecorded`：规则撤销改回「记不下就不生效」。
  - `m66h-keep-saved-as-rule`：keep 可以保存为规则。
  - `m66h-keep-covered`：keep 被授权覆盖，不再审批。
