# 43：桌面启动与 Gateway 连接

ID: 43
Type: task
Status: ready-for-agent
State: closed
Resolution: accepted-with-gaps
Assignee: none
Blocked by: none
Parent: 42
Stage: P0
GitHub: none
GitHub last known: not-created
Implementation commit: 19266db1895a80bd84f6ecdbd19886f25614f071
Sync: pending（实现已本地提交、未推送；恢复后发布实施、评审与带缺口接受记录并关闭）
Updated: 2026-11-02（本地提交实现与收尾记录）

父规格：[42：P0 骨架](42-p0-skeleton.md)。本票沿用其技术栈、领域术语、ADR 与 P0 范围；编号为本地编号。

**本地已关闭，结果为带缺口交付接受。** `Status` 保留实现票的分诊角色，`State` 记录本票已关闭；GitHub 尚未创建。CRAP 指标仍未达标，限定接受见 Closeout record。

实现已保存为本地提交 `19266db1`，P0 规划基线为 `fbe3a2c5`；本票与交付资产随独立的收尾文档提交保存。以下实施／评审节中的“未提交”保留其发生时的历史状态；当前未推送、未合并、未写 GitHub。

**What to build:** 用户启动 durio 桌面窗口，指定一个 Workspace 后能看到宿主保存并回读的工作目录信息，以及宿主实际拉起的 Gateway 的连接状态；连接失败有明确原因。交付后续 Pi 运行可直接使用的桌面入口、控制通道与最小数据基础。

**Blocked by:** None（可立即开始）。

## Acceptance criteria

- [x] `tauri dev` 或开发构建可显示 React 主窗口与开发模式标识；使用已定的 Tauri／Rust／TypeScript 栈和钉住的 Node，Gateway 由宿主启动，无需用户在另一终端手动启动它。
- [x] 用户可指定一处 Workspace；宿主保存最小 Project／Workspace 身份和关联，通过宿主查询接口回读并显示同一工作目录。核心库采用宿主独占的 rusqlite、WAL＋FULL；UI／Gateway 不直连数据库，不把 UI 内存当作持久记录。
- [x] 每应用实例使用一个长驻 Gateway；通过 Unix socket、一次性 token 和 NDJSON 完成协议版本、实例身份及当前能力握手。界面所示连接状态来自宿主实际观测，连接成功不冒充尚未实现的 Pi 执行能力已就绪。
- [x] Gateway 无法启动、认证失败或协议不兼容时，界面显示对应原因，不显示可运行或派发 Run。子进程 stdio 作为日志，不另作控制协议，日志不输出控制 token。
- [x] 正常退出开发应用时收束其启动的 Gateway，方便重复启动验证；只处理本票的普通启动／退出路径，不加入崩溃重连或重建。
- [x] 提供可重复的启动与握手行为检查，覆盖成功和拒绝路径，并手动确认窗口、Workspace 回读和真实连接状态；交付适用的格式、TypeScript 类型与 Rust 编译检查入口。按既定包职责和平台接缝组织实现，Rust 协议类型生成 TS 类型，不为未实现能力建立空包；代码遵守 `ub-mode`。

勾选表示 2026-11-01 在本机 `tauri dev` 下实测通过，证据见下节；不表示已提交、已同步 GitHub 或 P0 阶段通过。2026-11-02 独立评审发现第 2、3、4、5、6 条的实现存在缺陷（数据区未独占、UI 状态竞态、token 经解析错误泄露、后代进程残留、socket 残留、收帧未校验、平台接缝与日志写入者不合规），已按下文 Review fixes 修复并复验；同日第二轮复审指出其中 3 项仍有残留（EPERM 被当作已收束、合法 Hello 元数据带出 token、收帧验证器可抛异常），已按 Review fixes round 2 修复。勾选维持，依据以修复后的复验为准。

## Scope and handoff

本票不发送模型请求、不执行 shell，也不实现文件树、编辑器、Git、完整 Project 管理或 TCC 验收。Pi 运行和 Trace 由票 44 接续，执行监督器与 shell 通路由票 45 接续。没有既有产品代码需要单独 prefactor，不另设横向准备票。

## Delivery record（2026-11-01，未提交）

