# 规格 170／177 原生 `.app` 与真机休眠验收汇总（2026-12-08）

本归档汇总[规格 170：P2 执行生命周期收尾](../../../issues/170-p2-execution-lifecycle-closing.md)及[票 177：故障注入与原生界面验收](../../../issues/177-execution-lifecycle-fault-and-native-acceptance.md)的**接缝 ④（cmux 原生 `.app` 实测）**与**用户在场真机休眠／唤醒手动验证（`T10-09`／`T10-10`）**全套可独立复验实测结论。两轮 cmux 自动驱动分别依据 `~/Durio-artifacts/170-p2-execution-lifecycle/native/BRIEF.md` 与 `~/Durio-artifacts/170-p2-execution-lifecycle/native-r2/BRIEF.md` 执行；用户在场真机休眠／唤醒由用户亲自在真实 macOS 硬件上合盖休眠操作，并独立归档于 `~/Durio-artifacts/170-p2-execution-lifecycle/native/sleep-manual/`，与自动化／cmux 证据严格分栏。

**总结论：两轮原生 `.app` 验收组合覆盖 S0–S5（含 `R2-S1.3b` 多工具并行重规划）全部通过（PASS），另附用户在场真机休眠／唤醒 142s 手动验证通过（PASS，与自动化／cmux 分列）。**

- **Round 1（`7071e2fb6`／产品 `793a84d82`）**：在 cmux 内驱动完整 S0–S5，**S0、S1.1、S1.2、S2.1、S2.2、S3、S4、S5 全部通过（PASS）**，**仅 S1.3（票 `#172`）失败（FAIL）**——在 `beforeToolCall` 步边界暂停并发生同目录磁盘漂移后点击「继续」，Gateway 在 `packages/gateway/src/piRuns.ts` 本地返回 `{ block: true, reason: replan }` 而未向宿主登记 `ToolCall`（`call_synthetic_held-gated-write`），导致 Pi SDK 回传工具结果时被 `apps/desktop/src-tauri/src/relay.rs` 以 HTTP 503 `BeginError::UnrecordedToolResult` 拒绝，Run 1 失败并留下 `trace_gap`。
- **缺陷修复、独立双轴复审与门禁（`4370deecb` + `fbeb75f3b`）**：
  - `4370deecb1704379f988da35de0f3cfb6337cebb`（合入 `fix/175-pong-test-drain` @ `dc52b7eee`）：修复 Wave 5 `crates/supervisor/tests/supervisor.rs` 高优 `Pong` 循环饿死写队列的测试偶发抖动；
  - `fbeb75f3b8ddf7706ab0262b6d614d89a70b9503`（合入 `fix/172-before-tool-call-replan` @ `3d60f3786`）：将 `beforeToolCall` 磁盘漂移重规划经宿主路径落库登记为 `ToolCallState::NotStarted`（携带 `replanNote` 且绑定下一轮 `result_request_id`），**`relay.rs` 零修改**、保持 `SCHEMA_VERSION = 62` 与 `PROTOCOL_VERSION = 19` 不变；
  - 两笔修复均获独立双轴复审 **0 Blocking**（Axis 1 编码标准／并发安全 0 Blocking、Axis 2 规格契约 0 Blocking），并在主 checkout 经真实 `.githooks/pre-commit` 与合后全量 `scripts/agent-checks/heavy.sh pnpm check` 全部通过（exit 0，**2,979 通过／0 失败／27 ignored**：`@durio/desktop` 991、`@durio/gateway` 77、`test:fixtures` 155、`durio-desktop` 1,594／23 ignored、`durio-platform` 104／4 ignored、`durio-protocol` 5、`durio-supervisor` 53）。
