# durio macOS 初版本地进度跟踪

更新时间：2026-11-03。GitHub 尚未同步；本地编号不预占远端编号。

## 当前状态

| 项目         | 当前事实与入口                                                                                                                                                                                                                    |
| ------------ | --------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| 产品阶段     | P0 子票 43–46 已本地接受关闭；[父规格 42](issues/42-p0-skeleton.md)保持开放                                                                                                                                                       |
| 当前提交任务 | [P1 创建并运行（47）](issues/47-p1-create-and-run.md)实施父规格本地提交；实现子票由下一独立提交保存，当前不开始实现                                                                                                               |
| 规范与范围   | [票 40 现行收口](issues/40-scope-and-acceptance-consolidation.md#answer) → [P1 规格 47](issues/47-p1-create-and-run.md)；基线 ea2f5b47，沿用既有 18 行验收                                                                        |
| 环境工具     | 测试／变异证据、真实入口并发夹具、Markdown 检查和本地 hook、有界聊天回读已完成；[本地提交说明](../retro-2026-11-03/local-commit.md)                                                                                               |
| 检查与复核   | [维护记录](../retro-2026-11-03/README.md)保存 RED、GREEN、两路复核与适用限制；[测试约定](../../docs/agents/testing.md)给出日常入口                                                                                                |
| 负责人       | 无认领中的产品实现票                                                                                                                                                                                                              |
| 授权与下一步 | 本轮允许按任务本地提交；随后保存已确认的 29 张 P1 子票，不推送、不写 GitHub，当前会话不开始实现                                                                                                                                   |
| 原始证据     | [票 43](issues/43-desktop-gateway-connection.md)、[44 收尾](issues/44-pi-reply-and-trace.md)、[45 收尾](issues/45-host-shell-tool-roundtrip.md)、[46 收尾](issues/46-opendesign-p0-acceptance.md)；完整历史保留在责任票和交付目录 |
| 同步         | [SYNC](SYNC.md)；本地完成不代表远端发布                                                                                                                                                                                           |

40 张决策子票中 39 张已解决或关闭；[票 41](issues/41-git-operations-surface.md)属于 P2，待用户显式启动。

## P0 实现子票

父规格：[42：P0 骨架](issues/42-p0-skeleton.md)。用户于 2026-11-01 确认以下四个纵向切片；一票一文件，完成前置后再开始下一票。`ready-for-agent` 表示规格就绪，有未完成前置的票仍不可开始。

| 实现票                                                                          | Blocked by   | 当前进度                                                                                                                         | GitHub 同步                                                           |
| ------------------------------------------------------------------------------- | ------------ | -------------------------------------------------------------------------------------------------------------------------------- | --------------------------------------------------------------------- |
| [43：桌面启动与 Gateway 连接](issues/43-desktop-gateway-connection.md)          | none         | closed；用户接受本票限定 CRAP 缺口，指标仍未达标；实现已本地提交 `19266db1`                                                      | 待创建、发布接受记录并关闭，父票 42                                   |
| [44：发送一句话，收到 Pi 回复并查看 Trace](issues/44-pi-reply-and-trace.md)     | 43（已完成） | closed／completed；接受候选 `27e4a327`，独立双轴复审无剩余阻塞；历史 TDD 偏差及已披露限制保留                                    | 待创建、发布实施／修复／最终复审／Closeout record 并关闭，父票 42     |
| [45：Pi 执行宿主命令并根据结果继续回复](issues/45-host-shell-tool-roundtrip.md) | 44（已完成） | closed／completed；接受候选 `a63a33a3`（代码 `f96f4321`），独立双轴复审无阻塞；历史偏差、限制及可选 P3 保留                      | 待创建、发布实施／修复／最终复审／Closeout record 并关闭，父票 42     |
| [46：接通 OpenDesign，完成 P0 真实闭环](issues/46-opendesign-p0-acceptance.md)  | 45（已完成） | closed／completed；接受候选 `47b4ab38`（产品代码 `076de917`），P0 五行真实验收通过；两项非阻塞 P3 记录已修正，限制及证据缺口保留 | 待创建、发布实施／真实验收／独立复审／Closeout record 并关闭，父票 42 |

## P1 实施规格

父规格 [47：P1 创建并运行](issues/47-p1-create-and-run.md)已发布，`ready-for-agent`／`open`、无负责人，前置 46 已完成。本规格基于 `ea2f5b47`，区分 P0 已有能力与 P1 差距，沿用票 40 收口和既有 18 行验收。它不表示已开始 P1 实现或阶段验收通过。

本提交只保存 P1 父规格与实现交接入口；已确认的 29 张实现子票由随后独立提交保存。父票 47 的原正文与内容身份保持，不因本地提交自动关闭或认领。

## 全部决策票

| 决策票                                                                                                                                                                                          | 类型       | 本地进度                               | GitHub 同步                      |
| ----------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | ---------- | -------------------------------------- | -------------------------------- |
| [macOS 初版的首个可验证闭环、能力分期与完整 Core 验收如何确定？](issues/02-scope-and-stages.md)                                                                                                 | 讨论       | 已解决（2026-11-01 收口修订）          | 待追加澄清                       |
| [Project、Workspace、Session、Task、Turn、Run 与 Request 的身份和归属是什么？](issues/03-domain-identities.md)                                                                                  | 讨论       | 已解决                                 | 保留历史基线                     |
| [Pi SDK、Pi RPC 与 Codex App Server 实际暴露哪些执行和观测能力？](issues/04-provider-capabilities.md)                                                                                           | 研究       | 已解决                                 | 保留历史基线                     |
| [LangGraph.js 的编排、持久化与恢复能保证什么？](issues/05-langgraph-runtime.md)                                                                                                                 | 研究       | 已解决                                 | 保留历史基线                     |
| [Tauri 2 的 macOS 宿主、权限隔离与分发有哪些真实约束？](issues/06-desktop-host.md)                                                                                                              | 研究       | 已解决                                 | 保留历史基线                     |
| [可切换 Agent Provider、统一 Gateway 与事件协议如何划界？](issues/07-agent-gateway.md)                                                                                                          | 讨论       | 已解决（收口修订 LangGraph 角色）      | 待追加澄清                       |
| [权限、隔离和敏感信息保护的可执行边界如何定义？](issues/08-security-boundaries.md)                                                                                                              | 讨论       | 已解决（收口修订网络与别名）           | 待回读并追加澄清                 |
| [文件编辑、Inline Diff、代码检查点与回滚如何保护用户改动？](issues/09-file-git-recovery.md)                                                                                                     | 讨论       | 已解决                                 | 待发布结论／关闭                 |
| [会话、任务与终端进程的暂停、终止和崩溃恢复意味着什么？](issues/10-execution-lifecycle.md)                                                                                                      | 讨论       | 已解决                                 | 待发布结论／关闭                 |
| [完整请求可查与准确 Token／成本归属的契约是什么？](issues/11-trace-and-usage.md)                                                                                                                | 讨论       | 已解决（采集点＝中继）                 | 待发布结论／关闭                 |
| [项目 Verification 的执行对象、有效证据和完成判定是什么？](issues/12-verification.md)                                                                                                           | 讨论       | 已解决                                 | 待发布结论／关闭                 |
| [Evals 评估什么、怎样重现，并如何裁定有效结果？](issues/13-evals.md)                                                                                                                            | 讨论       | 已解决（收口：无统计门槛）             | 待发布结论／关闭                 |
| [多 Agent 的委派、隔离、结果整合与最终验收怎样成立？](issues/14-multi-agent.md)                                                                                                                 | 讨论       | 已解决（收口：LangGraph 编排层）       | 待发布结论／关闭                 |
| [模型服务配置、路由和能力差异如何对用户保持一致？](issues/15-model-services.md)                                                                                                                 | 讨论       | 已解决                                 | 待发布结论／关闭                 |
| [Skills、MCP 与自定义工具的扩展契约和信任边界是什么？](issues/16-extensions.md)                                                                                                                 | 讨论       | 已解决                                 | 待发布结论／关闭                 |
| [代码库智能的语言覆盖、索引一致性与检索质量如何验收？](issues/17-codebase-intelligence.md)                                                                                                      | 讨论       | 已解决（模块已出范围，归档）           | 待发布结论／关闭并追加出范围评论 |
| [项目长期记忆的来源、确认、冲突与失效规则是什么？](issues/18-project-memory.md)                                                                                                                 | 讨论       | 已解决                                 | 待发布结论／关闭                 |
| [本地持久化的写入责任、恢复一致性与保留边界是什么？](issues/19-storage.md)                                                                                                                      | 讨论       | 已解决                                 | 待发布结论／关闭                 |
| [durio 设计稿中的任务控制、改动接受与追踪查询能否形成一致交互？](issues/20-workbench-prototype.md)                                                                                              | 交互原型   | 已解决                                 | 待发布结论／关闭                 |
| [macOS 初版的进程部署、安装更新与平台适配契约如何确定？](issues/21-macos-deployment.md)                                                                                                         | 讨论       | 已解决（收口：只做 Tier A）            | 待发布结论／关闭                 |
| [项目打开、切换与基础编辑工作台应提供怎样的完整体验？](issues/22-project-workbench.md)                                                                                                          | 讨论       | 已解决                                 | 待发布结论／关闭                 |
| [各阶段的产品质量预算、支持矩阵与整体验收如何确定？](issues/23-quality-and-acceptance.md)                                                                                                       | 讨论       | 已解决（收口重写）                     | 待发布结论／关闭                 |
| [哪些 macOS 执行隔离机制能落实已选安全边界？](issues/24-isolation-research.md)                                                                                                                  | 研究       | 已解决                                 | 待发布结论／关闭                 |
| [macOS 初版采用哪条执行隔离路线及支持矩阵？](issues/25-isolation-route.md)                                                                                                                      | 讨论       | 已解决（收口重写：Seatbelt 单层）      | 待发布最新决议并关闭             |
| [远端 embedding 服务与接口候选能否满足代码外发、费用与 Trace 要求？](issues/26-embedding-service-research.md)                                                                                   | 研究       | 已解决（模块已出范围，归档）           | 待创建远端票并关闭               |
| [TS／JS 符号级与解析级引擎及参考项目的代码导航做法有哪些第一方事实？](issues/27-ts-js-engine-research.md)                                                                                       | 研究       | 已解决（模块已出范围，归档）           | 待创建远端票并关闭               |
| [第二轮交互原型：编辑器审阅、无障碍流程、扩展准入、记忆、持久化对话框、代码关系与 Evals 能否沿用同一交互语言？](issues/28-workbench-prototype-round-2.md)                                       | 交互原型   | 已解决                                 | 待创建远端票并发布决议           |
| [原生 Seatbelt 执行边界、受控出口与模型中继能否在 macOS 上落实已选安全契约？](issues/29-isolation-boundary-prototype.md)                                                                        | 可行性原型 | 已解决（失败结论；初版以已知残余处理） | 待创建远端票并关闭               |
| [Tauri WebView 平台事实验证：Monaco worker、持久 scope、TCC 拒绝与 FSEvents 网络卷在 Tauri 2 下的实际表现是什么？](issues/30-webview-platform-facts.md)                                         | 任务       | 已解决                                 | 待创建远端票并发布结论           |
| [随包 Node／Codex 二进制的签名公证要求、Tauri 逐二进制 entitlements 与 updater 产物在 Gatekeeper 下的行为有哪些第一方事实？](issues/31-signing-and-bundled-binaries-research.md)                | 研究       | 已解决（Tier B 事实归档）              | 待创建远端票并发布结论           |
| [随包 Node／Codex 的逐二进制签名流水线如何落地，登录钥匙串方案是否维持？](issues/32-bundled-binary-signing-pipeline.md)                                                                         | 讨论       | 已解决（收口：Tier A 交付规则）        | 待创建远端票并关闭               |
| [执行卷上的原生 Seatbelt 边界、别名检测、受控出口与模型中继能否在 macOS 上落实已选安全契约？](issues/33-execution-volume-boundary-prototype.md)                                                 | 可行性原型 | 已解决（组 1、4–6 证据有效）           | 待创建远端票并关闭               |
| [向 Apple 申请 `com.apple.developer.endpoint-security.client` entitlement 并记录结果](issues/34-endpoint-security-entitlement-request.md)                                                       | 任务       | 已关闭（出范围）                       | 待创建远端票并以出范围说明关闭   |
| [`es_new_descendants_client` 按 inode 授权文件访问、Developer ID 下受限 entitlement 的 provisioning，以及 deadline／缓存／崩溃语义有哪些第一方事实？](issues/35-descendants-client-research.md) | 研究       | 已解决（E′ 已出范围，归档）            | 待创建远端票并关闭               |
| [E′：`es_new_descendants_client` 能否在执行监督器子树内按 inode 关闭别名访问并满足构建负载？](issues/36-descendants-client-prototype.md)                                                        | 可行性原型 | 已关闭（出范围）                       | 待创建远端票并以出范围说明关闭   |
| [解析级 TS／JS 引擎在中型真实项目上的资源占用能否满足质量票上限，并据此选型？](issues/37-parse-level-engine-resource-prototype.md)                                                              | 可行性原型 | 已解决（模块已出范围，归档）           | 待创建远端票并关闭               |
| [远端 embedding 服务选哪家、以何种准入条件进入 P3 语义检索？](issues/38-embedding-service-selection.md)                                                                                         | 讨论       | 已关闭（出范围）                       | 待创建远端票并以出范围说明关闭   |
| [V2 执行卷镜像的备份、损坏恢复与迁移语义是什么？](issues/39-execution-volume-image-backup-and-recovery.md)                                                                                      | 讨论       | 已关闭（出范围）                       | 待创建远端票并关闭               |
| [初版范围与验收收口（对照原始需求）](issues/40-scope-and-acceptance-consolidation.md)                                                                                                           | 讨论       | 已解决（2026-11-01，两轮 HITL）        | 待创建远端票、发布结论并关闭     |
| [Git 操作面：状态、Diff、Commit、Branch、冲突检测与辅助解决的产品行为](issues/41-git-operations-surface.md)                                                                                     | 讨论       | 开放（前沿，未认领）                   | 待创建远端票                     |

## 使用方式

后续技能先读地图，再修改对应票的状态、Question／Answer 和 Comments；新增决议同时更新地图索引与 SYNC.md。逐票元数据是状态来源，本表随票据更新。票的 Answer 只保留现行结论，历史靠 git（基线 `8f35b97`）。

新票从本地编号 48 继续；P1 子票在下一独立提交保存。当前无实现票被认领，不开始产品实现。

本地入口由仓库 [issue tracker 配置](../../docs/agents/issue-tracker.md)指定。研究报告在主工作树 `docs/research/`；原型资产在 `prototypes/`。
