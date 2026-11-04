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