分支 `codex/p0-43-desktop-gateway`（自 `main` `e7c47be5`），全部改动未提交、未推送。环境：macOS 27.2 arm64、Rust 1.99.1、pnpm 12.16.1、钉住 Node v26.13.0（`pnpm sidecars:fetch` 按 SHA-256 拉取到 `apps/desktop/sidecars/`，不入 git；Homebrew Node 26.8.2 不参与运行）。

**落地布局（票 21）**：`apps/desktop/`（React UI＋`src-tauri` 宿主：`store.rs` 核心库、`gateway.rs` 拉起与控制通道）、`crates/protocol`（控制帧与 UI 视图类型，`gen-ts` 生成 `packages/protocol/src/index.ts`）、`crates/platform`（只落地接缝 ① Node 定位、② 进程组收束）、`packages/gateway`（TS Gateway）、`scripts/fetch-sidecars.mjs`。未建 supervisor crate 与其余平台接缝。

**握手与状态**：宿主在应用数据区 `run/`（0700）绑定 `gateway.sock`，铸造 32 字节 token 与 UUIDv7 实例身份经环境变量交给 Gateway；只 accept 一次，随后关闭监听并删除 socket 文件。首帧先比协议版本（精确相等），再核对 token 与实例身份；回 `welcome` 或带原因的 `rejected`。状态（Starting／Connected／Failed／Disconnected）只由监督任务经 `watch` 发布，UI 经命令与事件读取。Gateway 声明 `agentProviders: []`，UI 在任何状态下都显示「不可派发 Run」。Gateway stdout／stderr 写入 `logs/gateway.log`（JSON Lines），落盘前替换已知 token。

**检查入口**：`pnpm check`＝`protocol:check`（生成 TS 与 Rust 定义一致）→ `format:check`（rustfmt＋prettier）→ `typecheck`（tsc）→ `lint:rust`（clippy `-D warnings`）→ `test`（node:test＋cargo test）。2026-11-01 最终运行退出码 0，28 个测试全过；宿主测试连跑 3 次稳定。

| 验收 | 自动检查 | 手动证据（`tauri dev`） |
| --- | --- | --- |
| 主窗口、开发模式、宿主拉起钉住 Node | `real_gateway_connects_on_pinned_node_and_declares_no_agent_provider` | 窗口显示开发模式横幅；`ps` 显示 Gateway（pid 40913）父进程为宿主（pid 40799），命令为 `sidecars/node/bin/node …/packages/gateway/src/main.ts`，界面 Node v26.13.0 |
| Workspace 登记与回读 | `store` 6 个测试（重开回读、同目录幂等、规范化、各自 Project、WAL＋FULL、FK、拒绝非法路径） | 输入 `…/ws-demo/sub/..` 后列表显示规范化路径；`sqlite3` 读到 `journal_mode=wal`、`user_version=1`、workspace→project 关联；两次重启后仍从核心库读回 |
| 握手与真实连接状态 | 一次性 socket、错误 token→认证失败、协议 999→不兼容（含双方版本）、握手前退出、超时并收束、连接后进程退出／关闭通道→已断开；TS：Hello 内容、被拒处理 | 已连接时显示实例、pid、Node、协议 v1 与「不可派发 Run：Gateway 未声明任何 Agent Provider」 |
| 失败原因、日志不含 token | `missing_runtime_is_reported_as_such`、`control_token_is_redacted_from_gateway_logs`；UI 纯逻辑测试覆盖全部失败种类文案及「不可派发 Run」不变量 | 移走 sidecar Node 后启动：界面显示「连接失败 · 找不到钉住的 Node：…（先运行 pnpm sidecars:fetch）」 |
| 正常退出收束 | `real_gateway_connects…` 收束后进程组消失；`real_gateway_exits_when_the_host_disappears`（宿主消失→EOF→退出）；平台接缝测试含 SIGTERM 被忽略时升级 SIGKILL | 两次 ⌘Q 后宿主与 Gateway 进程均不存在；Gateway 日志无「channel closed」行，说明由宿主 SIGTERM 收束 |

截图在会话临时目录（不入库）：`01-connected.png`、`02-workspace-registered.png`、`03-runtime-missing-after-restart.png`、`04-relaunch-connected.png`。

