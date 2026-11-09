# 65：启动开发服务器并打开浏览器

ID: 65
Type: task
Status: ready-for-agent
State: closed
Resolution: completed（2026-11-09 最终候选 `78ce373d` 逐项核对后本地关闭）
Assignee: none
Blocked by: 64
Parent: 47
Stage: P1
GitHub: none
GitHub last known: not-created
Sync: pending（追加 2026-11-09 最终候选关闭记录，保留原关闭、重开、修复与复审历史；未同步远端）
Updated: 2026-11-09（最终候选逐项核对后本地关闭）
Implementation commits: 34c79249, ff107689, fe3a4c25, 42cb370d；核对修复 482671cc；方案 A 62ff1f5f, 9d35ab40；接手补测 02b4ad31, bb89791e, 819dd985；记录见本票 Delivery record（含「方案 A」更新）与[交付 README](../deliveries/65-development-server/README.md)；2026-11-07 终端生命周期修复产品 `aca3edff`

父规格：[47：P1 创建并运行](47-p1-create-and-run.md)。沿用其已确认范围、领域契约、验证规则与授权边界；编号为本地编号。

**What to build:** 区分启动、就绪、退出和未知；端口冲突不接管无关进程，浏览器打开实际服务地址。

**Blocked by:** [64：使用交互终端运行命令](64-interactive-terminal.md)。

## Acceptance criteria

- [ ] 启动项目开发服务器时记录命令、实例、实际监听地址／端口及输出，界面区分启动中、就绪、已退出、失败与未确认。
- [ ] 就绪依据与受管实例、实际服务对应，不能仅凭端口监听判定；由宿主在外部浏览器打开实际地址。
- [ ] 本机服务访问与监听例外绑定方向、端口、期限和 Run；端口被占用时不终止或接管无关进程，更换端口需相应授权生效。
- [ ] 关闭服务视图不停止进程；显式停止只针对已登记实例，进程退出或控制丢失后状态与实际结果一致。
- [ ] 验证正常启动、端口冲突、启动失败、就绪后退出和未知状态；外部浏览器打开路径可演示，完整样本可操作性由 76 判定。

## Scope and verification

跨 Run 保留服务需 66 的独立 Background Job 接管，本票不遗留隐藏后台进程。