- **Round 2（`fbeb75f3b`）**：重新打包并 ad-hoc deep-seal 后定向复验 `R2-S0`、`R2-S1.1`、`R2-S1.2`、`R2-S1.3`、`R2-S1.3b`、`R2-S5`，**6/6 全部通过（PASS）**；单工具（`R2-S1.3`）与多工具并行 `[write, edit, bash]` + 惰性升级 `ChangeBatch #2`（`R2-S1.3b`）均实现 0 HTTP 503、0 `trace_gap`、0 `UnrecordedToolResult`、零过期磁盘副作用。
- **用户在场真机休眠／唤醒手动验证（`T10-09`／`T10-10`）**：用户在场实机休眠 **142 秒（129 秒深度休眠）**，`native_power` 观察者完整触发 `Connected → Sleeping(epoch 1) → Rechecking(epoch 2, conn 3) → Connected` 零 panic／零 `run_event_gap`，三态跨休眠完整保活，收尾 `⌘Q` 干净退出零残留（详见证据 §4）。
- **治理状态**：父规格 `#170` 与子票 `#171`–`#177` 全员维持 `State: open` 等待用户最终签收；`docs/acceptance/stages/p2.md` 与 `main`（`95674f638484390606c099350dee138ebaa4b16b`）均未改动。

---

## 1. 被测对象、二进制摘要与外部校验清单

两轮被测产物均为集成分支 `int/p2-execution-lifecycle-170` 上的 ad-hoc deep-sealed debug `durio.app`（`SCHEMA_VERSION = 62`、`PROTOCOL_VERSION = 19`，**非 Tier A Apple Development 签名与公证**）。原始证据分别归档于本机 `~/Durio-artifacts/170-p2-execution-lifecycle/` 下的 `native/`、`native/sleep-manual/` 与 `native-r2/`。

| 项目 | Round 1（全量 S0–S5） | Round 2（定向复验 R2-S0／S1.1–S1.3b／S5） |
| --- | --- | --- |
| 外部证据目录 | `~/Durio-artifacts/170-p2-execution-lifecycle/native/` | `~/Durio-artifacts/170-p2-execution-lifecycle/native-r2/` |
| 被测 `HEAD` | `7071e2fb6f7f044b3c255b96888fd8848b07c1c6` | `fbeb75f3b8ddf7706ab0262b6d614d89a70b9503` |
| 产品代码提交 | `793a84d8236f82652070424c6891e78d258cc2ec`（对 `7071e2fb6` 的 `apps packages crates scripts` diff 为空） | `fbeb75f3b8ddf7706ab0262b6d614d89a70b9503`（与 `HEAD` 一致） |
| 代码签名 | ad-hoc deep-sealed debug，`codesign --verify --deep --strict --verbose=4` exit 0（非 Tier A） | ad-hoc deep-sealed debug，`codesign --verify --deep --strict --verbose=4` exit 0（非 Tier A） |
| `durio-desktop` | 112,226,544 B，`a952fd2d93e9121e362f18650f0196907c4c4c5aab0a19a54a26cc6448858758` | 112,233,072 B，`e88e20498d68c55682e3e25fb8b290ede12dfe173efe5c8cfb9915dc8710a823`（较 R1 更新） |
| `durio-supervisor` | 5,615,296 B，`283bc71f274c558d5cfab2e199b8d353adc0d3c1e27616175fdb2a690dd47ca5` | 5,615,296 B，`283bc71f274c558d5cfab2e199b8d353adc0d3c1e27616175fdb2a690dd47ca5`（未变） |
| `gateway/dist/main.mjs` | 12,150,003 B，`991e4b82b9dfae5d1b57b8866b228955e974e0812d4750dcd43fdf89fb8d3454` | 12,150,127 B，`09f0249adb76e4393b709fdf3186fdb8edf908ccc259c96297ab1756520d8175`（较 R1 更新） |
| `Helpers/node` | 146,471,056 B，`de3c6e171868fd2ad3e6fab731f050536f0c59909b10f4ca872be44674af0a36` | 146,471,056 B，`de3c6e171868fd2ad3e6fab731f050536f0c59909b10f4ca872be44674af0a36`（未变） |
| 隔离 `HOME`／socket 长度 | `/tmp/d177/home`（`supervisor.sock` 84 B、`jobs/<16-hex>.sock` 91 B，均 `< 104 B`） | `/tmp/d177r2/home`（`supervisor.sock` 86 B、`jobs/<16-hex>.sock` 93 B，均 `< 104 B`） |
| `RESULT.md` SHA-256 | `ffd2abf3c756031490282f2e7aed69310792b4938dc0fe3806e7c6f01970becf` | `8dd52f8eebf02c96b09aab708d98d94d01602b4af11a37a5010dd24e0cf63cfa` |
| `DONE.md` SHA-256 | `a6967f9f65fa3b918e94734e8dcfbd1d2ba29181a00a220d5e63de2658e0a8ce` | `22b9b1a020a0cbb0e28ae6327026c1db417477645e2b9425ba9467918294ad38` |
| `evidence-sha256.txt` SHA-256 | `502b338ae3668e37889cfc5b6877cdf4a1eb786356c741e126811a7077ab0fc7` | `cdf5d752176001d7f2b5af8e9d35870f297694654604a006edde5047d99a4c9b` |
| 清单复核结果 | **65/65 全部 OK**（`shasum -a 256 -c` exit 0） | **34/34 全部 OK**（`shasum -a 256 -c` exit 0） |