**质量工具（ub-mode）**：dryer 无 ≥0.8 重复；mutator：TS 13/13、gen-ts 5/5、平台 5/5（工具在 macOS 杀超时变异体时 `killpg` EPERM 崩溃，平台文件改为逐个手工变异）、宿主 19/20，唯一存活为日志泵 1 秒等待上限（等价变异）。crapper：除 Tauri 胶水（`setup`、`forward_status`、`on_run_event`）与 React 组件 `WorkspacePanel` 外均 < 10；这些无组件／Tauri 测试设施，由上表手动证据覆盖，未为指标另建测试设施。

**与上游决议的差异（待用户确认是否回写票 21）**：
- 开发拓扑用 Node 26 原生类型剥离直接运行 Gateway 源码，不用 `tsx watch`：一次性 token 下 watch 重启必然认证失败，支持它需要重启／重连，属本票排除范围。
- 未实现启动序列 ④ 的握手重试（3 次，1／2／4 s）与 ① 单实例锁；Gateway 启动只做单次 5 s 握手。
- 只验证 `tauri dev`；`GatewayLaunch::development` 用编译期源码路径，打包的开发构建需随包 Node 与打包 Gateway（票 32 签名流水线）。
- Workspace 以绝对路径输入登记，未接系统选目录面板；核心库 schema 版本用 `PRAGMA user_version`，遇到更高版本拒绝打开，未做迁移前快照（本票无旧数据）。
- 关窗即退出（Tauri 默认），未实现票 10／21 的「关窗留在 Dock」。

## Review fixes（2026-11-02，未提交）

来源：独立评审记录 `/private/tmp/durio43-review-k25bc18s/REPORT.md`（固定候选，Spec 5 项、Standards 3 项）。本轮只修这 8 项及其直接相关失败，仍在分支 `codex/p0-43-desktop-gateway`，未提交、未推送、未写 GitHub；票 44–46 未开始，父票 42 未改。上节 2026-11-01 记录保留为当时事实；其中「失败路径残留 socket 已修复」只覆盖了 RuntimeMissing 早退，spawn 失败分支直到本轮第 5 项才修复。

证据分三类：**自动**＝`pnpm check` 内的行为测试；**探针**＝评审提供的受控复现脚本；**实机**＝本机 `tauri dev`／同一调试二进制的手动操作（截图在会话临时目录 `fix-05`、`fix-06`）。

