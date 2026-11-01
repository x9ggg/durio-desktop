# durio macOS 初版本地进度跟踪

更新时间：2026-11-01。GitHub 暂不可用期间，以这里的 Markdown 继续规划；恢复访问后按同步清单合并回原仓库。本次未提交或推送。

**当前进度：38 张决策子票，全部已解决或关闭，没有开放票。** 2026-11-01 用户裁定 Codebase Intelligence 模块整体移出初版（Core 降为 13 个），并放弃 E′（票 34／36 出范围，路线票第三次修订）。 完成决策或研究不表示产品已实现或通过验收。

- [决策地图与已确认范围](map.md)
- [GitHub 待同步清单](SYNC.md)
- [导入来源与状态说明](IMPORT.md)

## 下一步可处理

以下列出当前可开始事项。研究票 26、27、31 已由后台研究子代理完成资料研究并在本地解决，结论见各票 Answer；26、27 仍未选型，31 核对出的四项修正交讨论票 32。研究票 35 已由后台研究子代理完成并本地解决，结论见票内 Answer；原型票 36 仍等待 34。质量票 23 已于 2026-11-01 经四轮 HITL 讨论解决，验收契约转录到主工作树 `docs/acceptance/`（未提交）；由其雾区毕业的讨论票 38 已于 2026-11-01 关闭出范围：用户回顾原始需求后裁定整个 Codebase Intelligence 模块不进入初版，票 02 写入范围修订，票 17／26／27／37 归档，ADR 0005 superseded，`docs/acceptance/` 与 GLOSSARY 同步删除代码智能条目；讨论票 39 已于 2026-11-01 经两轮 HITL 关闭出范围：用户选择不建卷的方案，路线票 25 写入第二次修订（撤销执行卷、外部植入别名改为检测、E′ 为按 inode 强制层），ADR 0002、GLOSSARY、`docs/acceptance/` 与下游票同步修订，用户承诺本周提交票 34 申请；讨论票 32 已于 2026-11-01 经一轮 HITL（Q1–Q7，都按推荐）解决：交付路径 C、Codex 保留 OpenAI 签名、Node 只带 `allow-jit`、登录钥匙串维持，验收资产与 ADR 0003 随之补充；原型票 37 已于 2026-11-01 以实测结果结案（用户「都按推荐」：引擎 TS 6 LanguageService、内存预算修订为解析级 2.5 GB RSS、三项逐项验证条目改为准入），验收资产随之修订。任务票 34 曾于 2026-11-01 认领并备好 Submission kit，同日用户回顾申请缘由后选择放弃 E′：票 34／36 关闭出范围，研究票 35 归档，路线票 25 写入第三次修订（初版隔离定格为 Seatbelt＋别名检测与披露），ADR 0002、支持矩阵与票 08／21／23／28／32 同步。

- 没有可开始或进行中的票。原型票 28 已于 2026-11-01 解决：用户走查裁剪后的[七场景单文件原型](prototypes/28-workbench-interaction/demo.html)并回复「可以」，七组界面表达定为对应责任票的规格与验收输入。地图 Destination 的「进入实现前没有未解决的关键决策」已达成，下一步是执行计划交接（在地图范围之外）。

## 全部决策票

