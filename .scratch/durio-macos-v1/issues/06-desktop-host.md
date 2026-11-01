# Tauri 2 的 macOS 宿主、权限隔离与分发有哪些真实约束？

ID: 06
Type: research
Status: resolved
Assignee: none
Blocked by: none
Parent: 01
GitHub: https://github.com/nineofoursyrup/durio-desktop/issues/6
GitHub last known: closed
Sync: baseline
Updated: 2026-10-31

地图：[durio macOS 初版：产品与架构规格决策地图](../map.md)。导入依据与状态含义见 [来源说明](../IMPORT.md)；同步动作见 [同步清单](../SYNC.md)。

## Question

以官方文档／源码核查 Tauri 2 + Rust/Tokio + React/TypeScript 加本地 TypeScript Agent 进程的事实边界：sidecar 启动／通信／退出／打包、Apple Silicon／Intel、macOS 最低版本、签名／公证／更新，以及将来 Windows/Linux 的平台适配位置。

重点区分 Tauri WebView 的 IPC capabilities／permissions 与 Agent 执行 shell、读取文件和网络时的操作系统隔离。Tauri capability 是否足以限制子进程？隔离不可信代码还有哪些官方机制或限制？调查 PTY／进程树控制、密钥保存的宿主边界，标出缺乏官方保证的部分。

本票只调查能力与约束，不决定默认权限或安装要求；不运行构建、不签名、不访问证书／凭证、不安装工具。研究产物保留在本地 research/desktop-host 分支；未经授权不提交或推送，resolution comment 附来源及 context pointer。

相关上下文：

- 地图：[durio macOS 初版：产品与架构规格决策地图](../map.md)

## Answer

原决议：[GitHub 评论](https://github.com/nineofoursyrup/durio-desktop/issues/6#issuecomment-6531503845)。此前已发布并读回；当前远端未重新核验。

已完成「Tauri 2 的 macOS 宿主、权限隔离与分发有哪些真实约束？」研究。固定核查 Tauri CLI/bundler `2.12.4`、shell 插件 `2.6.0`，并以 Node `24.22.2`／`26.13.0` 说明运行时约束；这些是事实基线，未选定产品版本或分发方案。

- Tauri capabilities 约束 WebView → 宿主 IPC；Rust core／插件不受这套前端权限系统约束。允许启动 Agent／shell 后，其 OS 行为不会自动受 IPC scope 限制。[官方安全模型](https://v2.tauri.app/security/)、[Runtime Authority](https://v2.tauri.app/security/runtime-authority/)
- shell `2.6.0` 支持显式进程组和 `kill_on_drop`，但默认关闭；Rust 直接 spawn 与 JavaScript API 的退出清理路径不同。关闭窗口、取消 future 或普通 child kill，不能直接解释为全部后代进程已终止。[固定版本进程实现](https://github.com/tauri-apps/plugins-workspace/blob/128190689dbe59b59d344e01bf07b00862aa3791/plugins/shell/src/process/mod.rs)、[注册与退出路径](https://github.com/tauri-apps/plugins-workspace/blob/128190689dbe59b59d344e01bf07b00862aa3791/plugins/shell/src/lib.rs)
- 最低 macOS 必须满足完整依赖链。所核查的 Node 版本要求 macOS ≥13.5；Node `24.22.2` SEA 的 macOS x64 当前不支持，不能由普通 Node 二进制支持 Intel 推导 SEA 也支持。[平台表](https://github.com/nodejs/node/blob/v24.22.2/BUILDING.md#platform-list)、[SEA 平台支持](https://github.com/nodejs/node/blob/v24.22.2/doc/api/single-executable-applications.md#platform-support)
- App Sandbox、helper 继承、密钥保存、Apple 签名／公证及 Tauri 更新签名须分别定义。用户文件读写授权不自动允许执行工作区程序；拥有 Keychain 存储也不等于所有接收密钥的进程均被隔离。[Apple 文件访问](https://developer.apple.com/documentation/security/accessing-files-from-the-macos-app-sandbox)、[Updater](https://v2.tauri.app/plugin/updater/)

后续由 [权限、隔离与敏感信息边界](08-security-boundaries.md)、[会话、任务与终端生命周期](10-execution-lifecycle.md)、[macOS 进程部署、安装更新与平台适配](21-macos-deployment.md)裁定产品政策。PTY／暂停、真实工具链沙箱兼容性、恶意后代进程清理、签名及更新收尾均为待验证事项。

Context pointer：branch `research/desktop-host`；base `222988821f528e16f0f45597c21d7acd217f7c12`；file `docs/research/desktop-host.md`；本地隔离工作树 `durio-wayfinder-desktop-host/Durio-desktop`。报告现已复制到主工作树 [`docs/research/desktop-host.md`](../../../docs/research/desktop-host.md)（票 40 Q19）。

已完成文档／源码引用与改动范围检查；未安装依赖、构建、签名、公证、访问凭证、运行 Agent 或调用模型。本研究不替代 macOS 安装与运行验收。

## Comments

- 2026-10-31：按用户要求迁移至本地 Markdown 跟踪。原始问题、已发布决议与未同步变更分别保留；本次迁移没有新增产品决策。