| # | 问题 | 修复 | 证据 | 缺口 |
| --- | --- | --- | --- | --- |
| 1 | 应用数据区无排他保护 | 新增 `AppDataArea`（`data_area.rs`）：对 `durio.lock` 取排他锁（std `File::try_lock`），在打开核心库与建立控制 socket 之前取得；`CoreStore` 与 `GatewayLaunch` 都持有 `Arc<AppDataArea>`，二者存续期间锁不释放，进程退出（含被杀）由系统释放。第二实例在 setup 中打印原因并以退出码 1 退出，不打开核心库、不触碰 `run/`（Tauri 2 的 setup 错误会变成 panic／abort，实测退出码 134，故不经错误返回） | 自动：同进程第二持有者被拒；另一进程持有期间被拒、其退出后可取得。实机：第一实例运行时 4 次启动第二实例均退出码 1 并给出原因，第一实例宿主与 Gateway 的 pid、父子关系不变，`core.db-wal`／`-shm` 修改时间不变；⌘Q 后再次启动正常连接；tauri dev 监视器强杀并重启宿主后，新宿主取得锁并连接 | 未实现聚焦已有窗口／转交打开路径；锁文件不记 pid，不判定「上次未正常退出」（票 21 ① 其余部分）。评审 `socket-rebind-race.py` 用 Python 重演旧绑定序列，与新实现无关，未重跑；新实现下第二实例到不了绑定步骤 |
| 2 | UI 快照与事件竞态 | 协议新增 `GatewayStatusUpdate { revision, status }`，宿主唯一写入者每次发布递增 `revision`；`gatewayStatusFeed.ts` 先等订阅注册完成再取快照，按 `revision` 合并、只采用更新的一条；停止后不再更新，并注销迟到完成的订阅；查询失败在面板显示错误 | 探针：`ui-status-race.mjs` 指向修复前的 `App.tsx`，两种调度均复现宿主 connected／UI starting。修复后 effect 结构已变，探针无法抽取；两种调度改为 `gatewayStatusFeed.test.ts` 对真实模块执行（另含停止注销、查询失败共 4 条）。自动：宿主每次发布的 `revision` 严格递增。实机：三次启动，界面实例与 pid 均与宿主日志一致 | 真实 Tauri IPC 时序无法注入延迟，竞态判定依据是可控桥测试 |
| 3 | 组长退出后后代残留 | `terminate` 以「组长已回收且组内无存活成员」判定收束：SIGTERM，最多等 3 s；未收束则 SIGKILL，再最多等 2 s；组一旦确认消失即不再发信号（组号此后可能复用）；返回收束方式（在 SIGTERM 下收束／SIGKILL 后收束／仍有残留）并写入宿主 stderr。平台接缝新增 `process_group_alive`（`killpg(…, 0)`；本机实测只剩僵尸成员时返回 EPERM，回收后返回 ESRCH，故 EPERM 视为无存活成员）〔此判断有误，已由 Review fixes round 2 第 1 项更正〕 | 自动：组长响应 SIGTERM 退出、后代忽略 SIGTERM 时 `shutdown` 后后代不存活（修复前失败：后代存活）；协作退出的组得到「在 SIGTERM 下收束」、忽略 SIGTERM 的组得到「SIGKILL 后收束」；协作退出的 Gateway 能完成自身 SIGTERM 处理且 `shutdown` 在 1.5 s 内返回；平台：组长回收后后代仍使组存活、SIGKILL 后消失。测试结束前对自建后代 `kill -9` 兜底 | 「仍有残留」只记录，不再处理；后代自行 `setsid` 脱离进程组不在普通退出通路范围内 |
| 4 | 解析错误回显 token | 畸形 Hello 只保留 serde 错误类别与列号（`malformed_hello`），不含输入值；读取失败只带 OS 错误描述 | 自动：合成 token 分别放进 `type` 与 `capabilities` 两种畸形 Hello，宿主状态的 Debug 文本（即宿主 stderr 日志格式）、发给 UI 的 JSON 载荷、`gateway.log` 均不含该值，失败仍分类为 `MalformedHello`（修复前失败：detail 含 token） | 宿主 stderr 未实际捕获，以同一 Debug 格式断言 |
| 5 | spawn 失败残留 socket | `ControlSocket` 守卫持有 listener 与路径，丢弃即移除 socket 文件；只能在持有 `AppDataArea` 时建立，路径上的旧文件只可能是本数据区上次运行的残留 | 自动：不可执行文件得到 `SpawnFailed`、`run/gateway.sock` 不存在、同一数据区重试可以连上（修复前失败：socket 残留） | — |
| 6 | Gateway 收帧未校验 | `packages/gateway/src/hostFrame.ts` 的 `parseHostFrame` 校验 JSON、帧类型、协议版本、实例关联及拒绝原因字段；规则表用 `satisfies Record<生成类型的 kind／type, …>` 与 `@durio/protocol` 绑定；握手后任何帧均视为协议错误；出错时关闭通道、返回 `protocolError`，`main.ts` 以退出码 4 退出，异常不逃出回调 | 自动：缺版本、实例不符、版本不兼容、未知类型、非法 JSON、非对象、未知拒绝原因、拒绝原因缺字段 8 种情况均为 `protocolError` 且不触发连接成功；握手后的帧为 `protocolError`（修复前：畸形 welcome 被当作连接成功）。实测删掉一种拒绝原因的校验，`tsc` 报 TS1360 | 校验规则仍是 TS 手写（键集合由编译器与 Rust 生成类型对齐），未从 Rust 生成校验器 |
| 7 | 平台操作越过接缝 | 目录权限（`create_private_dir`，0700）、组存活探测、退出原因解释（`exit_cause`：退出码／信号）收进 `crates/platform`；`gateway.rs` 不再引用 `std::os::unix` | 自动：平台测试覆盖 0700 权限、退出码与信号、进程组存活；宿主原有握手、拒绝、退出测试不变通过 | 数据区锁用的是 std 的跨平台 `File::try_lock`，不经平台接缝；Unix socket 仍在宿主（按要求不重新设计） |
| 8 | 日志双写入者 | `write_log` 一个任务同时读 stdout 与 stderr，唯一持有日志文件；两路都结束后退出，保留 `stream` 标识与 token 替换 | 自动：两路各 300 行长记录逐行可解析、各流完整且有序；两路关闭后写入者在 2 s 内结束；token 替换测试不变通过 | 不以「未观察到交错」作结论，结构上已只有一个写入者 |