验证沿用[父规格的 Testing Decisions](47-p1-create-and-run.md#testing-decisions)与[18 行验收映射](47-p1-create-and-run.md#18-行验收映射)；本票通过只证明本切片，不自动宣告整个 P1 通过。领域依据：[票 10](10-execution-lifecycle.md)、[票 22](22-project-workbench.md)、[票 8](08-security-boundaries.md)、[票 25](25-isolation-route.md)。以现行决议为准，原型与旧记录不覆盖父规格的收口顺序。

## Delivery record（2026-11-04，本地提交、未推送；待协调者整合核对）

实施者：Claude Code implementer 子 agent，worktree `/Users/nineofour/.codex/worktrees/durio-p1-t65/Durio-desktop`，分支 `codex/p1-65-development-server`，基线 `38a88554`。设计、证据目录与原生观察见[交付 README](../deliveries/65-development-server/README.md)。未调用模型，未读写 Keychain，未改 TCC、证书或签名；未联网安装依赖；未推送、未写 GitHub；父票 47 未改。

**提交：** `34c79249`（Seatbelt 监听例外、平台 `listening_sockets`、服务端口与就绪核对、迁移、协议、终端面板）、`ff107689`（CRAP 拆分、平台补测）、`fe3a4c25`（就绪后不再 HTTP 轮询、通配监听立即未确认、补“就绪后不回到启动中”）、`42cb370d`（存储 `record` 拆出 `view`，CRAP 10→<10）。四次 pre-commit `pnpm check` 均 PASS（`checks/pre-commit-1/2/3/4`；`pre-commit-4-no-cargo-on-path` 是一次 shell 未载入 cargo 的无效运行，保留）。

**迁移：** 新增 1 条（本分支第 25 条，首行 `-- 票 65：`）：`terminal_session.service_port`、`terminal_instance.service_address`、`terminal_instance.service_ready_at`。只给票 64 的两张终端表加列；batches／pauses／turns 三个升级夹具已整表撤掉这两张表，无需改动（本地运行通过）。集成分支第 25 条已被票 61 占用，合入时需顺延。

**协议：** `ExecutionGrant.listen: Vec<u16>`（`serde(default)`，旧记录读回为空；TS 字段 `listen`）；`StartTerminal.service_port: Option<NonZeroU16>`；`TerminalView.service: Option<ServiceView>`；新类型 `ServiceView`、`ServiceState`；新 Tauri 命令 `open_service`。控制协议 `control.rs` 与 `PROTOCOL_VERSION` 未改。平台 trait 新增 `listening_sockets`（Gateway 测试替身两处各加 3 行）。

### 设计判断（交协调者）

- 开发服务器是用户在工作台声明端口的 Terminal Session（复用票 64 实例模型）。本票没有 Agent 启动开发服务器的路径：现有 bash ToolCall 结束即收束进程组，长期服务工具需改 Gateway／run_manager（票 61 范围）。因此监听例外的归属是**该实例**（记在实例有效授权里），期限是实例存续期（profile 随进程固定），方向为入站监听——验收第 3 条字面的「Run」未落实为 Run；Agent 路径出现时按 Run 归属并按票 10 第 78 行判断写入归属（`dev server` 名称不是只读证明）。用户启动的服务沿用票 64 已接受的判断，不取 Agent 写入归属。
- Seatbelt 只能按端口强制：`(local ip/tcp "localhost:P")` 也放行通配地址 bind，且经本机 LAN 地址可连（`experiments/seatbelt-network.md`）。宿主核对实际监听地址，通配监听不算就绪、不打开浏览器、立即显示未确认；进程本身不被阻止——已披露残余。
- 浏览器打开的是核对到的实际地址；Node `listen(port,'localhost')` 在本机绑定 `::1`，故 URL 为 `http://[::1]:P/`（字面不是 `127.0.0.1`／`localhost`，但是实际 loopback 地址）。

### 验收逐项

| 验收条目                                                                                       | 结论                                     | 证据                                                                                                                                                                                                                                                                                                                                                                                            |
| ---------------------------------------------------------------------------------------------- | ---------------------------------------- | ----------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| 1 记录命令、实例、实际监听地址／端口及输出；界面区分启动中、就绪、已退出、失败与未确认         | 已证明（自动＋原生；未确认只有自动）     | 宿主 `a_dev_server_is_ready_only_once_its_own_listener_answers…`（端口、`ready_address`、输出）、`service::state` 全分支 `the_service_state_follows_the_instances_real_end…`、存储 `a_dev_server_keeps_its_port_and_only_the_first_ready_address…`；前端 `a dev server shows starting, ready, unconfirmed, exited and failed apart…`；原生 65-01／65-05、`native/65-07-core-store-readback.txt` |
| 2 就绪依据对应受管实例与实际服务，不凭端口监听；宿主在外部浏览器打开实际地址                   | 已证明（自动＋原生）                     | `a_listener_that_is_not_the_instances_own_never_makes_it_ready_and_a_stop_spares_it`（无关进程占端口并应答 HTTP→未确认、从未被请求、不打开）、`a_server_listening_beyond_loopback_is_not_ready_and_says_so`、`conclude` 用例；平台 `crates/platform/tests/listening.rs`；`open_service` 只对运行中且就绪的实例；原生 65-02（Chrome 前台、窗口标题为合成页面标题）                               |
| 3 本机访问与监听例外绑定方向、端口、期限和 Run；端口占用不终止或接管无关进程；换端口需相应授权 | 部分（例外绑定实例而非 Run，见设计判断） | 监督器 `a_listen_exception_lets_the_command_serve_its_granted_loopback_port_and_no_other`；宿主 `record.grant.listen == [port]`、`a_port_held_by_another_process_refuses_the_start_and_leaves_that_process_serving`、`a_server_that_cannot_listen_on_its_port_fails_before_it_is_ready`（私自换端口被边界拒绝）；原生 65-03                                                                     |
| 4 关闭服务视图不停止进程；显式停止只针对已登记实例；退出或控制丢失后状态与实际一致             | 已证明（自动＋原生；控制丢失只有自动）   | 停止沿用票 64 `Stop`；无关监听用例中停止后无关服务仍应答；`when_control_of_a_ready_server_is_lost_its_state_is_unconfirmed`、就绪后退出→`Exited`；原生 65-04（关闭视图后进程与监听仍在）、65-05、⌘Q 后无残留（`native/65-06`）                                                                                                                                                                  |
| 5 验证正常启动、端口冲突、启动失败、就绪后退出和未知状态；外部浏览器路径可演示                 | 已证明（完整样本可操作性由 76 判定）     | 以上用例；原生 65-01..05                                                                                                                                                                                                                                                                                                                                                                        |

### 检查与指标

- RED→GREEN：`red-seatbelt`（无效，原因见 README）、`red-seatbelt-2`→`green-seatbelt`；`red-platform`→`green-platform`；`red-host-service`→`green-host-service`；`red-ui`→`green-ui`；`red-ui-submit`→`green-ui-submit`；`red-host-service-2`→`green-host-service-2`（失败，夹具依赖核对请求）→`green-host-service-2b`。
- crapper：TS（组件纳入）`crapper-ts-2` 本票函数全部 < 10（最高 `stateText` 7，组件 ≤ 6）；Rust `crapper-rust-1` 的 `record` 12、`service::state` 10 → 拆分后 `crapper-rust-2-fe3a4c25` 仍有 `record` 10 → `42cb370d` 后 `crapper-rust-3-42cb370d` 本票函数全部 < 10（最高 `settled` 9，票 64 既有）。
- dryer：`dryer-1.txt` 无 ≥ 0.8 候选。
- mutator（副本 `scratchpad/t65m`）：平台 `mutator-platform-1`（7 存活）→ 补测后 `mutator-platform-2`，剩 3 个等价（`PROC_PIDLISTFDS` 的 arg 被忽略；字节数恒为 8 的倍数时 `<=0`↔`<=1`；truncate 失效时多余零项不是 socket）；`service.rs` `mutator-service-1/2/3` 全 KILLED，但 `>=`→`>`（期限边界）手工复跑存活（`manual-mutants/service-line-125.txt`，连续时间上等价），`ready = true`→`false` 手工复跑原先存活、补用例后 KILLED（`service-line-133.txt`）——mutator 在高负载下给出过假 KILLED。`publish` 的 `!=`→`==` 手工变异由稳定期不通知断言杀死。`seatbelt.rs` 改动行无变异点。

### 未覆盖、偏差与继续条件

- 原生未观察：通配监听、无关进程占端口、控制丢失（均有自动用例）；`fe3a4c25` 的“就绪后不再轮询”修改晚于原生观察（原生构建为 `ff107689`），未重做原生观察。
- TDD 偏差：存储 `set_service_ready` 随骨架先写，其用例与 `service::state` 全分支用例事后补写（无 RED）；`red-host-service` 之后改过两处测试夹具（README）。
- 限制：就绪后只核对监听归属，不再确认 HTTP 仍应答；从端口检查到服务 bind 之间端口被抢占时，服务自身 bind 失败或核对不归属——不会误判就绪。
- 残留风险：用例在停止服务前失败时（RED、变异体），测试进程结束后合成服务 `serve.pl` 曾成为 PPID 1 的孤儿（6 个，已按 PID 结束，`checks/orphans-cleanup.txt`）；通过的运行无残留，原生 ⌘Q 无残留。监督器随测试进程消失而未收束会话的原因未查明，可能与票 64 的监督器关闭路径或票 72 有关，交协调者判断。
- 无待授权项（真实浏览器打开为本次授权内的本机地址外部动作，未读取浏览器数据）。

### 核对更正（2026-11-04，协调者核对意见三项；上文原句保留）

- **验收 ③ 是确定缺口，不是限制。** 上文「设计判断」中「例外的归属是该实例」不被接受：依据 47 第 37／132 行与票 66 ①③，65 须提供 Agent 在 Run 内启动开发服务器的路径，例外绑定该 Run、随 Run 结束失效，未接管时按原 Run 收束。Agent 怎样登记服务，现行决议没有确定（票 10 只要求「明确注册为相应受管对象」），会改变 Pi 工具集或产品行为。按指示停在设计问题：三方案（新增宿主工具 `dev_server`／bash 上显式服务声明／Agent 提出、用户确认）及共用部分、对 61 与授权的影响、对 66 的接口见[交付目录 `design-question.md`](../deliveries/65-development-server/design-question.md)，待 HITL；本分支不含其实现。验收 ③ 维持「未证明（Run 绑定缺口）」。
- **serve.pl 孤儿是产品退出路径缺陷，测试失败时的孤儿属于同一机制。** 宿主持有的监督器句柄是 `kill_on_drop(true)` 的 `Child`，在 `run_channel` 任务里；运行时一丢弃，监督器就被 SIGKILL，来不及收束交互会话。旧 `Terminals::close` 只发关闭原因、不等待，`Host::shutdown` 之后进程立即退出，因此应用退出时仍在运行的开发服务器会成为孤儿（`checks/red-host-quit`）。修复 `482671cc`：`close` 改为 async，等各实例记下结局（有上限）→ `checks/green-host-quit`；测试夹具 `Fx` 的 `Drop` 按组长收回仍未结束的实例（`orphan-diagnosis/fixture-drop-after-panic.txt`）。机制与对照见 `orphan-diagnosis/README.md`。上文「监督器…原因未查明」一句撤回。范围外观察：Run 一次性命令在应用退出时可能有同类竞态，交协调者判断。
- **原生观察重做**：`fe3a4c25`、`482671cc` 之后的观察见下（`native-2/`）。

## Delivery record 更新：方案 A（2026-11-05，接手 implementer；本地提交、未推送；待协调者整合核对）

前任 implementer 在用户裁定（`design-question.md` 末节，2026-11-04 HITL：方案 A；监听例外走票 57 按端口审批、可存为 Workspace 规则、不默认授予；`start` 在就绪／失败／60 s 期限返回、服务继续运行；保留／接管归 66）后实现了 `62ff1f5f`、`9d35ab40` 并取得 RED／GREEN、手工变异与 `native-2/` 原生观察，但未写记录即失联。接手 implementer（Claude Code 子 agent，同一 worktree 与分支）在 HEAD `9d35ab40` 核对未提交改动与 `native-2/` 四个文件的 SHA-256 与协调者快照一致后接手，原样保留全部证据。设计与证据索引见[交付 README「方案 A」一节](../deliveries/65-development-server/README.md)。未调用模型，未读写 Keychain，未改 TCC、证书或签名；未推送、未写 GitHub；父票 47 未改；未合并集成分支。

**提交（方案 A）：** `62ff1f5f`（`dev_server` 工具、Gateway 交接、宿主服务路径、监听审批与规则、Run 归属实例与收束、迁移、协议 7→8、前端）、`9d35ab40`（`approve_access` CRAP 10→<10、`held_run` 去重、补 Gateway 断开与 shell 不得监听两个用例）、`02b4ad31`（接手补测：应用退出时 Run 的服务被收束；期限内未监听以未确认返回；只加测试）、`bb89791e`（接手补测：杀死修正口径 mutator 的 4 个存活变异；只加测试，另把 `terminal::service::owned` 放宽为 `pub(super)` 供测试调用、改正 `macos.rs` 一句与实测不符的注释）、`819dd985`（接手补测：再杀死 3 个存活变异，含等结论时实例记录读不出来的缺口路径；只加测试）。pre-commit `pnpm check`：`checks/pre-commit-7`（62ff1f5f）、`pre-commit-8`（9d35ab40）、`pre-commit-9`（02b4ad31）、`pre-commit-10`（bb89791e）、`pre-commit-12`（819dd985）均 PASS；`pre-commit-11` 是同一暂存树的第一次提交：`pnpm check` 读工作区，未暂存、尚未格式化的本票票据使 `docs:check` 失败，提交未发生，原样保留；`pre-commit-6-failed-flake` 是 62ff1f5f 首次提交时负载下的偶发失败（见下），原样保留。`checks/merge-1` 是合入 `37ea5944` 的 `8015b74f` 的 pre-commit（PASS）。

**迁移：** 方案 A 新增 1 条（本票共 2 条，均首行 `-- 票 65：`）：`terminal_instance.run_id`（实例归属的 Run），并重建 `workspace_rule` 使规则可以是监听规则（`action = 'listen'`、路径 `localhost:<port>`）。合入集成分支时与其他票的迁移一同顺延。

**协议／共享接口：** `PROTOCOL_VERSION` 7→8；`RunEvent::ServiceRequested { callId, modelCallId, request }`（宿主以同一结果帧回复）；新类型 `ServiceRequest`（`start {command, port, purpose}`／`stop {instanceId}`／`status {instanceId}`）；`AccessAction::Listen`（TS `"listen"`）；`TerminalInstanceView.owner: InstanceOwner`（`user`／`run {runId}`）。Pi 工具集 7→8（`packages/gateway/src/devServer.ts`、`piRuns.ts`），假上游新增 `durio-fake:dev-server`／`unready-dev-server`。与票 61 冲突面：`run_manager.rs`、`control.rs`、Gateway 工具注册。

### 方案 A 逐项

| 裁定项                                                                             | 结论                                   | 证据                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                  |
| ---------------------------------------------------------------------------------- | -------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| 1 宿主内置工具 `dev_server`（start／stop／status）                                 | 已证明（自动＋原生）                   | Gateway `dev_server is declared with its background semantics and its actions`、`a start is handed to the host as a service request…`、`a start the host could not confirm and a host failure both reach Pi as failed results`（`checks/red                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                           | green-gateway-service`）；宿主 `stop_and_status_reach_only_the_runs_own_server_and_the_workbench_cannot_restart_it`、控制表 `dev_server` 行（`checks/red | green-run-service`）；原生 `native-2/65-a02`、`65-a03`（ToolCall `dev_server` exit 0） |
| 2 监听例外走票 57 越界审批，按端口，可存为 Workspace 规则、下次重验，不默认授予    | 已证明（自动＋原生；存为规则只有自动） | `an_agent_starts_a_dev_server_on_an_approved_port_and_the_run_end_collects_it`（审批资源恰为 `localhost:<port>`、授权 `listen == [port]`）、`a_listen_rule_saved_with_the_approval_lets_a_later_run_serve_the_same_port_without_asking`、`approvals::tests::a_listen_exception_is_one_loopback_port_covered_and_widened_only_by_that_port`、`store::approvals::tests::an_approved_listen_exception_can_be_saved_as_a_rule_for_that_port`、`a_shell_command_that_declares_a_listen_exception_is_not_run`、`revoking_the_listen_approval_stops_the_runs_server`（同一 Run 的 shell 命令不得监听）；前端审批卡片 `a waiting approval shows the actual resources…`（`checks/red                                                                                                                                                                                                           | green-ui-service`）；原生 `65-a01`                                                                                                                       |
| 3 `start` 在就绪、失败或 60 s 期限返回实例身份、实际地址或未确认原因，服务继续运行 | 已证明（自动；就绪路径另有原生）       | 就绪：上述首个用例（结果含实例身份与 `http://127.0.0.1:<port>/`）；失败：`a_port_held_by_another_process_or_a_server_that_exits_early_is_reported_and_nothing_is_taken_over`；越出 loopback 立即未确认：`a_server_listening_beyond_loopback_is_reported_unconfirmed_to_the_agent_and_still_collected`；**期限到达**：接手补测 `a_server_not_listening_by_the_deadline_is_reported_unconfirmed_and_keeps_running_for_the_run`（`checks/green-run-service-deadline`；忽略期限的手工变异 KILLED，`compare-run-service-deadline-ignored.json`）。测试里期限为 3 s，产品常量 60 s（`terminal/service.rs` `READY_DEADLINE`）                                                                                                                                                                                                                                                                |
| 4 Run 结束且未被接管时按原 Run 收束；保留／接管入口归 66                           | 已证明（自动＋原生）                   | Run 完成：首个用例（`stop_reason` 「Run 已结束」、端口无人服务）；**记录缺口**：接手补测 `when_the_servers_record_cannot_be_read_while_waiting_the_run_stops_for_the_gap`（等结论时实例记录读不出来→按缺口停止本 Run、服务随之收束）；停止／Gateway 断开／撤销：`when_the_gateway_is_lost_the_runs_server_is_taken_down_with_it`、`revoking_the_listen_approval_stops_the_runs_server`；收束确认前保持写入归属：`terminal::tests::what_a_run_instance_holds_is_kept_until_its_collection_is_confirmed`；**应用退出**：接手补测 `a_runs_dev_server_still_running_when_the_app_quits_is_collected_not_orphaned`（`checks/green-run-service-quit`；`Terminals::close` 不等待的手工变异 KILLED，`compare-run-service-quit-close-no-wait.json`）；工作台不能重启 Run 的实例（`票 65: a dev server an agent started belongs to its run…`）；原生 `65-a03`（`collected`、信号 15）、`65-a04` |

### 原验收逐项（方案 A 之后）

| 验收条目                                                                               | 结论                                                                  | 说明                                                                                                                                                                                                        |
| -------------------------------------------------------------------------------------- | --------------------------------------------------------------------- | ----------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| 1 记录命令、实例、实际地址／端口及输出；界面区分各状态                                 | 已证明                                                                | 用户路径见上文原记录；Agent 路径记录同一组字段并另记 `run_id`（`65-a03`），Pi 收到的失败结果附实例输出末尾                                                                                                  |
| 2 就绪依据对应受管实例与实际服务；宿主在外部浏览器打开实际地址                         | 已证明（Agent 路径的浏览器打开只有自动）                              | 两条路径共用 `terminal/service.rs` 核对；浏览器打开原生只观察过用户路径（`native/65-02`），Agent 路径的实例在 Run 存续期内可用同一按钮（`open_service` 不区分归属），未原生观察                             |
| 3 本机访问与监听例外绑定方向、端口、期限和 Run；端口占用不终止或接管；换端口需相应授权 | **已证明**（上文「部分」与核对更正中的「Run 绑定缺口」由方案 A 补上） | 例外记在本 Run 的审批或重验通过的规则上，实例授权只放行该端口，期限至 Run 结束（Run 结束即收束实例，profile 随进程失效）；换端口是新的 `localhost:<新端口>`，需新的批准或规则；端口占用用例见方案 A 第 3 项 |
| 4 关闭视图不停止进程；显式停止只针对已登记实例；退出或控制丢失后状态一致               | 已证明                                                                | Agent 的 `stop`／`status` 只作用于本 Run 的实例（他 Run 的实例为「不是本 Run 启动的」且不受影响）                                                                                                           |
| 5 验证正常启动、端口冲突、启动失败、就绪后退出和未知状态；浏览器路径可演示             | 已证明（完整样本可操作性由 76 判定）                                  | 见方案 A 各项与上文原记录                                                                                                                                                                                   |

### 检查与指标（方案 A）

- RED→GREEN：`red-run-service`→`green-run-service`、`red-gateway-service`→`green-gateway-service`、`red-ui-service`→`green-ui-service`（RED 均在 `8015b74f` 上的工作区取得，失败用例即新增用例与控制表新行）。接手补测（`02b4ad31`、`bb89791e`、`819dd985`）描述的都是已实现的行为，**没有 RED**；以 GREEN＋手工变异 KILLED 证明它们能发现对应失效。其中 `02b4ad31` 的期限用例第一次运行因断言文字写错失败（产品文案是「没有在端口 P 上监听」），那次是开发中的 `cargo test`，未存证据。
- 手工变异：`m65-release-end-run`、`m65-listen-not-narrowed`、`m65-hold-dropped-at-once` 各被一个用例杀死；**`m65-end-run-before-finish` 存活**：去掉 `end_run` 里「Run 记为终态之前」的那次 `terminals.end_run` 后，紧随其后的 `release` 仍以同一原因收束，现有用例分辨不出两者（差别只在 `stop_requested_at` 与 Run `ended_at` 的先后，同一毫秒内）。未删除也未补测，交协调者判断：若 66 需要「Run 终态之前已开始收束」的顺序保证，由 66 接管入口一并钉住；否则可删去这次重复调用。
- crapper：TS（组件纳入）`crapper-ts-4`（`62ff1f5f` 之上、与最终 TS 相同）本票函数全部 < 10（最高 `createPiRuns` 8，组件 ≤ 6）；Rust `crapper-rust-6-9d35ab40` 本票函数全部 < 10（最高 9：`start_service`、`settled`、`revoke_approval` 等）。表中 `UiEvent::into_event` 14.3 不是本票改动（最后由票 61 合入）。`02b4ad31`、`bb89791e`、`819dd985` 只加测试（`owned` 只改可见性、`macos.rs` 只改注释），不改变产品函数的复杂度，未重测。
- dryer：`dryer-2`（`controls.rs`／`services.rs` 的 `live_run` 重复 1.00）→ `9d35ab40` 去重 → `dryer-3`、`dryer-4-02b4ad31`（本票全部产品文件与相关测试文件，阈值 0.8）无候选；之后 `dryer-5-bb89791e`、`dryer-6-819dd985`（另含 `approvals/tests.rs`）也无候选。
- mutator（修正口径，`checks/mutator-65-corrected/`）：共享 `CARGO_TARGET_DIR=<worktree>/target/mutator-target`、`--timeout-factor 60`、`--max-workers 1`、`--no-coverage --mutate-all`；变异行＝HEAD 上 `git blame` 属于本票提交的行（共 67 个变异点，其余改动文件无变异点）。`macos.rs`、`terminal/service.rs`、`terminal.rs`、`store/terminals.rs` 在 `02b4ad31` 上一次跑完；`run_manager/services.rs` 的第一次运行被中止（`*-aborted.txt`：变异 `services.rs:59` 使 `controls::when_the_executor_cannot_be_recorded…` 无限等待，按 60 倍基线要等约 2 小时），之后 `services.rs`、`approvals.rs`、`run_manager.rs`、`host.rs` 在 `bb89791e` 上重跑，测试命令外包 900 s 超时（`t-run.sh` 的内容与每次运行的退出码、被变异的行记在 `runs-2.log`；超时退出 124 同样记为 KILLED，逐个列在下面）。
  - 结果：共 67 个变异点，50 KILLED、17 SURVIVED：`macos.rs` 18（13／5）、`terminal/service.rs` 15（13／2）、`terminal.rs` 12（9／3）、`store/terminals.rs` 3（1／2）、`services.rs` 9（7／2）、`approvals.rs` 6（5／1）、`run_manager.rs` 3（2／1）、`host.rs` 1（0／1）。KILLED 中有 6 个是 900 s 外层超时（退出 124：`services.rs:59`、`approvals.rs:40`、`121`、`122`、`131`、`run_manager.rs:2075`），都是变异体让某个控制／审批用例无限等待；其中 `services.rs:59` 在 `checks/hang-probe-services-59.txt` 里可见超时前已有大批用例失败，`approvals.rs:122` 手工复核为单元用例立即失败（`checks/compare-s65-approvals-122-timeout.json`，KILLED）
  - 存活变异的处置：`bb89791e` 补测杀死 `macos.rs:401`（errno 预置；实测关闭全部描述符的进程 `proc_pidinfo` 返回 0 且不置 errno，僵尸与已回收进程置 ESRCH，原注释说的是僵尸，已改正）、`terminal/service.rs:219`（通配监听由核对本身判为越界）、`terminal.rs:325`（Run 的服务会话记为管道）、`store/terminals.rs:294`（视图带自己的 Workspace）；`819dd985` 补测杀死 `services.rs:193`（启动后的 Run 通知指向本 Run）、`services.rs:198`（等结论时实例记录读不出来→按缺口停止本 Run、服务随之收束）、`approvals.rs:67 0→1`（端口下界 1）。每个都在隔离副本 `scratchpad/t65-kill` 用 `check:evidence` 取得 GREEN、变异与 `compare`（`checks/green-kills*`、`mutant-m65c-*`、`compare-m65c-*.json`，均 KILLED）。
  - 等价或不处理（交协调者判断）：`macos.rs:398 *→/`（传给内核的缓冲长度变小，循环放大后结果相同，只多几次调用）、`405`（`PROC_PIDLISTFDS` 的 arg 被忽略）、`410 0→1`（字节数恒为 8 的倍数）、`418 /→*`（截断失效时多出的零项不是 socket）、`terminal/service.rs:126 >=→>`（连续时间上等价）、`terminal.rs:389`、`531` 第二个 `+→-`（停止／退出时等待上限由 3.5 s 变 1.5 s，测试里收束在 0.5 s 内完成；只是上限）、`store/terminals.rs:233`（`#[cfg(test)]` 夹具函数）。`services.rs:238`、`239` 的 KILLED 是变异后 `match` 不完整、编译失败（2–3 s 退出 101），不是测试杀死，记为无效变异体。`run_manager.rs:2522`（`record_tool_end` 的 Run 取成 call id；该行在 `62ff1f5f` 只改了借用写法，行为属票 61）在 mutator 的测试范围外由票 61 的既有用例杀死（`checks/compare-s65-run-manager-2522-2.json`，KILLED）。`host.rs:174 false→true`（打开服务地址时 `reveal`）只有原生证据：真实应用里按钮打开的是默认浏览器（`native/65-02`），自动测试要调用真实 `/usr/bin/open`，未补。
  - 旧口径（`mutator-run-service-1/2`、`mutator-platform-2`）报告 KILLED、修正口径为 SURVIVED 的有 `macos.rs:398`、`401`、`terminal.rs:389`（第二个 `+`），说明旧结果里有假 KILLED；`mutator-service-1/2/3` 中 `service.rs:125`（现 126）的假 KILLED 前任已手工发现（`manual-mutants/service-line-125.txt`）。
  - KILLED 抽样手工复核（隔离副本，`check:evidence compare`）：`terminal/service.rs:130 ready=true→false`、`terminal.rs:399 ==→!=`（`end_run` 的归属过滤）、`macos.rs:469 ||→&&` 均 KILLED，`killedBy` 为既有用例（`checks/compare-s65-*-2.json`；不带 `-2` 的三份因诊断串取了未被捕获的 `panicked` 而 INVALID，保留）。

### 范围外事实（交协调者）

- **Run 一次性命令在应用退出时存活**（`checks/probe-run-command-quit.txt`，`8015b74f` 上的工作区；`checks/probe-run-command-quit-head`，`02b4ad31`）：按 `Host::shutdown` 的顺序收束后丢弃运行时，`durio-fake:shell-slow` 的 shell 在 5 s 后仍存活，两次都复现。机制与 `482671cc` 修复前的终端相同：`RunManager::close_supervisors` 只关闭、不等待，运行时一丢弃，`kill_on_drop` 的执行监督器被 SIGKILL，来不及收束在途命令的进程组。这是 bash ToolCall（票 61／64 的 Run 执行监督器）的退出路径，不是开发服务器；Run 的 `dev_server` 实例由 `Terminals::close` 等待收束，已有用例钉住（见方案 A 第 4 项）。探针以 `#[ignore]` 留在 `run_manager/tests/stop.rs`，不影响 65 的验收；是否另开票由协调者判断。
- **`pre-commit-6` 的偶发失败**：`terminal::tests::a_dev_server_is_ready_only_once_its_own_listener_answers_and_the_browser_opens_that_address` 在「就绪后不再发请求」一句失败（`left: 1, right: 0`）。推断（未复现）：就绪之前若有两次核对请求到达服务（负载下第一次等应答超时），第二行 `request` 可能在测试取基数之后才经输出管道送达；产品在就绪后不再发 HTTP 请求（`probe(…, ready)`）。只有测试计数受影响；未改，交协调者判断是否修正夹具。

- **记录写不下时 Run 结束不停止它的服务**（接手调试中观察，未存为证据）：缺口用例的第一版把 `terminal_instance` 表改名藏起来，Run 因缺口停止后 `Terminals::end_run` 打印「停止请求没能记下，未生效：no such table: terminal_instance」，`sleep 30` 服务继续运行，直到测试结束。这是票 64 的「先记下停止请求再生效」约定；对 Run 的服务而言意味着核心库写入失败时服务会活过它的 Run（应用退出时由 `Terminals::close` 收束）。最终用例改为只让读取失败、写入可用。是否要为 Run 的服务放宽这条约定，交协调者判断。
- **缺口路径不记下 ToolCall 与模型尝试的结局**：上述用例里 `dev_server` 的 ToolCall 保持 Running、模型尝试保持 InFlight，与票 61 既有用例「the unrecorded result is not made up」的约定一致，未改。
- **可能遗留的孤儿**：修正口径重跑中 6 个变异体在 900 s 外层超时被结束；超时向进程组发 TERM，测试自建进程组里的合成命令可能成为 PPID 1 的孤儿。收尾时 PPID 1、cwd 在本 worktree 或隔离副本下的进程为 0；另有 1 个 `serve.pl`（本票独有的合成服务，cwd 是已删除的系统临时目录，启动时刻落在本票 `terminal.rs` 变异运行期间）按 PID 结束；其余 PPID 1 的合成 shell 同样在已删除的临时目录，无法归属到本票，未结束（PID 见回报）。

### 未覆盖与继续条件

- 原生未观察：Agent 路径的保存为 Workspace 规则、`stop`／`status`、浏览器打开、期限到达、应用退出（均有自动用例）；`native-2/` 对应的构建提交未被前任记录：隔离数据区 `scratchpad/t65native3` 建于 2026-11-04 22:31、截图在 23:21–23:23，晚于 `9d35ab40` 的提交（22:25），接手时工作区除文档外与 `9d35ab40` 相同；之后的提交只加测试（另一处可见性与一句注释），未重做原生观察。
- 与 66 的边界：65 不提供保留／接管入口和相关界面；Run 结束时一律按原 Run 收束。66 接管时把实例 `owner` 从 `Run` 改为 `Job` 并建立 Job 自己的授权；`dev_server` 结果里的实例身份就是接管对象。工作台对 Run 的实例拒绝重启，正是为 66 留出的边界。
- 受控自动开发下监听例外是否默认授予：用户已裁定不默认授予，按端口审批。
- 无待授权项。

## Closeout record（2026-11-05，本地关闭）

- **整合**：
  - 前任 implementer 交付用户手动路径后，协调者核对时退回两项：Run 绑定的设计问题（经 HITL 裁定为方案 A），以及应用退出时开发服务器成为孤儿（修复 `482671cc`）。
  - 方案 A 由前任实现（`62ff1f5f`、`9d35ab40`）。前任失联后，由接手 implementer 在原 worktree 核对快照，补测（`02b4ad31`、`bb89791e`、`819dd985`）并写记录（`9a58119a`）。
  - 经合并 `de90a83d` 并入集成分支，快进至 `53b2474f`。迁移最终为第 28、29 条，`PROTOCOL_VERSION` 为 8。合并 pre-commit PASS（`checks/merge-2/`）。
- **协调者核对**：
  - 原验收 ①–⑤ 都有自动用例。①②④⑤ 有用户路径的原生观察（`native/65-01`..`65-06`）。方案 A 第 1、2、4 项有 Agent 路径的原生观察（`native-2/65-a01`..`a04`）。
  - 以下只有自动证据：Agent 路径的浏览器打开（与用户路径共用 `open_service`）、保存为 Workspace 规则、期限到达、应用退出时收束。协调者判定不需补原生观察：前两项与已原生观察的路径共用同一宿主命令，后两项由真实进程用例证明。
  - `native-2` 的构建提交未被记录：截图晚于 `9d35ab40`；接手时工作区除文档外与该提交相同；之后的提交只加测试。协调者接受。
  - Rust 变异按修正口径（共享 `CARGO_TARGET_DIR`、60 倍超时、单 worker）复核，结果在 `checks/mutator-65-corrected/`：67 个位点中 7 个补测杀死，9 个等价或不处理（理由见交付 README），抽样手工复核 4 个 KILLED 均成立。
- **交接**：
  - 给[票 66](66-background-job-handoff.md)：65 不提供保留／接管入口；Run 结束一律按原 Run 收束。66 接管时把实例 `owner` 由 `Run` 改为 `Job`，并建立 Job 自己的授权；`dev_server` 结果里的实例身份即接管对象；工作台对 Run 的实例拒绝重启。
  - 给[票 73](73-window-and-quit.md)：应用退出时，Run 的一次性 bash 命令会存活 5 s 以上（`checks/probe-run-command-quit-head`）。原因是 `close_supervisors` 只关闭、不等待，属于退出协调收束的范围。
- **保留，交最终评审**：
  - 核心库写不下停止请求时，Run 结束不会停止它的服务。这是票 64「先记下再生效」的约定，接手调试时观察到，未存证据。
  - 手工变异 `m65-end-run-before-finish` 存活（同一收束调用的重复）。
  - `pre-commit-6` 的偶发失败未修。
  - 前任 mutator 按旧口径报告的 KILLED 中，至少 3 个不成立。
  - 原生观察为 ad-hoc debug 构建，不代表 Tier A。
- 本次关闭不改父票 47，不代表 P1 阶段或 18 行验收通过；未推送、未写 GitHub。

## Comments

- 2026-11-03：用户确认 29 张纵向切片后，本票作为 47 的子票在本地发布；标题、范围与直接依赖沿用已确认方案。未认领、未实施、未提交、未推送或写 GitHub，父票 47 保持不变。
- 2026-11-04：票 64 交接（协调者登记）：长期进程复用终端实例模型（`terminal_session`／`terminal_instance`、实例绑定的输入／尺寸／停止、旧实例拒绝）与监督器 `Spawn`／`Stop`／`stop_session`（组长进程组后收束整个会话，仍有成员则未确认并保持占用）；授权变化后已运行实例显示「待重启生效」（票 57）。用户终端不取 Agent 写入归属（票 09 第 46／172 行），由 Agent 启动的开发服务器是否持有写入归属须按票 10 第 78 行判断（`dev server` 名称不是只读证明）。
- 2026-11-04：前置 64 已关闭，认领实施；本票分支 `codex/p1-65-development-server`。未推送、未写 GitHub。
- 2026-11-04：implementer 交付：提交 `34c79249`、`ff107689`、`fe3a4c25`、`42cb370d`（本地，未推送）；新增迁移 1 条；协议改动见 Delivery record；State 保持 open，待协调者整合核对。
- 2026-11-04：按协调者核对意见：Run 绑定路径停在设计问题（`design-question.md`，待 HITL）；修复应用退出时开发服务器成为孤儿（`482671cc`）；原生观察重做见 `native-2/`。
- 2026-11-05：前任 implementer 失联后由接手 implementer 在原 worktree 继续（快照核对一致）；方案 A 记录、补测 `02b4ad31`、`bb89791e` 与修正口径 mutator 见 Delivery record「方案 A」更新。State 保持 open，未推送、未写 GitHub、未合并集成分支。
- 2026-11-05：merger 把集成分支 `codex/p1-remaining`（`4980eae2`）并入本票分支（`merge: integrate codex/p1-remaining into ticket 65`）。本票两条 `-- 票 65：` 迁移整体移到集成分支第 27 条（票 68）之后，保持原有先后，最终为**第 28 条**（`terminal_session.service_port`、`terminal_instance.service_address`／`service_ready_at`）与**第 29 条**（`terminal_instance.run_id`、重建 `workspace_rule` 容纳 `listen`）；集成分支对 `workspace_rule` 的定义（票 57 建表、票 59 加 `removed_at`）在重建中逐列保留，票 63、64、67、68 的迁移未引用该表。票 67／68 的两个升级夹具按迁移注释定位，现一并撤掉票 65 给终端表加的四列。`PROTOCOL_VERSION` 最终为 8。pre-commit 见 `checks/merge-2/`。
- 2026-11-05：协调者整合核对通过，本地 closed／completed，清除认领；见 Closeout record。

## 独立评审后续（2026-11-07，候选 7dfd0a07）

固定候选的 Spec 3–5、Standards 3 发现终端最终授权、撤销后输入、重启身份及 Stop／Keep 边界缺陷。本票据此重开，原验收、关闭记录及检查证据按历史保留。[双轴原始评审与修复索引](../deliveries/p1-coordinator/review-7dfd-20261107/README.md)

## 终端生命周期修复整合（2026-11-07，保持 open）

Agent Stop 在最终派发点核对并停止已登记的本 Run 实例。实际退出且进程组收束已确认才报成功。Pending、Lost 和尚未入账均报告未确认，迟到结果仍可查。

产品 `aca3edff` 随来源 `d0126703` 快进进入本地集成分支。实现已整合，待受影响独立复审。[整合记录与验证原件](../integrations/64-review-lifecycle-2026-11-07/README.md)

## Closeout record（2026-11-09，最终候选本地关闭，接受 gateway-loss 残余风险）

最终候选是 INT `78ce373d`（tree `865f0958`），产品字节与 `d530c3b2`（tree `b4ba93e8`）一致；之后 INT 只快进了 `.scratch/` 原生证据 `f6f6c36b`。当前字节上的全量依据有两份：`d530c3b2` 提交时的来源普通 hook（[日志](../../checks/review-fix-b55db383/hook-1.log)，Rust 1122／0／26 ignored，前端 421、Gateway 48、夹具 136，绑定见[整合记录](../integrations/review-fix-b55db383-2026-11-09/README.md)），以及原生核验在 `78ce373d` 本身上用独立 target 重跑的普通 hook `pnpm check`（[绑定](../../checks/native-final-run-20261109/03-ordinary-hook/hook-binding.json)，exit 0，Rust 共 1122 项 ok，其中 Desktop 990 passed／22 ignored）。下文「当前 hook」指这两份。逐票判定依据[关票审计](../deliveries/p1-coordinator/TICKET-AUDIT.md)与[协调者日志](../deliveries/p1-coordinator/COORDINATOR-LOG.md)。

| 验收项                                                         | 适用证据                                                                                                                                                               |
| -------------------------------------------------------------- | ---------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| 1 记录命令、实例、实际地址／端口及输出；界面区分各状态         | Delivery record「原验收逐项（方案 A 之后）」用例＋原生 `65-01..06`、`65-a01..a04`；当前 hook                                                                           |
| 2 就绪对应受管实例；宿主在外部浏览器打开实际地址               | 同上；原生 `65-02`（用户路径）；Agent 路径浏览器打开只有自动证据，完整样本由 76 判定                                                                                   |
| 3 本机访问与监听例外绑定方向、端口、期限与 Run；端口占用不接管 | 方案 A 各项及端口占用用例；当前 hook                                                                                                                                   |
| 4 关视图不停；显式停止只针对登记实例；退出或控制丢失后状态一致 | `aca3edff` 的 Agent Stop 修复（实际退出且进程组收束才报成功）；`when_the_gateway_is_lost_the_runs_server_is_taken_down_with_it` 在两份当前 hook 中均通过；残余风险见下 |
| 5 正常启动、端口冲突、启动失败、就绪后退出、未知状态           | 方案 A 各项与原记录；[变异修正](../deliveries/65-development-server/)；当前 hook                                                                                       |

- **残余风险（协调者已明文接受，COORDINATOR-LOG 第 56 步）**：`when_the_gateway_is_lost_the_runs_server_is_taken_down_with_it` 曾在 53 整合 check-1 中失败 1 次，根因未确认。那次失败发生在准备阶段（`services.rs:343` 的 dev_server 启动调用），Gateway 尚未被 kill，没有执行到第 4 项的断言；之后单跑 5/5、全量压测 16/16 通过；测试辅助已改为失败时输出 NotStarted 的原因（`8b15659e`），下次复现可区分测试问题与产品问题。[诊断](../integrations/review-fix-a9928e98-2026-11-09/gateway-loss-flake/DIAGNOSIS.md)。
- 复审映射：票头「待受影响独立复审」实际由 [review-fixed-20261107](../deliveries/p1-coordinator/review-fixed-20261107/README.md) 覆盖（含 `aca3edff`，无新发现）；测试诊断改动由 [review-8b14d6d6](../deliveries/p1-coordinator/review-8b14d6d6-20261109/) 覆盖。
- 前置：64 已于本日先行关闭。

本次关闭是 50–75 授权内的技术交付，不代表 Tier A 或 P1 整体通过（47 的 18 行中第 1、3、6、7、10、17 行未满足）。原关闭、重开、首次失败、INVALID 与存活记录均保留。未推送、未合主线、未写 GitHub。
