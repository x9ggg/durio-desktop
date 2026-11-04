# 票 56 补证：原生 WebView 中的提交、重复提交、冲突与界面重载（2026-11-03）

## 构建与环境

- 代码：分支 `codex/p1-native-56`，提交 `43cbbeb1f7d881989cf6551f64243ed19f1b7417`（集成分支 tip，含 56 的合并 `71ffd28f`），本次未改产品代码。
- 构建：`deliveries/50-edit-and-save/scripts/desktop-check.sh build`（前端 build＋`durio-supervisor`＋`durio-desktop --features tauri/custom-protocol` debug，页面经 `tauri://` 加载）。观察结束后复核哈希未变：
  - `target/debug/durio-desktop` SHA-256 `e36b2e27939f1041c4d54016da1b236125cfc19ff7d692c99945b1cc1387fefa`
  - `target/debug/durio-supervisor` SHA-256 `5ad53f3f7e3c06578283e2cb6e5362d06b7fb70a71fb2bf504c60c5378d10102`
- 隔离 HOME：会话 scratchpad 下 `n56/iso/home`（经 `/tmp/durio-check-<pid>` 短链接启动）；`desktop-check.sh seed` 经产品打开流程预置当前 Workspace `n56/ws56`（Workspace `01a1a1eb-862d-764d-8f51-962b37d40e4f`，初始 `durio-marker.txt`、`notes.md`），不经系统面板。核心库 v18。
- 模型：`DURIO_MODEL_*` 开发接缝指向本机假上游 `scripts/fake-upstream/serve.mjs`（`http://127.0.0.1:64077/v1`），合成凭证经环境变量 `DURIO_SYNTH_KEY` 传入。未调用真实模型，未读写 Keychain，未改 TCC、证书或签名。观察结束后数据区与执行侧缓存 `grep -rl` 合成凭证 0 命中。
- 发送前门槛：启动日志 `[durio] 隔离自检：Passed`；工具链在界面中经「发现工具链」只读发现 Homebrew node／npm 并「确认登记所选」（只写隔离数据区）。
- 驱动：cmux-cua 像素点击＋前台键入；GUI 锁按简报取得并释放。界面输入均为小写 ASCII（`run durio-fake:shell-ok` 等），截图可见未被首字母大写。
- 观察 IPC：debug 构建的 WebKit Web Inspector（⌘⌥I 打开、分离为独立窗口）。Tauri 2 在 macOS 上把 `invoke` 发成 `ipc://localhost/<命令>` 请求，Network 面板可见每次 `start_run` 的请求与宿主答复原文。

## 受限命令与副作用计数

`run durio-fake:shell-ok`：假上游提出一次 `bash` 调用 `echo ran >> durio-ran.log; cat durio-marker.txt; pwd; env`，经宿主授权、执行监督器、Seatbelt 在 Workspace 内运行。`durio-ran.log` 的行数即该命令实际执行次数。

## 观察