**附带发现与处理**
- 宿主测试新增的偶发失败：同一测试进程内释放锁后立刻重取时，并行测试 fork 出的子进程在 exec 前短暂共享锁的 fd。产品中锁在整个进程生命周期内只取一次，「重启」发生在新进程，所以把数据区与核心库重开测试改为一次持有或跨进程持有；宿主测试连跑 10 次无失败。
- tauri dev 监视器重启宿主后，有一次窗口为空白（AX 树中没有 web 内容）；全新启动未复现，界面正常，未继续调查。
- mutator 因超时强杀测试进程时，测试自建的进程组不会被清理（工具层面）；本轮发现 6 个残留的 `trap '' TERM` 进程组，均为本会话自建，已按组清理。

**检查结果（2026-11-02 修复后）**
- `pnpm check` 退出码 0，共 49 个测试：宿主 28、平台 6、协议 3、Gateway 5、UI 7。宿主与平台测试在最终代码上连跑 8 次无失败，结束后无残留测试进程。
- Tauri 实机：完成启动与状态展示、第二实例竞争（4 次）、⌘Q 退出、退出后再次启动；每次退出后宿主、Gateway 进程与 `run/gateway.sock` 均不残留。
- dryer：没有 ≥0.8 的重复。
- crapper：`supervise` 由 10.0 拆分降到 7；仍 ≥10 的只有 Tauri 胶水（`setup` 30、`forward_status`／`on_run_event` 12）与 React 组件（`WorkspacePanel` 20、`GatewayPanel` 12）。这些没有组件／Tauri 测试设施，由实机验证覆盖，**数值要求未满足**，未为指标另建测试设施。
- mutator：
  - TS（`control.ts`、`hostFrame.ts`、`gatewayStatusFeed.ts`、`gatewayView.ts`）35/35 杀死。
  - `data_area.rs`、`store.rs` 14/14 杀死。
  - `gateway.rs` 24 个变异点杀死 22 个（其中 L376 通过超时杀死）。存活 2 个，均判为等价变异：初始 revision 0→1（UI 只比较相对大小）、探测出错时的默认值（现有测试走不到出错分支）。〔后者表述有误：测试走不到只说明未覆盖，不构成等价证明；更正见 Review fixes round 2〕
  - `crates/platform/src/macos.rs` 9/9：原先存活的「探测信号 0→1」（会向组发 SIGHUP）已补测试杀死。
  - 首轮存活者中，revision 递增、协作退出、组已消失后补发 SIGKILL、日志写入者收尾 4 类均已补行为测试并复跑杀死；其中「组已消失后补发 SIGKILL」是把 `terminate` 的收束方式作为返回值暴露出来后才能断言。
- mutator 的限制：变异体导致测试超时后，工具强杀测试进程组时会因 macOS `killpg` EPERM 崩溃；测试自建的进程组若继承了工具的输出管道，还会让工具无限等待。为此改为逐行运行，并让测试自建的 shell 进程组不继承 stdio；每轮结束后清理本会话自建的残留进程组。

## Review fixes round 2（2026-11-02，未提交）

来源：第二轮复审记录 `/private/tmp/durio43-review2-_g9qmmdk/REPORT.md`（原 8 项中 5 项闭合；Spec S1、S2 与 Standards T1 共 3 项仍有残留）。本轮只修这 3 项及其直接相关失败，已闭合的 5 项未重做；仍在分支 `codex/p0-43-desktop-gateway`，未提交、未推送、未写 GitHub；票 44–46 未开始，父票 42 未改。上节记录保留为当时事实，其中两处已被本轮更正的判断就地加了指向。

证据分类：**自动**＝`pnpm check` 内的行为测试；**探针**＝评审提供的受控复现脚本，改为链接修复后的实现重跑；**实机**＝本机 `tauri dev` 操作（截图在会话临时目录，不入库：`r3-01-connected.png`、`r3-02-relaunch-connected.png`）。三项都先在修复前的实现上让新测试失败，确认失败原因与缺陷一致后才修复。

