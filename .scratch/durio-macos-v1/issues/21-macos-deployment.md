# macOS 初版的进程部署、安装更新与平台适配契约如何确定？

ID: 21
Type: grilling
Status: resolved
Assignee: none
Blocked by: 16, 15, 19, 25
Parent: 01
GitHub: https://github.com/nineofoursyrup/durio-desktop/issues/21
GitHub last known: open
Sync: pending（追加 2026-11-09 Codex 布局裁定评论、Tier A 签名身份变更评论；未同步远端）
Updated: 2026-11-09（Tier A 签名身份变更评论追加）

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

2026-10-31，经三轮 HITL 讨论（第一轮 Q1–Q13、第二轮 Q1–Q6、第三轮 Q1–Q4），用户确认全部推荐项，并在第一轮明确修订两处：Q1 初版不支持 Intel Mac、只提供 arm64；Q2 只在 macOS 27 实测，由此构建下限为 27.0。2026-11-01 收口（[票 40](40-scope-and-acceptance-consolidation.md#answer) Q5、Q8–Q10）：只做 Tier A 开发构建，Developer ID／公证／updater 移出初版；受控出口删除；启动序列改五步；对端核验改为一次性 token。本文为现行决议，历史见文末与 git 基线 `8f35b97`。**本票不表示已构建、签名或通过安装验收。**

消费的既定输入不重开：票 25 的拓扑、Unix socket 控制通道与不启用 App Sandbox；票 19 的数据目录与 `logs/`；票 10 的关窗继续、退出协调停止与不引入常驻服务；票 22 的 TCC／拖放路径；票 16 的 Provider 配置目录；票 15 的系统凭证库。本机事实：macOS 27.2（Darwin 27.2.0）、arm64、Xcode 已安装、Homebrew Node 26.8.2。

### 结论

- **平台**：初版只提供 Apple silicon（arm64）构建，不支持 Intel Mac；`minimumSystemVersion` 为 macOS 27.0，支持矩阵只列实测的 27.x。
- **运行时**：随包固定版本 Node（冻结时的 Active LTS 线，当前 26.x）加 esbuild 打包的 Gateway；随包独立签名的执行监督器与固定版本 Codex CLI；不依赖用户安装的运行时。
- **拓扑**：每应用实例一个长驻 Gateway；宿主是唯一控制通道 hub；监督器寿命等于其进程树寿命；宿主消失即收束退出。
- **分发**：初版只有开发构建（Tier A）：稳定自签名证书「Durio Dev」与 `.dev` identifier，本机安装自用；升级＝重新构建安装。Developer ID、公证、DMG 与 updater 移出初版（票 40 Q5）；不进 Mac App Store。
- **可诊断**：固定五步启动序列与降级模式；JSON Lines 日志；崩溃标记；用户导出的诊断包；无远程遥测。

### 平台支持与矩阵取值

| 维度       | 初版取值                                                                        | 依据                                                                                                |
| ---------- | ------------------------------------------------------------------------------- | --------------------------------------------------------------------------------------------------- |
| CPU 架构   | 仅 arm64；x86_64 与 universal 不支持                                            | 用户确认；Apple 已宣布 macOS 26 为最后支持 Intel 的版本；Node 26 x64 仅 Tier 2；无 Intel 机器可验收 |
| macOS 版本 | 构建下限 27.0；矩阵只列实测的 27.x                                              | 票 25「只列实测通过的版本」；用户确认只测 27                                                        |
| 版本变化   | 27 的后续小版本上线前重跑启动自检与 P1 清单；放宽下限须先在目标版本实测再改字段 | 票 25 已决                                                                                          |

构建脚本不写死 target triple（由参数给出），这只是工程便利，不构成对 Intel 的任何支持承诺。

### 进程拓扑与运行时交付

| 组件        | 交付形式                                                                                                                | 说明                                                                                                                                                                                   |
| ----------- | ----------------------------------------------------------------------------------------------------------------------- | -------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Rust 宿主   | Tauri 应用主可执行文件                                                                                                  | 承载 Tauri 命令、核心库、模型中继、Gateway 与监督器的启动与控制通道 hub；中继是宿主内 Tokio 任务，不是独立二进制                                                                       |
| 执行监督器  | 独立 Rust bin crate，`externalBin`                                                                                      | 每 Run 一个（票 25）；寿命等于其进程树寿命：Run 结束但仍有 Background Job 时继续存活并改挂到作业                                                                                       |
| TS Gateway  | 随包 Node 运行时＋esbuild 打包的 JS（原生模块预编译 arm64）                                                             | 每应用实例一个，宿主完成启动自检后立即拉起；宿主负责带退避的崩溃重启，受影响 Run 按票 10 重连／重建；协议不假设单例，每条消息携带 Gateway 实例标识，为按 Project 分片留口              |
| Node 运行时 | Node 官方 arm64 二进制，预签名后经 `bundle.macOS.files` 放入 `Contents/Helpers/`（票 32）                               | 钉住冻结时的 Active LTS 线（当前 26.x），每次发行只升补丁版；只供 durio 自己的进程使用（控制侧 Gateway，以及将来由监督器在边界内启动的 Pi RPC）；不登记为项目工具链资源、不进项目 PATH |
| Codex CLI   | 固定版本官方二进制，保留 OpenAI 原签名，经 `bundle.macOS.files` 放入 `Contents/Helpers/codex/`，附许可与校验和（票 32） | 版本即 adapter 准入锚点（当前 rust-v0.166.0）；不提供「使用系统 codex」选项                                                                                                            |
| Pi          | npm 包，进 Gateway bundle                                                                                               | 控制侧 Pi SDK；边界内 Pi RPC 复用随包 Node                                                                                                                                             |
| UI          | React 资产随包                                                                                                          | 不在可信执行链内（票 25）                                                                                                                                                              |

放弃的形式：Node SEA（仍 active development、只能嵌一个 CommonJS 脚本）、pkg 单文件（仅教程示例）、Bun（Pi SDK／LangGraph／node-pty 兼容未证）、依赖用户自装 Node（GUI 应用不继承 shell PATH，版本漂移无法准入）。

### 控制通道与生命周期

- **星形拓扑**：宿主在应用数据区 `run/`（0700）监听 Unix socket；Gateway 与每个监督器由宿主启动，经环境变量取得 socket 路径与一次性 token，连接后宿主以该 token 校验对端（票 40 Q10：不做 designated requirement 核验）。控制通道不用 loopback TCP（票 25）。
- **帧与载荷**：NDJSON 帧承载票 07 的事件协议；大对象走 Blob 引用，不在帧内传内容。
  - **Gateway 读取 Blob 的接缝（2026-11-02 补充，用户在票 45 评审 R3 中裁定）**：这是对 Unix socket 数据读取方式的补全，不是允许 loopback TCP 或大对象内联控制帧的例外。
    - 连接：复用 Gateway 控制 socket 的同一地址；连接首帧区分控制握手（`hello`）与读取请求（`readToolOutput`）。读取是独立短连接，不占用长驻控制连接，也不消费 Gateway 的一次性握手 token；控制连接建立后再次握手一律拒绝，读取请求出现在控制连接上按协议错误处理。协议类型统一定义在 `crates/protocol`。
    - 鉴权与归属：`startRun` 下发独立的每 Run 读取 token，只在宿主与 Gateway 内存中，不交给执行监督器或工具、不落日志。每次读取核对：token 属于仍有效的该 Run 与本 Gateway 实例；ToolCall 属于该 Run；结果已可靠落库；`blobId` 正是该 ToolCall 已登记的输出 Blob。不提供任意路径或任意 blobId 下载；有效期内可重复只读，读取不消耗 token。
    - 返回与完整性：先返回一行状态及长度元数据（`ok{blobId, byteLen}` 或 `refused{detail}`），成功后发送该 Blob 已脱敏的原始字节再关闭连接。Gateway 核对 blobId、字节数与内容 SHA-256，完整读取成功后才交给 Provider；提前 EOF、长度／哈希不符、Blob 缺失或读取失败一律明确失败，不以内存副本兜底，不把部分内容当作结果。
    - 生命周期：Run 结束、停止、出现 Trace 缺口或 Gateway 断开时撤销读取资格并收束在途读取。读取被拒或失败时接入依赖停止规则：Gateway 上报并中止该 Run 的 Provider 会话，宿主按记录缺口停止该 Run，不继续后续模型请求、不重新执行命令。历史 Trace 的宿主查询入口不依赖此短期 token。
    - 实现与验证见[票 45](45-host-shell-tool-roundtrip.md) 的 Review fixes（第二轮）。
- **stdio 归属**：所有子进程的 stdout／stderr 只作日志由宿主收集；边界内 Provider、工具与 PTY 的字节流由监督器持有，经宿主转发给 Gateway；不传 fd（Node 无接收任意 fd 的 API）、不开 TCP。
- **孤儿语义**：宿主消失（socket EOF）时，Gateway 与监督器停止接受新命令，对进程树先协作后强制终止，然后退出；初版不保留孤儿等待重连，符合票 10「不引入退出后继续工作的常驻服务」。
- **退出路径**（票 10 已决，部署落实）：关闭窗口应用继续留在 Dock；用户退出触发协调停止并显示仍在运行、停止中与未确认对象；不安装 LaunchAgent 或守护进程。

### 外部依赖发现

| 依赖                             | 规则                                                                                                                                                                                                                              |
| -------------------------------- | --------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `/usr/bin/sandbox-exec`          | 由启动自检负责；缺失即拒绝执行工具（票 25）                                                                                                                                                                                       |
| git                              | 先查 `xcode-select -p` 与 Homebrew 路径再调用，避免 `/usr/bin/git` 在未装 Command Line Tools 的机器上触发系统安装对话框；缺失则 Git 功能显示「未安装」并给安装指引。边界内须登记 CLT 真实二进制并注入 `SDKROOT`（票 25 实测事实） |
| 项目工具链（node、npm／pnpm 等） | 首次启动引导与手动「重新扫描」时做一次登录 shell PATH 探测，加已知安装根（Homebrew、nvm、fnm、volta、mise、asdf、cargo）；用户确认后登记为只读工具链资源（票 25），登记写入核心库；每次启动核对登记路径是否仍存在                 |
| 代装                             | durio 初版不代装任何工具；首个闭环缺 Node 时给安装指引，不用随包 Node 顶替                                                                                                                                                        |

### 签名（只有 Tier A）

- 证书：自建并长期保存的自签名证书「Durio Dev」，不是 ad-hoc（ad-hoc 无稳定 designated requirement，Keychain ACL 与 TCC 授权会在每次重建后重弹）；identifier `app.durio.desktop.dev`，初版之后不再更改（更改等于数据迁移加全部重新授权）。
- 随包二进制（票 32）：Node 预签名（只带 `allow-jit`，冒烟不过再加 `allow-unsigned-executable-memory`）与 Codex（保留 OpenAI 原签名，不重签）经 `bundle.macOS.files` 放入 `Contents/Helpers/`；执行监督器维持 `externalBin`，与宿主共用不含 JIT 的 entitlements；`.node` 原生模块预签放 `Contents/Frameworks/`；自签名下 library validation 不过则 Node 加 `disable-library-validation`，再不过关 hardened runtime，结果记入 P1 清单。
- 凭证库：登录钥匙串 generic password，service 名由 identifier 派生，访问控制靠稳定的签名身份；只有宿主进程访问。
- 应用不启用 App Sandbox（票 25）。

### 更新、迁移与回退

- 初版没有 updater：新版本＝重新构建并安装，覆盖 `.app`。
- 新构建首启先做迁移前快照再前向迁移（票 19），期间显示进度、不接受新命令；旧构建打开新 schema 直接拒绝并指向快照恢复。
- 回滚＝重装旧构建＋在应用内恢复迁移前快照。
- 索引库版本不兼容时静默重建；Provider 私有状态的兼容由各 adapter 负责，无法 resume 则按票 10 重建 Run。

### 日志、崩溃与诊断包

- 日志在应用数据区 `logs/`（票 19）：JSON Lines，按进程分文件（host、gateway、supervisor），Gateway 与监督器的 stderr 由宿主收集；每进程 10 MB 轮转、保留 7 天、每进程 ≤ 10 个文件；脱敏在宿主边界（票 19）。
- 崩溃：Rust panic 钩子写日志并留崩溃标记；下次启动检测到崩溃标记或 pid 已死的锁文件即显示「上次未正常退出」并提供导出。
- 诊断包：版本、自检结果、工具链登记、支持矩阵命中项、最近 3 天日志（脱敏，≤ 20 MB），打包到用户选择的位置；提示系统崩溃报告位于 `~/Library/Logs/DiagnosticReports`。
- 初版不做任何远程遥测或崩溃上报。

### 离线启动与资源

- 无网络时可完整启动并查看历史；模型服务不可达不阻塞启动，只在对应面板显示状态。
- 所有前端资产（Monaco、xterm.js、字体、图标）随包；运行时 CSP 不含远程源（`worker-src 'self'`，票 30），dev 模式只放行 Vite dev server。
- 字体：UI 用系统字体栈；代码与终端随包一款 OFL 等宽字体并以 Menlo 回退，许可文件入包；具体字体名跟设计稿 token。
- Info.plist 携带 Desktop、Documents、Downloads、可移动卷与网络卷的 usage description。

### 启动序列与降级模式

| 步骤             | 内容                                                                                                                                       | 失败处理                            |
| ---------------- | ------------------------------------------------------------------------------------------------------------------------------------------ | ----------------------------------- |
| ① 单实例         | 二次启动聚焦已开窗口并转交打开路径；宿主对数据目录加锁（票 19）；锁文件 pid 已死视为上次异常退出                                           | 阻止进入主界面                      |
| ② 数据目录与迁移 | 创建布局；旧构建遇新 schema 拒绝并给快照恢复入口；需迁移先快照再迁移并显示进度                                                             | 阻止进入主界面                      |
| ③ 隔离自检       | 票 25 的阳性／阴性对照，应用启动一次                                                                                                       | 降级模式                            |
| ④ Gateway        | 拉起并完成版本精确匹配握手，单次 5 s 超时，最多 3 次（间隔 1、2、4 s）；运行中崩溃重启退避 1、2、4、8 s，5 分钟内第 6 次崩溃停止重启并降级 | 降级模式                            |
| ⑤ 工具链核对     | 已登记资源路径是否仍存在                                                                                                                   | 降级模式（缺失项在 Run 启动时提示） |

降级模式：应用打开，可浏览历史、编辑文件、导出诊断包，拒绝新 Run，「启动诊断」面板逐项显示原因。「可运行」＝五步全部通过且首个闭环样本可跑；「可诊断」＝每步失败都有原因与诊断包。

### 开发拓扑

- 开发与发行走同一条启动代码路径，只有二进制路径不同。`tauri dev` 下 UI 走 Vite；Gateway 由 `tsx watch` 从源码运行，仍用 `sidecars/` 里钉住的 Node，不用 Homebrew Node；监督器 debug 构建。
- `tauri dev` 下 bundler 不签名，窗口显示「开发模式」横幅；Keychain 与 TCC 行为用开发构建（Tier A）验收，不用 `tauri dev` 的结果冒充。
- sidecar 拉取脚本校验 SHA-256 与来源 URL，失败即中止构建；`sidecars/` 不入 git。
- 本机与 CI 共用 `scripts/` 的同一套构建、签名、拉取脚本；CI 待 GitHub 恢复后接入，不是初版前置。

### 仓库与包边界

```
apps/desktop/            Tauri 应用
  src/                   React UI（Tailwind、shadcn/ui、Monaco、xterm.js）
  src-tauri/             宿主 bin crate：Tauri 命令、核心库、模型中继、Gateway 与监督器的启动、控制通道 hub
  sidecars/              构建时按校验和拉取的 Node 运行时与 Codex CLI，不入 git
crates/supervisor/       执行监督器 bin crate（externalBin）
crates/platform/         Platform trait ＋ macos 模块（五个接缝）
crates/protocol/         控制通道与事件协议类型，生成 TS 类型
packages/gateway/        TS Gateway：Pi SDK adapter、Codex app-server adapter、Pi RPC adapter、LangGraph 编排层（P3）、MCP 客户端
packages/protocol/       由 crates/protocol 生成的 TS 类型（生成产物）
scripts/                 构建、签名、sidecar 拉取、诊断包校验；本机与 CI 共用
```

Rust workspace 与 pnpm workspace 都放仓库根。没有第二个消费者就不抽库：宿主内的核心库与中继先作为 `src-tauri` 内的模块，出现第二个二进制需要复用时再抽 crate。

**平台接口（Windows／Linux 只留接口）**：平台差异只允许出现在五个接缝：① 路径与运行时／工具定位；② 进程监督与 PTY（session、进程组、停止语义）；③ 执行边界与文件授权（profile 编译、TCC）；④ 凭证库访问；⑤ 安装与签名。`crates/platform` 承载 trait 加 `macos` 模块（cfg 门控），非 macOS 目标 `compile_error!`，不建 windows／linux 空包；其余 crate 只经 trait 使用平台能力；Tauri 的分平台配置留在 tauri.conf 的平台分段。

### 库选择与系统机制

- **SQLite**：rusqlite 开 `bundled` 静态编入 SQLite 并启用 FTS5；不开 `load_extension`、不装动态扩展；不链接 sqlite-vec（代码智能模块已移出初版）。
- **Git 读取库**：git2（libgit2 vendored 静态链接），关闭 HTTPS／SSH 传输特性与外部 filter／hook／credential helper，宿主只做本地读取；clone 与所有 `git` 命令按票 25 由系统 git 以用户身份或在边界内执行。
- **Spotlight 与 Time Machine 排除**：`.noindex` 只在目录名后缀生效，票 19 的 `index/`、`providers/` 改名为 `index.noindex/`、`providers.noindex/`，其余布局不变；Time Machine 排除在创建目录时用 CoreServices `CSBackupSetItemExcluded` 设置，不调用 `tmutil` 子进程。
- **Provider 环境注入**：各 adapter 的 home／配置路径环境变量（如 Codex 的 `CODEX_HOME`）按票 16／19／25 指向 Provider 私有目录与 durio 控制的配置目录，具体变量名在各 adapter 准入时按版本文档核对。
- **凭证库**：登录钥匙串 generic password（见签名节）。
- **Provider 与工具链的实测事实**（Codex 配置项、Pi `BashOperations` 环境覆盖、CLT 真实二进制、`com.apple.FSEvents`）见[路线票「实现交接事实」](25-isolation-route.md#answer)，不在本票重复。

### 验收路径

**开发验收（Tier A，本机，P1 起，证据自动／手动）**：开发构建首启通过全部五步；首个闭环样本可跑；二次启动聚焦；关窗继续、退出协调停止；人工制造 Gateway 崩溃后的降级与恢复；崩溃标记与诊断包导出；「Durio Dev」签名下 Keychain／TCC 重建后不重弹；新构建首启迁移前快照与进度、旧构建拒绝新 schema。发行验收（Tier B）随票 40 移出初版。

### 新开票与下游责任

- [Tauri WebView 平台事实验证：Monaco worker、持久 scope、TCC 拒绝与 FSEvents 网络卷在 Tauri 2 下的实际表现是什么？](30-webview-platform-facts.md)（已解决）：`tauri://` 下 module worker 可用、`worker-src 'self'`、persisted-scope 跨重启、TCC 拒绝为 EPERM。
- [随包 Node／Codex 二进制的签名公证要求、Tauri 逐二进制 entitlements 与 updater 产物在 Gatekeeper 下的行为有哪些第一方事实？](31-signing-and-bundled-binaries-research.md)（已解决）与 [随包 Node／Codex 的逐二进制签名流水线如何落地，登录钥匙串方案是否维持？](32-bundled-binary-signing-pipeline.md)（已解决）：Tier A 交付规则；公证与 updater 事实归档。
- `docs/acceptance/stages/p1.md`：部署 Tier A 行。
- [第二轮交互原型](28-workbench-prototype-round-2.md)：启动诊断面板与降级模式、工具链登记确认、「开发模式」横幅、「上次未正常退出」与诊断包导出的交互表达（更新重启提示随 updater 移出）。
- 交接清单（实现阶段前置，不开票）：「Durio Dev」自签名证书创建、预签脚本、Codex 随包裁剪与许可文件、Node 冒烟样例。

### 术语与 ADR

术语已入主工作树 `GLOSSARY.md`：控制通道、诊断包、开发构建、支持矩阵。ADR：`docs/adr/0003-apple-silicon-only-bundled-runtime-developer-id.md`（2026-11-01 改写为只做 Tier A）。

### 历史

- 2026-10-31：三轮 HITL 首版：两级签名（Tier A 自签名、Tier B Developer ID＋公证＋updater）、六步启动序列、受控出口在宿主内承载、对端 pid 到签名核验。
- 2026-11-01：研究票 31 核对出四项修正（Codex 亦需 JIT 例外、bundler 无逐二进制 entitlements、`.node` 需预签、file-based keychain 走向弃用），票 32 决定路径 C。
- 2026-11-01：路线票三次修订（执行卷→撤销→放弃 E′）对本票的启动序列与执行侧数据区位置来回调整；原型 33 的实现交接事实登记。
- 2026-11-01：收口（票 40）：只做 Tier A、删除受控出口、五步启动、一次性 token 对端校验；即本文。完整过程见 git 基线 `8f35b97`。

## Comments

- 2026-10-31：按用户要求迁移至本地 Markdown 跟踪。
- 2026-10-31：三轮 HITL 后本地解决（用户修订 Q1 仅 arm64、Q2 只测 macOS 27，其余按推荐）；新票 30／31、ADR 0003。
- 2026-11-01：票 30／31／32／33／37 与路线票三次修订的澄清评论见 git 基线 `8f35b97`；其中仍有效的事实已并入 Answer。
- 2026-11-01：收口修订（[票 40](40-scope-and-acceptance-consolidation.md#answer)）：Answer 改写为现行决议。远端：追加澄清评论，保持 CLOSED。
- 2026-11-02：用户在票 45 独立评审修复 R3 中裁定 Gateway 读取 Blob 的接缝（同一 Unix socket 地址上的读取短连接、每 Run 读取 token、头行＋原始字节、Gateway 核对长度与哈希），作为「帧与载荷」的补充写入 Answer；不是 TCP 或内联大对象的例外。远端：追加澄清评论，保持 CLOSED。
- 2026-11-09：Codex 入包布局裁定（票 74，产品提交 `8b0db90c` 与复审修复 `d347ecba`，[整合记录](../integrations/repair74-codex-layout-2026-11-09/README.md#第二次整合)）：Codex 的 Mach-O 留在 `Contents/Helpers/codex/`（保留 OpenAI 原签名）；非代码文件（`LICENSE`、`NOTICE`、`RIPGREP-LICENSE-MIT`、`package.json`、`vendor/aarch64-apple-darwin/codex-package.json`）放在 `Contents/Resources/durio/codex/`；包根原位放一个相对符号链接 `Helpers/codex/vendor/aarch64-apple-darwin/codex-package.json` → `../../../../Resources/durio/codex/vendor/aarch64-apple-darwin/codex-package.json`。Stage 只精确放行这一个链接，其他符号链接（前端、Gateway、Helpers 中任何别的路径）一律拒绝；`--verify` 按磁盘遍历 `Contents/Helpers`，除该链接外每个文件都必须是 arm64 Mach-O。本票第 109 行「Codex CLI」一行「经 `bundle.macOS.files` 放入 `Contents/Helpers/codex/`，附许可与校验和」的原表述以本条为准，正文不改写。
- 2026-11-09：Tier A 签名身份变更（[ADR 0003](../../../docs/adr/0003-apple-silicon-only-bundled-runtime-developer-id.md) 2026-11-09 修订，用户选择「改用 Apple Development（推荐）」；[R3 签名](../deliveries/r3-signing-2026-11-09/README.md) · [K2／T1（Durio Dev）](../deliveries/k2-t1-2026-11-09/RESULT.md) · [K2（Apple Development）](../deliveries/k2-appledev-2026-11-09/RESULT.md) · [T1（Apple Development）](../deliveries/t1-appledev-2026-11-09/RESULT.md) · [整合记录](../integrations/signing-identity-2026-11-09/README.md)）：由自签名「Durio Dev」改为本机 Apple Development 身份（SHA-1 `97D3EFB6F2741CE2124928DD9DF16FD00071FA23`，Team ID `4WSZ5T33CY`，2027-08-10 到期）。Durio Dev（无 Team ID）签名的 A／B：K2 FAIL（重建的 B 读取 A 建的合成条目时弹出 SecurityAgent 钥匙串提示；推断 partition list 对无 Team ID 签名按 cdhash 记录），T1 PASS，Node 冒烟 PASS。同一冻结件改用 Apple Development 签名的 A′／B′（cdhash 不同、DR 与 Team 相同）：K2 PASS（B′ 读取全程无钥匙串提示），T1 PASS（A′ 首次 TCC 提示由用户允许，B′ 不重弹）。Team ID 是唯一变量；partition list 未直接读取。 本票 Answer「分发」「证书」、开发验收与交接清单中的「Durio Dev」表述以本条为准，验收含义不变（重建后 Keychain／TCC 不重弹），正文不改写；identifier `app.durio.desktop.dev` 不变。代价：证书每年续签，签名带开发者 Apple ID 标识，身份只在本机，不分发、不公证。
