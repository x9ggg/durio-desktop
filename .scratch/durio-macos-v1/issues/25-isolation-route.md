# macOS 初版采用哪条执行隔离路线及支持矩阵？

ID: 25
Type: grilling
Status: resolved
Assignee: none
Blocked by: 24, 09, 10
Parent: 01
GitHub: https://github.com/nineofoursyrup/durio-desktop/issues/25
GitHub last known: unknown; creation-receipt-only
Sync: pending
Updated: 2026-11-02（票 45 评审 R3：工具输出读取 token 与通道边界）

地图：[durio macOS 初版：产品与架构规格决策地图](../map.md)。导入依据与状态含义见 [来源说明](../IMPORT.md)；同步动作见 [同步清单](../SYNC.md)。

前置：[哪些 macOS 执行隔离机制能落实已选安全边界？](24-isolation-research.md)；[文件编辑、Inline Diff、代码检查点与回滚如何保护用户改动？](09-file-git-recovery.md)；[会话、任务与终端进程的暂停、终止和崩溃恢复意味着什么？](10-execution-lifecycle.md)。

## Question

在已确定的安全策略和机制研究基础上，macOS 初版采用哪条执行隔离路线，如何覆盖 Host Tool Execution 与 Provider-native Tool Execution，并明确支持矩阵及不可用时的行为？

比较真实 Workspace／已登记 Git 元数据直接读写、受控 macOS 工具链、公网开放与本机／内网限制、宿主秘密及控制数据隔离、进程监督和授权撤销的共同保证。不能通过静默退回完整主机权限、换用 Linux 行为或降低必需安全保证来使某个 Provider 可运行。

候选选择必须说明哪些结论来自文档、哪些已被实验验证、哪些仍未知。若关键可行性需要实验，先形成最小原型票及明确验收边界；在关键证据不足时不得将本票关闭为“已选定可实施路线”。不要在本票重做已确认的产品权限偏好；确有冲突时指出需要重新讨论的具体决议。

输出所选机制、可信组件与实际强制边界、Host／执行侧资源通路、具体 Provider 模式所需适配、平台／架构／版本限制、拒绝路径和验证入口。把签名、公证、运行时分发和生命周期约束交给部署票，不把方案决定当作产品实现或验收完成。

相关上下文：

- 前置研究：[哪些 macOS 执行隔离机制能落实已选安全边界？](24-isolation-research.md)
- 地图：[durio macOS 初版：产品与架构规格决策地图](../map.md)
- [权限、隔离和敏感信息保护的可执行边界如何定义？](08-security-boundaries.md)
- [可切换 Agent Provider、统一 Gateway 与事件协议如何划界？](07-agent-gateway.md)
- [macOS 初版的进程部署、安装更新与平台适配契约如何确定？](21-macos-deployment.md)

### 文件改动与恢复决议输入（本地补充，待同步）

