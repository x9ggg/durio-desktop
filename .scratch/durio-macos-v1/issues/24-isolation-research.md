# 哪些 macOS 执行隔离机制能落实已选安全边界？

ID: 24
Type: research
Status: resolved
Assignee: none
Blocked by: 08
Parent: 01
GitHub: https://github.com/nineofoursyrup/durio-desktop/issues/24
GitHub last known: unknown; creation-receipt-only
Sync: pending
Updated: 2026-10-31

地图：[durio macOS 初版：产品与架构规格决策地图](../map.md)。导入依据与状态含义见 [来源说明](../IMPORT.md)；同步动作见 [同步清单](../SYNC.md)。

前置：[权限、隔离和敏感信息保护的可执行边界如何定义？](08-security-boundaries.md)。

## Question

哪些 macOS 执行隔离机制能够落实 [权限、隔离和敏感信息保护的可执行边界如何定义？](08-security-boundaries.md) 已选定的策略？按官方文档和固定版本源码比较候选，明确能证明什么、尚待原型证明什么，不代替用户选择方案。

输入包括：macOS 项目行为与受控工具链；脚本直接读写真实 Workspace 及已登记 Git 元数据（包括适用的共享 Git 数据）；公网默认开放，本机／内网／链路本地和控制服务按用途或禁区规则限制；宿主凭证与控制记录不向普通项目代码开放；后代进程、两种 Tool Execution 模式和权限撤销均须受同一边界约束。可写资源可能删改、可读数据可能向获准公网外发已被接受，不研究无法兑现的任意破坏／外发语义识别。

至少核对 App Sandbox／独立执行服务、现存但弃用的 sandbox-exec 路径、本机 macOS VM 及其他有官方依据的候选；候选不是承诺采用。区分 OS 可强制保证、应用协议约束、可信组件责任和仅用于提示的检查。不要把 Tauri IPC、Node Permission Model、命令名单、sidecar、PTY 或普通 Git Worktree 单独当成恶意项目隔离证明。

输出固定观察日期、系统／架构／工具版本边界，比较真实目录与 Git 共享数据、symlink／hardlink／路径替换、继承资源、环境与凭证、实际网络目标及重定向／解析变化、DNS／开发预览例外、子进程树／后台进程、撤销与崩溃、原生 Provider 工具适配。重点覆盖脚本改写 Git 配置／hooks／filters／credential helper 后，宿主或 Provider 后续 Git 操作不能将其带入可信宿主权限执行的场景。检查签名／entitlement／分发、工具链兼容和最低系统方面的约束；无法从资料证明的地方明确标为未知。

给出最小且有判别力的后续原型验收计划及待 HITL 裁决的取舍。本票只做研究，不运行隔离实验、不安装或签名软件、不读取真实凭证、不更改安全配置。研究结论不能写成产品已通过隔离验收。

资产保留在隔离的本地 `research/*` 工作树，注明未提交／未推送。按 `research` skill 记录来源，resolution comment 链接本地报告。方案选择由后续独立 HITL 票承接；部署票消费选定方案的约束。

相关上下文：

- 方案选择：[macOS 初版采用哪条执行隔离路线及支持矩阵？](25-isolation-route.md)
- 地图：[durio macOS 初版：产品与架构规格决策地图](../map.md)
- [Tauri 2 的 macOS 宿主、权限隔离与分发有哪些真实约束？](06-desktop-host.md)
- [可切换 Agent Provider、统一 Gateway 与事件协议如何划界？](07-agent-gateway.md)
- [macOS 初版的进程部署、安装更新与平台适配契约如何确定？](21-macos-deployment.md)

## Answer

本地研究已完成；以下结论尚未发布至 GitHub，远端关闭仍待同步。

研究日期：2026-10-31（Asia/Shanghai）。用户明确授权在 GitHub 暂不可访问时先开展本地研究，并保留报告和待同步内容；未授权提交或推送。本文为待发布的研究结论，发布前须回读远端状态、并发认领及已有评论，避免重复或覆盖。

本票完成的是第一方资料与固定版本源码研究，不选择最终隔离路线，也不宣称产品已通过安全验收。权限目标沿用 [权限、隔离和敏感信息保护的可执行边界如何定义？](08-security-boundaries.md#answer) 的已确认决议。

### 结论

- 不能从 App Sandbox entitlement、sidecar、PTY、Node 权限开关或现成 Provider 的单个 sandbox 配置推导出完整安全契约。文件、网络、宿主秘密与控制资源、后代进程及授权撤销需要分别举证。
- App Sandbox 的文件执行与网络客户端权限有具体边界；`sandbox-exec` 的现存接口和弃用／不受支持状态需要同时考虑，不能仅因命令存在就认定长期可依赖，也不能因弃用就断言当前已不存在。
- macOS VM 的共享目录可作为真实 Workspace 直写的候选通路，但路径映射、外部 Git 元数据和已有访问的撤销仍需验证。NAT、bridged 或 vmnet 接口隔离不能自动满足公网开放而本机／内网受限；受控出口或过滤组件引入自己的可信责任、部署限制和故障路径。
- 获准直接改写的 Git 元数据可以影响宿主后续操作。只读查询也可能通过 fsmonitor／textconv 执行项目程序，其他 Git 操作还涉及 hooks、filters 和 credential helpers；`safe.directory` 不是恶意项目隔离证明。
- Provider 准入必须覆盖全部实际执行入口及凭证流向。执行回调、工具 wrapper 或审批事件只是接缝；同进程项目代码、旁路 shell／process API、继承环境及桥接失败后的本机回退均需单独排除或验证。
- 本次没有证据证明某个单一现成候选已完整满足全部约定。报告给出候选对比、版本边界、未知项和最小原型验收计划，作为 [macOS 初版采用哪条执行隔离路线及支持矩阵？](25-isolation-route.md) 的输入。必要实验未完成前，不应将后续选择票关闭为“已选定可实施路线”。

### 研究资产与状态

报告：`docs/research/macos-execution-isolation.md`。

本地 context pointer（未公开发布）：

- 工作树：`/Users/nineofour/.codex/worktrees/durio-wayfinder-macos-isolation/Durio-desktop`
- 分支：`research/macos-execution-isolation`
- 基线：`222988821f528e16f0f45597c21d7acd217f7c12`
- 报告未提交、未推送；本地交付与同步记录位于 `/Users/nineofour/.codex/task-evidence/durio-desktop-security-20261031/`。

报告中的官方来源链接、固定源码版本、事实／推论／未知项及原型计划是详细研究依据。GitHub 关闭本票仅表示资料研究已完成；实际机制选择、原型和产品准入验收继续由下游决策承接。

本次未实现产品、运行隔离实验或 VM、安装软件、签名、公证、读取真实凭证、改变系统安全配置或调用真实模型。主工作树现有修改保持原样。

## Comments

- 2026-10-31：按用户要求迁移至本地 Markdown 跟踪。原始问题、已发布决议与未同步变更分别保留；本次迁移没有新增产品决策。

- 研究资产：[完整报告](../../../docs/research/macos-execution-isolation.md)；未提交、未推送。报告 SHA-256：`6f07dea414899377d7521adc5a7c57cf2b58d4fba7ec1c6001d8c87efec9c90d`。
- 2026-11-01：研究报告已复制到主工作树 `docs/research/`（[票 40](40-scope-and-acceptance-consolidation.md#answer) Q19），上文指向 `~/.codex/worktrees` 的工作树路径仅为历史来源；链接已改指主工作树。