| # | 步骤 | 观察 | 证据 |
| --- | --- | --- | --- |
| 1 | 界面键入 `run durio-fake:shell-ok`，点「发送」 | 真实 `invoke('start_run')`：`ipc://localhost/start_run` 200，答复 `{"kind":"accepted","run":{"id":"01a1a1ee-f7b0-…","status":{"state":"accepted"},…},"replayed":false}`（受理时状态为 `accepted`，即登记事务已提交、尚未开始）。界面清空输入、列表出现该 Run 并选中，随后「已完成 · SYNTHETIC_TOOL_REPLY」，Trace「已记录 2 次模型调用」，ToolCall #1 退出码 0，文件树出现 `durio-ran.log` | `56-n01-ui-submit-accepted.png`、`56-n02-start-run-ipc-response.png` |
| 2a | 构造「同键异内容」：在 Inspector 控制台把 `crypto.randomUUID` 固定为第 1 步的幂等键 `1af39559-…-9920b99ddf85`（核心库 `command_receipt` 读得），界面键入 `say hi` 发送 | 界面在输入框下显示「这次提交的幂等键已用于另一内容（Run 01a1a1ee-f7b0-7496-bf37-0ab0df32195c），未受理」；IPC 答复 `{"kind":"conflict","runId":"01a1a1ee-…"}`；没有新 Run，`command_receipt` 未新增行 | `56-n03-conflict-same-key-other-content.png`、`56-n08-ipc-conflict-response.png`、`56-n04-console-key-pin-and-restore.png` |
| 2b | 控制台 `delete crypto.randomUUID` 恢复随机键，把输入改为 `say hello` 发送 | 输入改变即铸造新键，受理为第二个 Run（`01a1a1f7-475f-…`，「已完成 · SYNTHETIC_MODEL_REPLY」，无工具调用）并被选中 | `56-n05-second-run-selected.png` |
| 2c | 再把 `crypto.randomUUID` 固定为第 1 步的键，界面键入与第 1 步相同的 `run durio-fake:shell-ok` 发送 | IPC 答复 `{"kind":"accepted","run":{"id":"01a1a1ee-f7b0-…","status":{"state":"completed"},"output":"SYNTHETIC_TOOL_REPLY",…},"replayed":true}`（返回原 Run 的**当前**状态）；界面选中从第二个 Run 跳回原 Run，列表仍只有两个 Run，输入清空；`durio-ran.log` 仍为 1 行（命令未再执行），上游无新请求 | `56-n06-replay-selects-original-run.png`、`56-n09-ipc-replayed-response.png`、`56-n07-start-run-ipc-list.png`（四次 `start_run`：受理 598 B、冲突 234 B、受理 584 B、重放 625 B） |
| 3a | 运行中重载：发送 `run durio-fake:shell-gated`（命令等 Workspace 出现 `durio-go`），在命令执行中经控制台 `location.reload()` 重载 WebView | 重载后页面从顶部重新渲染；Run 列表从宿主读回：「运行中 · run durio-fake:shell-gated」及两条已完成 Run 的输出。选中运行中的 Run：Trace「已记录 1 次模型调用」，Change Batch「基线完整，持有写入归属」，ToolCall #1「执行中」，实际执行者 executionSupervisor（pid 46989） | `56-n10-gated-running-before-reload.png`（重载前）、`56-n11-after-reload-running-run-restored.png` |
| 3b | 宿主侧 `touch durio-go` 放行 | 重载后的页面继续收到宿主事件：Run 变为「失败 · 模型调用」（假上游对该场景任何工具结果都返回 400，属预期），其余 Run 输出不变 | `56-n12-after-reload-run-ends-live.png` |
| 3c | ⌘Q 退出后以同一隔离 HOME 重启应用 | 启动面板「上次退出 正常退出」；Run 列表三条与退出前一致（失败的 gated、`say hello` 的 `SYNTHETIC_MODEL_REPLY`、`shell-ok` 的 `SYNTHETIC_TOOL_REPLY`）；选中 `shell-ok`：Trace「已记录 2 次模型调用」，Change Batch、ToolCall #1 退出码 0、执行边界等记录完整显示 | `56-n13-after-restart-run-list.png`、`56-n14-after-restart-shell-ok-trace.png`、`app-launch2.log` |
| 4 | 核心库只读回读（第一次 ⌘Q 后、第二次启动前） | `command_receipt` 3 行（`shell-ok`、`say hello`、`shell-gated` 各一；`say hi` 冲突与重放都未写入）；`run` 3 行；`run_event`：`shell-ok` 1–4（started、toolExecRequested、output、finished），`say hello` 1–3，`shell-gated` 1–3，序号连续；`run_event_gap` 0 行；`tool_call` 2 行（`shell-ok` exited 0、`shell-gated` exited 5）；`durio-ran.log` 1 行 | `core-db-readback.txt` |

**缺口显示：** 本次三个 Run 的事件序号都连续，`run_event_gap` 为空，`run.trace_gap` 为空；界面 Trace 标题都是「已记录 N 次模型调用」，没有出现「记录缺口：…」。原生界面中**未构造出**缺口：缺口只在 Gateway 乱序、重复异内容、断开时缺段或事件写不进核心库时产生，从界面无法触发，也没有不改代码的注入手段。缺口的记录与显示（`traceState` 先报缺口）由自动测试覆盖，见责任票 Delivery record 第 2、3 项。

**关于第 2 项的构造方式：** 界面本身不会让同一幂等键在受理后再次发出——受理即清除待定键、清空输入，双击时第二下落在已禁用的按钮上（9 ms 内已答复）。重复提交只会发生在「已登记但答复丢失后的重试」。为在原生 WebView 中走通这条路径，只在 Inspector 控制台替换了键的铸造函数 `crypto.randomUUID`，提交仍经界面 `Composer` → `submission` → 真实 `invoke('start_run')` → 宿主受理事务；答复与界面行为都是产品代码的真实结果。替换前后的控制台记录见 `56-n04`。

