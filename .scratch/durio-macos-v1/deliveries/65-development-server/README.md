# 票 65：本地交付材料

日期：2026-11-04。分支 `codex/p1-65-development-server`（自集成分支 `38a88554`），worktree `/Users/nineofour/.codex/worktrees/durio-p1-t65/Durio-desktop`。责任票：[65：启动开发服务器并打开浏览器](../../issues/65-development-server.md)；验收对应与缺口以票内 Delivery record 为准。

仅本地提交，未推送、未写 GitHub。只用临时数据区、合成项目目录与合成服务（`/usr/bin/perl`、`/usr/bin/nc`、本机 Homebrew node 的内置 `http`）；未联网安装依赖，未调用模型，未读写 Keychain，未改 TCC、证书或签名。

## 设计

| 部分 | 做法 |
| --- | --- |
| 身份 | 开发服务器是声明了端口的 Terminal Session（`StartTerminal.servicePort`，`terminal_session.service_port`），沿用票 64 的会话／实例、执行监督器、停止与收束；每次运行一个实例，重启新建实例 |
| 本机例外 | `ExecutionGrant.listen`：方向＝入站监听，端口＝会话声明的那一个，期限＝该实例（Seatbelt profile 随进程固定，实例结束即失效），归属＝该实例（记在实例的有效授权里）。profile 只多 `(allow network-bind network-inbound (local tcp "localhost:P"))`，向 loopback 的出站仍拒绝 |
| 端口占用 | 启动／重启前宿主连 `127.0.0.1:P` 与 `[::1]:P`，有进程接受连接即不启动（`端口 P 已被其他进程占用…`），不记录、不发信号；换端口＝以新端口新建会话，新端口才有例外。服务私自改用别的端口被边界拒绝（就绪前退出→失败） |
| 就绪 | 宿主按间隔（500 ms）核对：实例会话（`session_members(leader)`）里的进程在 P 上有 TCP LISTEN（`listening_sockets(pid)`，libproc `socket_fdinfo`），地址是 loopback，且宿主经该地址得到 `HTTP/` 应答。期限（60 s）内未就绪为启动中，之后为未确认并继续核对；监听越出例外（通配地址）立即为未确认；就绪后只核对监听归属（不再发请求，避免淹没服务日志），不成立立即为未确认。首次就绪的实际地址与时刻记入 `terminal_instance.service_address／service_ready_at` |
| 状态 | 宿主纯函数 `service::state`：实例结局优先——启动中／就绪（URL）／未确认（运行中未核对到、或 Lost）／已退出（曾就绪）／失败（未启动或就绪前退出）。界面只呈现 |
| 浏览器 | `open_service(instance)`：只对仍在运行、此刻核对为就绪的实例，由宿主 `/usr/bin/open http://<实际地址>/`（复用平台 `open_externally`）；URL 来自核对到的监听地址，不来自进程输出 |
| 关闭视图／停止 | 沿用票 64：关闭视图只是不显示；停止只经该实例的监督器 `Stop`，作用于已登记实例的进程组与会话 |
| 写入归属 | 用户从工作台启动，沿用票 64 已被接受的判断（用户终端不取 Agent 写入归属）；本票不提供 Agent 启动开发服务器的路径，票 10 第 78 行留给该路径 |

## 目录与证据

