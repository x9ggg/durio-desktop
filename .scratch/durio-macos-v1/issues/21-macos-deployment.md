# macOS 初版的进程部署、安装更新与平台适配契约如何确定？

ID: 21
Type: grilling
Status: resolved
Assignee: none
Blocked by: 16, 15, 19, 25
Parent: 01
GitHub: https://github.com/nineofoursyrup/durio-desktop/issues/21
GitHub last known: open
Sync: pending
Updated: 2026-11-01

地图：[durio macOS 初版：产品与架构规格决策地图](../map.md)。导入依据与状态含义见 [来源说明](../IMPORT.md)；同步动作见 [同步清单](../SYNC.md)。

前置：[Skills、MCP 与自定义工具的扩展契约和信任边界是什么？](16-extensions.md)；[模型服务配置、路由和能力差异如何对用户保持一致？](15-model-services.md)；[本地持久化的写入责任、恢复一致性与保留边界是什么？](19-storage.md)；[macOS 初版采用哪条执行隔离路线及支持矩阵？](25-isolation-route.md)。

## Question

在 Tauri 2 + Rust/Tokio + React/TypeScript、Tailwind、shadcn/ui、Monaco、xterm.js 的指定栈下，如何组织桌面宿主、TypeScript Agent 运行进程、资源与协议，使 macOS 初版可安装、可运行、可诊断，并从第一天隔离平台代码？

决定最低 macOS 版本、Apple Silicon／Intel 支持、Node／运行时是否随包交付、开发与发行拓扑、sidecar 生命周期／IPC、签名公证、更新与数据迁移／回退、日志位置、离线启动、字体／资源打包以及外部依赖发现。尚未具备证书或分发账号时，应区分开发验收与正式分发验收。

Windows/Linux 在本地图只确定可替换的平台接口与未来兼容约束，不开展实际移植或验收。给出项目目录／包边界与验证路径，避免复制参考目录而制造无职责空包。架构异议在本票 grilling，不预先更换用户技术栈。

相关上下文：

- 地图：[durio macOS 初版：产品与架构规格决策地图](../map.md)
- [macOS 初版的首个可验证闭环、能力分期与完整 Core 验收如何确定？](02-scope-and-stages.md)
- [Tauri 2 的 macOS 宿主、权限隔离与分发有哪些真实约束？](06-desktop-host.md)
- [可切换 Agent Provider、统一 Gateway 与事件协议如何划界？](07-agent-gateway.md)
- [权限、隔离和敏感信息保护的可执行边界如何定义？](08-security-boundaries.md)
- [本地持久化的写入责任、恢复一致性与保留边界是什么？](19-storage.md)
- [模型服务配置、路由和能力差异如何对用户保持一致？](15-model-services.md)
- [Skills、MCP 与自定义工具的扩展契约和信任边界是什么？](16-extensions.md)

## 已决策输入（本地补充，待同步）