| # | 问题 | 修复 | 证据 | 缺口 |
| --- | --- | --- | --- | --- |
| S1 | EPERM 被当作进程组已消失 | `process_group_alive` 只把 ESRCH 映射为 `Ok(false)`（确认组已消失）；EPERM 与其他错误原样返回 `Err`，接口文档写明 `Err` 不能当作已收束。`terminate` 的等待函数改为 `observe_group_within`，交出最后一次观测：确认消失才是 `OnTerminate`／`AfterKill`，到期仍存活为 `Lingering`，到期仍无法探测为新增的 `Unconfirmed(ErrorKind)`。进程归属保护（先回收组长再探测、组消失后不再发信号）、SIGTERM→3 s→SIGKILL→2 s 的有界流程不变 | 自动：对组 1（launchd，属 root、始终存活）探测，断言结果不是 `Ok(false)`：修复前得到 `Ok(false)`，修复后普通用户得到 `Err`（以 root 运行时探测成功，同样通过；断言不依赖调用者身份）；探测总被拒绝、信号照常送达的平台包装下，协作退出的组修复前被记为 `Lingering`，修复后为 `Unconfirmed(PermissionDenied)`，两者都不是成功收束。原有正常退出、组长退出后后代忽略 TERM、协作退出不被补发 SIGKILL 且 1.5 s 内返回、忽略 TERM 的组为 `AfterKill` 等测试不变通过。探针：`group-probe` 复制到会话临时目录并改为链接仓库内平台 crate，在临时进程级 Seatbelt「deny signal」下探测同用户、仍存活的 `sleep` 组，得到 `Err(PermissionDenied)`（冻结实现为 `Ok(false)`）；自建进程已回收，未改系统设置。实机：两次启动、两次 ⌘Q，宿主日志均为「收束：OnTerminate」，宿主、Gateway 与 `run/gateway.sock` 无残留 | 未做僵尸识别，依据如下：按产品 25 ms 的轮询节奏，三种组形态各 10 次，组长回收后到 ESRCH 都在 30 ms 内，宽限期足以等过僵尸阶段。只有在无间隔的密集 `killpg` 循环中出现过 1–3 s 的 ok／EPERM 阶段，原因未查，不能推广为普遍规则。若僵尸阶段长于剩余宽限期，结果会是 `Unconfirmed` 而不是成功，即宁可少报成功。实机运行中的权限拒绝无法注入，这条路径依据的是自动测试与探针 |
| S2 | 认证通过的 Hello 元数据带出 token | `check_hello` 先完成版本与身份认证，再把 `(nodeVersion, capabilities)` 序列化后检查是否含本次 token；含 token 时整帧拒绝为 `MalformedHello { detail: "首帧的 nodeVersion 或 capabilities 含控制 token" }`，不写入 token 值。选择拒绝而不是脱敏，是为了不改写 Gateway 声明的版本或能力；按序列化检查，以后新增的能力字段也在覆盖范围内 | 自动：沿用原 token 回显测试（改名 `hello_carrying_the_token_is_rejected_without_echoing_it`），新增 `nodeVersion` 等于 token、`agentProviders` 含 token 两种合法形状的 Hello。修复前前者被接受为 Connected，token 出现在宿主状态行中。修复后 4 种输入（含原有 2 种解析失败）都分类为 `MalformedHello`；宿主 stderr 所用的 Debug 格式、发给 UI 的 JSON、`gateway.log` 都不含本次 Gateway 生成的合成 token。错误 token 仍为 `AuthFailed`（原测试不变），新检查在认证之后才运行，不会改变认证结论 | 宿主 stderr 与 Tauri IPC 未实际抓取，用相同的 Debug／serde 格式断言。评审的 `hello-token-main.rs` 内嵌冻结版 `check_hello` 副本，链接不到新实现（私有函数），没有重跑；它覆盖的两条路径改由上述测试经真实 `Gateway::start` 验证。只检查完整 token，不处理部分片段或编码变形 |
| T1 | 收帧验证器对未知对象强制转换而抛异常 | welcome 校验先判 `typeof protocolVersion === 'number'`，不是数字时返回固定描述「welcome 缺少数字形式的协议版本」；只有确认是数字才插入版本不兼容的描述。回调里没有加 try/catch，因为异常的根因在验证器 | 自动：复现输入 `{"type":"welcome","protocolVersion":{"toString":null},"gatewayInstanceId":"instance-from-host"}` 加入现有协议错误用例表，经真实 `runControlChannel` 与假宿主 socket 运行。修复前 `TypeError: Cannot convert object to primitive value` 从 line 回调逃出，测试失败；修复后通道关闭、结果为 `protocolError`、不触发 `onWelcome`。原 8 种协议错误与握手后额外帧的校验不变通过 | 校验仍是 TS 手写（同上节第 6 项） |