| 路径 | 内容 |
| --- | --- |
| `experiments/seatbelt-network.md`、`experiments/socket-fdinfo-offsets.*` | Seatbelt 网络过滤实验；`socket_fdinfo` 偏移（C 编译取得） |
| `plans/` | `check:evidence` 计划 |
| `checks/red-seatbelt` | **无效 RED**：here-string 在边界内建不了临时文件，nc 未启动，失败与例外无关；保留 |
| `checks/red-seatbelt-2` → `green-seatbelt` | 改用文件作 stdin 后，暂去掉 profile 中的 `listen(…)` 取得有效 RED（授予端口无人服务、他端口被拒）→ 恢复后通过 |
| `checks/red-platform` → `green-platform` | `listening_sockets` 桩返回空 → libproc 实现 |
| `checks/red-host-service` → `green-host-service` | 宿主 6 项（就绪与浏览器、端口占用、无关监听、改端口失败、越出 loopback、控制丢失）在骨架上失败 → 实现后通过。RED 之后改过两处夹具：perl 服务先读请求行再应答；越界用例等待含 `0.0.0.0` 的未确认 |
| `checks/red-ui` → `green-ui`、`red-ui-submit` → `green-ui-submit` | 前端服务状态、浏览器按钮、端口校验与 `submit` |
| `checks/red-host-service-2` → `green-host-service-2`（失败）→ `green-host-service-2b` | 越界立即未确认（纯函数 `conclude`）、就绪后不再发请求。第一次 GREEN 失败：就绪后退出的用例原先靠核对请求触发服务退出，改为测试自己像浏览器那样再请求一次 |
| `checks/pre-commit-*/output.txt` | 各代码提交的 pre-commit `pnpm check`（输入为暂存树＝提交内容） |
| `checks/crapper-*`、`dryer-1.txt`、`mutator-*`、`manual-mutants/` | 质量工具原始输出 |
| `native/`、`screenshots/` | 原生观察 |

## 原生观察（真实 Tauri WebView，cmux-cua，GUI 锁内）

构建：`desktop-check.sh build`（代码 `ff107689`，工作区与提交相同）；`seed` 预置隔离 HOME 与合成项目 `t65native/project/server.mjs`（Node 内置 `http`，`listen(port, 'localhost')`），经界面「发现工具链／确认登记所选」登记本机 Homebrew node 26.8.2／npm。

| 截图 | 观察 |
| --- | --- |
| 65-01 | 管道方式运行 `node server.mjs 41735`、端口 41735：「运行中 · 实例 #1 · 组长 10376」「开发服务器就绪 · 端口 41735 · 本机监听例外：入站，仅此端口，至本实例结束 · 本实例监听 [::1]:41735 并已应答 HTTP · http://[::1]:41735/」；`lsof`：node 10376 `TCP [::1]:41735 (LISTEN)` |
| 65-02 | 点「在浏览器中打开」：系统默认浏览器（Google Chrome）成为前台，窗口标题 `durio 65 sample`（合成页面的 `<title>`，`native/65-02-browser.txt`）；未读取浏览器数据、未截取浏览器窗口 |
| 65-03 | 同端口再运行一次：「端口 41735 已被其他进程占用：未启动，也不会终止或接管那个进程；改用其他端口要以新端口重新启动」，原实例仍就绪、组长不变 |
| 65-04 | 「关闭视图」后仍为运行中／就绪；`native/65-04-processes-after-view-closed.txt` 进程与监听仍在 |
| 65-05 | 「停止」：「已退出 · 被信号 15 终止 · 停止请求：用户请求停止」「开发服务器已退出 · 曾在 [::1]:41735 就绪，之后已退出」，「在浏览器中打开」禁用；进程与监听已不在 |

⌘Q 之后 `native/65-06-processes-after-quit.txt`：本 worktree 的 durio-desktop、监督器与合成服务都已退出。`native/65-07-core-store-readback.txt`：会话 `service_port` 41735、实例组长、停止原因、信号 15、`service_address` `[::1]:41735`、收束 `collected`、有效授权 `listen` `[41735]`。

原生观察中发现：就绪后每 500 ms 的 HTTP 核对把服务日志刷满（65-02 截图中的 `GET / -`），看不到浏览器的请求行；随后改为就绪后只核对监听归属（`green-host-service-2b`），该改动未重做原生观察。通配监听、无关进程占端口、控制丢失只有自动证据。

## 方案 A：Agent 经 `dev_server` 在 Run 内启动开发服务器（2026-11-04 用户裁定；2026-11-05 接手整理）