| 决策票 | 类型 | 本地进度 | GitHub 同步 |
| --- | --- | --- | --- |
| [macOS 初版的首个可验证闭环、能力分期与完整 Core 验收如何确定？](issues/02-scope-and-stages.md) | 讨论 | 已解决 | 待补范围修订 |
| [Project、Workspace、Session、Task、Turn、Run 与 Request 的身份和归属是什么？](issues/03-domain-identities.md) | 讨论 | 已解决 | 保留历史基线 |
| [Pi SDK、Pi RPC 与 Codex App Server 实际暴露哪些执行和观测能力？](issues/04-provider-capabilities.md) | 研究 | 已解决 | 保留历史基线 |
| [LangGraph.js 的编排、持久化与恢复能保证什么？](issues/05-langgraph-runtime.md) | 研究 | 已解决 | 保留历史基线 |
| [Tauri 2 的 macOS 宿主、权限隔离与分发有哪些真实约束？](issues/06-desktop-host.md) | 研究 | 已解决 | 保留历史基线 |
| [可切换 Agent Provider、统一 Gateway 与事件协议如何划界？](issues/07-agent-gateway.md) | 讨论 | 已解决 | 保留历史基线 |
| [权限、隔离和敏感信息保护的可执行边界如何定义？](issues/08-security-boundaries.md) | 讨论 | 已解决 | 待回读并补后续引用 |
| [文件编辑、Inline Diff、代码检查点与回滚如何保护用户改动？](issues/09-file-git-recovery.md) | 讨论 | 已解决 | 待发布结论／关闭 |
| [会话、任务与终端进程的暂停、终止和崩溃恢复意味着什么？](issues/10-execution-lifecycle.md) | 讨论 | 已解决 | 待发布结论／关闭 |
| [完整请求可查与准确 Token／成本归属的契约是什么？](issues/11-trace-and-usage.md) | 讨论 | 已解决 | 待发布结论／关闭 |
| [项目 Verification 的执行对象、有效证据和完成判定是什么？](issues/12-verification.md) | 讨论 | 已解决 | 待发布结论／关闭 |
| [Evals 评估什么、怎样重现，并如何裁定有效结果？](issues/13-evals.md) | 讨论 | 已解决 | 待发布结论／关闭 |
| [多 Agent 的委派、隔离、结果整合与最终验收怎样成立？](issues/14-multi-agent.md) | 讨论 | 已解决 | 待发布结论／关闭 |
| [模型服务配置、路由和能力差异如何对用户保持一致？](issues/15-model-services.md) | 讨论 | 已解决 | 待发布结论／关闭 |
| [Skills、MCP 与自定义工具的扩展契约和信任边界是什么？](issues/16-extensions.md) | 讨论 | 已解决 | 待发布结论／关闭 |
| [代码库智能的语言覆盖、索引一致性与检索质量如何验收？](issues/17-codebase-intelligence.md) | 讨论 | 已解决（模块已出范围，归档） | 待发布结论／关闭并追加出范围评论 |
| [项目长期记忆的来源、确认、冲突与失效规则是什么？](issues/18-project-memory.md) | 讨论 | 已解决 | 待发布结论／关闭 |
| [本地持久化的写入责任、恢复一致性与保留边界是什么？](issues/19-storage.md) | 讨论 | 已解决 | 待发布结论／关闭 |
| [durio 设计稿中的任务控制、改动接受与追踪查询能否形成一致交互？](issues/20-workbench-prototype.md) | 交互原型 | 已解决 | 待发布结论／关闭 |
| [macOS 初版的进程部署、安装更新与平台适配契约如何确定？](issues/21-macos-deployment.md) | 讨论 | 已解决 | 待发布结论／关闭 |
| [项目打开、切换与基础编辑工作台应提供怎样的完整体验？](issues/22-project-workbench.md) | 讨论 | 已解决 | 待发布结论／关闭 |
| [各阶段的产品质量预算、支持矩阵与整体验收如何确定？](issues/23-quality-and-acceptance.md) | 讨论 | 已解决（四轮 HITL） | 待合并正文、发布结论并关闭 |
| [哪些 macOS 执行隔离机制能落实已选安全边界？](issues/24-isolation-research.md) | 研究 | 已解决 | 待发布结论／关闭 |
| [macOS 初版采用哪条执行隔离路线及支持矩阵？](issues/25-isolation-route.md) | 讨论 | 已解决（2026-11-01 两次修订） | 待发布失败依据、两次修订决议并关闭 |
| [远端 embedding 服务与接口候选能否满足代码外发、费用与 Trace 要求？](issues/26-embedding-service-research.md) | 研究 | 已解决（模块已出范围，归档） | 待创建远端票、发布结论并追加出范围评论 |
| [TS／JS 符号级与解析级引擎及参考项目的代码导航做法有哪些第一方事实？](issues/27-ts-js-engine-research.md) | 研究 | 已解决（模块已出范围，归档） | 待创建远端票、发布结论并追加出范围评论 |
| [第二轮交互原型：编辑器审阅、无障碍流程、扩展准入、记忆、持久化对话框、代码关系与 Evals 能否沿用同一交互语言？](issues/28-workbench-prototype-round-2.md) | 交互原型 | 已解决 | 待创建远端票并发布决议 |
| [原生 Seatbelt 执行边界、受控出口与模型中继能否在 macOS 上落实已选安全契约？](issues/29-isolation-boundary-prototype.md) | 可行性原型 | 已解决（失败结论） | 待创建远端票、发布结论并关闭 |
| [Tauri WebView 平台事实验证：Monaco worker、持久 scope、TCC 拒绝与 FSEvents 网络卷在 Tauri 2 下的实际表现是什么？](issues/30-webview-platform-facts.md) | 任务 | 已解决 | 待创建远端票并发布结论 |
| [随包 Node／Codex 二进制的签名公证要求、Tauri 逐二进制 entitlements 与 updater 产物在 Gatekeeper 下的行为有哪些第一方事实？](issues/31-signing-and-bundled-binaries-research.md) | 研究 | 已解决 | 待创建远端票并发布结论 |
| [随包 Node／Codex 的逐二进制签名流水线如何落地，登录钥匙串方案是否维持？](issues/32-bundled-binary-signing-pipeline.md) | 讨论 | 已解决 | 待创建远端票、发布结论并关闭 |
| [执行卷上的原生 Seatbelt 边界、别名检测、受控出口与模型中继能否在 macOS 上落实已选安全契约？](issues/33-execution-volume-boundary-prototype.md) | 可行性原型 | 已解决（V2 轮，用户裁定；V2 入矩阵与 pnpm 12 条目已被路线第二次修订撤销） | 待创建远端票、发布结论并关闭 |
| [向 Apple 申请 `com.apple.developer.endpoint-security.client` entitlement 并记录结果](issues/34-endpoint-security-entitlement-request.md) | 任务 | 已关闭（出范围，未提交申请） | 待创建远端票并以出范围说明关闭 |
| [`es_new_descendants_client` 按 inode 授权文件访问、Developer ID 下受限 entitlement 的 provisioning，以及 deadline／缓存／崩溃语义有哪些第一方事实？](issues/35-descendants-client-research.md) | 研究 | 已解决（E′ 已出范围，归档） | 待创建远端票、发布结论并追加出范围评论 |
| [E′：`es_new_descendants_client` 能否在执行监督器子树内按 inode 关闭别名访问并满足构建负载？](issues/36-descendants-client-prototype.md) | 可行性原型 | 已关闭（出范围） | 待创建远端票并以出范围说明关闭 |
| [解析级 TS／JS 引擎在中型真实项目上的资源占用能否满足质量票上限，并据此选型？](issues/37-parse-level-engine-resource-prototype.md) | 可行性原型 | 已解决（本地；模块已出范围，归档） | 待创建远端票、发布决议并追加出范围评论 |
| [远端 embedding 服务选哪家、以何种准入条件进入 P3 语义检索？](issues/38-embedding-service-selection.md) | 讨论 | 已关闭（出范围） | 待创建远端票并以出范围说明关闭 |
| [V2 执行卷镜像的备份、损坏恢复与迁移语义是什么？](issues/39-execution-volume-image-backup-and-recovery.md) | 讨论 | 已关闭（出范围：执行卷已撤销） | 待创建远端票、发布出范围结论并关闭 |

## 使用方式

后续技能先读地图，再修改对应票的状态、Question／Answer 和 Comments；新增决议同时更新地图索引与 SYNC.md。逐票元数据是状态来源，本表随票据更新。

新票从本地编号 40 继续，一票一文件；记录 `GitHub: none`，同步时再记录真实远端编号。当前活动认领为「第二轮交互原型」和「向 Apple 申请 `com.apple.developer.endpoint-security.client` entitlement 并记录结果」（均为 nineofour）。

本地入口由仓库 [issue tracker 配置](../../docs/agents/issue-tracker.md)指定。现有术语、领域布局和分诊标签保持原样。研究报告继续保留在各自隔离工作树，路径见对应票；同步 Issue 不等于提交或推送报告分支。