**检查结果（本轮修复后）**
- `pnpm check` 退出码 0，共 51 个测试：宿主 29、平台 7、协议 3、Gateway 5、UI 7（比上节各多 1 个宿主、平台测试；Gateway 用例表多 1 行）。
- 宿主与平台测试在最终代码上再连跑 3 次，均通过。`terminate` 改动影响收束时序，所以只重跑这一部分，没有重复上节的 8 轮全量。
- Tauri 实机：启动后界面显示「已连接」，实例、pid、Node v26.13.0 与宿主日志一致，并显示「不可派发 Run」；⌘Q 后收束结果为 `OnTerminate`；再次启动重新连接（新实例与 pid），再次 ⌘Q 收束；两次退出后都没有残留进程和 socket。权限拒绝和 token 污染两条失败路径不能在实机注入，由上表的自动测试与探针覆盖。
- crapper（`gateway.rs`、`macos.rs`、`hostFrame.ts`）：本轮改动的函数 `check_hello` 7.0、`terminate` 5.0、`observe_group_within` 5.0、`process_group_alive` 5.0、`parseHostFrame` 5.0，均 < 10。上节已披露的 Tauri 胶水与 React 组件 CRAP ≥ 10 未变，**数值要求仍未满足**，本轮未处理，也不以实机验证抵充。
- dryer：没有 ≥0.8 的重复。
- mutator（逐行运行改动行，规避工具超时强杀时的 `killpg` EPERM 崩溃）：
  - `macos.rs` `process_group_alive` 4/4 杀死。
  - `gateway.rs` 中 `check_hello` 4/4、`terminate` 3/3、`observe_group_within` 6/6 杀死。唯一存活的是上节已有的 `start` 初始 revision 0→1，本轮未涉及。
  - 工具没有生成变异点的两处做了手工变异：`hostFrame.ts` 类型检查取反，导致正常握手与协议错误用例失败；`gateway.rs` token 检查取反，导致 10 个宿主测试失败。去掉检查本身就是修复前的状态，即上表的红灯。两处均已杀死，源码已复原。
- 更正上节的变异等价表述：上节把「探测出错时的默认值 `unwrap_or(true)`」判为等价变异，理由是「现有测试走不到出错分支」。这只能说明该分支未覆盖，不能证明等价；把它改为 false 时，Err 路径会被当作已收束，行为确实不同。本轮这段代码已被显式的 Err 处理取代，Err 路径由 `ProbeDenied` 测试覆盖，相关变异点已杀死。
- 本轮 code-review（Standards／Spec 两路独立子代理，以评审冻结快照与当前文件的 `diff -u` 作为差异）：
  - Standards 没有硬违规。判断题 4 条均不改：`ProbeDenied` 测试替身大多是转发，但只有一处使用；token 子串匹配依赖 `mint_token` 产出 hex，不存在 JSON 转义问题；`(platform, child, pid)` 一起传递是存量；去掉「只剩僵尸不算存活」的语义后，僵尸阶段按有界重试处理，到期为 `Unconfirmed`，即上表 S1 的取舍。
  - Spec 未发现缺失或范围蔓延，提出 2 条低风险意见。其一：平台测试依赖非 root 调用者，已改为断言「不是 `Ok(false)`」，并在修复前的映射上复验仍会失败。其二：第一阶段探测出错后仍发 SIGKILL，未改。理由是组号合法时 `killpg(…, 0)` 只会返回 ESRCH 或 EPERM；EPERM 说明组号仍被占用，若被他人的组复用，SIGKILL 同样会因 EPERM 失败，与修复前 `unwrap_or(true)` 的行为相同。
- 质量工具运行中，变异体使收束失效或工具超时强杀测试后，留下了 2 个本会话自建的 `trap '' TERM` 进程组（启动于 02:20、02:23，落在本轮变异运行期间）。已核对来源并按组清理，之后无残留。

