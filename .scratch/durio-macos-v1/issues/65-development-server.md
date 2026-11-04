# 65：启动开发服务器并打开浏览器

ID: 65
Type: task
Status: ready-for-agent
State: open
Assignee: Claude Code 本地会话（2026-11-04 起由 P1 剩余票协调者派发 implementer 子 agent；分支 codex/p1-65-development-server，自集成分支 codex/p1-remaining 认领提交起）
Blocked by: 64
Parent: 47
Stage: P1
GitHub: none
GitHub last known: not-created
Sync: pending（仅本地发布；恢复后按真实映射同步正文、父子及阻塞关系）
Updated: 2026-11-04（implementer 交付，待协调者整合核对）
Implementation commits: 34c79249, ff107689, fe3a4c25, 42cb370d；核对修复 482671cc；记录见本票 Delivery record 与[交付 README](../deliveries/65-development-server/README.md)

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

## Comments

- 2026-11-03：用户确认 29 张纵向切片后，本票作为 47 的子票在本地发布；标题、范围与直接依赖沿用已确认方案。未认领、未实施、未提交、未推送或写 GitHub，父票 47 保持不变。
- 2026-11-04：票 64 交接（协调者登记）：长期进程复用终端实例模型（`terminal_session`／`terminal_instance`、实例绑定的输入／尺寸／停止、旧实例拒绝）与监督器 `Spawn`／`Stop`／`stop_session`（组长进程组后收束整个会话，仍有成员则未确认并保持占用）；授权变化后已运行实例显示「待重启生效」（票 57）。用户终端不取 Agent 写入归属（票 09 第 46／172 行），由 Agent 启动的开发服务器是否持有写入归属须按票 10 第 78 行判断（`dev server` 名称不是只读证明）。
- 2026-11-04：前置 64 已关闭，认领实施；本票分支 `codex/p1-65-development-server`。未推送、未写 GitHub。
- 2026-11-04：implementer 交付：提交 `34c79249`、`ff107689`、`fe3a4c25`、`42cb370d`（本地，未推送）；新增迁移 1 条；协议改动见 Delivery record；State 保持 open，待协调者整合核对。
- 2026-11-04：按协调者核对意见：Run 绑定路径停在设计问题（`design-question.md`，待 HITL）；修复应用退出时开发服务器成为孤儿（`482671cc`）；原生观察重做见 `native-2/`。