已决策输入：[权限、安全与授权生命周期决议](08-security-boundaries.md#answer) 确定允许范围与必需保证。实际隔离路线及支持矩阵由 [macOS 初版采用哪条执行隔离路线及支持矩阵？](25-isolation-route.md) 选择；本票消费其进程、签名、工具链与平台约束，不重新决定产品权限偏好。前置资料由 [哪些 macOS 执行隔离机制能落实已选安全边界？](24-isolation-research.md) 提供，资料研究不能替代原型或发行验收。

### 文件改动与恢复决议输入（本地补充，待同步）

[文件编辑、Inline Diff、代码检查点与回滚如何保护用户改动？](09-file-git-recovery.md#answer) 已确定：文件保护以真实 Workspace 直接写入为输入；系统／文件属性支持、恢复依据隔离和实际写入者收束需落实到部署支持矩阵。独立 Workspace 不能仅靠路径别名成立；Git 查询和恢复相关代码仍须避免执行项目配置时获得宿主权限。

### 执行生命周期决议输入（本地补充，待同步）

[会话、任务与终端进程的暂停、终止和崩溃恢复意味着什么？](10-execution-lifecycle.md#answer) 已确定：落实宿主／Provider／工具／PTY 的具体监督与实例识别，独立后台作业交接须在原临时授权失效前成立。关闭窗口继续，真正退出应用协调停止，初版不默认引入退出后继续工作的独立常驻服务。停止只针对明确拥有范围，不能误终止共享服务或其他用户进程。

### Evals 决议输入（本地补充，待同步）

[Evals 评估什么、怎样重现，并如何裁定有效结果？](13-evals.md#answer) 已确定：评测执行与评分使用明确的进程、目录及数据通路，落实原 Workspace／共享 Git 与评分材料保护，以及项目／会话／记忆／可控缓存起点和资源清理。普通 Coding 默认真实 Workspace 直写不能原样套用于评测；采用隔离路线票选定机制并逐模式验证，不能由独立目录推导外部副作用可回滚。

### 多 Agent 决议输入（本地补充，待同步）

[多 Agent 的委派、隔离、结果整合与最终验收怎样成立？](14-multi-agent.md#answer) 已确定：落实嵌套后代监督、总并发／预算准入、消息与控制、实际 writer 收束及受管副本生命周期。父子同目录写权安全交接，避免父持权或可让出的最后执行容量等待子任务形成死锁；共享 Git 另行协调。崩溃后按既定规则先核对、需重建时等用户明确继续，不因有任务树而自动重建或清理目录。

### 模型服务决议输入（本地补充，待同步）

[模型服务配置、路由和能力差异如何对用户保持一致？](15-model-services.md#answer) 已确定：落实 macOS 系统凭证库、指定环境变量引用及可信宿主／sidecar／SDK 的最小用途传递，在下一次实际发送／重试边界取得当前有效凭证并重验停用／撤权。缓存旧秘密、自行排队或重试的 adapter 必须可刷新、拦截或安全收束；无法保证时阻止新的依赖发送，不静默回退旧秘密。初版不交付本地模型接入、下载／安装或推理进程管理；本地 Agent／工具运行时、静态索引及受控测试仍按既定部署职责处理。

### 扩展契约决议输入（本地补充，待同步）

[Skills、MCP 与自定义工具的扩展契约和信任边界是什么？](16-extensions.md#answer) 已确定：MCP 协议层由 TS Gateway 实现，stdio 服务进程由 Rust 宿主按其 Execution Grant 启动与监督并纳入隔离路线，作为 Workspace 级受管资源懒启动、可配置空闲停止，硬停止按关闭 stdin→SIGTERM→SIGKILL；命令工具经 Host Tool Execution 执行且不经 shell 拼接。部署须为各 Provider 提供 durio 控制的配置目录，使其不读取用户的 `~/.codex`、`~/.pi/agent` 等目录，落实 Provider 原生 MCP／扩展加载默认关闭；durio 自身模型凭证与宿主敏感环境不进入任何扩展进程环境。全局技能安装来源为本地目录与固定 commit 的 git，无自动更新与市场。

### 本地持久化决议输入（本地补充，待同步）

[本地持久化的写入责任、恢复一致性与保留边界是什么？](19-storage.md#answer) 已确定：数据目录固定为 Tauri `app_data_dir`（macOS 为 `~/Library/Application Support/<identifier>/`）且初版不可配置，布局为 `core.db`、`blobs/`、`index/`、`providers/`、`backups/`、`ledger/`、`logs/`；核心库只由 Rust 宿主进程打开（WAL、`synchronous=FULL`、不开 fullfsync），宿主对数据目录持单实例锁；Provider 私有目录按 adapter × Workspace 分配并通过各 Provider 的 home／配置／checkpoint 路径注入；`index/` 与 `providers/` 排除 Time Machine 并以 `.noindex` 排除 Spotlight。本票需落实应用 identifier 与目录、环境注入、文件权限与进程锁、备份排除的实现，以及 SQLite 绑定与 FTS5／向量扩展的静态链接。不采用 `tauri-plugin-sql` 作为核心库访问层：它把 SQL 执行暴露给前端 IPC，违反“只有宿主进程打开核心库”（研究核对）。

### 项目工作台决议输入（本地补充，待同步）

[项目打开、切换与基础编辑工作台应提供怎样的完整体验？](22-project-workbench.md#answer) 已确定需由本票落实的平台机制：TCC 受保护目录的隐式授权（系统面板／拖放）与被拒后的“权限不足”路径；删除移到废纸篓；递归文件监听、FSEvents 目录级通知与丢事件整目录重扫、网络卷／外接卷限制；Monaco web worker 在 Tauri WebView 自定义协议下的加载（未经第一方文档确认，需原型）；dialog 授予的 fs scope 是否跨重启保留；文件对话框与拖放入口、系统 git 调用与凭证助手（克隆）、“在外部应用中打开”；初版不集成 Dock“打开最近使用”。事实与未核实项见 `docs/research/project-workbench-reference.md`（未提交／未推送）。

### 隔离路线决议输入（本地补充，待同步）

[macOS 初版采用哪条执行隔离路线及支持矩阵？](25-isolation-route.md#answer) 已确定候选路线为原生 Seatbelt 执行边界，本票须落实：durio 应用本身不启用 App Sandbox，仅 hardened runtime 与公证；每 Run 一个执行监督器作为独立签名可执行文件随包交付，受控出口与模型中继在宿主内承载；以 `/usr/bin/sandbox-exec -p … -D` 命令行启动项目进程并在应用与 Run 启动前执行隔离自检，自检失败即拒绝执行工具；执行侧数据区目录（替代 home、每 Run 临时目录，与应用数据区分离）、工具链资源的发现与用户确认登记、生成的最小 gitconfig 与 `GIT_CONFIG_GLOBAL`／`GIT_CONFIG_NOSYSTEM` 注入；Provider 配置目录（Codex 的 `model_providers` 指向模型中继、`shell_environment_policy` 排除中继 token、`externalSandbox`；Pi SDK 的 Operations 接线与 grep／find 替换）；控制通道只用 Unix socket 并校验对端，受控出口与中继使用每 Run 专属 loopback 端口；需要凭证的 git push／fetch 的一次性凭证通道；最低 macOS 版本与架构按原型票 29 实测结果定稿，VM 与 Network Extension 不在初版。部署不替代原型票的准入证据。

## Answer

2026-10-31，经三轮 HITL 讨论（第一轮 Q1–Q13、第二轮 Q1–Q6、第三轮 Q1–Q4），用户确认全部推荐项，并在第一轮明确修订两处：Q1 初版不支持 Intel Mac、只提供 arm64；Q2 只在 macOS 27 实测，由此第二轮收口构建下限为 27.0。本票确定 macOS 初版的部署契约：平台支持、进程拓扑与运行时交付、控制通道与生命周期、依赖发现、签名与两级验收、更新与迁移／回退、日志与诊断、离线启动与资源、启动序列、开发拓扑、仓库边界与平台接缝、库选择与验收路径。**本票不替代原型票 29 的准入证据，也不表示已构建、签名、公证或通过安装验收。** GitHub 暂不可用，先在本地记录，未提交、未推送。

消费的既定输入不重开：票 25 的拓扑、Unix socket 控制通道与不启用 App Sandbox；票 19 的数据目录与 `logs/`；票 10 的关窗继续、退出协调停止与不引入常驻服务；票 22 的 TCC／拖放路径；票 16 的 Provider 配置目录；票 15 的系统凭证库。本机事实：macOS 27.2（Darwin 27.2.0）、arm64、Xcode 已安装、Homebrew Node 26.8.2。

### 结论

- **平台**：初版只提供 Apple silicon（arm64）构建，不支持 Intel Mac；`minimumSystemVersion` 为 macOS 27.0，支持矩阵只列实测的 27.x。
- **运行时**：随包固定版本 Node（冻结时的 Active LTS 线，当前 26.x）加 esbuild 打包的 Gateway；随包独立签名的执行监督器与固定版本 Codex CLI；不依赖用户安装的运行时。
- **拓扑**：每应用实例一个长驻 Gateway；宿主是唯一控制通道 hub；监督器寿命等于其进程树寿命；宿主消失即收束退出。
- **分发**：开发构建用稳定自签名证书与 `.dev` identifier；发行构建 Developer ID＋hardened runtime＋公证，DMG 安装、updater 更新；不进 Mac App Store。
- **可诊断**：固定六步启动序列与降级模式；JSON Lines 日志；崩溃标记；用户导出的诊断包；无远程遥测。

### 平台支持与矩阵取值

| 维度 | 初版取值 | 依据 |
| --- | --- | --- |
| CPU 架构 | 仅 arm64；x86_64 与 universal 不支持 | 用户确认；Apple 已宣布 macOS 26 为最后支持 Intel 的版本；Node 26 x64 仅 Tier 2；无 Intel 机器可验收 |
| macOS 版本 | 构建下限 27.0；矩阵只列实测的 27.x | 票 25「只列实测通过的版本」；用户确认只测 27 |
| 版本变化 | 27 的后续小版本上线前重跑隔离自检与原型组；放宽下限须先在目标版本实测再改字段 | 票 25 已决 |

构建脚本不写死 target triple（由参数给出），这只是工程便利，不构成对 Intel 的任何支持承诺。票 25 矩阵中的 x86_64 行改为不适用，原型票 29 不再需要 x86_64 实测。

### 进程拓扑与运行时交付

| 组件 | 交付形式 | 说明 |
| --- | --- | --- |
| Rust 宿主 | Tauri 应用主可执行文件 | 承载 Tauri 命令、核心库、受控出口、模型中继、Gateway 与监督器的启动与控制通道 hub；受控出口与中继是宿主内 Tokio 任务，不是独立二进制 |
| 执行监督器 | 独立 Rust bin crate，`externalBin` | 每 Run 一个（票 25）；寿命等于其进程树寿命：Run 结束但仍有 Background Job 时继续存活并改挂到作业 |
| TS Gateway | 随包 Node 运行时＋esbuild 打包的 JS（原生模块预编译 arm64） | 每应用实例一个，宿主完成隔离自检后立即拉起；宿主负责带退避的崩溃重启，受影响 Run 按票 10 重连／重建；协议不假设单例，每条消息携带 Gateway 实例标识，为按 Project 分片留口 |
| Node 运行时 | Node 官方 arm64 二进制，`externalBin`，由 durio 重新签名 | 钉住冻结时的 Active LTS 线（当前 26.x），每次发行只升补丁版；只供 durio 自己的进程使用（控制侧 Gateway，以及将来由监督器在边界内启动的 Pi RPC）；不登记为项目工具链资源、不进项目 PATH |
| Codex CLI | 固定版本官方二进制，`externalBin`，附许可与校验和 | 版本即 adapter 准入锚点（当前 rust-v0.166.0）；不提供「使用系统 codex」选项 |
| Pi | npm 包，进 Gateway bundle | 控制侧 Pi SDK；边界内 Pi RPC 复用随包 Node |
| UI | React 资产随包 | 不在可信执行链内（票 25） |

放弃的形式：Node SEA（仍 active development、只能嵌一个 CommonJS 脚本）、pkg 单文件（仅教程示例）、Bun（Pi SDK／LangGraph／node-pty 兼容未证）、依赖用户自装 Node（GUI 应用不继承 shell PATH，版本漂移无法准入）。

### 控制通道与生命周期

- **星形拓扑**：宿主在应用数据区 `run/`（0700）监听 Unix socket；Gateway 与每个监督器由宿主启动，经环境变量取得 socket 路径与一次性 token，连接后宿主做 peer 校验（pid 到签名的核验方式交原型 29）。控制通道不用 loopback TCP（票 25）。
- **帧与载荷**：NDJSON 帧承载票 07 的事件协议；大对象走 Blob 引用，不在帧内传内容。
- **stdio 归属**：所有子进程的 stdout／stderr 只作日志由宿主收集；边界内 Provider、工具与 PTY 的字节流由监督器持有，经宿主转发给 Gateway；不传 fd（Node 无接收任意 fd 的 API）、不开 TCP。
- **孤儿语义**：宿主消失（socket EOF）时，Gateway 与监督器停止接受新命令，对进程树先协作后强制终止，然后退出；初版不保留孤儿等待重连，符合票 10「不引入退出后继续工作的常驻服务」。
- **退出路径**（票 10 已决，部署落实）：关闭窗口应用继续留在 Dock；用户退出触发协调停止并显示仍在运行、停止中与未确认对象；不安装 LaunchAgent 或守护进程。

### 外部依赖发现

| 依赖 | 规则 |
| --- | --- |
| `/usr/bin/sandbox-exec` | 由隔离自检负责；缺失即拒绝执行工具（票 25） |
| git | 先查 `xcode-select -p` 与 Homebrew 路径再调用，避免 `/usr/bin/git` 在未装 Command Line Tools 的机器上触发系统安装对话框；缺失则 Git 功能显示「未安装」并给安装指引 |
| 项目工具链（node、npm／pnpm 等） | 首次启动引导与手动「重新扫描」时做一次登录 shell PATH 探测，加已知安装根（Homebrew、nvm、fnm、volta、mise、asdf、cargo）；用户确认后登记为只读工具链资源（票 25），登记写入核心库；每次启动核对登记路径是否仍存在 |
| 代装 | durio 初版不代装任何工具；首个闭环缺 Node 时给安装指引，不用随包 Node 顶替 |

### 签名、公证与两级验收

| | 开发构建（Tier A） | 发行构建（Tier B） |
| --- | --- | --- |
| 签名 | 自建并长期保存的自签名证书「Durio Dev」，不是 ad-hoc（ad-hoc 无稳定 designated requirement，Keychain ACL 与 TCC 授权会在每次重建后重弹） | Developer ID Application＋hardened runtime＋公证＋staple |
| identifier | `app.durio.desktop.dev` | `app.durio.desktop` |
| 数据与授权 | 独立数据目录、Keychain 条目与 TCC 记录，可与发行版并存 | 同上 |
| updater | 关闭 | 开启 |
| 用途 | 本机开发验收；P1–P3 阶段预览版自用 | P4 安装与更新验收；对外分发 |
| 前置 | 无 | Apple Developer Program 账号（记入交接清单，不开票） |

- identifier 初版之后不再更改：更改等于数据迁移加全部重新授权。
- 每个二进制有自己的 entitlements：Node 带 JIT 例外，宿主与监督器不带；Tauri bundler 默认对全部二进制套同一份配置，定制方式由研究票 31 核对。已核对（2026-11-01）：bundler 没有逐二进制配置项，Codex 重签同样需要 JIT 例外，`.node` 原生模块需自行预签；交付路径由 [随包 Node／Codex 的逐二进制签名流水线如何落地，登录钥匙串方案是否维持？](32-bundled-binary-signing-pipeline.md) 决定。
- 系统凭证库：用登录钥匙串的 generic password 条目，service 名由 identifier 派生，访问控制靠稳定的签名身份；不用 data protection keychain（需 keychain-access-groups 类 entitlement 与 provisioning，事实由票 31 核对）。已核对（2026-11-01）：Developer ID 应用可用 data protection keychain，但需嵌入 provisioning profile；Apple 将 file-based keychain 标为「走向弃用」；是否维持由上一条所引讨论票决定。
- 不进 Mac App Store：应用不启用 App Sandbox（票 25），外部分发是唯一路径。

### 更新、迁移与回退

- tauri-plugin-updater；静态 `latest.json` 与 `.app.tar.gz` 产物放 GitHub Releases（恢复后）；更新私钥离线保存，与 Apple 签名分离；单一渠道。
- 启动后非阻塞检查加手动检查，后台下载；安装只在用户确认重启时执行，走票 10 的协调停止，有活动 Run 先提示停止、不自动杀。
- 新版本首启先做迁移前快照再前向迁移（票 19），期间显示进度、不接受新命令；旧版本打开新 schema 直接拒绝并指向快照恢复。
- 初版不做应用自动回滚：回滚＝重装旧 DMG＋在应用内恢复迁移前快照。
- 索引库版本不兼容时静默重建；Provider 私有状态的兼容由各 adapter 负责，无法 resume 则按票 10 重建 Run。
- 发行构建无论是否经 updater 安装均须公证。

### 日志、崩溃与诊断包

- 日志在应用数据区 `logs/`（票 19）：JSON Lines，按进程分文件（host、gateway、supervisor），Gateway 与监督器的 stderr 由宿主收集；按大小轮转加保留天数，数值交质量票 23；脱敏在宿主边界（票 19）。
- 崩溃：Rust panic 钩子写日志并留崩溃标记；下次启动检测到崩溃标记或 pid 已死的锁文件即显示「上次未正常退出」并提供导出。
- 诊断包：版本、自检结果、工具链登记、支持矩阵命中项、最近日志（脱敏），打包到用户选择的位置；提示系统崩溃报告位于 `~/Library/Logs/DiagnosticReports`。
- 初版不做任何远程遥测或崩溃上报。

### 离线启动与资源

- 无网络时可完整启动并查看历史；更新检查与模型服务不可达都不阻塞启动，只在对应面板显示状态。
- 所有前端资产（Monaco、xterm.js、字体、图标）随包；运行时 CSP 不含远程源，dev 模式只放行 Vite dev server。
- 字体：UI 用系统字体栈；代码与终端随包一款 OFL 等宽字体并以 Menlo 回退，许可文件入包；具体字体名跟设计稿 token。
- Info.plist 携带 Desktop、Documents、Downloads、可移动卷、网络卷与本地网络的 usage description；本地网络一项是因为受控出口在宿主进程内，用户放行内网目标时 macOS 15 以上会向 durio 弹本地网络权限。

### 启动序列与降级模式

| 步骤 | 内容 | 失败处理 |
| --- | --- | --- |
| ① 单实例 | 二次启动聚焦已开窗口并转交打开路径；宿主对数据目录加锁（票 19）；锁文件 pid 已死视为上次异常退出 | 阻止进入主界面 |
| ② 数据目录与迁移 | 创建布局；旧应用遇新 schema 拒绝并给快照恢复入口；需迁移先快照再迁移并显示进度 | 阻止进入主界面 |
| ③ 隔离自检 | 票 25 的阳性／阴性对照 | 降级模式 |
| ④ Gateway | 拉起并完成版本精确匹配握手，超时重试有限次 | 降级模式 |
| ⑤ 工具链核对 | 已登记资源路径是否仍存在 | 降级模式（缺失项在 Run 启动时提示） |
| ⑥ 更新检查 | 非阻塞 | 仅显示状态 |

降级模式：应用打开，可浏览历史、编辑文件、导出诊断包，拒绝新 Run，「启动诊断」面板逐项显示原因。「可运行」＝六步全部通过且首个闭环样本可跑；「可诊断」＝每步失败都有原因与诊断包。

### 开发拓扑

- 开发与发行走同一条启动代码路径，只有二进制路径不同。`tauri dev` 下 UI 走 Vite；Gateway 由 `tsx watch` 从源码运行，仍用 `sidecars/` 里钉住的 Node，不用 Homebrew Node；监督器 debug 构建。
- `tauri dev` 下 bundler 不签名，对端校验退为 pid 加可执行路径核验，窗口显示「开发模式」横幅；签名核验、Keychain 与 TCC 行为用开发构建（Tier A）验收，不用 `tauri dev` 的结果冒充。
- sidecar 拉取脚本校验 SHA-256 与来源 URL，失败即中止构建；`sidecars/` 不入 git。
- 本机与 CI 共用 `scripts/` 的同一套构建、签名、拉取脚本；CI 待 GitHub 恢复后接入，不是初版前置。

### 仓库与包边界

```
apps/desktop/            Tauri 应用
  src/                   React UI（Tailwind、shadcn/ui、Monaco、xterm.js）
  src-tauri/             宿主 bin crate：Tauri 命令、核心库、受控出口、模型中继、Gateway 与监督器的启动、控制通道 hub
  sidecars/              构建时按校验和拉取的 Node 运行时与 Codex CLI，不入 git
crates/supervisor/       执行监督器 bin crate（externalBin）
crates/platform/         Platform trait ＋ macos 模块（五个接缝）
crates/protocol/         控制通道与事件协议类型，生成 TS 类型
packages/gateway/        TS Gateway：Pi SDK、LangGraph、Codex app-server、Pi RPC adapter，MCP 客户端
packages/protocol/       由 crates/protocol 生成的 TS 类型（生成产物）
scripts/                 构建、签名、sidecar 拉取、诊断包校验；本机与 CI 共用
```

Rust workspace 与 pnpm workspace 都放仓库根。没有第二个消费者就不抽库：宿主内的核心库、受控出口、中继先作为 `src-tauri` 内的模块，出现第二个二进制需要复用时再抽 crate。

**平台接口（Windows／Linux 只留接口）**：平台差异只允许出现在五个接缝：① 路径与运行时／工具定位；② 进程监督与 PTY（session、进程组、停止语义）；③ 执行边界与文件授权（profile 编译、TCC）；④ 凭证库访问；⑤ 安装、更新与签名。`crates/platform` 承载 trait 加 `macos` 模块（cfg 门控），非 macOS 目标 `compile_error!`，不建 windows／linux 空包；其余 crate 只经 trait 使用平台能力；Tauri 的分平台配置留在 tauri.conf 的平台分段。

### 库选择与系统机制

- **SQLite**：rusqlite 开 `bundled` 静态编入 SQLite 并启用 FTS5；不开 `load_extension`、不装动态扩展；sqlite-vec 静态链接且只进索引库路径，语义检索开启时才初始化（票 17 默认关闭）；核心库不链接向量扩展。
- **Git 读取库**：git2（libgit2 vendored 静态链接），关闭 HTTPS／SSH 传输特性与外部 filter／hook／credential helper，宿主只做本地读取；clone 与所有 `git` 命令按票 25 由系统 git 以用户身份或在边界内执行。
- **Spotlight 与 Time Machine 排除**：`.noindex` 只在目录名后缀生效，票 19 的 `index/`、`providers/` 改名为 `index.noindex/`、`providers.noindex/`，其余布局不变（已在票 19 追加澄清）；Time Machine 排除在创建目录时用 CoreServices `CSBackupSetItemExcluded` 设置，不调用 `tmutil` 子进程。
- **Provider 环境注入**：各 adapter 的 home／配置路径环境变量（如 Codex 的 `CODEX_HOME`）按票 16／19／25 指向 Provider 私有目录与 durio 控制的配置目录，具体变量名在各 adapter 准入时按版本文档核对。
- **凭证库**：登录钥匙串 generic password（见签名节）。

### 验收路径

**开发验收（Tier A，本机，P1 起）**：开发构建首启通过全部六步；首个闭环样本可跑；二次启动聚焦；关窗继续、退出协调停止；人工制造 Gateway 崩溃后的降级与恢复；崩溃标记与诊断包导出；`.dev` 与发行版并存不串数据。

**发行验收（Tier B，P4，干净的 macOS 27 机器或虚拟机）**：浏览器下载 DMG（带 quarantine），默认 Gatekeeper 下首启；断网首启；TCC 弹窗与拒绝路径；Keychain 条目在升级版本后仍可读；updater 从 n−1 升到 n，含迁移前快照、迁移进度、旧版本拒绝新 schema；回滚流程走通；诊断包字段齐全。

证据命令固定为 `codesign --verify --deep --strict`、`spctl --assess --type execute`、`xcrun stapler validate`、`notarytool log`；结果连同机器与系统版本记入质量票 23 的验收矩阵。

### 新开票与下游责任

- [Tauri WebView 平台事实验证：Monaco worker、持久 scope、TCC 拒绝与 FSEvents 网络卷在 Tauri 2 下的实际表现是什么？](30-webview-platform-facts.md)（task，AFK，无前置）：跑最小样例记录事实，不做产品代码；若 worker 在 `tauri://` 下不可用，UI 资产服务的替代方案在该票结论后决定。地图雾区对应条目已清除。
- [随包 Node／Codex 二进制的签名公证要求、Tauri 逐二进制 entitlements 与 updater 产物在 Gatekeeper 下的行为有哪些第一方事实？](31-signing-and-bundled-binaries-research.md)（research，AFK，无前置）：Node 的 hardened runtime entitlements、Tauri bundler 逐二进制 entitlements 定制、公证检查项、updater 产物与 Gatekeeper、Codex CLI 再分发许可与官方二进制来源及校验、登录钥匙串与 data protection keychain 的 entitlement 要求。
- 两票都不阻塞本票结案，结果进交接与质量票 23。
- 研究票 31 已于 2026-11-01 解决；核对出的四项修正（Codex 亦需 JIT 例外、bundler 无逐二进制配置项、`.node` 需自行预签、file-based keychain 走向弃用）由 [随包 Node／Codex 的逐二进制签名流水线如何落地，登录钥匙串方案是否维持？](32-bundled-binary-signing-pipeline.md)（grilling，HITL，无前置）承接，待验证项归属亦在该票决定。
- [各阶段的产品质量预算、支持矩阵与整体验收如何确定？](23-quality-and-acceptance.md)：日志轮转与保留数值、启动时间预算、Tier A／B 验收清单入矩阵、矩阵取值（arm64、27.x）。
- [第二轮交互原型：编辑器审阅、无障碍流程、扩展准入、记忆、持久化对话框、代码关系与 Evals 能否沿用同一交互语言？](28-workbench-prototype-round-2.md)：启动诊断面板与降级模式、工具链登记确认、更新重启提示、「开发模式」横幅、「上次未正常退出」与诊断包导出的交互表达。
- [原生 Seatbelt 执行边界、受控出口与模型中继能否在 macOS 上落实已选安全契约？](29-isolation-boundary-prototype.md)：x86_64 项不再适用；peer 校验的 pid 到签名核验方式。
- 交接清单（实现阶段前置，不开票）：Apple Developer Program 账号与 Developer ID 证书、notarytool 凭证、updater 密钥对生成与离线保存、自签名「Durio Dev」证书创建。

### 术语与 ADR

术语已入主工作树 `GLOSSARY.md`：控制通道、诊断包、开发构建、发行构建、支持矩阵。ADR：`docs/adr/0003-apple-silicon-only-bundled-runtime-developer-id.md`（主工作树，未提交／未推送）。ADR 0002 以「Intel 与 Apple silicon 都在范围」为选择 Seatbelt 的理由之一，本票收窄为仅 arm64，其余理由仍成立，路线不重开。

本次未构建、未签名、未公证、未申请账号、未安装工具、未读取凭证、未调用模型、未实现产品。本票关闭仅表示部署契约已决定；可实施性与准入以原型票 29、事实票 30、研究票 31 的证据为准。

## Comments

- 2026-10-31：按用户要求迁移至本地 Markdown 跟踪。原始问题、已发布决议与未同步变更分别保留；本次迁移没有新增产品决策。

- 2026-10-31：第一轮 Q1–Q13（架构、最低版本、运行时交付、Gateway 模型、控制通道与孤儿语义、随包二进制与依赖发现、两级签名、identifier、更新与回退、日志诊断、离线资源、新开两票、平台接缝），用户修订 Q1 为不支持 Intel 仅 arm64、Q2 为只测 macOS 27，其余按推荐。第二轮 Q1–Q6（下限收口 27.0、仓库布局、启动序列与降级模式、开发拓扑、验收路径、术语与 ADR）与第三轮 Q1–Q4（rusqlite bundled＋FTS5 与 sqlite-vec 静态、git2 vendored、`.noindex` 目录命名与 `CSBackupSetItemExcluded`、登录钥匙串）用户均「都按建议」。本票本地解决；Answer、地图索引与雾区、下游输入（19／23／25／28／29）、术语、ADR 0003 与新票 30／31 已更新。研究票 31 的后台研究子代理已启动，完成后在该票登记 context pointer。GitHub 同步待恢复后按清单执行。

- 2026-11-01：研究票 31 的后台研究子代理被用户终止，未产出报告；该票回到前沿待认领。本票决议不受影响，其中标注「由票 31 核对」的 entitlements、逐二进制签名定制与凭证库 entitlement 事实仍为待验证。

- 2026-11-01：更正前一条：研究票 31 的子代理实际已完成，报告 `docs/research/macos-signing-and-bundled-binaries.md`（主工作树，未提交／未推送）于 01:45 落盘，票 31 已本地解决。核对结果：Developer ID＋hardened runtime＋公证＋staple、Tier A 稳定自签名、`.dev` 并存、identifier 不改、minisign 静态 JSON、确认后重启、登录钥匙串方向与证据命令均得到支撑。四项需修正或细化，本票 Answer 不自行改写（只在两处加注核对结果），交新建讨论票 [随包 Node／Codex 的逐二进制签名流水线如何落地，登录钥匙串方案是否维持？](32-bundled-binary-signing-pipeline.md)：① Codex 重签同样需要 JIT 例外（官方签名带 `allow-jit`＋`allow-unsigned-executable-memory`），「仅 Node 带 JIT」需改写；② Tauri bundler 无逐二进制 entitlements 配置项且 `beforeBundleCommand` 预签会被 `--force` 覆盖，可行路径为 `bundle.macOS.files` 预签（Node／Codex 不再走 `externalBin`）、构建后重签加手工公证、`--no-sign` 全手工，后两者需重做 DMG／`.app.tar.gz`／`.sig`；③ Gateway `.node` 原生模块放 Resources 时 bundler 不签，须由同一 Team ID 预签并建议放 `Contents/Frameworks`；④ Apple 将 file-based keychain 标为「走向弃用」，data protection keychain 对 Developer ID 可行但需嵌入 provisioning profile。待验证项已作为候选登记到原型票 29 与质量票 23 的 Comments。
- 2026-11-01：票 30 实测：`tauri://` 下 module worker 可用，UI 资产保持自定义协议、`worker-src 'self'`，不开 loopback HTTP；TCC 对 ad-hoc（linker-signed）构建按 CDHash 记账，重建即重新弹窗，印证开发签名用稳定自签名证书的决定。详见 `../prototypes/30-webview-facts/REPORT.md`。

- 2026-11-01：原生边界原型的 hardlink 读写证据触发隔离路线重开，见 [文件门控报告](../prototypes/29-isolation-boundary/REPORT.md)。本票既有平台／发行选择保留为历史决议；依赖执行边界的部署与控制侧拓扑在路线重新确定后须核对，不据本票已解决推导隔离可实施或准入。原型本轮未完成 Durio Dev／Developer ID 签名矩阵。

- 2026-11-01：隔离路线票修订：执行侧数据区迁至执行卷；六步启动序列增加执行卷挂载核对与跨卷 `link()`＝EXDEV 自检（判定同卷用 `statfs` 挂载身份）；V1 由用户在磁盘工具新建 APFS 卷、durio 只引导与核对（不代做、不提权，沿用「不代装」）；V2 稀疏镜像由 durio 用户态管理，是否进矩阵待原型票 33；`/private/tmp` 不授予。若 E′ 获批，签名流水线（票 32）增加 entitlement 与 provisioning。「不安装 LaunchAgent 或守护进程」不变（uid 分离仅为后备）。详见[macOS 初版采用哪条执行隔离路线及支持矩阵？](25-isolation-route.md#answer)。

- 2026-11-01：原型票 33（V2 镜像轮）结案，用户裁定 V2 进矩阵、组 4／5 入口与 Codex 边界内布局按证据准入；本票实现交接须落实以下事实（见 `../prototypes/33-execution-volume-boundary/REPORT.md` 第 8 节）：① 模型中继与控制通道的对端核验以 designated requirement（`SecCode`／`SecRequirement`）实现，替代原型的 Team ID／CDHash 字符串比对，核验链为连接→pid→属于该 Run 进程树→可执行文件→签名要求；ad-hoc 签名无稳定身份，随包 Node、监督器与 Gateway 的签名身份交票 32。② V2 镜像由用户态 `diskutil image create／attach／eject` 管理（macOS 27 已把 `hdiutil create／attach／detach` 标为 deprecated），挂载须 owners on 与 nobrowse（`diskutil image attach` 默认 noowners）；登记与自检以 APFS Volume UUID 为身份键（设备节点与 fsid 重挂后可变）；启动序列的执行卷核对可用用户态 `fsck_apfs -n`／`diskutil verifyVolume`（无需管理员）；band 不自动回收、bundle 文件参与 Time Machine 而挂载卷不参与，bundle 的备份处理待实现交接时决定。③ 工具链登记：边界内不能用 `/usr/bin/git`、`cc` 等 xcrun shim（dlopen Xcode.app 被拒），须登记 CLT 真实二进制并注入 `SDKROOT`；corepack shim 需 `COREPACK_HOME` 在执行侧数据区；初版登记 npm 与 pnpm ≤11，pnpm 12 已知不兼容。④ Codex 配置：`sandbox_mode` 只接受 read-only／workspace-write／danger-full-access，`externalSandbox` 仅在协议层（`turn/start.sandboxPolicy`），边界内布局以 `danger-full-access` 关闭 Codex 自带沙箱（Seatbelt 不可嵌套）、由 durio profile 约束整树；`shell_environment_policy.exclude` 对 `command/exec` 与 `thread/shellCommand` 均生效；对 loopback 中继须设 `NO_PROXY=127.0.0.1,localhost`；app-server 在 stdin 关闭即退出；Codex 启动时向 github.com／chatgpt.com 发非模型请求，受控出口默认拒绝、按用途授权。⑤ Pi 1.4.0 的 `BashOperations.exec` 传入 Gateway 自身环境，监督器须以自己的环境覆盖 HOME／TMPDIR／PATH；bash 工具需 `sessionManager` 上下文且 `exposeSessionEnvironment: false`。⑥ 边界内 `fs.watch` 依赖 profile 放行 `com.apple.FSEvents`，事件类型一律 rename。详见[执行卷上的原生 Seatbelt 边界、别名检测、受控出口与模型中继能否在 macOS 上落实已选安全契约？](33-execution-volume-boundary-prototype.md#answer)。

- 2026-11-01：质量票 23 已解决，本票交其裁定的数值与验收维度均已给出（见[各阶段的产品质量预算、支持矩阵与整体验收如何确定？](23-quality-and-acceptance.md#answer) 的「模块数值」「部署与隔离数值」「产品级预算」各节），并转录到主工作树 `docs/acceptance/budgets.md`；本票验收场景按引用进入 `docs/acceptance/stages/`。实现按该目录执行，修订经其修订记录。
- 2026-11-01：原型票 37 裁定解析级引擎为 TypeScript 6 LanguageService，由随包 Node 的 sidecar 独占一个引擎进程（`--max-old-space-size=2048`，RSS 预算 2.5 GB），归入本票进程树内存口径；引擎版本与项目 TS 版本可能不同，索引状态记录。

- 2026-11-01：隔离路线票第二次修订撤销执行卷，本票实现交接相应调整：① 启动序列去掉「执行卷挂载」，六步改五步（单实例与锁、数据目录核对、隔离自检、Gateway 拉起与握手、工具链核对；更新检查非阻塞不计），隔离自检只保留阳性／阴性对照，不再有挂载身份与跨卷探针；② 执行侧数据区回到 `~/Library/Caches/<identifier>/exec/`，Provider 私有目录回到应用数据区；③ 上一条评论第 ② 项的 V2 镜像管理（`diskutil image`、Volume UUID 身份、`fsck_apfs`、bundle 备份处理）全部取消；④ `/private/tmp` 整体仍不授予，但授予 `/private/tmp/pnpm-store-operation-locks-<uid>` 字面路径的创建与读写，工具链登记改为 npm 与 pnpm 不限版本、均待验证；⑤ profile 生成器对 Workspace 与执行侧数据区之外的任何源一律不放行 `file-link`，临时授权也不例外。对端核验 designated requirement、CLT 真实二进制与 `SDKROOT`、Codex／Pi 配置事实、非模型端点默认拒绝不变。详见[macOS 初版采用哪条执行隔离路线及支持矩阵？](25-isolation-route.md#answer) 的「第二次修订」各节与[V2 执行卷镜像的备份、损坏恢复与迁移语义是什么？](39-execution-volume-image-backup-and-recovery.md#answer)。

- 2026-11-01：讨论票 32 已解决，本票「签名、公证与两级验收」「进程拓扑与运行时交付」两节按其决议细化（正文不改，以本评论为准）：① 随包 Node 与 Codex 不再走 `externalBin`，改为预签名后经 `bundle.macOS.files` 放入 `Contents/Helpers/`，执行监督器仍为 `externalBin` 并与宿主共用不含 JIT 的全局 entitlements，bundler 的公证、DMG 与 updater 产物流程不变；② Codex 保留 OpenAI 原签名与其 JIT 例外、不重签，随包取 npm 平台包布局去掉 voice 组件并附许可文件，对端核验用 OpenAI 的 designated requirement 加 bundle 内路径条件，「仅 Node 带 JIT 例外」改为「随包 Node 带 JIT 例外，Codex 保留原签名自带例外」；③ Node 只带 `allow-jit`，冒烟不过再加 `allow-unsigned-executable-memory`，永不带其余四项，标识符 `app.durio.desktop[.dev].node`；④ `.node` 原生模块由 durio 预签放 `Contents/Frameworks/`，JS 留 Resources，Tier A library validation 不过时 Node 加 `disable-library-validation` 或关 hardened runtime，差异只在 Tier A；⑤ 凭证库维持登录钥匙串 generic password、只由宿主访问，file-based keychain「走向弃用」与 SecItem shim 缺陷为接受的风险，data protection keychain 待 E′ 的 provisioning profile 到位后再评估；⑥ 交接清单新增预签脚本、Codex 随包裁剪与许可文件、Node 冒烟样例、Tier B 预检（拿到 Developer ID 后立即做一次签名、公证与 staple）。详见[随包 Node／Codex 的逐二进制签名流水线如何落地，登录钥匙串方案是否维持？](32-bundled-binary-signing-pipeline.md#answer)。
- 2026-11-01：隔离路线票第三次修订：用户放弃 E′，票 34／36 关闭出范围（[路线票](25-isolation-route.md#answer)）。签名流水线不再预留 ES entitlement 与 provisioning profile 的嵌入；守护进程决议不受影响（uid 分离仍不启用）。不重开本票，待同步澄清。