- **真机休眠手动归档校验清单**（`~/Durio-artifacts/170-p2-execution-lifecycle/native/sleep-manual/`）：
  - `SLEEP-RESULT.md` SHA-256：`7ef312915b116e54769dd39fb43724ba0ae52df31312efda0bceefb44ad6d634`
  - `sleep-sha256.txt` SHA-256：`9bbbda5dd7de224c1db32b47a4cee0e18d40f13c922117a29f72f48ca1495757`（**19/19 全部 OK**）
- **Track A/B 外部总清单**（`~/Durio-artifacts/170-p2-execution-lifecycle/SHA256SUMS.txt`）：
  - SHA-256：`94d364b486bc29fefd4261bb89ca12a80ff509a3def091f5f2d43f815e9688ac`（**93/93 全部 OK**）

---

## 2. 隔离环境与驱动事实

- 两轮均严格在独立短路径隔离目录运行（Round 1：`/private/tmp/durio-177-native`／`/tmp/d177`；Round 2：`/private/tmp/durio-177-native-r2`／`/tmp/d177r2`），全程未触碰用户真实 `~/Library/Application Support/...`、真实 Login Keychain 或真实 `~/.gitconfig`。
- 两轮均仅使用本机 `127.0.0.1` 回环假上游（Round 1：`127.0.0.1:56858`、`synthetic-177-native-key`；Round 2：`127.0.0.1:53868`、`synthetic-177-r2-key`），零真实模型服务请求。
- 两轮均通过 `cmux-cua:check_permissions({"prompt": false})` 探针核实 `Accessibility: granted`、`Screen Recording: granted`，未绕过任何 TCC 弹窗；收尾均显式调用 `end_session` 关闭 CUA 会话。
- 首次 Run 前均经产品界面「设置 → 工具链 → 发现工具链」仅登记本机已安装的 Homebrew Node（`/opt/homebrew/bin/node`）与 npm（`/opt/homebrew/bin/npm`），仅写入隔离 `core.db`，未安装依赖或运行包管理器。

---

## 3. S0–S5 两轮对照验收结论表（cmux 原生 `.app`）

逐条截图、AX 转储、SQLite 快照与日志路径分别见 `~/Durio-artifacts/170-p2-execution-lifecycle/native/RESULT.md` 与 `~/Durio-artifacts/170-p2-execution-lifecycle/native-r2/RESULT.md`：