用户裁定原文见 `design-question.md` 末节。实现提交 `62ff1f5f`、`9d35ab40`；接手后补测 `02b4ad31`（只加测试）、`bb89791e`（杀死修正口径 mutator 的存活变异：只加测试，另把 `terminal::service::owned` 放宽为 `pub(super)`、改正 `macos.rs` 一句注释）、`819dd985`（再杀死 3 个：Run 通知、等结论时记录缺口、端口下界；只加测试）。

| 部分 | 做法 |
| --- | --- |
| 工具 | Pi 第 8 个工具 `dev_server`（`start {command, port, purpose}`／`stop {instanceId}`／`status {instanceId}`），定义里写明后台语义（`packages/gateway/src/devServer.ts`）；Gateway 把每次调用作为 `RunEvent::ServiceRequested` 交给宿主，并把宿主结果交回 Pi。控制协议 7 → 8 |
| 监听例外 | 启动按端口声明 `localhost:<port>` 的 `AccessAction::Listen`，超出有效授权时走票 57 越界审批（不默认授予）；可保存为 Workspace 规则，之后的 Run 按端口重验后复用。shell 命令自己声明监听时不审批也不执行；同一 Run 的 shell 命令不因该批准得到监听 |
| 实例 | 与 shell 命令同一条路径（登记、审批、暂停、取得本 Run 的写入归属、派发点），交出归属本 Run 的终端实例（`InstanceOwner::Run`，`terminal_instance.run_id`），它自己的执行监督器、本 Run 的有效授权，只放行该端口监听。端口已被占用时不启动，也不终止或接管那个进程 |
| 回复 | 就绪、失败、已退出或未确认（核对期限 60 s 已过、监听越出例外、控制丢失）时回复实例身份与实际地址或原因（退出码 0／1／2），服务继续运行；`stop`／`status` 只作用于本 Run 的实例 |
| 收束 | Run 结束（含停止、Gateway 断开、监听批准被撤销）且未被接管时按原 Run 停止实例；收束确认前实例持有本 Run 的写入归属。工作台不能重启 Run 的实例（那是接管，归票 66）。应用退出时同样收束（`Terminals::close` 等实例结局） |
| 迁移 | 1 条（`-- 票 65：`，第二条）：`terminal_instance.run_id`；重建 `workspace_rule` 使规则可以是监听规则 |

