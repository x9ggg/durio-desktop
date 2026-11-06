# Tauri 2 的 macOS 宿主、权限隔离与分发约束

研究日期：2026-10-31（Asia/Shanghai）。关联 [Tauri 2 的 macOS 宿主、权限隔离与分发有哪些真实约束？](https://github.com/nineofoursyrup/durio-desktop/issues/6)、[durio macOS 初版：产品与架构规格决策地图](https://github.com/nineofoursyrup/durio-desktop/issues/1)。

Context pointer：本地分支 `research/desktop-host`；基线 `222988821f528e16f0f45597c21d7acd217f7c12`；文件 `docs/research/desktop-host.md`。本文件未提交、未推送。本票只研究单用户 macOS Coding Agent 的宿主约束，不确定默认权限、安全政策、安装要求或分发渠道，不实现产品。

证据标记：**官方说明**表示文档明确描述的能力及适用条件；**源码事实**只适用于所列版本／commit；**推论**表示结合事实得到的产品约束；**待验证**表示本次没有运行证据。文档可变化，以下网页均于研究日期读取；不将文档描述当作本产品已经通过验收。

## 研究结论

1. **Tauri capabilities 不是 Agent 子进程的 OS 沙箱。** 它控制 WebView 调用哪些宿主命令；Rust core 和插件具有宿主可用的系统访问能力。授权启动 Node／shell 后，该程序及其工具链的文件、网络和执行行为不会自动被 Tauri 的 IPC scope 限制。[Tauri Security](https://v2.tauri.app/security/)、[Runtime Authority](https://v2.tauri.app/security/runtime-authority/)
2. **sidecar 是打包与进程启动机制，不是完整 Agent 协议或生命周期保证。** shell 2.6.0 有显式进程组和 `kill_on_drop`，但默认关闭；JavaScript API 与 Rust 直接 `spawn` 的退出管理不同。不能承诺关闭窗口／取消 future 即终止全部后代进程。[shell 2.6.0 源码](https://github.com/tauri-apps/plugins-workspace/blob/128190689dbe59b59d344e01bf07b00862aa3791/plugins/shell/src/process/mod.rs)
3. **携带 TypeScript Agent 运行时需要独立的兼容性决策。** Tauri 支持携带 Node 加 JavaScript 资源，也有单可执行文件示例；不是把任意 npm 依赖自动编译成可分发 sidecar。Node 版本、原生模块、CPU 架构和签名共同决定安装产物。[Tauri Node sidecar](https://v2.tauri.app/learn/sidecar-nodejs/)
4. **最低 macOS 不能直接采用 Tauri 配置默认的 10.13。** 例如本次核查的 Node 24.22.2 和 26.13.0 官方平台表均要求 macOS ≥13.5。产品最低版本须取完整依赖链约束，并在相应系统实测。[Tauri MacConfig](https://v2.tauri.app/reference/config/#macconfig)、[Node 24.22.2](https://github.com/nodejs/node/blob/v24.22.2/BUILDING.md#platform-list)、[Node 26.13.0](https://github.com/nodejs/node/blob/v26.13.0/BUILDING.md#platform-list)
5. **App Sandbox、Hardened Runtime、签名、公证、更新签名分别解决不同问题。** 它们不能互相替代，也不自动给出“只访问当前工作区”的产品保证。[Apple App Sandbox](https://developer.apple.com/documentation/security/app-sandbox)、[Apple Hardened Runtime](https://help.apple.com/xcode/mac/current/en.lproj/devf87a2ac8f.html)、[Tauri Updater](https://v2.tauri.app/plugin/updater/)

## 核查版本

| 对象 | 本次证据锚点 | 限制 |
| --- | --- | --- |
| Tauri CLI／bundler | [`tauri-cli-v2.12.4`](https://github.com/tauri-apps/tauri/releases/tag/tauri-cli-v2.12.4)，2026-10-21 发布；commit `993038c49185307dfc895ab7657d77ca0d5ed7c7` | CLI 版本不等于所有 Rust crate／插件版本 |
| Shell 插件 | [`shell-v2.6.0`](https://github.com/tauri-apps/plugins-workspace/releases/tag/shell-v2.6.0)，2026-10-28 发布；commit `128190689dbe59b59d344e01bf07b00862aa3791` | 不把新 API 倒推为旧版 2.x 已支持 |
| Node | [`v24.22.2`](https://github.com/nodejs/node/releases/tag/v24.22.2)、[`v26.13.0`](https://github.com/nodejs/node/releases/tag/v26.13.0)，均为 2026-10-28 发布 | 用于说明约束，不代表项目已选定版本 |
| Tokio | [1.54.1 `Child` 文档](https://docs.rs/tokio/1.54.1/tokio/process/struct.Child.html)，2026-10-21 发布 | 不是 shell 插件所有内部行为的替代证据 |
| node-pty | [commit `3d2987da008509ead5a89dcf7285ac469afe0d28`](https://github.com/microsoft/node-pty/tree/3d2987da008509ead5a89dcf7285ac469afe0d28)，2026-10-23 | 只作为 PTY 能力和边界的第一方例证，未选用或安装 |

## WebView、宿主与 Agent 的权限边界

| 边界 | 官方说明／源码事实 | 对本项目的推论 |
| --- | --- | --- |
| React WebView → Rust／插件命令 | Runtime Authority 核验调用来源、capability 和命令权限，并把 scope 传给命令；命令负责实施其细粒度限制。[来源](https://v2.tauri.app/security/runtime-authority/) | 需要明确哪些宿主操作可由 UI 请求；命令获准不代表其中所有副作用都安全 |
| Rust／插件 → OS | Tauri 明确 core／插件不受其前端权限系统约束。[来源](https://v2.tauri.app/security/) | Rust 自己调用进程、文件或网络 API 时，不能依赖 WebView capabilities 代做检查 |
| WebView → shell 插件 | `prepare_cmd` 校验命令／sidecar 和参数 scope；之后建立普通 OS 子进程。[shell commands.rs](https://github.com/tauri-apps/plugins-workspace/blob/128190689dbe59b59d344e01bf07b00862aa3791/plugins/shell/src/commands.rs#L103) | 允许执行解释器、Agent 或脚本，无法仅靠启动参数白名单约束它随后读写的路径、连接的地址、启动的工具 |
| Agent → 工具／后代进程 | 已核查 shell 实现使用 `std::process::Command`，进程组用于管理生命周期；没有将 Tauri capabilities 转译为文件／网络 OS 沙箱的步骤。[process/mod.rs](https://github.com/tauri-apps/plugins-workspace/blob/128190689dbe59b59d344e01bf07b00862aa3791/plugins/shell/src/process/mod.rs#L387) | 隔离目标必须由单独的 OS 机制和威胁模型支持；“本地单用户”不等于不可信项目代码可信 |

**待讨论：** 威胁对象是 UI 注入、误操作、模型生成命令、恶意仓库／依赖、还是恶意 Agent 扩展。这些目标需要不同证据；本票不替用户选择。

## sidecar、Node 与打包

**官方说明：** `bundle.externalBin` 指向预先存在的可执行文件，文件名按目标 triple 带后缀，例如 `aarch64-apple-darwin`。Rust `shell().sidecar()` 使用文件名；JavaScript `Command.sidecar()` 使用配置中的名称。文档示例分别展示 `spawn`、stdout 事件和 stdin 写入；长期进程可选择 stdio、local socket 或 localhost 服务，每种方案均有自己的通信和安全问题。[Embedding External Binaries](https://v2.tauri.app/develop/sidecar/)、[Node sidecar](https://v2.tauri.app/learn/sidecar-nodejs/)

**推论：** sidecar 包装不提供现成的 Agent 会话协议、请求关联、版本协商、背压、重连和退出握手；这些仍需后续规格定义。不能把工具日志与机器协议混为一个未经约束的字节流。采用 socket／localhost 也不能仅凭“本机”推定调用方可信。

| 运行时路径 | 已知约束 | 尚未证明 |
| --- | --- | --- |
| 打包 Node 可执行文件 + JS 资源 | Tauri 官方明确支持这种组织方式，用户可无需另装 Node。[来源](https://v2.tauri.app/learn/sidecar-nodejs/) | Agent 的资源定位、ESM／动态加载、扩展发现、原生模块以及各架构部署 |
| JS／TS 打成单可执行文件 | Tauri 教程使用 `@yao-pkg/pkg` 示例；这只是一个工具示例。[来源](https://v2.tauri.app/learn/sidecar-nodejs/) | Pi／Codex／LangGraph 的具体接入方式与依赖是否适合该打包器 |
| Node 官方 SEA | Node 24.22.2 文档标为 active development，限制为单个嵌入 CommonJS 脚本；其 macOS 平台说明为 arm64，明确 x64 当前不支持且跳过测试。[固定版本 SEA 文档](https://github.com/nodejs/node/blob/v24.22.2/doc/api/single-executable-applications.md) | 不能将 Node 普通二进制支持 Intel 推导为该版 SEA 也支持 Intel；其他 Node 版本需分别核查 |
| 依赖用户已安装的运行时／工具链 | macOS GUI 应用不继承 shell dotfiles 的 `$PATH`。[Tauri macOS bundle](https://v2.tauri.app/distribute/macos-application-bundle/) | 安装位置、版本漂移、启动环境如何成为可说明的安装要求 |

**源码事实与推论：** CLI 2.12.4 的 `external_binaries` 只是为路径加目标 triple／Windows `.exe`；不能凭这一机制声称会将任意 sidecar、原生 addon 自动转换为 universal binary。Tauri 有 `universal-apple-darwin` 宿主构建／打包路径，但每个嵌入二进制和原生依赖仍须匹配实际执行架构。[资源路径源码](https://github.com/tauri-apps/tauri/blob/993038c49185307dfc895ab7657d77ca0d5ed7c7/crates/tauri-utils/src/resources.rs)、[官方 universal 示例](https://v2.tauri.app/distribute/app-store/)

Tauri `minimumSystemVersion` 默认 `10.13`，写入 bundle／部署目标，在 `tauri dev` 中忽略。Node 24.22.2 的 macOS x64／arm64 均为 Tier 1、最低 13.5；26.13.0 的 arm64 为 Tier 1，x64 为 Tier 2，最低仍为 13.5。**推论：开发模式运行成功不能证明最低系统上的已签名安装包可运行；也不能把降低 Tauri 字段视为降低 Node 的支持门槛。** [MacConfig](https://v2.tauri.app/reference/config/#macconfig)、[Node 24 平台表](https://github.com/nodejs/node/blob/v24.22.2/BUILDING.md#platform-list)、[Node 26 平台表](https://github.com/nodejs/node/blob/v26.13.0/BUILDING.md#platform-list)

## PTY、暂停与进程生命周期

以下 shell 行为均锚定 2.6.0，不能用教程中“退出时清理子进程”的概括替代这些条件：

| 行为 | 源码事实 | 产品承诺的边界 |
| --- | --- | --- |
| I/O | `spawn` 创建 stdin／stdout／stderr pipe；输出有按行及 raw 模式 | 这不是 PTY；交互终端、窗口尺寸和终端信号需另行支持 |
| JavaScript `spawn` | `commands.rs` 把 child 放入插件 children 集合；`RunEvent::Exit` 对集合中的 child 调用 `kill` | 这是正常应用退出路径，不是宿主崩溃／强杀后清理保证；关闭一个窗口也不等同 `Exit` |
| Rust 直接 `spawn` | `Shell::sidecar` 返回 `Command`；直接 `spawn` 不经过上述 JavaScript children 注册路径；`kill_on_drop` 默认 false | 生命周期归持有 child 的宿主代码管理；不能假定插件会统一兜底 |
| 进程组 | `set_process_group(true)`／JS `processGroup` 为显式选项；默认 false。POSIX 建新进程组，kill 调用 `killpg(..., SIGKILL)`；Windows 使用 job object | 默认 kill 不能被表述为清理所有后代；启用后也只覆盖组／job 的实际成员 |
| 停止 | `CommandChild::kill` 发终止信号并等待；该实现没有跨平台 pause/resume API | 强杀不等于 graceful cancel，也不保证工具已保存、外部请求撤销或事务回滚 |

来源：[进程实现](https://github.com/tauri-apps/plugins-workspace/blob/128190689dbe59b59d344e01bf07b00862aa3791/plugins/shell/src/process/mod.rs)、[JS 注册及移除](https://github.com/tauri-apps/plugins-workspace/blob/128190689dbe59b59d344e01bf07b00862aa3791/plugins/shell/src/commands.rs#L244)、[Rust 入口和 Exit 回调](https://github.com/tauri-apps/plugins-workspace/blob/128190689dbe59b59d344e01bf07b00862aa3791/plugins/shell/src/lib.rs)。

**官方说明：** Tokio 1.54.1 的 `Child` 默认在 handle 被 drop 后继续运行，`kill_on_drop` 可改变该行为。因此取消 async task 不能自动解释为取消 OS 工作。[Tokio Child](https://docs.rs/tokio/1.54.1/tokio/process/struct.Child.html)

**推论：** POSIX 进程组不等于永不逃离的进程树；符合条件的后代可用 `setsid` 建立新 session／进程组。Windows job 的成员／breakaway 规则又不同。不能把一种平台的“停止全部”直接平移至另一种平台。[Apple `setsid`](https://developer.apple.com/library/archive/documentation/System/Conceptual/ManPages_iPhoneOS/man2/setsid.2.html)、[Microsoft Job Objects](https://learn.microsoft.com/en-us/windows/win32/procthread/job-objects)

**官方说明／待验证：** node-pty 提供 PTY 和 flow control，但明确其进程与父进程同权限。XON／XOFF 的流控描述不能充当任意计算、后台网络和后代进程都暂停的保证。本项目须先定义“暂停”是停止发起下一步、暂停终端输出、冻结进程，还是可持久恢复的会话；本次不承诺统一实现。[node-pty README](https://github.com/microsoft/node-pty/blob/3d2987da008509ead5a89dcf7285ac469afe0d28/README.md#security)

## OS 隔离的可用机制与限制

| 机制 | 官方事实 | 推论／未知 |
| --- | --- | --- |
| App Sandbox | 以 entitlements 限制文件、网络和硬件；Mac App Store 分发必须启用。[Apple 文档](https://developer.apple.com/documentation/security/app-sandbox) | 可作为 OS 访问边界，但“只访问当前工作区／限定网络目标”须单独核实，不能从启用开关推导 |
| 子进程继承 | sandboxed app 通过 `Process` 或 fork/exec 启动 helper 时，helper 继承同一 sandbox；要不同能力，Apple 列出 XPC service、login item、helper app 等方式。[Apple 诊断指南](https://developer.apple.com/documentation/security/discovering-and-diagnosing-app-sandbox-violations) | 单纯 sidecar 拆进程不自动获得更小权限，也不是 XPC 权限分离的替代品 |
| 用户选中文件与 bookmarks | 文件选择可扩大 sandbox 对所选 URL 的访问；持久访问有 security-scoped bookmark 机制。Apple 明确 user-selected file 权限不允许运行 bundle／container／app group 之外位置的程序。[Apple 文件访问](https://developer.apple.com/documentation/security/accessing-files-from-the-macos-app-sandbox) | 选择仓库目录并不证明可执行该目录下任意构建工具；需以实际工作流验证，不能把 read/write 与 execute 混同 |
| Helper 签名／继承 | Apple 有嵌入 helper 的专门流程；适用于 App Store，也说明可用于 Developer ID 分发。[Helper 指南](https://developer.apple.com/documentation/xcode/embedding-a-helper-tool-in-a-sandboxed-app) | 主宿主、Node 和其他 helper 的 entitlements／签名需要分别审查；具体方案尚未选定 |
| `sandbox-exec` | 本机 Apple 手册 `/usr/share/man/man1/sandbox-exec.1`（手册日期 2017-03-09；读取环境 macOS 27.2 build 26B123）明确标为 deprecated，并建议 App Sandbox | 只读手册，未执行 sandbox。没有从本次官方证据得到未来存续、完整 profile 语言兼容性或替代方案的保证；不宜写成长期稳定产品保证 |
| Virtualization | Apple 框架可管理 VM，并提供 guest 的网络、磁盘、socket 等设备接口。[官方框架文档](https://developer.apple.com/documentation/virtualization) | 是可进一步调查的隔离方向，不等于本机 macOS 工具链行为不变；guest OS、共享目录、网络、最低系统及资源成本未作选型 |
| Node Permission Model | Node 24.22.2 明确其面向可信代码的误用防护，不提供恶意代码存在时的安全保证。[固定版本权限文档](https://github.com/nodejs/node/blob/v24.22.2/doc/api/permissions.md) | 不能将 `--permission` 当作不可信仓库／扩展的 OS 沙箱替代物 |

**待验证：** App Sandbox 下真实 git／shell／编译器／包管理器、工作区外工具、网络与用户文件访问是否满足产品需求；动态授权如何传递给 helper。文档描述的机制不构成本项目的完整 sandbox 验收。

## 凭证保存与宿主边界

**官方说明：** Apple Keychain 支持按应用身份／access group 或 macOS ACL 控制条目访问；其控制对象是取得 Keychain 条目的主体。不同 Keychain 类型和配置的访问机制不能混写为一个固定规则。[Keychain access groups](https://developer.apple.com/documentation/security/sharing-access-to-keychain-items-among-a-collection-of-apps)、[macOS ACL](https://developer.apple.com/documentation/security/access-control-lists)

**源码事实：** shell 2.6.0 构造的是普通进程环境；可显式 `env_clear`，默认追加变量不是清空父环境。[shell Command](https://github.com/tauri-apps/plugins-workspace/blob/128190689dbe59b59d344e01bf07b00862aa3791/plugins/shell/src/process/mod.rs#L260)、[JS options](https://github.com/tauri-apps/plugins-workspace/blob/128190689dbe59b59d344e01bf07b00862aa3791/plugins/shell/src/commands.rs#L79)

**推论：** 将密钥存入 Keychain 仅解决保存和取出的一部分问题。宿主若再把明文经 IPC、环境变量或配置文件交给 Agent，接收进程就进入了该密钥的信任范围。宿主代理网络请求与 Agent 自行持密钥请求，会产生不同的边界；本票不选其中一种。不能仅声称“使用 Keychain”就保证 WebView、Agent、工具后代、日志和 SQLite memory 无法取得秘密。

**待验证：** release 签名身份下的读取／拒绝／用户提示、升级后身份与 access group 行为、环境继承、崩溃及日志脱敏。本次未访问任何证书、Keychain 条目或模型凭证。

## 签名、公证与更新

- **官方说明：** 外部分发要在默认 Gatekeeper 设置下正常通过，涉及 Developer ID 签名及公证；ad-hoc 签名仍可能要求用户在系统设置中放行，不能等同于该分发体验。App Store 与外部分发是不同路径。[Apple 签名流程](https://support.apple.com/en-ie/guide/security-pdf/sec3ad8e6e53/web)、[Tauri macOS signing](https://v2.tauri.app/distribute/sign/macos/)
- **官方说明：** 公证要求对应用及命令行目标启用 Hardened Runtime 等条件。JIT、动态代码／原生库应检查实际所需 exceptions；Apple 的 `allow-jit` 说明是条件性能力，不是所有运行时一律添加相同 entitlement 的依据。[Apple 公证](https://developer.apple.com/documentation/security/notarizing-macos-software-before-distribution)、[JIT entitlement](https://developer.apple.com/documentation/bundleresources/entitlements/com.apple.security.cs.allow-jit)
- **源码事实：** CLI 2.12.4 将 external binaries 列为签名目标，先签内部代码再签 app；签名循环从同一个 macOS entitlements 配置取值。**推论：** 如果主 app 与 helper 要不同 entitlements，不能假定一个全局配置已完成区分，应核查具体签名定制和最终签名内容。[bundle app.rs](https://github.com/tauri-apps/tauri/blob/993038c49185307dfc895ab7657d77ca0d5ed7c7/crates/tauri-bundler/src/bundle/macos/app.rs#L99)、[sign.rs](https://github.com/tauri-apps/tauri/blob/993038c49185307dfc895ab7657d77ca0d5ed7c7/crates/tauri-bundler/src/bundle/macos/sign.rs#L46)
- **官方说明：** Tauri updater 的产物签名验证不可关闭；公钥嵌入应用，私钥用于发布更新。macOS 更新产物为 app 的 `.tar.gz` 及签名。**推论：** 这份更新签名与 Apple 代码签名／公证是两套责任，不能互代。[Updater](https://v2.tauri.app/plugin/updater/)
- **待验证：** 更新时正在运行的 Agent／工具如何收尾、旧 sidecar 与新宿主兼容性、SQLite schema 升级、失败恢复与重新启动。Updater 文档没有为本项目这些状态给出保证；本票没有选更新渠道或发布服务。

## 未来 Windows／Linux 的平台适配讨论边界

以下是由上述差异导出的**接口职责建议**，不是实现设计或已决定的模块划分：

| 需要保留差异的职责 | macOS 事实牵引 | 将来不能直接复用的假设 |
| --- | --- | --- |
| 运行时与工具定位 | bundle 资源、目标架构、GUI PATH | 可执行文件路径／扩展名、用户工具安装方式 |
| 进程监督／PTY | POSIX group、pipe／PTY、退出等待 | Windows job／ConPTY 的终止和交互语义 |
| 隔离与文件授权 | App Sandbox、bookmarks、helper 边界 | 将 capability 配置视为各 OS 同等强度沙箱 |
| 凭证访问 | Keychain 身份／ACL／access group | 将明文交给 Agent 后仍只由宿主掌握 |
| 安装和更新 | app／DMG、Apple 签名、公证 | installer 格式、更新时进程锁定、签名体系 |

平台差异依据：[shell 平台实现](https://github.com/tauri-apps/plugins-workspace/blob/128190689dbe59b59d344e01bf07b00862aa3791/plugins/shell/src/process/mod.rs)、[Tauri 分发格式](https://v2.tauri.app/distribute/)、[Microsoft Job Objects](https://learn.microsoft.com/en-us/windows/win32/procthread/job-objects)。跨平台业务协议是否一致与 OS 权限／生命周期是否一致，应分别讨论。

## 留给决策地图的事项与验证入口

1. **执行信任目标：** 允许哪些外部工具／项目代码；希望阻止什么副作用；失败时如何解释。先明确目标，才能判断 App Sandbox、独立 helper 或 VM 是否值得继续调查。
2. **运行时与系统支持：** 携带运行时或依赖本机安装；arm64-only／双架构／universal；最低 macOS。需要用选定 Agent 依赖组合验证启动、动态资源及原生 addon。
3. **暂停／取消／退出语义：** 对排队动作、活动模型请求、shell、PTY、进程组和宿主退出分别描述。后续实测至少覆盖普通退出、宿主强杀、工具派生后代及脱离组、stdin/pipe 保持打开、长输出和拒绝取消。
4. **凭证流向：** 谁取出密钥、谁持明文、谁发模型请求，哪些信息进入日志和 memory。Keychain 只完成其中一段。
5. **分发与升级：** 本机开发运行、手动安装包和默认 Gatekeeper 下安装分别验收；最后再验证签名／公证／更新与 Agent 及 SQLite 状态收尾。

本次只做官方文档、发布记录、固定源码及系统手册的只读核查；未安装依赖，未构建、运行 Agent、调用模型、签名、公证或测试沙箱。项目当前没有可引用的 `GLOSSARY.md`／ADR；研究未创建领域定义或架构决策。
