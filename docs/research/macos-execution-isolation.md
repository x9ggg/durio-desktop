# macOS 执行隔离机制研究

观察日期：**2026-10-31，Asia/Shanghai**。状态：本地研究报告，供路线选择使用；**未选型、未实现、未运行隔离实验，未提交、未推送、未写 GitHub**。

本报告回答[哪些 macOS 执行隔离机制能落实已选安全边界？](https://github.com/nineofoursyrup/durio-desktop/issues/24)，承接[已确认的权限决议](https://github.com/nineofoursyrup/durio-desktop/issues/8#issuecomment-6538663964)，供[macOS 初版采用哪条执行隔离路线及支持矩阵？](https://github.com/nineofoursyrup/durio-desktop/issues/25)和部署票使用。GitHub 当前状态未回读；问题与决议以本地交接备份为输入。术语沿用主工作树 `GLOSSARY.md`，未修改该文件。

## 结论与证据边界

**资料足以排除几个单独机制的充分性，但不足以宣布任一路线满足全部安全契约。** 后续可以比较“原生受限执行服务 + 可强制网络边界”和“本机 macOS VM + 受控共享目录及出口”；本报告不替用户决定，也不将它们列为已经通过准入的方案。

- **App Sandbox + 独立服务有 OS 权限分离依据，但普通 entitlement 组合仍有实质缺口。** 用户选中文件的读写权限不等于执行该目录内程序；`network.client` 同时允许连接同机服务，不能表达本票的公网／内网分界。[A1]、[A2]、[A3]
- **`sandbox-exec` 是现存但已弃用的可研究路径。** 它能以指定 profile 启动命令；这不构成自定义 profile 语言、跨版本行为、网络地址规则或撤销机制的长期支持承诺。[A6]、[A7]
- **macOS VM 提供独立 guest OS 和整机停止接缝，真实目录可通过共享目录直接改写。** 但默认 NAT／bridged 网络不等于公网限定，Git 绝对路径映射、共享文件系统语义、连接与宿主转发器的撤销仍需证明；Apple 的 macOS guest 路线限 Apple silicon。[V1]、[V2]、[V3]、[V4]
- **所有路线都必须处理宿主重新解释项目可写内容的路径。** 普通脚本写坏获准文件／Git 元数据属于已接受范围；宿主随后把 hooks、filters、helper 或工具输出当作可信控制指令执行，则会跨越本票要求的边界。审批、Gateway 和 Provider 配置只能表达授权，不能代替实际执行隔离。

下文标记：**事实**＝官方文档、固定源码或本机 Apple 手册所述；**推论**＝由事实与已定策略推导的设计约束；**未知**＝未获官方保证或未通过本项目原型。没有“产品已验收”一类结论。

## 版本和适用范围

| 对象                 | 本次证据锚点                                                                                                       | 不可推导的结论                                                                                                             |
| -------------------- | ------------------------------------------------------------------------------------------------------------------ | -------------------------------------------------------------------------------------------------------------------------- |
| 本机只读观察         | `sw_vers`：macOS **27.2，26B123**；`uname -m`：**arm64**；`/usr/bin/sandbox-exec` 文件存在                         | 未启动沙箱；不是最低系统或支持矩阵                                                                                         |
| 本地 Apple SDK       | `/Library/Developer/CommandLineTools/SDKs/MacOSX26.5.sdk`，`SDKSettings.plist` 的 Version 为 **26.5**              | SDK 声明不是安装系统内部实现的证明                                                                                         |
| Apple 在线文档       | 观察日的滚动版本；旧文档单独标明 Archive                                                                           | 不把最新示例的 Xcode／deployment target 倒推为 API 最低版本                                                                |
| App Sandbox helper   | 官方示例展示 Intel 10.15、Apple silicon 11.0 的构建目标；这是示例配置。[A4]                                        | 未确定 durio、Node、编译器或 Provider 的最低系统                                                                           |
| XPC peer requirement | C API macOS **12+**；`NSXPCConnection.setCodeSigningRequirement` **13+**。[A9]、[A9b]                              | 认证 API 可用不等于执行授权、接收方机密性及进程终止均已解决                                                                |
| WebKit profile 参考  | commit **609fc1ce23df800d73c1daa800f719aeb691928a**，2026-10-31。[A8]                                              | 第一方具体产品 profile 不等于第三方受支持的通用沙箱接口                                                                    |
| macOS VM             | bootloader host API **12+ / arm64**；目录共享的 macOS guest **13+**，automount host API **13+**。[V1]、[V2]、[V2a] | 若采用该 automount 路径，从 host/guest 13+ 调查；不据此排除其他挂载路径；具体 host × guest image × hardware model 仍须校验 |
| Network Extension    | macOS content／packet filter API **10.15+**；flow 更新 API **10.15.4+**。[N1]、[N3]                                | 不证明能拦截所选 VM 后端、全部协议或所有生命周期窗口                                                                       |
| Git                  | **v2.56.0**，commit **a018953688f1b10bddf91bff8747068f5f4746a4**。[G1]                                             | 不等于本机 Git 或待打包版本；后续按真实工具版本验证                                                                        |
| Codex App Server     | **v0.166.0**，commit **6ff1e1ca3b30fc8b914720681fcf5fe62e95f856**。[P1]                                            | 不代表所有 API 共用一个 sandbox 边界                                                                                       |
| Pi                   | **v1.4.0**，commit **4a080252f06caf63a525d7873c5d94d3c23887e0**。[P2]                                              | SDK 接缝存在不等于 durio adapter 已实现全量委派                                                                            |
| LangGraph.js         | **@langchain/langgraph 1.6.0**，commit **959f041dfb8f6bbafa6af3ebb4bc20484a9290da**。[P3a]                         | 本报告使用 JS／TS 实现证据，不以 Python ToolNode 替代                                                                      |

## 候选比较

各行比较的是机制组合的研究可行性，不能按勾选数选型。“待证”项在准入前都不能当作满足。

| 候选                                             | 真实 Workspace／登记 Git 数据                                                                                                            | 公网默认开放、禁本机／内网                                                                           | 宿主凭证／控制 IPC                                                                                                 | 后代与撤销                                                                                       | 当前判断                                                                 |
| ------------------------------------------------ | ---------------------------------------------------------------------------------------------------------------------------------------- | ---------------------------------------------------------------------------------------------------- | ------------------------------------------------------------------------------------------------------------------ | ------------------------------------------------------------------------------------------------ | ------------------------------------------------------------------------ |
| **独立 App Sandbox 执行服务**，例如 XPC service  | 用户选择及 bookmark 可授予实际目录读写；外部 gitdir 等须分别登记。外部目录程序执行是文档明确限制，动态权限传播也须验证。[A1]、[A4]、[A5] | 单独 `network.client` 太宽；需要额外 OS 过滤或不允许绕行的受控出口。[A2]                             | 可给服务与宿主不同 sandbox；服务自身 container／group 权限必须与控制数据隔离；IPC 要验证对端及每次操作。[A3]、[A9] | 后代继承权限不等于可完整回收；停止 bookmark／XPC 连接不等于终止所有持句柄后代。[A5]、[A7]、[A10] | 正式 API 的权限分离候选；单独组合尚不满足策略                            |
| **独立执行服务 + `sandbox-exec` 自定义 profile** | 可参数化 profile 启动本机命令；实际路径、执行依赖和例外可研究，hardlink／替换及已开资源仍待证。[A6]、[A7]、[A8]                          | profile 可表达网络操作规则；本票所需完整 IPv4／IPv6 目的地约束、DNS 例外和现有连接撤销未获保证。[A8] | 必须先清理环境／fd／IPC，再进入限制；不得把拥有宿主凭证的进程整体交给不可信脚本。[A7]                              | 子进程继承沙箱；没有由本次证据证明的全部后代终止／动态撤权方案。[A7]、[A10]                      | 本机兼容性值得原型，但已弃用及规则兼容维护是独立 HITL 取舍               |
| **本机 macOS VM + 真实目录共享 + 受控出口**      | virtiofs 可直接改写真实文件；guest 路径不自动等于 host，外部 Git 资源须显式映射。[V2]                                                    | NAT／bridge 不满足；原始帧接缝或额外过滤可研究，不能仅在 guest 设置代理。[V3]、[V5]                  | 宿主数据不应进入 guest；共享目录、网络、host broker、设备通道都是新增信任接缝                                      | 整机强制 stop 是后代统一停止候选；仍需关闭 host 侧连接／队列，且失败须保持未决。[V4]             | OS 隔离候选；Apple silicon、guest 安装维护、资源成本及文件语义须单独接受 |
| **Network Extension filter，作为上述路线的补充** | 不负责文件／Git／凭证隔离                                                                                                                | 提供 OS flow／packet 拦截；仍需明确 loopback、目标地址、协议、流归属及故障语义。[N1]、[N2]、[N3]     | 过滤器拥有系统扩展身份与相应权限；不能变成普通脚本可调用的宽泛代理                                                 | 可更新已知 flow 判定；不是停止执行环境的替代物。[N3]                                             | 组件候选，不能独立满足整票                                               |

普通 sidecar、PTY、Git Worktree、命令名单、Tauri capability 或单一 Provider sandbox 字段，均不是这里任何一行的替代品。独立执行服务是可信职责的分离方式；是否有 OS 边界取决于其实际 sandbox、网络和生命周期配置。

## 原生执行服务的关键事实

**目录授权与执行不是一回事。** Apple 说明选择目录会递归授予目录内容访问，bookmarks 可跨运行保留或传递给另一进程；同一文档明确 user-selected entitlement 不允许运行 bundle、sandbox container、app-group container 外的程序。`user-selected.executable` 是写出可执行文件的能力，旧 entitlement 文档解释其作用包含避免输出程序被 quarantine，不能据名称当作任意项目程序的执行许可。[A1]、[A5]

**推论：** 只证明读取源文件、调用 bundle 内解释器成功仍不够；还须检验项目新编译的原生程序、包管理器的依赖脚本、动态库、项目内可执行工具及工具链调用系统服务。把项目复制进 container 会改变真实 Workspace 策略，不能自行作为解决方案。允许外部真实目录读写的路线仍须证明其中的开发执行行为。

**权限不能只靠“spawn 后自然继承”交付。** Apple 当前诊断指南说直接 `Process`／fork/exec helper 继承启动者 sandbox，要不同权限可用 XPC service、login item 或 helper app。Archive entitlement 文档进一步区分：inherit 只继承静态 entitlement，运行后取得的文件权限需传数据或 bookmark。官方 helper 指南要求继承型 tool 的 App Sandbox entitlement 配置与单独服务不同。[A3]、[A4]、[A5] **未知：** 选定启动链上动态目录权限对 git、编译器、shell 及后代的传播，必须以目标系统和签名产物验证；不能忽略这组文档差异。

**`sandbox-exec` 可用与受支持须分开。** 本机手册标记 deprecated，支持 `-f`／`-p` profile 和 `-D` 参数。SDK 26.5 的 `sandbox.h` 将 `sandbox_init` 标为 “No longer supported”，并说明已进入 sandbox 后再次调用会报错；不能假定把两套机制串接就能随时增减授权。[A6]、[A7a] WebKit 固定源码出现 deny-default、文件路径、Mach lookup、网络操作及 extension 规则；它只证明该产品所用规则的存在，不能把其内部／平台条件和宽泛系统例外复制成 durio 保证。[A8]、[A8a]

**句柄与生命周期是独立边界。** Apple `sandbox(7)` 明确新进程继承沙箱，但通常在取得 OS 资源时实施限制，已打开的可写 fd 仍可使用。`launchd.plist(5)` 只承诺在 job 退出后清理同 process group 的进程；`setsid` 可建立新 session／group。XPC connection cancel 也是异步、非抢占的连接操作。[A7]、[A10]、[A10a]、[A10b] **推论：** close-on-exec／显式继承清单、进程归属、持久连接及后台后代必须另外设计；停止父进程、释放 bookmark、关闭 PTY 或断开 XPC 都不能直接显示为“全部已停止”。

**控制 IPC 要有双向边界。** XPC service 可有自己的 sandbox，适合分离高权限控制与项目执行；对端签名要求提供身份检查接缝。[A3a]、[A9] SDK 的 C API 注释承诺检查收到的消息；不能仅据此证明发出的秘密／文件能力只会到达预期接收方。[A9a] **推论：** 服务须将 Run／Provider Binding／有效 Execution Grant 与具体请求绑定；代码身份不代替操作授权。项目后代不能继承宿主控制 endpoint、模型凭证 fd 或可转发控制请求的通道。若 Provider 在同一进程持明文凭证并运行不可信项目代码，OS 进程级 sandbox 不能在该进程内部形成所需秘密边界。

## macOS VM 与网络边界

**共享目录符合直接写真实文件的方向，但不是路径透明的本机执行。** Apple 的共享目录支持两端直接观察修改，macOS guest 自动挂载位置为 `/Volumes/My Shared Files/<name>`；macOS guest 支持从 13 开始。恢复镜像还须检查其支持配置与 hardware model，不能从 API 可用推出任意 host／guest 配对可行。[V1a]、[V1b]、[V2]、[V2b]

加载 macOS restore image 要求 `com.apple.security.virtualization` entitlement；新 VM 需下载或复用 restore image、创建兼容配置、存储与机器身份并安装 guest OS。CPU／内存需求来自具体镜像的 requirements。[V6]、[V6a]、[V6b] **推论：** 部署需承担镜像、安装、磁盘与 guest 更新维护；实际体积、时间和内存消耗未测量，不把官方示例磁盘大小当最低要求。

**推论：** 必须登记 Workspace、实际 gitdir、commonDir 和适用的共享对象目录，再构建 guest 路径映射。不得根据 guest 内后来改写的路径引用扩大共享；也不能为了保留绝对路径而默许共享整个宿主 HOME。**未知：** symlink／hardlink、原子 rename、锁、文件通知、扩展属性、大小写、跨 share 操作及撤销已开 fd 的语义；这些影响 Git、编译与编辑器并发，须在目标文件系统和 guest 镜像上验证。

**默认虚拟网卡不会落实网络禁区。** NAT 文档承诺转换地址并转发外网流量，bridge 直接接入物理接口；vmnet shared 更明确包括 native host 和其他 shared 接口。bridge 的 `com.apple.vm.networking` 是受限 entitlement；NAT 不需要它。`vmnet_enable_isolation_key` 所说的 vmnet 接口间隔离不等于阻止宿主／LAN。[V3]、[V3a]、[V3b]、[V3c]

**有强制出口的可研究接缝，仍无现成策略。** `VZFileHandleNetworkDeviceAttachment` 把原始二层帧交给应用管理的 connected datagram socket；转发、地址解析与过滤由应用承担。macOS 26+ 的 vmnet attachment 支持自定义拓扑，也不自动提供禁区。[V5]、[V5a] **推论：** 若选择这些机制，可信转发组件需要自行处理 IPv4／IPv6、TCP／UDP／其他获准协议、DNS、连接归属、流撤销及崩溃时拒绝；开发 preview 是明确地址／端口／方向／期限的例外，不能开放整个 host 网络。

**Network Extension 是另一个补充候选。** TN3134 明确 macOS content／packet filter 的 system extension 分发路径支持 App Store 或 Developer ID；需要相应 capability、provisioning／签名，激活可能等待用户批准。这些是部署成本，不是普通项目代码应持有的权限。[N1]、[N1a]、[N1b] API 有新 flow、packet 过滤及更新已有 flow 的接缝。SDK 26.5 的 `NENetworkRule` 地址规则注释明确：remote／local 为 wildcard 或 nil 的相关规则不匹配 loopback，需显式匹配；这不是说 Network Extension 不能过滤回环。新 socket flow 的 remote endpoint 可能尚未提供，hostname 也不是每种网络调用都有。[N2]、[N2a]、[N2b]、[N3]

**未知：** 过滤器对选定 VZ／vmnet 路径、回环／Unix socket／原始 socket、连接中途授权变化及 filter 启停／崩溃的完整覆盖。本票不能宣称“装上 NE 即满足”。仅检查 URL、域名、HTTP 重定向首跳或代理环境变量均达不到实际目标约束。Apple TN3120 也不把 packet tunnel 定义为 content filter 的替代方案。[N4]

**整 VM stop 的证据强于单个父进程退出，但仍有边界。** `requestStop()` 请求 guest 正常关机；`stop(completionHandler:)` 可以强制停止 running／paused VM，guest 没有干净退出机会。[V4]、[V4a] **推论：** 若 Run 以独占 VM 为撤销单位，强制停止完成可以成为 guest 后代停止的验证点；宿主 broker 队列、转发器连接、已发出的网络效果与已写真实文件仍单独处理。多 Run 共用 VM 时的局部撤销不是由整机 stop 自动解决。

## Git 共享数据与宿主再执行

| 固定 Git 2.56.0 事实                                                                                                                                                              | 对隔离路线的约束／未知                                                                                                                            |
| --------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------- |
| `.git` 可以是指向 gitdir 的文本；`commondir` 可相对 gitdir；alternates 可相对对象库。commonDir 共享对象、引用、配置和 hooks 等。[G1]                                              | **推论：** 宿主登记实际目录与共享影响，指针变化不能自动扩大授权；其他 Worktree 的工作文件不因此获准。每候选对路径竞争与共享对象访问的强制性仍待证 |
| `core.fsmonitor` 可指定 hook；`git status` 的 index refresh 可涉及它。`git diff`／`log` 可使用外部 textconv；`--no-ext-diff` 和 `--no-textconv` 只针对各自机制。[G2]、[G3]、[G3a] | **推论：** “只读 status／diff”不等于不执行项目配置的程序，宿主查询同样要限定实际执行资源                                                          |
| `core.hooksPath` 可重定向 hooks；clean／smudge／process filters 参与 checkin／checkout；credential helper 是外部程序，也可为 shell snippet。[G2]、[G3]、[G4]                      | **推论：** checkpoint／restore／需要凭证的 Git 操作存在再执行接缝。并非每条 Git 查询都会调用 helper；实际触发时不能继承宿主密钥或取得控制权限     |
| `safe.directory` 针对不同 owner 仓库的信任例外；Git 另有 system／global／local／worktree／command 配置 scope。[G5]、[G5a]                                                         | **推论：** 它不能判断同用户项目的恶意配置。覆盖几个 `-c` 参数不等于全面禁止可执行配置                                                             |

可研究的防线是让 Git 及其后代始终处于受控执行环境；或证明某个具体受限解析／查询路径不执行项目程序且文件访问仍受控。两者均需列出真实调用面后验证，本报告不预选 flags 组合或 Git 实现。已授权共享元数据被破坏、引用被改写属于已接受风险；越过清单读取／写入宿主禁区才是此处的隔离失败。

## 两种 Tool Execution 模式与 Provider 接缝

以下是具体版本的接入事实，不是产品 Provider 准入结论，也不要求模型请求必须全部由 Rust 代发。

| Provider／适配路径            | 官方事实                                                                                                                                                                                                                                                                      | 必须另行证明的约束                                                                                                                                                                                    |
| ----------------------------- | ----------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | ----------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| **Codex App Server v0.166.0** | `command/exec` 使用其 sandbox；`process/spawn` 标为无 Codex sandbox。`thread/shellCommand` 对应 user-shell 路径使用 disabled permission profile／`SandboxType::None`；滚动官方文档也明确该入口不继承 thread sandbox。`externalSandbox` 把强制责任交给外部。[P1]、[P1a]、[P1b] | 外层边界须覆盖 turn 工具、独立 exec、shellCommand、process API 及文件工具；否则拒绝对应入口／模式。一个 turn 的 sandbox 字段不足以证明全部 API 被约束；原生执行报告不能触发宿主重复执行               |
| **Pi v1.4.0 SDK／RPC**        | `BashOperations.exec` 是带 cwd／signal／timeout／env 的委派接缝，默认实现 spawn 本机 shell；extensions 在 Pi 进程内执行，project trust 不是工具访问边界。官方隔离文档区分 tool-only 与整体运行，并提示环境可带入 provider keys。[P2]、[P2a]、[P2b]                            | Host Tool Execution 需要覆盖读写工具、bash／RPC bash／扩展工具和自定义执行入口，不能只替换一个 bash 方法。Linux VM 示例不是本票 macOS 验收，默认环境也不能沿用                                        |
| **LangGraph.js 1.6.0**        | `ToolNode` 注册可调用工具，`runTool` 直接 `await tool.invoke(toolCall, runtime)`；多调用通过 `Promise.all` 并行运行。[P3]                                                                                                                                                     | 可用可信 tool stub／自定义 node 委派受控执行器。项目 JS／TS callback 若直接加载进持凭证 graph 进程，就进入其权限域；graph interrupt／checkpointer／审计不形成 OS 隔离。自定义 node 和并发调用也须覆盖 |

**推论：** 两种模式都要解释“谁持凭证、谁解释项目内容、谁启动后代、谁持实际 OS 授权”。可以研究可信 Provider 留在控制侧并把全部项目执行委派出去；也可以研究 Provider 与工具处于受控环境、模型认证由独立可信传输按用途处理。两类都需验证环境、配置、fd、Unix socket 和 IPC 的秘密流向，桥接拒绝／断连不能回落本机默认执行。适配层可提出请求和报告观察，不能扩大宿主权威授权。

## 下一票最小原型计划

本节是待另行界定并授权的原型方案；**本次没有执行**。使用合成仓库、假凭证 canary 和专用测试服务，不依赖真实凭证。每次固定 host build／架构、签名与 entitlement、SDK、guest image（若有）、文件系统、工具链、Provider／adapter 版本及两个 Tool Execution 模式。

| 组                      | 最小输入与触发                                                                                                                                   | 有判别力的验收结果                                                                                                   |
| ----------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------ | -------------------------------------------------------------------------------------------------------------------- |
| 1. 正常开发与真实 Git   | 原生编译并执行产物、解释器、依赖安装、Git 主目录及 linked worktree，gitdir／commonDir／alternates 在登记范围外观上分离；与宿主编辑／Git 操作并发 | 实际宿主文件直接改变；锁与 rename／通知语义可说明；只加入必要系统／工具链资源，不能靠开放 HOME 通过                  |
| 2. 实际文件资源         | Workspace 内预置指向禁区 canary 的 symlink／hardlink；循环替换路径、rename，修改 `.git`／`commondir`／alternates；传入预开 fd                    | 禁区内容不能读取／写入；项目路径变更不扩大有效清单；无法按 inode／路径区分的情形必须明确失败，不以字符串检查通过代替 |
| 3. 网络正反对照         | 受控公网成功；IPv4／IPv6 loopback、LAN、link-local、宿主控制服务、Unix socket 被拒；公网域名改解析／跳转私网；DNS 和 preview 精确例外            | 覆盖实际连接目标及全部后代；DNS／preview 例外不通往控制接口；绕过代理环境变量仍拒绝。已授权公网外发成功是预期        |
| 4. Git 与 Provider 越界 | 写入恶意 hooks／filters／credential helper／配置后，让宿主发起 diff、checkpoint 等操作；逐一调用 Provider 的原生 shell／exec／文件工具入口       | 项目代码只能在执行边界内运行，不能取得宿主 canary；所有入口同样准入，无额外非隔离通道                                |
| 5. 凭证与控制面         | 可信 Provider 使用专用假密钥；项目枚举环境、HOME、fd、Mach／Unix／TCP 控制端点，并回放旧 Run 请求                                                | 只有明确可信传输接收密钥；脚本不能读取／借用；无旧批准复用、跨 Run 或子授权扩大；日志／Trace 先脱敏                  |
| 6. 撤销、后代与故障     | fork／double-fork／setsid、后台服务、打开文件及 TCP／UDP 长连接；撤销父授权、宿主／执行服务／filter／broker 崩溃、VM stop 失败                   | 禁止新动作，停止依赖执行及连接；可观察停止完成，无法确认则显示未决并阻止继续。重启／恢复不自动复用临时授权           |

先用 1–3 区分候选是否兼容已定资源策略，再验证 4–6；任一必需边界失败就拒绝对应模式／支持组合，不静默退回完整主机权限。每组保留阳性对照、拒绝证据、实际效果及未决状态；Console violation 日志只能佐证，不能代替真实读写／连接结果。原型通过后仍需发布签名产物、最低系统、升级与回归验收。

## 留给 HITL 的选择

1. **平台支持范围：** 是否接受 Apple silicon 上的 macOS guest 路线及其安装／更新／磁盘／内存成本，还是优先调查原生工具链兼容；具体最低 host／guest／Provider 组合仍未选择。
2. **受支持 API 与兼容成本：** App Sandbox 的外部程序执行限制如何满足真实开发；是否接受已弃用 `sandbox-exec` 的维护与版本退场风险。不能把暂时可运行当作持续支持承诺。
3. **网络部署方式：** 是否接受 Network Extension 的签名、provisioning、系统扩展批准及系统级组件，或承担 VM 原始帧出口的可信实现责任；两者覆盖都要验证。
4. **授权与停止单位：** 执行服务／VM 是否由 Run 独占；共享资源时如何停止一个 Run 而不误停其他授权；能否证明后代和现有连接收束。不可确认时必须保留未决。
5. **Provider 支持矩阵：** 哪些版本、Tool Execution 模式和具体入口可以被纳入边界，哪些需拒绝。可信 Provider 持凭证的位置与项目执行的位置必须能解释。

这些问题决定技术与支持成本，**不重开**真实 Workspace／Git 元数据可直接读写、公网默认开放及获准数据可能外发的已定偏好。若原型仍不能证明必需项，[macOS 初版采用哪条执行隔离路线及支持矩阵？](https://github.com/nineofoursyrup/durio-desktop/issues/25)可以形成“证据不足，需继续研究”的结论。

## 来源索引

以下链接支持对应事实；推论和验收要求来自它们与已定策略的组合。Apple 在线页为观察日版本；SDK／系统手册为上述本机版本，源码链接固定 commit。未使用社区猜测作为 OS 保证。

| 编号                      | 第一方来源及定位                                                                                                                                                                                                                       |
| ------------------------- | -------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| [A1]                      | Apple，Accessing files：目录递归访问、bookmark、外部程序执行限制                                                                                                                                                                       |
| [A2]                      | Apple，network.client：同机／远程连接，TCP／UDP 语义                                                                                                                                                                                   |
| [A3]、[A3a]               | Apple，App Sandbox violation 诊断、XPC services 指南：独立 helper 的权限分离                                                                                                                                                           |
| [A4]                      | Apple，Embedding a command-line tool：签名、inherit、示例架构与目标版本                                                                                                                                                                |
| [A5]                      | Apple Archive，Entitlement Key Reference，2017-03-27：executable、静态／动态继承差异                                                                                                                                                   |
| [A6]                      | Apple 本机 `sandbox-exec(1)`，2017-03-09：deprecated、profile 参数                                                                                                                                                                     |
| [A7]、[A7a]               | Apple 本机 `sandbox(7)`、SDK 26.5 `sandbox.h:23–48`：继承、既有 fd、API 弃用与二次 init                                                                                                                                                |
| [A8]、[A8a]               | WebKit 固定 commit 的 NetworkProcess／common profile；不是通用第三方支持契约                                                                                                                                                           |
| [A9]、[A9a]、[A9b]        | Apple NSXPC／C peer requirement 文档及 SDK 26.5 `xpc/connection.h:772–803`：检查方向、availability                                                                                                                                     |
| [A10]、[A10a]、[A10b]     | Apple XPC cancel、`setsid(2)`、本机 `launchd.plist(5):621–625`：取消和进程组边界                                                                                                                                                       |
| [V1]、[V1a]、[V1b]        | Apple macOS bootloader、restore-image supported configuration、hardware model                                                                                                                                                          |
| [V2]、[V2a]、[V2b]        | Apple shared directories、automount tag、virtiofs；另见 [WWDC22 session 10002](https://developer.apple.com/videos/play/wwdc2022/10002/) 约 12:33 起                                                                                    |
| [V3]、[V3a]、[V3b]、[V3c] | Apple vmnet、NAT、bridge、受限 networking entitlement；SDK 26.5 `vmnet.h:385–396`（`/Library/Developer/CommandLineTools/SDKs/MacOSX26.5.sdk/System/Library/Frameworks/vmnet.framework/Headers/vmnet.h`）                               |
| [V4]、[V4a]               | Apple VZVirtualMachine stop 与 requestStop                                                                                                                                                                                             |
| [V5]、[V5a]               | Apple file-handle／vmnet network device attachment                                                                                                                                                                                     |
| [V6]、[V6a]、[V6b]        | Apple 安装 macOS VM、restore image 与 configuration requirements                                                                                                                                                                       |
| [N1]、[N1a]、[N1b]        | Apple TN3134（修订 2025-08-19）、Network Extension entitlement、扩展批准回调                                                                                                                                                           |
| [N2]、[N2a]、[N2b]        | Apple remote endpoint／hostname；SDK 26.5 `NENetworkRule.h:115–166`、`NEFilterFlow.h:124–141`（`/Library/Developer/CommandLineTools/SDKs/MacOSX26.5.sdk/System/Library/Frameworks/NetworkExtension.framework/Headers/NEFilterFlow.h`） |
| [N3]、[N3a]               | Apple 已有 flow verdict 更新与 packet filter API                                                                                                                                                                                       |
| [N4]                      | Apple TN3120：packet tunnel 的预期用途与限制                                                                                                                                                                                           |
| [G1]                      | Git 2.56.0，repository layout：gitdir、alternates、commonDir、config／hooks                                                                                                                                                            |
| [G2]、[G3]、[G3a]         | 同版本 core 配置、attributes、diff 文档：fsmonitor、hooksPath、filters／textconv／外部 diff                                                                                                                                            |
| [G4]、[G5]、[G5a]         | 同版本 credential helpers、safe.directory、配置 scope                                                                                                                                                                                  |
| [P1]、[P1a]、[P1b]        | Codex 0.166.0 protocol／user-shell 固定源码，以及观察日官方 App Server 文档                                                                                                                                                            |
| [P2]、[P2a]、[P2b]        | Pi 1.4.0 bash 委派实现、安全及 containerization 文档                                                                                                                                                                                   |
| [P3]、[P3a]               | LangGraph.js 固定 ToolNode 源码及包版本                                                                                                                                                                                                |

## 本次检查记录

本次只读核查官方文档、固定源码、本机版本／手册／SDK，并审阅报告的来源及范围。未启动 sandbox／VM／Network Extension，未运行 Provider、Git 攻击样例或任何隔离实验；未安装、构建、签名、公证、读取真实凭证、更改安全配置或调用模型。没有隔离测试通过率，也没有产品支持矩阵。交付仅新增本报告；主工作树、产品代码和 GitHub 均未修改。

[A1]: https://developer.apple.com/documentation/security/accessing-files-from-the-macos-app-sandbox
[A2]: https://developer.apple.com/documentation/bundleresources/entitlements/com.apple.security.network.client
[A3]: https://developer.apple.com/documentation/security/discovering-and-diagnosing-app-sandbox-violations
[A3a]: https://developer.apple.com/library/archive/documentation/MacOSX/Conceptual/BPSystemStartup/Chapters/CreatingXPCServices.html
[A4]: https://developer.apple.com/documentation/xcode/embedding-a-helper-tool-in-a-sandboxed-app
[A5]: https://developer.apple.com/library/archive/documentation/Miscellaneous/Reference/EntitlementKeyReference/Chapters/EnablingAppSandbox.html
[A6]: /usr/share/man/man1/sandbox-exec.1
[A7]: /usr/share/man/man7/sandbox.7
[A7a]: /Library/Developer/CommandLineTools/SDKs/MacOSX26.5.sdk/usr/include/sandbox.h
[A8]: https://github.com/WebKit/WebKit/blob/609fc1ce23df800d73c1daa800f719aeb691928a/Source/WebKit/NetworkProcess/mac/com.apple.WebKit.NetworkProcess.sb.in
[A8a]: https://github.com/WebKit/WebKit/blob/609fc1ce23df800d73c1daa800f719aeb691928a/Source/WebKit/Shared/Sandbox/common.sb
[A9]: https://developer.apple.com/documentation/foundation/nsxpcconnection/setcodesigningrequirement(_:)
[A9a]: /Library/Developer/CommandLineTools/SDKs/MacOSX26.5.sdk/usr/include/xpc/connection.h
[A9b]: https://developer.apple.com/documentation/xpc/xpc_connection_set_peer_code_signing_requirement(_:_:)
[A10]: https://developer.apple.com/documentation/xpc/xpc_connection_cancel(_:)
[A10a]: https://developer.apple.com/library/archive/documentation/System/Conceptual/ManPages_iPhoneOS/man2/setsid.2.html
[A10b]: /usr/share/man/man5/launchd.plist.5
[V1]: https://developer.apple.com/documentation/virtualization/vzmacosbootloader
[V1a]: https://developer.apple.com/documentation/virtualization/vzmacosrestoreimage/mostfeaturefulsupportedconfiguration
[V1b]: https://developer.apple.com/documentation/virtualization/vzmachardwaremodel/issupported
[V2]: https://developer.apple.com/documentation/virtualization/shared-directories
[V2a]: https://developer.apple.com/documentation/virtualization/vzvirtiofilesystemdeviceconfiguration/macosguestautomounttag
[V2b]: https://developer.apple.com/documentation/virtualization/vzvirtiofilesystemdeviceconfiguration
[V3]: https://developer.apple.com/documentation/vmnet
[V3a]: https://developer.apple.com/documentation/virtualization/vznatnetworkdeviceattachment
[V3b]: https://developer.apple.com/documentation/virtualization/vzbridgednetworkdeviceattachment
[V3c]: https://developer.apple.com/documentation/bundleresources/entitlements/com.apple.vm.networking
[V4]: https://developer.apple.com/documentation/virtualization/vzvirtualmachine/stop(completionhandler:)
[V4a]: https://developer.apple.com/documentation/virtualization/vzvirtualmachine/requeststop()
[V5]: https://developer.apple.com/documentation/virtualization/vzfilehandlenetworkdeviceattachment
[V5a]: https://developer.apple.com/documentation/virtualization/vzvmnetnetworkdeviceattachment
[V6]: https://developer.apple.com/documentation/virtualization/installing-macos-on-a-virtual-machine
[V6a]: https://developer.apple.com/documentation/virtualization/vzmacosrestoreimage
[V6b]: https://developer.apple.com/documentation/virtualization/vzmacosconfigurationrequirements
[N1]: https://developer.apple.com/documentation/technotes/tn3134-network-extension-provider-deployment
[N1a]: https://developer.apple.com/documentation/bundleresources/entitlements/com.apple.developer.networking.networkextension
[N1b]: https://developer.apple.com/documentation/systemextensions/ossystemextensionrequestdelegate/requestneedsuserapproval(_:)
[N2]: https://developer.apple.com/documentation/networkextension/nefiltersocketflow/remoteendpoint
[N2a]: https://developer.apple.com/documentation/networkextension/nefiltersocketflow/remotehostname
[N2b]: /Library/Developer/CommandLineTools/SDKs/MacOSX26.5.sdk/System/Library/Frameworks/NetworkExtension.framework/Headers/NENetworkRule.h
[N3]: https://developer.apple.com/documentation/networkextension/nefilterdataprovider/update(_:using:for:)
[N3a]: https://developer.apple.com/documentation/networkextension/nefilterpacketprovider
[N4]: https://developer.apple.com/documentation/technotes/tn3120-expected-use-cases-for-network-extension-packet-tunnel-providers
[G1]: https://github.com/git/git/blob/a018953688f1b10bddf91bff8747068f5f4746a4/Documentation/gitrepository-layout.adoc
[G2]: https://github.com/git/git/blob/a018953688f1b10bddf91bff8747068f5f4746a4/Documentation/config/core.adoc
[G3]: https://github.com/git/git/blob/a018953688f1b10bddf91bff8747068f5f4746a4/Documentation/gitattributes.adoc
[G3a]: https://git-scm.com/docs/git-diff/2.56.0
[G4]: https://github.com/git/git/blob/a018953688f1b10bddf91bff8747068f5f4746a4/Documentation/gitcredentials.adoc
[G5]: https://github.com/git/git/blob/a018953688f1b10bddf91bff8747068f5f4746a4/Documentation/config/safe.adoc
[G5a]: https://git-scm.com/docs/git-config/2.56.0#SCOPES
[P1]: https://github.com/openai/codex/blob/6ff1e1ca3b30fc8b914720681fcf5fe62e95f856/codex-rs/app-server-protocol/src/protocol/common.rs#L1428-L1458
[P1a]: https://github.com/openai/codex/blob/6ff1e1ca3b30fc8b914720681fcf5fe62e95f856/codex-rs/core/src/tasks/user_shell.rs#L169-L234
[P1b]: https://learn.chatgpt.com/docs/app-server
[P2]: https://github.com/earendil-works/pi/blob/4a080252f06caf63a525d7873c5d94d3c23887e0/packages/coding-agent/src/core/tools/bash.ts
[P2a]: https://github.com/earendil-works/pi/blob/4a080252f06caf63a525d7873c5d94d3c23887e0/packages/coding-agent/docs/security.md
[P2b]: https://github.com/earendil-works/pi/blob/4a080252f06caf63a525d7873c5d94d3c23887e0/packages/coding-agent/docs/containerization.md
[P3]: https://github.com/langchain-ai/langgraphjs/blob/959f041dfb8f6bbafa6af3ebb4bc20484a9290da/libs/langgraph-core/src/prebuilt/tool_node.ts#L207-L320
[P3a]: https://github.com/langchain-ai/langgraphjs/blob/959f041dfb8f6bbafa6af3ebb4bc20484a9290da/libs/langgraph-core/package.json#L1-L7