## Closeout record（2026-11-02，未提交）

第三轮独立评审已确认剩余 3 项闭合：EPERM 不再冒充进程组消失、含控制 token 的合法 Hello 元数据被拒、验证器不再转换未知对象而抛异常。此前 5 项闭合保持；本轮 Spec 新增 0 项、Standards 新增 0 项，未新增 P1 门槛。

用户随后要求「进行收尾」。本次将[交付材料](../deliveries/43-desktop-gateway/README.md)、最终评审报告、固定候选清单和两张实机截图归档到本主题，记录文件校验值，避免仅依赖临时目录。归档前核对 121 个文件与第三轮候选完全一致；复用最终 51 项测试、3 轮相关重复和已有实机证据，未重跑产品检查或修改实现。

**最终接受与关闭（2026-11-02）：** 用户明确确认：

> 票 43 接受这几处已列明的 CRAP 缺口；以后修改这些函数时，再结合真实行为补测试或重构。这只适用于本票，不修改全局 ub-mode，也不把指标记录成已达标。

接受范围仅为已披露的五个函数：Tauri `setup`（记录值 30）、`forward_status`／`on_run_event`（各 12）、React `WorkspacePanel`（20）、`GatewayPanel`（12）。这些数值仍未满足 < 10；本票第 6 项中的该要求按本次明确接受保留缺口，不记为指标通过。以后修改这些函数时结合真实行为补测试或重构；不自动扩展到其他票、新函数或全局 `ub-mode`。

据此将本票本地生命周期记为 `closed`、结果记为 `accepted-with-gaps`，清除当前负责人。票 44 对本票的前置已满足，依赖关系保留；票 44–46 尚未实施。父票 42 与 P0 阶段清单不改动，本票关闭不代表 P0 整体通过。沿用不提交、不推送的限制，未暂存、提交、推送、合并或写 GitHub。

## Comments

- 2026-11-01：用户确认四票拆分后通过 `to-tickets` 发布。规格就绪，未认领、未实施；GitHub 待同步。
- 2026-11-01：Claude Code 本地会话按 `implement`＋`ub-mode` 实施，见 Delivery record。六项验收在本机 `tauri dev` 实测通过；本地评审（非独立）发现并修复失败路径残留 socket 文件一处。改动未提交、未推送、未写 GitHub；票保持开放，待用户审阅提交后再决定状态。父票 42 未改动，票 44–46 未开始。
- 2026-11-02：按独立评审（8 项）修复，见 Review fixes。修复后 pnpm check 通过，Tauri 实机完成启动、状态、第二实例拒绝、退出与再次启动检查；剩余缺口逐项列在表中。改动仍未提交、未推送、未写 GitHub；票保持开放，未宣称票 43 或 P0 通过。
- 2026-11-02：按第二轮复审修复剩余 3 项（EPERM 不再算作已收束、含 token 的 Hello 元数据被拒、收帧验证器不再抛异常），见 Review fixes round 2。pnpm check 通过（51 个测试），Tauri 实机完成启动、状态显示、退出与再次启动检查；已披露的 CRAP 缺口与各项剩余缺口仍保留。改动未提交、未推送、未写 GitHub；票保持开放，未宣称票 43 或 P0 通过。
- 2026-11-02：第三轮独立评审无新增实质发现，剩余代码问题全部闭合。按用户「进行收尾」归档最终评审与实机截图并更新本地记录；CRAP 缺口未擅自豁免，票保持开放，见 Closeout record。
- 2026-11-02：用户明确接受本票已列明的 CRAP 缺口及后续修改时补测试／重构的处理方式。本地按带缺口交付关闭，票 44 前置已满足；不修改全局 `ub-mode`，指标仍记未达标。历史评审与证据原样保留，代码未提交、未推送。
- 2026-11-02：用户明确授权在当前分支按任务分开做本地提交。已分开保存 P0 规格与拆票（`fbe3a2c5`）和本票产品实现（`19266db1`），本票与验收归档随后单独提交。53 个产品文件与最终评审候选逐项 SHA-256 相同，复用 51 项测试和既有实机证据；提交前空白检查仅在自动生成协议类型中发现 4 处既有行尾空格，其余产品文件通过，保持已评审生成产物不变。票 44 未实施；未推送、合并、发布或写 GitHub。