[文件编辑、Inline Diff、代码检查点与回滚如何保护用户改动？](09-file-git-recovery.md#answer) 已确定：以真实目录直写、按批次的有效基线、脚本不可改写的恢复依据、已登记 Git 数据、后台写入者收束及实际重叠资源协调为输入。候选原型须分别说明文件访问隔离、捕获／恢复和撤销证据，不能由单写入 Run 推导无外部写竞争或原子快照。

### 执行生命周期决议输入（本地补充，待同步）

[会话、任务与终端进程的暂停、终止和崩溃恢复意味着什么？](10-execution-lifecycle.md#answer) 已确定：实际验证后代监督、已声明的进程挂起范围、后台作业独立授权／监督、writer 收束与停止未决。暂停释放占用只在核实安全后进行；不能靠 Job 改归属或计划修改不同文件绕过单 Workspace 写入规则。进程组信号、连接关闭和 Provider completed 不自动构成全部所需目标已停止的证据。

### Evals 决议输入（本地补充，待同步）

[Evals 评估什么、怎样重现，并如何裁定有效结果？](13-evals.md#answer) 已确定：Evals 对会执行代码／改文件的试次采用独立可重置副本，必须保护原 Workspace、共享 Git 状态及受保护评分材料，约束候选／工具／子 Agent 的实际访问通路。不同目录或 Git Worktree 不独自证明隔离；验证可控项目／会话／记忆／缓存 reset，防止跨试次污染。真实可写业务资源默认评测专用，使用真实资源须明确授权；本地 reset 不回滚外部副作用。本票选择机制时同时满足这些评测边界，不改变普通开发默认权限。

### 多 Agent 决议输入（本地补充，待同步）

[多 Agent 的委派、隔离、结果整合与最终验收怎样成立？](14-multi-agent.md#answer) 已确定：每层派生须有有效授权与实际资源范围，Host／原生委派均满足前置准入。验证独立写入目录及共享 Git 协调、上下文／消息的数据边界、writer 安全交接、整合写入及清理前真实收束；不同角色、目录或子 Task 身份不构成隔离／独立永久授权证明，不能放宽 Evals 的隐藏材料与原项目保护。

### 模型服务决议输入（本地补充，待同步）

[模型服务配置、路由和能力差异如何对用户保持一致？](15-model-services.md#answer) 已确定：模型服务的凭证和数据按实际服务、账号、接收目标及用途约束；端点、账号或用途实质变化须重新准入，重定向／代理／fallback 不能自动扩大范围。可信传输与普通项目脚本的访问权分开，普通脚本不默认继承模型凭证或宿主敏感环境，服务秘密须有针对用途的明确授权；此规则不改写既定普通脚本公网默认策略。验证停用／撤权在真实发送、排队及 SDK 重试通路的强制边界，不由保存配置或 UI 状态推导保证成立。

### 扩展契约决议输入（本地补充，待同步）

[Skills、MCP 与自定义工具的扩展契约和信任边界是什么？](16-extensions.md#answer) 已确定：选定机制须覆盖 MCP stdio 服务进程（项目声明的服务器默认与项目脚本同一受控边界，全局服务器按声明资源范围）、命令工具进程（在调用 Run 的 Execution Grant 下）与 Provider 原生工具路径；服务进程是 Workspace 级受管资源，撤销或停用须能硬停止并收束其后代。远端 MCP 服务是对已准入 origin 的网络出口，本机／内网目的地仍按安全决议逐项放行。扩展进程不得取得宿主凭证库、控制 socket 或 durio 自身模型凭证；无法在所选路线下落实这些边界的服务器类型或 Provider 模式不准入。

### 本地持久化决议输入（本地补充，待同步）

[本地持久化的写入责任、恢复一致性与保留边界是什么？](19-storage.md#answer) 已确定：应用数据区（核心库、Blob 库、索引库、Provider 私有区、备份、账本、日志）是安全票所称“宿主控制数据”的具体范围，列入普通项目脚本禁区；Provider 私有目录只由对应 Provider 进程写入，MCP 服务进程与命令工具不得访问应用数据区；核心库只由宿主进程打开。本票需以所选机制证明这些边界，并覆盖 symlink／hardlink／子进程等绕过路径。

### 项目工作台决议输入（本地补充，待同步）

[项目打开、切换与基础编辑工作台应提供怎样的完整体验？](22-project-workbench.md#answer) 已确定作为输入：用户在工作台的文件操作与编辑由宿主以用户身份执行，不经执行隔离；指向 Workspace 外的 symlink 在编辑器只读、不扩大写入范围；Provider 原生工具的未协调写入直接落盘并以冲突状态呈现；受管临时副本只读浏览、不可作为用户 Run 目标；用户主目录、根卷与系统目录不得登记为 Workspace。

## Answer

> 2026-11-01 收口（[票 40](40-scope-and-acceptance-consolidation.md#answer) Q8–Q10）。本文只保留现行决议；2026-10-31 候选决议与其后三次修订见文末「历史」与 git 基线 `8f35b97`。

### 结论

- **初版隔离＝每个 Run 一份 Seatbelt profile。** 执行监督器以按 Run 生成的 profile（`/usr/bin/sandbox-exec -p … -D`，与 Codex CLI、Claude Code 同一机制）启动每条命令与长进程，跟踪进程树，执行停止与撤销。没有受控出口、没有别名检测、没有按 inode 的强制层、没有执行卷；VM、Network Extension、uid 分离、FSKit、E′ 均不在初版。
- **文件：deny-default 加一份禁区清单。** 读写 Workspace（含其 `.git`）、登记的外部 gitdir／commondir／alternates、执行侧数据区；只读执行系统路径与登记的工具链资源；其余一律拒绝，特别是应用数据区、`~/Library/Keychains` 与 securityd 类 mach 服务、控制 socket 目录、HOME 其余部分（含 `~/.ssh`、`~/.aws`、`~/.config/gh`、`~/.netrc`、`~/.npmrc`、`~/.docker/config.json` 等）、其他 Workspace。profile 对 Workspace 与执行侧数据区之外的任何源不放行 `file-link`，临时授权也不例外。
- **网络：只拒本机。** profile 拒绝 loopback（v4／v6）与 Unix socket，其余 outbound 放行（公网与内网都放行）；开发服务器等本机端口以（方向、端口、期限、Run）显式授予。代价：票 08 原选的「内网默认阻止」在初版不兑现，Seatbelt 不支持按网段拒绝。
- **模型中继：唯一采集点与凭证注入点。** 本机转发代理；所有 Provider（含控制侧 Pi SDK）的模型调用一律经它，记录脱敏后的实际请求与应用协议层响应流（票 11），注入真实凭证，按每 Run 一次性 token 认证；真实凭证不进入边界，也不进入宿主以外的进程。
- **别名：已知残余。** 原型 29 证明边界内造不出指向禁区的 hardlink（EPERM），别名只能由边界外以用户身份运行的主体放置，而这些主体本来就能读禁区；初版不检测、不阻止，ADR 0002 一句话记录。
- **自检：启动时一次。** 应用启动时做阳性／阴性对照（边界内可读 Workspace canary、不可读 HOME canary、loopback 连接被拒）；失败即拒绝执行工具并进入降级模式，不退回无边界；每 Run 不复查。
- **布局。** Pi SDK 控制侧（Gateway 进程内，bash／read／write／edit／ls 经监督器在边界内执行，grep／find 整体替换为宿主工具，扩展默认禁用）；Codex App Server 边界内（`danger-full-access` 关闭自带沙箱、整树受 durio profile 约束）；Pi RPC 边界内、排在 Codex 之后、不进首个闭环；LangGraph 不是 Provider，是 P3 的编排层（票 40 Q11）。

### 可信组件

| 组件 | 职责 | 边界 |
| --- | --- | --- |
| Rust 宿主 | 授权事实、审批、审计与核心库的唯一写入者；下发有效 Execution Grant；承载模型中继与控制通道 hub | 不直接作为项目进程的父进程 |
| 执行监督器（每 Run 一个） | 把宿主下发的授权编译为 profile；以该 profile 启动每条命令与长进程（每条命令新进程、新 session）；持有 PTY；跟踪进程树；执行停止与撤销；向宿主报告实际状态 | 独立 helper 进程，不持凭证；自身不进入项目 profile |
| 模型中继 | 转发模型请求、注入凭证、记录请求与响应 | 宿主内 Tokio 任务，每 Run 专属 loopback 端口 |
| TS Gateway 进程 | 承载控制侧 Provider（Pi SDK）、协议适配，以及 P3 的 LangGraph 编排层 | 可信控制侧进程，不进入执行边界；不代 Agent 直接读写 Workspace，Agent 的文件工具一律经监督器在边界内执行 |
| UI／WebView | 展示与交互 | 不在可信执行链内 |

durio 应用本身不启用 App Sandbox：宿主必须启动用户工具链并为子进程套 profile。控制通道（宿主与 Gateway、监督器之间）只用 Unix socket，对端以宿主下发的一次性 token 校验（票 21），不使用 loopback TCP。

### 文件边界

默认 profile 为 deny-default，按 Run 的有效授权生成：

| 范围 | 规则 |
| --- | --- |
| Workspace 根目录（含其中 `.git`）、登记的外部 gitdir／commondir／alternates、执行侧数据区 | 读写；共享 Git 影响在有效资源清单显示（票 08） |
| 系统路径（`/usr`、`/bin`、`/System`、`/Library/Developer`、`/private/etc` 等必要项）与登记的工具链资源 | 只读＋执行 |
| 禁区清单：真实 HOME 其余部分、应用数据区、`~/Library/Keychains` 与 securityd 类 mach 服务、durio 控制 socket、其他 Workspace、`/private/tmp`（除 pnpm 锁目录字面路径） | 拒绝 |
| mach-lookup | 默认拒绝，按工具链实际需要列白名单（TLS 信任评估、`com.apple.FSEvents` 等必需项允许，凭证类拒绝） |
| 读取他进程信息（`process-info`、`sysctl`） | 拒绝，防止读取 Provider 进程环境 |
| `file-link` | 源不在 Workspace 或执行侧数据区内一律拒绝 |

直接路径、symlink、路径竞争、Git 指针（alternates／gitdir／commondir）、预开 fd 与边界内新建 hardlink 由 OS 按实际 vnode 判定并已由原型 29／33 证实；用户在工作台的文件操作仍以用户身份执行、不经此边界（票 22）。

**HOME 替换：** 项目进程的 `HOME`／`TMPDIR`／`XDG_*` 指向执行侧数据区（`~/Library/Caches/<identifier>/exec/`，与应用数据区分离、不列禁区），内含替代 home（npm／pnpm／cargo／pip 等缓存全 durio 共享一份）与每 Run 临时目录；shell 以非登录、非交互方式启动且 `ZDOTDIR` 指向替代 home，不 source 用户 rc。`PATH` 由 durio 从登记的工具链资源构造：宿主一次性探测用户登录 shell 的 PATH，发现 nvm／volta／homebrew／cargo 等安装目录后由用户确认登记为只读资源。需要写入用户真实缓存或读取用户配置（如 `~/.npmrc` 私有源）按具体资源授权。代价是首次构建缓存冷。

**替代 home 中的 Git 配置：** durio 生成最小 gitconfig，`user.name`／`user.email` 从用户真实全局配置复制，`credential.helper` 置空，不继承 `core.hooksPath`／`core.fsmonitor`，`safe.directory` 按登记目录；通过 `GIT_CONFIG_GLOBAL` 指向它并设 `GIT_CONFIG_NOSYSTEM=1`。用户其他全局设置（别名、`insteadOf`、`sshCommand`、`http.proxy`）不自动继承，按需逐项授权；项目自己的 `.git/config` 仍在边界内生效（已接受）。

### 网络边界

- profile 拒绝 loopback 与 Unix socket，其余 outbound 放行；初版声明不阻止内网、链路本地与多播目的地，也不做 DNS 判定。
- 本机例外以（方向，loopback 端口，期限，所属 Run）显式授予：允许项目进程在授予端口上 listen 并相互连接；外部浏览器预览由用户在宿主侧访问。控制通道不用 loopback TCP，端口例外不触及控制面。
- 模型中继在每 Run 专属 loopback 端口监听，是 profile 放行的唯一 loopback 目的地（授予的开发服务器端口除外）。Codex 经 `model_providers.base_url` 指向它并设 `NO_PROXY=127.0.0.1,localhost`；Pi SDK 改写 base URL 指向它（P0 验证，不能则由 Pi SDK 的 provider stream hooks 采集并在票 11 补充）。
- Codex 启动时向 github.com／chatgpt.com 发非模型请求，初版放行；非模型出站不经中继、不入 Trace。

### Provider 布局与凭证

| 布局 | 含义 | 准入条件 |
| --- | --- | --- |
| 控制侧 Provider | Provider 进程位于可信控制侧；全部项目执行经 Host Tool Execution 委派给执行监督器 | 每个执行入口（bash、读写编辑、ls、grep／find、扩展工具、自定义工具）都被委派，且项目代码不被加载进该进程 |
| 边界内 Provider | Provider 整棵进程树由执行监督器以该 Run 的 profile 启动，原生工具执行天然在边界内 | 凭证经模型中继注入、不以文件或环境形式进入边界；Provider 自带 sandbox 关闭（Seatbelt 不可嵌套） |

初版布局：Pi SDK adapter 为控制侧（TS Gateway 进程内，Pi 扩展默认禁用）；Codex App Server 为边界内（含 `command/exec`、`thread/shellCommand`、`process/spawn` 与文件工具）；Pi RPC 为边界内、排在 Codex 之后复用同一机制，不进首个闭环。

**控制侧 Provider 的文件工具也在边界内执行：** read／write／edit／ls／grep／find 均经执行监督器在边界内执行，由 OS 强制。Pi SDK 的落法：bash 用 `BashOperations.exec` 委派；read／write／edit／ls 用各自 Operations 接口转发到监督器；grep／find 用 `createAgentSession` 的 `tools`／`excludeTools` 整体换成宿主工具（Pi 的 grep 无条件调用本地 `rg` 且会下载，find 未传自定义 glob 时调用本地 `fd`）。

**凭证流向：** 边界内进程能读到的文件与环境变量，项目脚本原则上也能读到，因此真实模型凭证不进入边界。Codex 用自定义 `model_providers` 的 `base_url` 指向中继、`env_key` 为每 Run 一次性 token，并在 durio 控制的 Codex 配置中把 `shell_environment_policy` 设为排除该 token（Codex 默认 `inherit=All` 且不过滤 KEY／SECRET／TOKEN）；`CODEX_HOME` 置于 Provider 私有目录且不含真实凭证；Pi RPC 同理。残余：token 若泄露给项目脚本，脚本可借该 Run 额度调用模型，直到 Run 结束 token 失效；初版接受。

**工具输出读取 token 与通道（2026-11-02 补充，票 45 评审 R3 用户裁定）：** 控制侧 Provider 取回完整工具输出时，凭宿主在 `startRun` 下发的每 Run 读取 token，经 Gateway 控制 socket 同一地址上的读取短连接读取（细则见[票 21](21-macos-deployment.md) 控制通道「帧与载荷」的补充）。该 token 与中继 token、Gateway 一次性握手 token 互相独立，只在宿主与 Gateway 内存中，不交给执行监督器、命令或边界内进程，不落日志；只能读取该 Run 已记录 ToolCall 的已登记输出，Run 结束、停止、出现缺口或 Gateway 断开即失效。通道仍是 Unix socket，控制通道不用 loopback TCP 的决议不变；这不是 TCP 或大对象内联控制帧的例外。

### 宿主 Git 再执行

- 宿主对项目仓库的全部读取（状态、diff、gitdir／commondir／alternates 解析、worktree 登记）使用不执行外部程序的库（git2 vendored，票 21），不在项目仓库上调用 `git` 可执行文件。
- 任何对项目仓库的 `git` 命令（Agent 的命令、工作台中用户触发的 commit 等）在该 Workspace 的执行边界内运行；hooks／filters 若执行也只在边界内。
- 需要凭证的 push／fetch 不依赖边界内的 osxkeychain，由宿主按用途提供一次性凭证通道（如 `GIT_ASKPASS`／credential helper 指向宿主 Unix socket，`SSH_AUTH_SOCK` 仅按操作授予）。
- `git clone` 到新目录由宿主以用户身份执行（仓库配置尚不存在，只读用户自己的全局配置），与票 22 一致。

### 停止、撤销与 profile 静态性

Seatbelt profile 在进程启动后不可增减。授权扩大对后续启动的命令即时生效，对已运行的长进程（dev server、MCP 服务、边界内 Provider 树）需重启才生效，重启前界面显示「待重启生效」。授权收窄／撤销＝中继拒绝该 Run 的 token＋监督器终止跟踪到的进程树（先协作后强制，票 10）＋枚举残留；无法确认的残留显示未决并阻止依赖继续。边界内 Provider 树重启依赖 Provider 自身 resume 能力，否则按票 10 重建 Run。

Background Job、Workspace 级 MCP 服务进程、边界内 Provider 树的有效边界等于启动时的 profile；后台作业接管时登记的授权记录必须等于该实际边界。进程树追踪采用监督器作为全部项目进程的父进程＋每条命令独立 session＋枚举；`setsid` 双重 fork 逃逸的进程仍受 profile 约束并由枚举回收（原型 33 组 6 已证）。

### Evals、多 Agent 与 MCP

受管临时副本与评测副本各作为独立根生成 profile，不含原 Workspace 与评分材料，共享 Git 数据按登记范围；副本位于应用数据区 `copies/`。项目级 MCP stdio 服务器作为 Workspace 级受管资源以该 Workspace 的 profile 启动，撤销其准入或授权即硬停止（票 16）；全局 MCP 服务器按声明资源范围生成单独 profile；命令工具经 Host Tool Execution 以调用 Run 的 profile 执行；子 Agent 的 Run 各有自己的监督器与 profile（父授权子集）。

### 实现交接事实（原型 29／30／33 实测，继续有效）

- Seatbelt 行为与卷无关。原型 33 组 1（npm 闭环）、组 4／5（Pi 五入口委派与 grep／find 替换、Codex 三入口、边界内布局与中继认证）、组 6（撤销收束含双重 fork 孤儿、监督器被杀后进程仍受 profile、嵌套 `sandbox-exec` 不可用）的证据继续有效，是 P1 L2 套件的起点；组 2 的别名检测与组 3 的受控出口证据随票 40 归档。
- 边界内不能用 `/usr/bin/git`、`cc` 等 xcrun shim（dlopen Xcode.app 被拒），须登记 CLT 真实二进制并注入 `SDKROOT`；corepack shim 需 `COREPACK_HOME` 在执行侧数据区；pnpm 12 的锁目录 `/private/tmp/pnpm-store-operation-locks-<uid>` 按字面路径授予；npm 与 pnpm 不限版本、实现期验证。
- Codex：`sandbox_mode` 只接受 read-only／workspace-write／danger-full-access，边界内布局用 `danger-full-access`；`shell_environment_policy.exclude` 对 `command/exec` 与 `thread/shellCommand` 均生效；app-server 在 stdin 关闭即退出。
- Pi 1.4.0：`BashOperations.exec` 传入 Gateway 自身环境，监督器须以自己的环境覆盖 HOME／TMPDIR／PATH；bash 工具需 `sessionManager` 上下文且 `exposeSessionEnvironment: false`。
- 边界内 `fs.watch` 依赖 profile 放行 `com.apple.FSEvents`，事件类型一律 rename。

### 支持矩阵（现行取值，转录于 `docs/acceptance/support-matrix.md` ②）

| 入口 | 取值 | 证据 |
| --- | --- | --- |
| Pi SDK bash／read／write／edit／ls 与替换的 grep／find | 已验证 | 原型 33 组 4／5 |
| Pi SDK 模型调用经中继 | 未验证 | P0 |
| Codex `command/exec`、`thread/shellCommand`、`turn/start` 及边界内布局与认证 | 已验证 | 原型 33 组 4／5 |
| Codex 原生文件工具；Pi RPC；终端会话；MCP stdio；命令工具 | 未验证 | 实现期 |

不可用情形（自检失败、profile 编译失败、`sandbox-exec` 缺失、监督器不可达）时拒绝新的执行工具并显示原因，已运行进程按撤销处理；绝不退回无边界执行或「完整主机访问」。

### 验证入口

- 启动自检：阳性／阴性对照，失败即拒绝执行工具。
- P1 清单一行：「profile 生效：禁区路径与 loopback 被拒、阳性对照通过」（证据：自动）；L2 套件＝原型组 1、4、5、6 脚本去掉受控出口与别名断言，在真实 Workspace 位置运行。
- 实现后验收沿用票 08 验收场景：边界内自身的绕过路径（直接路径、symlink、路径竞争、Git 指针、预开 fd、新建 hardlink）强制阻止；边界外植入的别名不在承诺内；长进程授权变化显示「待重启生效」；撤销后进程树终止与残留未决分别可见；边界内 Provider 的配置与环境无真实凭证、旧 Run token 失效；宿主 status／diff／checkpoint 面对恶意 hooks／filters／helper 不执行项目程序；Pi grep／find 不调用或下载本地二进制。

### 下游责任

- [macOS 初版的进程部署、安装更新与平台适配契约如何确定？](21-macos-deployment.md)：监督器承载、`sandbox-exec` 调用与启动自检、执行侧数据区、工具链登记、生成的 gitconfig、Provider 配置目录、中继端口、控制通道。
- [权限、隔离和敏感信息保护的可执行边界如何定义？](08-security-boundaries.md)：网络表与验收场景按本文（已追加澄清）。
- [完整请求可查与准确 Token／成本归属的契约是什么？](11-trace-and-usage.md)、[模型服务配置、路由和能力差异如何对用户保持一致？](15-model-services.md)：中继为唯一采集点与凭证注入点。
- [Skills、MCP 与自定义工具的扩展契约和信任边界是什么？](16-extensions.md)、[会话、任务与终端进程的暂停、终止和崩溃恢复意味着什么？](10-execution-lifecycle.md)、[文件编辑、Inline Diff、代码检查点与回滚如何保护用户改动？](09-file-git-recovery.md)：MCP 进程 profile、长进程有效边界、宿主 Git 库读取规则。
- [各阶段的产品质量预算、支持矩阵与整体验收如何确定？](23-quality-and-acceptance.md)／`docs/acceptance/`：P1 一行与 L2 套件、矩阵 ②。

参考研究：`docs/research/macos-execution-isolation.md`（机制）、`docs/research/execution-isolation-reference.md`（Codex／Claude Code／OpenCode 对照）、`docs/research/shared-inode-isolation-alternatives.md`（别名替代方案），均在主工作树。ADR：`docs/adr/0002-native-seatbelt-boundary-over-vm.md`。

### 历史

- 2026-10-31 候选决议（Q1–Q22，用户都按推荐）：Seatbelt＋执行监督器＋受控出口（HTTP CONNECT／SOCKS5、按解析后实际地址拒私网、fail-closed）＋模型中继；入口级矩阵草案；新建原型票 29。
- 2026-11-01 原型 29：直接路径、symlink、边界内新建 hardlink 被拒，但外部预置或运行中植入的 hardlink 可读写禁区同一 inode；组 2 失败，本票重开；替代机制研究 `docs/research/shared-inode-isolation-alternatives.md`。
- 2026-11-01 第一次修订（Q1–Q8，都按推荐）：执行卷（全部可写授权路径位于不含一级禁区 inode 的文件系统，`link(2)` 跨卷 EXDEV）＋一级／二级禁区＋别名检测；E′（`es_new_descendants_client`）并行申请（票 34／35／36）；原型 33 在 V2 稀疏镜像上通过组 1–6，用户裁定 V2 进矩阵。
- 2026-11-01 第二次修订（票 39，Q1–Q10，都按推荐）：撤销执行卷（项目须搬进镜像的产品代价）；一级禁区改为边界内不可造别名＋外部植入别名按 inode 集合检测并停止 Run；二级披露；E′ 为按 inode 强制层。
- 2026-11-01 第三次修订（票 34）：放弃 E′，不申请 entitlement；初版定格为检测与披露。
- 2026-11-01 收口（票 40 Q8–Q10）：删除受控出口与内网阻止、删除别名检测与禁区分层、自检只在启动、中继收缩为转发代理并成为唯一采集点；即本文。

## Comments

- 2026-10-31：按用户要求迁移至本地 Markdown 跟踪。
- 2026-10-31：两轮 HITL（Q1–Q22）后本地解决；新建原型票 29，ADR 0002 建立，九个术语入 GLOSSARY。
- 2026-11-01：原型 29 失败后重开；替代机制调查后第一次修订（Q1–Q8）并解决，新建票 33／34／35／36；票 39 触发第二次修订；票 34 触发第三次修订。各轮问题清单、推荐与裁定见 git 基线 `8f35b97` 中的本文件。
- 2026-11-01：收口修订（票 40 Q8–Q10）：Answer 改写为现行决议，历史压缩为一节；ADR 0002、GLOSSARY、`docs/acceptance/`、票 08／21／23／33 同步。远端：发布为后续评论，保持 CLOSED。
- 2026-11-02：票 45 评审 R3 用户裁定工具输出读取接缝；在「Provider 布局与凭证」补记读取 token 的流向与通道边界，细则引用票 21。远端：追加澄清评论，保持 CLOSED。