| 证据 | 内容 |
| --- | --- |
| `checks/red-run-service` → `green-run-service` | 宿主：审批、规则保存与复用、Run 结束收束、越出 loopback 未确认、停止／查看只限本 Run、撤销批准即停止、端口占用与早退、shell 不得声明监听、各工具在派发点前停止／撤销的控制表加 `dev_server` 行 |
| `checks/red-gateway-service` → `green-gateway-service` | Gateway：工具声明与后台语义、启动交给宿主、未确认与宿主失败都作为失败结果交回 Pi |
| `checks/red-ui-service` → `green-ui-service` | 前端：Run 的服务实例显示归属与「Run 结束时随之收束」，不能在工作台重启；审批卡片显示入站监听 |
| `checks/manual-mutants/m65-*` | `9d35ab40` 的手工变异：去掉 release 里的 `end_run`、不收窄监听、立即放下写入归属 → 各有用例失败；`m65-end-run-before-finish`（去掉 `end_run` 里 Run 记为终态前的那次收束）**存活**，见票内说明 |
| `checks/green-run-service-quit`、`mutant-run-service-quit-close-no-wait`、`compare-run-service-quit-close-no-wait.json` | 接手补测：应用退出时 Run 的开发服务器被收束；`Terminals::close` 不等待时该用例失败（KILLED） |
| `checks/green-run-service-deadline`、`mutant-run-service-deadline-ignored`、`compare-run-service-deadline-ignored.json` | 接手补测：期限内没有监听时以未确认返回、服务继续运行、Run 结束时收束；忽略期限时该用例失败（KILLED） |
| `checks/probe-run-command-quit.txt`（`8015b74f` 上的工作区）、`checks/probe-run-command-quit-head`（`02b4ad31`） | 范围外探针：应用退出时 Run 的一次性 shell 命令存活 5 s 以上（两次都复现），见票内说明 |
| `checks/pre-commit-6-failed-flake`、`pre-commit-7`～`pre-commit-12`、`merge-1` | `pre-commit-6` 为负载下 `a_dev_server_is_ready_only_once…` 偶发失败（原样保留）；`pre-commit-11` 为未暂存、未格式化的票据使 `docs:check` 失败（提交未发生，原样保留）；7＝`62ff1f5f`，8＝`9d35ab40`，merge-1＝`8015b74f`，9＝`02b4ad31`，10＝`bb89791e`，12＝`819dd985`，均 PASS（输入为暂存树＝提交内容） |
| `checks/crapper-rust-4/5/6`、`crapper-ts-3/4`、`dryer-2/3/4/5/6` | 质量工具原始输出（`dryer-4/5/6` 为接手后在 `02b4ad31`、`bb89791e`、`819dd985` 上的复测） |
| `checks/mutator-run-service-1/2.txt` | 旧口径（副本 `scratchpad/t65m`，未共享 target）结果，保留；修正口径复核见 `checks/mutator-65-corrected/` |
| `checks/mutator-65-corrected/` | 修正口径（共享 `CARGO_TARGET_DIR=target/mutator-target`、`--timeout-factor 60`、`--max-workers 1`、`--no-coverage --mutate-all`），变异行＝HEAD 上 `git blame` 属于本票提交的行，逐文件一份输出。`*-aborted.txt` 是被中止的一次（见票内），`*-2.txt` 与 `runs-2.log` 是外包 900 s 超时后的重跑 |
| `checks/green-kills-*`、`green-kills-2-*`、`mutant-m65c-*`、`compare-m65c-*.json`、`manual-mutants/m65c-*` | `bb89791e` 的四个与 `819dd985` 的三个补测各自杀死一个存活变异（隔离副本 `scratchpad/t65-kill` 中施加） |
| `checks/green-sample-*`、`mutant-s65-*`、`compare-s65-*.json`、`manual-mutants/s65-*` | 修正口径报告 KILLED 的抽样手工复核（`service-130`、`terminal-399`、`macos-469`、超时的 `approvals-122`，均 KILLED）与存活的 `run_manager.rs:2522` 在范围外既有用例上的复核（KILLED）；三份不带 `-2` 的 `compare-s65-*.json` 因诊断串取了未被捕获的 `panicked` 而 INVALID，保留 |
| `checks/hang-probe-services-59.txt` | `services.rs:59` 变异下哪个用例无限等待（170 s 外层超时） |

原生观察（`native-2/`，真实 Tauri WebView，隔离数据区 `scratchpad/t65native3`，假上游提出 `dev_server` 调用，合成服务 `/usr/bin/perl serve.pl`）：

| 文件 | 观察 |
| --- | --- |
| `65-a01-listen-approval.png` | 越界审批卡片：「入站监听（仅此端口，至 Run 结束）· localhost:41765」、Run、命令、期限、可保存为 Workspace 规则。上方失败的 Run 是前一次启动时假上游已退出（`app-1-upstream-gone.log`），与本观察无关 |
| `65-a02-run-completed.png` | 批准后 Run 完成，回复 `SYNTHETIC_DEV_SERVER_READY` |
| `65-a03-agent-core-store.txt` | 核心库回读：审批 `listen` `tcp:41765`；ToolCall `dev_server` exit 0、授权 `listen [41765]`、来源为该审批；实例 `run_id` 为该 Run、`stop_reason` 「Run 已结束」、信号 15、收束 `collected`、`service_address` `127.0.0.1:41765`；Change Batch 已释放；端口此刻无监听 |
| `65-a04-run-server-collected.png` | 终端面板：「开发服务器已退出 · 由 Run … 的 Agent 启动，Run 结束且未被接管时随之收束 · 曾在 127.0.0.1:41765 就绪」，停止／重启／在浏览器中打开均不可用 |
