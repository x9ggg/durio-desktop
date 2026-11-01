# LangGraph.js 的编排、持久化与恢复能保证什么？

ID: 05
Type: research
Status: resolved
Assignee: none
Blocked by: none
Parent: 01
GitHub: https://github.com/nineofoursyrup/durio-desktop/issues/5
GitHub last known: closed
Sync: baseline
Updated: 2026-10-31

地图：[durio macOS 初版：产品与架构规格决策地图](../map.md)。导入依据与状态含义见 [来源说明](../IMPORT.md)；同步动作见 [同步清单](../SYNC.md)。

## Question

当前 LangGraph.js 在独立 Agent Provider 适配场景下具备哪些官方能力与限制？基于 JavaScript／TypeScript 版本文档和源码（不能拿 Python 支持直接代替），调查 State／thread／checkpoint、流式事件、interrupt／resume、失败重试、持久化、SQLite、本地运行、并行子图、多 Agent 消息和可观察性。

区分工作流状态 Checkpoint 与代码／Git Checkpoint；区分图恢复与外部命令／文件编辑副作用的恢复。检查重放是否可能再次执行副作用、哪些幂等保证必须由宿主提供、进程崩溃／取消时有哪些未确定状态。说明 LangSmith 等托管服务是否必需，离线／本地可行性的证据是什么。

给出 Pi、Codex 与 LangGraph 可替换边界需要面对的事实，不在研究票中决定它们必须如何组合。仅读取官方来源，不运行真实模型、不安装依赖。研究产物保留在本地 research/langgraph-runtime 分支；未经授权不提交或推送，resolution comment 附来源及 context pointer。

相关上下文：

- 地图：[durio macOS 初版：产品与架构规格决策地图](../map.md)

## Answer

原决议：[GitHub 评论](https://github.com/nineofoursyrup/durio-desktop/issues/5#issuecomment-6531453184)。此前已发布并读回；当前远端未重新核验。

已完成「LangGraph.js 的编排、持久化与恢复能保证什么？」的官方 JS/TS 文档与发行源码研究。核查版本为 `@langchain/langgraph 1.5.3`、checkpoint `1.2.1`、SQLite saver `1.1.0`；这是事实基线，不是产品依赖选型决定。

- LangGraph 可在本机编排、保存图状态并恢复；已保存的 task 结果可复用，但未可靠记录结果的外部副作用仍可能重跑。`interrupt` 恢复会重进节点开头；取消信号也不保证外部进程停止。[Interrupts](https://docs.langchain.com/oss/javascript/langgraph/interrupts)、[Functional API](https://docs.langchain.com/oss/javascript/langgraph/functional-api)、[Fault tolerance](https://docs.langchain.com/oss/javascript/langgraph/fault-tolerance)
- 工作流 checkpoint 不等于 Git／文件／进程快照，SQLite saver 也不等于项目长期记忆或完整 trace。本地函数图与 SQLite checkpoint 不以 LangSmith 云为前提；远程模型节点仍可能需要联网。[Overview](https://docs.langchain.com/oss/javascript/langgraph/overview)、[SQLite 发行源码](https://github.com/langchain-ai/langgraphjs/blob/4510774dd362264f44efd34b29b4f5648eeb4c4c/libs/checkpoint-sqlite/src/index.ts)
- 已确认一项文档与发行实现差异：当前 Checkpointers 页对 `sync` 的描述与 1.5.3 的 scheduler 不一致；发行 tag 和 npm tarball 均在完整 superstep 边界等待已跟踪的 checkpoint promises。该观察不代表外部效果与数据库原子提交，或断电零损失。[当前文档](https://docs.langchain.com/oss/javascript/langgraph/checkpointers#durability-modes)、[锁版本实现](https://github.com/langchain-ai/langgraphjs/blob/b09eb0662358457955131fe0bfec1d7c11e7d7c5/libs/langgraph-core/src/pregel/loop.ts#L1283-L1289)

后续由 [Agent Provider、Gateway 与事件协议](07-agent-gateway.md)、[会话、任务与终端生命周期](10-execution-lifecycle.md)、[完整请求与 Token／成本契约](11-trace-and-usage.md)、[本地持久化责任](19-storage.md)裁定产品契约。未在本研究中选择 Pi/Codex/LangGraph 组合。

完整研究资产的 context pointer：branch `research/langgraph-runtime`；base `222988821f528e16f0f45597c21d7acd217f7c12`；file `docs/research/langgraph-runtime.md`；位于本地隔离工作树 `durio-wayfinder-langgraph-runtime/Durio-desktop`，报告现已复制到主工作树 [`docs/research/langgraph-runtime.md`](../../../docs/research/langgraph-runtime.md)（票 40 Q19）。

已检查来源引用、文件结构及改动范围。未安装依赖、运行模型、执行崩溃或硬件实测；这些限制与后续验收候选均已记录在研究文件。

## Comments

- 2026-10-31：按用户要求迁移至本地 Markdown 跟踪。原始问题、已发布决议与未同步变更分别保留；本次迁移没有新增产品决策。