**无效操作（保留说明）：** 从 Inspector 窗口切回主窗口后的第一次像素点击只用于激活窗口、未落到输入框，随后的键入落在页面上（空格翻页、页面文字被全选），未发出任何请求；之后改为切换窗口后先点一次再键入。第一次点「发送」偶有同样情况，改按回车提交。

## 文件与 SHA-256

| 文件 | 内容 | SHA-256 |
| --- | --- | --- |
| `56-n01-ui-submit-accepted.png` | 界面提交后 Run 被选中并完成 | `8e4c1d0b29aabed141e570ae128dad9a00812620edd9edf8b0eec2522186e1a1` |
| `56-n02-start-run-ipc-response.png` | 第一次 `start_run` 答复（accepted，replayed false） | `209d14ab589ebe13d9e8644fa24a679a9b2cc47765924fa335bb541bdba86a75` |
| `56-n03-conflict-same-key-other-content.png` | 同键异内容的冲突提示 | `f845e1346719a0e4216c8e74bc5ff5576fa9380ce70d3afce907f44401f85a04` |
| `56-n04-console-key-pin-and-restore.png` | 控制台固定与恢复键铸造函数的完整记录 | `0f986af3db3c92111ac00fe6b215b03602767b1138b8fd82f66236ab3080c489` |
| `56-n05-second-run-selected.png` | 新键受理第二个 Run 并选中 | `f9e7e97d44aa2702e02ed7a24fd4ca7069c61ed2a3c886d8dc85a9f7972cd74b` |
| `56-n06-replay-selects-original-run.png` | 重复提交后选中原 Run，无新 Run | `779a2bc605c9315009bcebf94876c6832228d19c61907ab91e52cf40e2c1eb14` |
| `56-n07-start-run-ipc-list.png` | 本次启动的全部四次 `start_run` 请求 | `1ca4a6c04d5b356e55ee248099e73d2b376e4899f9cf7b52c8bd163fb4c73ba7` |
| `56-n08-ipc-conflict-response.png` | 冲突答复原文 | `ce8ac16a470b67daf7465b6da007aea96c706a8052fc35cf4b552bf8f1432d76` |
| `56-n09-ipc-replayed-response.png` | 重放答复原文（replayed true，原 Run 当前状态） | `a57f0ac38e2f56c899f3c1c82f41e1a261bc445b638e3ac3474cf5a1e844c3ec` |
| `56-n10-gated-running-before-reload.png` | 重载前（命令执行中） | `d32f8916bade9df316ae0c3a5570b085eb80deb4c948e101dea41f89d703ef4b` |
| `56-n11-after-reload-running-run-restored.png` | WebView 重载后读回运行中 Run 与执行中的 ToolCall | `2fd49846481e21da7ac2c06b3ac4ceb5f381c21f725273fb10d073e7fc13ea6d` |
| `56-n12-after-reload-run-ends-live.png` | 重载后的页面继续收到 Run 结束 | `4b7264401597d1ce1bedf83a31025a45ce66d853dbc5685c55bde405dda6daa2` |
| `56-n13-after-restart-run-list.png` | 重启应用后的 Run 列表与已记录输出 | `835e9ddd781e463f5d8ce687297579767b620c78920d1ce320c6862ca190b788` |
| `56-n14-after-restart-shell-ok-trace.png` | 重启后 `shell-ok` 的 Trace 与 ToolCall | `de87b39c4c16fdc8dbfd3a54c93ab1b9007bff7d863bd4ab45655b39f782bd6b` |
| `core-db-readback.txt` | `command_receipt`／`run`／`run_event`／`run_event_gap`／`tool_call` 回读与副作用计数 | `fb5e4f5bab2d963ef8f156fdda15cba8226cea20ac96dcc46cec906a666f8517` |
| `app-launch1.log` | 第一次启动的宿主日志（自检、三次监督器收束、Gateway 收束） | `59b92015d7031cd6614b794afa6699dd3c0583d13764096d11899aae1b68d340` |
| `app-launch2.log` | 重启后的宿主日志 | `d562ba30dd05ee6a771b11d04e59eced67a4f36dc0c6c59b95f2b336cd834bc6` |

两次 ⌘Q 后日志均有 Gateway 与监督器 `OnTerminate`，数据区 `run/` 为空；本 worktree 路径下无 PPID 为 1 的 `bin/node -e` 残留。