| 场景 | 对应票 | Round 1（`7071e2fb6`） | Round 2（`fbeb75f3b`） | 最终状态与实测要点 |
| --- | --- | --- | --- | --- |
| **S0 启动健康** | `#170`/`#175`/`#177` | 通过 | 通过（`R2-S0`） | **通过**。R1（宿主 PID `47484`／Gateway `47544`）与 R2（宿主 PID `54403`／Gateway `54580`）均实测 `PRAGMA user_version = 62`、`protocol_version = 19`、Gateway `Connected`（Node `v26.13.0`／`pi-sdk 1.4.0`）、Seatbelt `Passed`、`native_power` 主线程安装 0 报错、0 panic、`run_event_gap = 0`；经 `open -a` 同实例登记 `ws-a`/`ws-b`/`ws-c` 并完成界面工具链登记解锁发送 |
| **S1.1 在途写入后暂停并释锁** | `#172` | 通过 | 通过（`R2-S1.1`） | **通过**。`ws-a` 发送 `durio-fake:two-file-writes` 写入 `first-effect.txt` 建立 `Change Batch #1`，在 `held-gated-write` 响应流在途点击「暂停」→ `POST /__fake/release` 后进入「已暂停」，`Change Batch #1` 结算（`state='released'`），`run_pause` 精确记录 `paused_at IS NOT NULL`、`lease_released_at IS NOT NULL`、`lease_hold_reason IS NULL` |
| **S1.2 QuitPanel 展示暂停态** | `#172` | 通过 | 通过（`R2-S1.2`） | **通过**。Run 1 `已暂停` 时按 `⌘Q` 打开「退出 durio」，活动资源显式列出 Run 1 并标 **`已暂停`** 徽章（说明已释放写入归属）；点击「取消」后应用保活且 Run 1 仍维持 `已暂停` |
| **S1.3 暂停释锁交接与恢复重规划** | `#172` | **失败（FAIL）** | **通过（`R2-S1.3`）** | **通过**。R1 中 Run 2 交接成功但恢复 Run 1 触发 Relay HTTP 503 `BeginError::UnrecordedToolResult` 与 `trace_gap`；R2（Run 1 `01a25457-fa64…`／Run 2 `01a2545a-50ef…`）中 Run 2 改写 `ws-a/durio-marker.txt` 为 `DURIO_WORKSPACE_EDITED`，点击「继续」后 `run_pause.end_kind='resumed'`、Run 1 **`status='completed'`**、`trace_gap=NULL`、**0 HTTP 503**、**0 `UnrecordedToolResult`**、`tool_call` 精确 2 条（`#1` `exited/0`，`#2` `call_synthetic_held-gated-write` **`state='notStarted'`** 含 `[durio 暂停恢复磁盘核对]` 且 `result_request_id` 绑定模型调用 `#3`），UI 呈 **`ToolCall #2 · write · 未执行`** 与 `SYNTHETIC_GATED_WRITE_DONE`，磁盘仍为 `DURIO_WORKSPACE_EDITED`、`change_batch` 精确为 `1` |
| **S1.3b 多工具并行漂移 + 惰性 `ChangeBatch #2`** | `#172` | 未执行（R2 新增回归） | **通过（`R2-S1.3b`）** | **通过**。在干净 `ws-b` 发送 `durio-fake:pause-multi-tool-replan`（Run 3 `01a2545c-8f4d…`），暂停期间由 Run 4（`01a2545e-161d…`）改写 `ws-b/durio-marker.txt` 为 `DURIO_WORKSPACE_EDITED`；恢复后 Run 3 **`status='completed'`**、`trace_gap=NULL`、回复 **`SYNTHETIC_MULTI_REPLAN_DONE`**，**0 HTTP 503**；`tool_call` 精确 5 条（`#1` `exited/0`，并行 3 项 `write`/`edit`/`bash` 全部 **`state='notStarted'`** 含 `[durio 暂停恢复磁盘核对]` 且均绑 `result_request_id`，`#5` `call_synthetic_pause-multi-tool-fresh` `exited/0`）；磁盘零 `stale-multi-write.txt`/`stale-multi-bash.txt`、`durio-marker.txt` 保持 `DURIO_WORKSPACE_EDITED`、`replanned-fresh.txt` 为 `FRESH_AFTER_REPLAN`；`change_batch` 精确 **`2`** 批（重规划新写入惰性升级打开 `Change Batch #2`） |
| **S2.1 并发上限 2 + 3 任务 FIFO** | `#173` | 通过 | 未重跑（未触及该路径） | **通过**。默认并发 `2` 占满 `ws-a`/`ws-b` 后，`ws-c` 两条任务入 `run_queue` 且零上游请求；点击「上移排队项」换序、「取消」置 `cancelled` 零请求；释放后余项自动出队完成（`SYNTHETIC_MODEL_REPLY`） |
| **S2.2 Pi `followUp()` 3 态与规则注入** | `#173`/`#09 G5` | 通过 | 未重跑（未触及该路径） | **通过**。`g5-held-write-1` 运行中提交追问呈现 `已接受 · 等安全边界再生效`，释流后转为 **`已加入执行`**（`adopted_at_event_seq=6`），写 `g5-trace.txt` 为 `STEP_1\nSTEP_2\n`（零 `<durio-rule` 污染）并命中 `.durio/rules/demo.md`（`RULE_DEMO_MARKER_177`）；另启 Run 运行中提交追问后停止，转为 **`未消费（可重发为新 Run）`** |
| **S3 专属 `dev_server` 作业、挂起继续、`stop_task` 与 1:N 重启** | `#174` | 通过 | 未重跑（未触及该路径） | **通过**。`agent-keeps-dev-server durio-port=18771` 批准保留为独立后台作业（`detach_stage='armed'`、`jobs/live-registry.json` 写入、PID `79314`/`79315`、`200 OK`）；「挂起进程组」后 `suspended_at` 置位且 `curl` 超时，「继续进程组」恢复 `200 OK`；`stop_task(false)` 取消排队并单列 `关联后台作业清单（1）· 可写（持写锁）` 且服务存活，`stop_task(true)` 协调停止并清空 `jobs/`；「按作业授权重启」零二次审批启动实例 `#2`（PID `87844`/`87845`） |
| **S4 真实 `SIGKILL` 宿主崩溃与脱离重连** | `#176` | 通过 | 未重跑（未触及该路径） | **通过**。对核实的隔离宿主 PID `47484` 执行 `kill -9`，专属 `durio-supervisor`（PID `87844`, `PPID=1`）与 `serve.pl`（`87845`）继续存活且 `18771` 持续 `200 OK`；重启新宿主（`90241`）后终端抽屉展示 **`已重连（崩溃前保留）`**，`core.db` 记 `reattached_at=1796668698870`、`token_generation=2`（双 token 轮换），`host.log` 记 `previousExit: abnormal` 且零 panic；点击「停止」后 `87844`/`87845` 退出且 `jobs/` 清空 |
| **S5 `⌘Q` 干净退出与零残留** | `#176`/`#177` | 通过 | 通过（`R2-S5`） | **通过**。两轮均经 `⌘Q` →「确认退出并停止活动」干净退出（R1 另验证活作业实例 `#3` 先撤防后收束），停假上游后 `pgrep` 0 残留进程、`run/` 与 `jobs/` 0 socket/token/`live-registry.json`、`exit.marker` 0 字节、`host.log` 尾行 `"event":"shutdown","forced":false,"problems":[]`、工作树干净且 `.git/durio-heavy.lock` 立即 `LOCK_FREE` |

