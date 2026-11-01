# Pi SDK、Pi RPC 与 Codex App Server 实际暴露哪些执行和观测能力？

ID: 04
Type: research
Status: resolved
Assignee: none
Blocked by: none
Parent: 01
GitHub: https://github.com/nineofoursyrup/durio-desktop/issues/4
GitHub last known: closed
Sync: baseline
Updated: 2026-10-31

地图：[durio macOS 初版：产品与架构规格决策地图](../map.md)。导入依据与状态含义见 [来源说明](../IMPORT.md)；同步动作见 [同步清单](../SYNC.md)。

## Question

根据当前官方文档与源码，Pi SDK、Pi RPC 和 Codex App Server 各自能提供哪些能力，哪些需要 durio 补足，哪些无法保证？给出带日期／版本或 commit 的能力矩阵，不替用户裁定产品降级。

调查：会话／分支、流式事件、Tool Calling 与工具替换／拦截、权限握手、暂停／取消／恢复、上下文压缩、多模型与推理参数、错误／重试、原始 Prompt／请求参数／最终出站请求／回复／用量／费用的可见层级，以及父子 Agent 关联。区分官方支持、源码观察、推论、待验证；未知不能当成已实现。

尤其回答：适配层是否能完整观察每个实际模型调用？仅有聚合 tokens 或 UI 事件时，不能声称获得全部原始请求。模型服务商与 Agent Provider 也不能混为一谈。

首要来源：[Pi Quickstart](https://pi.dev/docs/latest/quickstart)、[Pi 源码](https://github.com/earendil-works/pi)、Codex 官方 App Server 文档／源码。仅读取，不运行付费模型请求、不读取凭证。研究产物保留在本地 research/provider-capabilities 分支；未经授权不提交或推送。结论与来源写入 resolution comment，完整研究文件用 context pointer 定位。

相关上下文：

- 地图：[durio macOS 初版：产品与架构规格决策地图](../map.md)

## Answer

原决议：[GitHub 评论](https://github.com/nineofoursyrup/durio-desktop/issues/4#issuecomment-6531501481)。此前已发布并读回；当前远端未重新核验。

已完成「Pi SDK、Pi RPC 与 Codex App Server 实际暴露哪些执行和观测能力？」的官方文档与固定版本源码研究。事实基线是 Pi `v1.4.0`（`4a080252f06caf63a525d7873c5d94d3c23887e0`）和 Codex `rust-v0.166.0`（`6ff1e1ca3b30fc8b914720681fcf5fe62e95f856`），不是产品依赖选型决定。

- 默认 Pi SDK／Pi RPC 会话事件及 Codex 公开 App Server 事件，都不足以保证完整记录每次实际模型调用。Pi SDK 的 transcript、payload、provider stream hooks 提供较深的采集入口，但摘要、内部重试、辅助调用和传输转换需要另外覆盖；Pi RPC 不默认输出这些 hooks。[Pi SDK](https://github.com/earendil-works/pi/blob/4a080252f06caf63a525d7873c5d94d3c23887e0/packages/coding-agent/docs/sdk.md)、[扩展契约](https://github.com/earendil-works/pi/blob/4a080252f06caf63a525d7873c5d94d3c23887e0/packages/coding-agent/docs/extensions.md)、[压缩调用路径](https://github.com/earendil-works/pi/blob/4a080252f06caf63a525d7873c5d94d3c23887e0/packages/coding-agent/src/core/compaction/compaction.ts#L619-L752)
- Codex 不能简单概括为“只能得到聚合 tokens”：该版本有 internal raw notifications 和可选的本地 rollout trace。不过，内部通知被排除在公开 JSON schema 外；trace 明确为 best-effort，部分 WebSocket 情况保存逻辑请求，回复保存完成的 output items，不能等同于稳定公共契约或完整 wire 记录。[Codex trace](https://github.com/openai/codex/blob/6ff1e1ca3b30fc8b914720681fcf5fe62e95f856/codex-rs/rollout-trace/README.md)、[内部通知排除](https://github.com/openai/codex/blob/6ff1e1ca3b30fc8b914720681fcf5fe62e95f856/codex-rs/app-server-protocol/src/export.rs#L74-L78)
- 取消当前工作、恢复历史后继续、任意执行点的无损暂停恢复是不同能力。Pi Durable 是单独的实验 harness，不能把其持久化语义套到普通 SDK／RPC。[Pi RPC](https://github.com/earendil-works/pi/blob/4a080252f06caf63a525d7873c5d94d3c23887e0/packages/coding-agent/docs/rpc-commands.md)、[Pi Durable](https://github.com/earendil-works/pi/blob/4a080252f06caf63a525d7873c5d94d3c23887e0/packages/durable/README.md)

完整能力矩阵、观测层级、费用／用量缺失和待实测路径保存在研究资产。后续由 [Agent Provider、Gateway 与事件协议](07-agent-gateway.md)、[完整请求与 Token／成本契约](11-trace-and-usage.md)、[会话、任务与终端生命周期](10-execution-lifecycle.md)裁定产品保证。本票没有替用户选择架构或降低完整记录要求。

Context pointer：branch `research/provider-capabilities`；base `222988821f528e16f0f45597c21d7acd217f7c12`；file `docs/research/provider-capabilities.md`；本地隔离工作树 `durio-wayfinder-provider-capabilities/Durio-desktop`。报告现已复制到主工作树 [`docs/research/provider-capabilities.md`](../../../docs/research/provider-capabilities.md)（票 40 Q19）。

已核查引用、关键来源地址和改动范围；未安装依赖、读取凭证、调用模型或执行协议集成测试。研究事实不等于产品能力已经验收。

## Comments

- 2026-10-31：按用户要求迁移至本地 Markdown 跟踪。原始问题、已发布决议与未同步变更分别保留；本次迁移没有新增产品决策。