---

## 4. 用户在场真机休眠／唤醒手动验证（`T10-09`／`T10-10`，独立于自动／cmux）

为满足 `docs/acceptance/stages/p2.md`（L9、L19）「自动＋手动」门槛，用户在场亲自对隔离启动的 `durio.app`（`HOME=/tmp/d177/home`，宿主 PID `9405`／Gateway `9458`／假上游 `127.0.0.1:51456`）构造三态并存并执行真实 macOS 整机休眠，全套只读快照与硬件日志归档于 `~/Durio-artifacts/170-p2-execution-lifecycle/native/sleep-manual/`（`SLEEP-RESULT.md`、`sleep-sha256.txt` **19/19 OK**）：

1. **真实硬件电源事件与 `native_power` 转换**：
   - `pmset -g log`（`pmset-sleep-log.txt`）记录：`2026-12-08 01:26:03 +0800 Sleep`（`Software Sleep pid=421`，3s）→ `01:26:06 DarkWake`（13s）→ `01:26:19 Sleep`（`Maintenance Sleep`，126s）→ `01:28:25 +0800 Wake`（`Wake from Deep Idle [CDNVA] pwrbtn`），**总休眠跨度 142 秒（含 129 秒深度休眠，远超 ≥ 30s 要求）**。
   - `sleep-manual/logs/stderr.log` 精确捕获真实主线程观察者回调序列：
     `Connected (pid 9458, protocol 19)` → `Sleeping (power_epoch: 1)` → `Rechecking (power_epoch: 2, connection_epoch: 3)` → `Connected`；全程 **0 次** `ObservingDisconnected`、**0 次**心跳误杀、**0 条** `run_event_gap`、**0 次** panic。
2. **三态跨休眠回读结果（`snapshot-before-sleep` `17:25:00Z` → `snapshot-after-wake` `17:30:41Z` → `snapshot-after-release` `17:32:22Z` → `snapshot-final` `17:40:03Z`）**：
   - **状态 ①（活跃推进 Run · `ws-c`，`01a25188-b107-7177-9951-6c08b2d35749`）**：唤醒后 136 秒（`snapshot-after-wake`）仍处于 `status='running'`，未因休眠／唤醒或挂钟跳变误杀、`run_event_gap=0`。随后在唤醒后 163 秒（`1796664667961`，总活跃等待 `425.5s - 129s = 296.5s ≈ 300s`，早于 `POST /__fake/release` 38.5s）因静默假流命中 Node undici 默认 300s `bodyTimeout`，如实记录 `status='failed', failure_stage='model', status_detail='terminated'` 并完整保留部分输出 `SYNTHETIC_PURE_TEXT_` 与后续 Relay 补录的真实 `attempt`（`200 / usage 5+3=8`），零静默丢记录、零伪标成功。
   - **状态 ②（手动暂停 Run · `ws-b`，`01a25183-9ff8-7039-b873-3a6ce27b7501`）**：跨休眠、唤醒及释流全程严格保持 `Paused`（`paused_at=1796664072473`, `ended_at=NULL`），**`model_request_count = 1` 零新增请求**，绝不因连接恢复自动续跑；最终由用户停止收束（`end_kind='stopped'`）。
   - **状态 ③（独立 Background Job · `ws-a`，`01a25183-44f4-7293-b6d1-eebf76833f3c`）**：跨休眠与唤醒全程保持 `detach_stage='armed'`、`supervisor_pid=14183` 与 `serve.pl=14184` 原 PID 存活、`127.0.0.1:18771` 持续返回 `HTTP/1.0 200 OK / ok`。
3. **收尾干净退出**：用户执行 `⌘Q` 确认退出后，宿主先撤防再以 `SIGTERM(15)` 收束后台作业（`detach_stage='none'`），`host.log` 记录 `"event":"shutdown","forced":false,"problems":[]`，`exit.marker` 归零（0 字节），`run/` 与 `jobs/` 零残留，停止假上游后 `pgrep` 零进程。

---

## 5. 新观察、限制与治理边界

- **非阻塞新观察（Round 1 S2.1，不开票）**：`ws-c` 将排队任务入队时 Composer 上方显示提示条「已达并发上限（当前 2/2），等待空闲槽位」；队列清空完成后该提示条仍停留在空会话视图上，需手动关闭或切换会话消失，不违背验收契约。
- **签名类型限制**：两轮测试产物均为 ad-hoc deep-sealed debug `durio.app`（`codesign --verify --deep --strict --verbose=4` 退出 0），**不代表 Tier A Apple Development 签名与公证**。
- **Tauri WebView 前台键入首字符现象**：`cmux-cua` 首次聚焦 WebView 输入框时偶发吞首字符，两轮均严格按 `docs/agents/environment.md` 在发送前逐字回读确认输入完整。
- **Round 2 定向范围说明**：Round 2 未重跑 Round 1 已通过的 S2、S3、S4 与用户真机休眠；`7071e2fb6..fbeb75f3b` 的产品代码变更仅涉及 `packages/gateway/src/piRuns.ts` 与 `apps/desktop/src-tauri/src/{run_manager.rs,run_manager/{files,pause,queue}.rs,store/tools.rs}`（外加 `crates/supervisor/tests/supervisor.rs` 单测），并已通过全量 `heavy.sh pnpm check`（2,979/0/27）确认零跨模块回归。
- **收口治理守恒**：`#170`–`#177` 全部保持 `State: open`、`docs/acceptance/stages/p2.md` 与 `main`（`95674f638`）均未改动，等待用户最终审阅与签收。
