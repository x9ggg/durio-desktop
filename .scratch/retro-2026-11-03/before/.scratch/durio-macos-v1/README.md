# durio macOS 初版本地进度跟踪

更新时间：2026-11-03（P1 实施规格票 47 本地发布）。GitHub 暂不可用期间，以这里的 Markdown 继续规划；恢复访问后按同步清单合并回原仓库。本地已有基线 commit `8f35b97`（收口前）与收口后的后续 commit，均未推送。

**当前进度：40 张决策子票，39 张已解决或关闭，1 张开放（票 41，待用户显式启动）。** 2026-11-01 用户以[初版范围与验收收口（对照原始需求）](issues/40-scope-and-acceptance-consolidation.md) 对照原始需求收口：无障碍验收删除、预算缩为 5 个观察值、证据只分自动／手动、支持矩阵 3 维、只做 Tier A、Evals 无统计门槛、新增 P0 骨架、隔离收口为 Seatbelt 单层＋模型中继、LangGraph 恢复为 P3 多 Agent 编排层；票 25／23／21／32 等改写为现行结论，`docs/acceptance/`、ADR、GLOSSARY 同步；实现起点见 `docs/handoff/implementation-start.md`。完成决策或研究不表示产品已实现或通过验收。

- [决策地图与已确认范围](map.md)
- [GitHub 待同步清单](SYNC.md)
- [导入来源与状态说明](IMPORT.md)

**实现进度：2 张父规格票：[P0 骨架（42）](issues/42-p0-skeleton.md)与[P1 创建并运行（47）](issues/47-p1-create-and-run.md)；已发布实现子票 4 张（43–46）。票 43 已按用户限定接受本地关闭；票 44 的最终候选 `27e4a327` 经独立 Standards／Spec 复审均为 0 项当前发现，用户要求收尾后已本地接受并关闭，历史偏差和限制保留，见[收尾记录](issues/44-pi-reply-and-trace.md)与[交付材料](deliveries/44-pi-reply-trace/README.md)。P0 规格、实现与收尾均仅本地提交，未推送。票 45 已由本地会话实施（代码候选 `ff6ff748`，三轮全新上下文独立评审已处理）；随后的第二轮独立评审在 `18ded536` 上发现 R1–R3（停止覆盖生命周期、取消抹掉退出事实、完整输出内联控制帧），已本地修复（代码候选 `8e5bc416`，`pnpm check` 195 项，`tauri dev` 复验；R3 读取接缝由用户裁定并补入票 21／25）；独立复审在 `04dafc1f` 上发现 F1（缺口／Run 结束与最终派发竞态）与 F2（握手失败丢失停止请求），已本地修复（代码候选 `ca39df83`，`pnpm check` 203 项）；第二次独立复审在 `7f23fa7e` 上判定剩余 F1（中继原生缺口与最终派发之间的窗口），已本地修复（代码候选 `f96f4321`，`pnpm check` 207 项）；最终候选 `a63a33a3` 经外部独立复审确认 F1 闭合（Standards 0 硬违规／1 可选 P3，Spec 0 项），用户要求收尾后已本地接受并关闭，见[票 45 收尾记录](issues/45-host-shell-tool-roundtrip.md#closeout-record2026-11-02本地接受与关闭)与[交付材料](deliveries/45-host-shell-roundtrip/README.md)；票 46 已由本地会话实施（产品代码候选 `076de917`：中继启用 TLS 以连接 https 上游、传输错误记录原因链；`pnpm check` 208 项），2026-11-03 以用户指定的 env 文件在 `tauri dev` 中完成一次真实 OpenDesign Responses Run，P0 五行登记为通过；最终候选 `47b4ab38` 经独立复审无产品实现缺陷，两项 P3 记录问题已修正，用户要求收尾后已本地接受并关闭，见[票 46 Closeout record](issues/46-opendesign-p0-acceptance.md)与[交付材料](deliveries/46-opendesign-p0-acceptance/README.md)。依赖链 43 → 44 → 45 → 46 保留；父票 42 不改。**

## 下一步可处理

- [P1 创建并运行（47）](issues/47-p1-create-and-run.md)已基于 `ea2f5b47` 发布本地实施规格，`ready-for-agent`、前置 46 已满足、未认领；包含现有能力／差距和既有 18 行验收映射。下一步可按规格确认纵向拆票，本轮未创建实现子票、未开始 P1 产品实现、未提交。P0 子票 43–46 均已本地接受关闭，父规格票 42 保持开放、不重复实施。
- 开放票：[Git 操作面：状态、Diff、Commit、Branch、冲突检测与辅助解决的产品行为](issues/41-git-operations-surface.md)（grilling，P2，不超过 10 问），前沿、未认领，待用户显式启动。
- 地图 Destination 已达成，P0 骨架已完成本次真实闭环验证；后续范围按 `docs/handoff/implementation-start.md` 交接，不由本次收尾自动启动。
- P3 开始前：LangGraph 编排层的最小图原型票（票 40 Q15）届时新开。

## P0 实现子票

父规格：[42：P0 骨架](issues/42-p0-skeleton.md)。用户于 2026-11-01 确认以下四个纵向切片；一票一文件，完成前置后再开始下一票。`ready-for-agent` 表示规格就绪，有未完成前置的票仍不可开始。

| 实现票 | Blocked by | 当前进度 | GitHub 同步 |
| --- | --- | --- | --- |
| [43：桌面启动与 Gateway 连接](issues/43-desktop-gateway-connection.md) | none | closed；用户接受本票限定 CRAP 缺口，指标仍未达标；实现已本地提交 `19266db1` | 待创建、发布接受记录并关闭，父票 42 |
| [44：发送一句话，收到 Pi 回复并查看 Trace](issues/44-pi-reply-and-trace.md) | 43（已完成） | closed／completed；接受候选 `27e4a327`，独立双轴复审无剩余阻塞；历史 TDD 偏差及已披露限制保留 | 待创建、发布实施／修复／最终复审／Closeout record 并关闭，父票 42 |
| [45：Pi 执行宿主命令并根据结果继续回复](issues/45-host-shell-tool-roundtrip.md) | 44（已完成） | closed／completed；接受候选 `a63a33a3`（代码 `f96f4321`），独立双轴复审无阻塞；历史偏差、限制及可选 P3 保留 | 待创建、发布实施／修复／最终复审／Closeout record 并关闭，父票 42 |
| [46：接通 OpenDesign，完成 P0 真实闭环](issues/46-opendesign-p0-acceptance.md) | 45（已完成） | closed／completed；接受候选 `47b4ab38`（产品代码 `076de917`），P0 五行真实验收通过；两项非阻塞 P3 记录已修正，限制及证据缺口保留 | 待创建、发布实施／真实验收／独立复审／Closeout record 并关闭，父票 42 |

## P1 实施规格

| 规格票 | 基线与前置 | 当前进度 | GitHub 同步 |
| --- | --- | --- | --- |
| [47：P1 创建并运行](issues/47-p1-create-and-run.md) | `ea2f5b47`；46（已完成） | ready-for-agent；本地规格已发布、未认领、未拆实现子票、未实施；复用 P0，沿用票 40 收口与 18 行 P1 清单 | 待创建并发布规格、标签及关系，保持 OPEN，父票为地图 |

本次仅发布 Markdown 规格与索引，未提交、未推送、未写 GitHub；没有 P1 产品验收结果。

## 全部决策票

| 决策票 | 类型 | 本地进度 | GitHub 同步 |
| --- | --- | --- | --- |
| [macOS 初版的首个可验证闭环、能力分期与完整 Core 验收如何确定？](issues/02-scope-and-stages.md) | 讨论 | 已解决（2026-11-01 收口修订） | 待追加澄清 |
| [Project、Workspace、Session、Task、Turn、Run 与 Request 的身份和归属是什么？](issues/03-domain-identities.md) | 讨论 | 已解决 | 保留历史基线 |
| [Pi SDK、Pi RPC 与 Codex App Server 实际暴露哪些执行和观测能力？](issues/04-provider-capabilities.md) | 研究 | 已解决 | 保留历史基线 |
| [LangGraph.js 的编排、持久化与恢复能保证什么？](issues/05-langgraph-runtime.md) | 研究 | 已解决 | 保留历史基线 |
| [Tauri 2 的 macOS 宿主、权限隔离与分发有哪些真实约束？](issues/06-desktop-host.md) | 研究 | 已解决 | 保留历史基线 |
| [可切换 Agent Provider、统一 Gateway 与事件协议如何划界？](issues/07-agent-gateway.md) | 讨论 | 已解决（收口修订 LangGraph 角色） | 待追加澄清 |
| [权限、隔离和敏感信息保护的可执行边界如何定义？](issues/08-security-boundaries.md) | 讨论 | 已解决（收口修订网络与别名） | 待回读并追加澄清 |
| [文件编辑、Inline Diff、代码检查点与回滚如何保护用户改动？](issues/09-file-git-recovery.md) | 讨论 | 已解决 | 待发布结论／关闭 |
| [会话、任务与终端进程的暂停、终止和崩溃恢复意味着什么？](issues/10-execution-lifecycle.md) | 讨论 | 已解决 | 待发布结论／关闭 |
| [完整请求可查与准确 Token／成本归属的契约是什么？](issues/11-trace-and-usage.md) | 讨论 | 已解决（采集点＝中继） | 待发布结论／关闭 |
| [项目 Verification 的执行对象、有效证据和完成判定是什么？](issues/12-verification.md) | 讨论 | 已解决 | 待发布结论／关闭 |
| [Evals 评估什么、怎样重现，并如何裁定有效结果？](issues/13-evals.md) | 讨论 | 已解决（收口：无统计门槛） | 待发布结论／关闭 |
| [多 Agent 的委派、隔离、结果整合与最终验收怎样成立？](issues/14-multi-agent.md) | 讨论 | 已解决（收口：LangGraph 编排层） | 待发布结论／关闭 |
| [模型服务配置、路由和能力差异如何对用户保持一致？](issues/15-model-services.md) | 讨论 | 已解决 | 待发布结论／关闭 |
| [Skills、MCP 与自定义工具的扩展契约和信任边界是什么？](issues/16-extensions.md) | 讨论 | 已解决 | 待发布结论／关闭 |
| [代码库智能的语言覆盖、索引一致性与检索质量如何验收？](issues/17-codebase-intelligence.md) | 讨论 | 已解决（模块已出范围，归档） | 待发布结论／关闭并追加出范围评论 |
| [项目长期记忆的来源、确认、冲突与失效规则是什么？](issues/18-project-memory.md) | 讨论 | 已解决 | 待发布结论／关闭 |
| [本地持久化的写入责任、恢复一致性与保留边界是什么？](issues/19-storage.md) | 讨论 | 已解决 | 待发布结论／关闭 |
| [durio 设计稿中的任务控制、改动接受与追踪查询能否形成一致交互？](issues/20-workbench-prototype.md) | 交互原型 | 已解决 | 待发布结论／关闭 |
| [macOS 初版的进程部署、安装更新与平台适配契约如何确定？](issues/21-macos-deployment.md) | 讨论 | 已解决（收口：只做 Tier A） | 待发布结论／关闭 |
| [项目打开、切换与基础编辑工作台应提供怎样的完整体验？](issues/22-project-workbench.md) | 讨论 | 已解决 | 待发布结论／关闭 |
| [各阶段的产品质量预算、支持矩阵与整体验收如何确定？](issues/23-quality-and-acceptance.md) | 讨论 | 已解决（收口重写） | 待发布结论／关闭 |
| [哪些 macOS 执行隔离机制能落实已选安全边界？](issues/24-isolation-research.md) | 研究 | 已解决 | 待发布结论／关闭 |
| [macOS 初版采用哪条执行隔离路线及支持矩阵？](issues/25-isolation-route.md) | 讨论 | 已解决（收口重写：Seatbelt 单层） | 待发布最新决议并关闭 |
| [远端 embedding 服务与接口候选能否满足代码外发、费用与 Trace 要求？](issues/26-embedding-service-research.md) | 研究 | 已解决（模块已出范围，归档） | 待创建远端票并关闭 |
| [TS／JS 符号级与解析级引擎及参考项目的代码导航做法有哪些第一方事实？](issues/27-ts-js-engine-research.md) | 研究 | 已解决（模块已出范围，归档） | 待创建远端票并关闭 |
| [第二轮交互原型：编辑器审阅、无障碍流程、扩展准入、记忆、持久化对话框、代码关系与 Evals 能否沿用同一交互语言？](issues/28-workbench-prototype-round-2.md) | 交互原型 | 已解决 | 待创建远端票并发布决议 |
| [原生 Seatbelt 执行边界、受控出口与模型中继能否在 macOS 上落实已选安全契约？](issues/29-isolation-boundary-prototype.md) | 可行性原型 | 已解决（失败结论；初版以已知残余处理） | 待创建远端票并关闭 |
| [Tauri WebView 平台事实验证：Monaco worker、持久 scope、TCC 拒绝与 FSEvents 网络卷在 Tauri 2 下的实际表现是什么？](issues/30-webview-platform-facts.md) | 任务 | 已解决 | 待创建远端票并发布结论 |
| [随包 Node／Codex 二进制的签名公证要求、Tauri 逐二进制 entitlements 与 updater 产物在 Gatekeeper 下的行为有哪些第一方事实？](issues/31-signing-and-bundled-binaries-research.md) | 研究 | 已解决（Tier B 事实归档） | 待创建远端票并发布结论 |
| [随包 Node／Codex 的逐二进制签名流水线如何落地，登录钥匙串方案是否维持？](issues/32-bundled-binary-signing-pipeline.md) | 讨论 | 已解决（收口：Tier A 交付规则） | 待创建远端票并关闭 |
| [执行卷上的原生 Seatbelt 边界、别名检测、受控出口与模型中继能否在 macOS 上落实已选安全契约？](issues/33-execution-volume-boundary-prototype.md) | 可行性原型 | 已解决（组 1、4–6 证据有效） | 待创建远端票并关闭 |
| [向 Apple 申请 `com.apple.developer.endpoint-security.client` entitlement 并记录结果](issues/34-endpoint-security-entitlement-request.md) | 任务 | 已关闭（出范围） | 待创建远端票并以出范围说明关闭 |
| [`es_new_descendants_client` 按 inode 授权文件访问、Developer ID 下受限 entitlement 的 provisioning，以及 deadline／缓存／崩溃语义有哪些第一方事实？](issues/35-descendants-client-research.md) | 研究 | 已解决（E′ 已出范围，归档） | 待创建远端票并关闭 |
| [E′：`es_new_descendants_client` 能否在执行监督器子树内按 inode 关闭别名访问并满足构建负载？](issues/36-descendants-client-prototype.md) | 可行性原型 | 已关闭（出范围） | 待创建远端票并以出范围说明关闭 |
| [解析级 TS／JS 引擎在中型真实项目上的资源占用能否满足质量票上限，并据此选型？](issues/37-parse-level-engine-resource-prototype.md) | 可行性原型 | 已解决（模块已出范围，归档） | 待创建远端票并关闭 |
| [远端 embedding 服务选哪家、以何种准入条件进入 P3 语义检索？](issues/38-embedding-service-selection.md) | 讨论 | 已关闭（出范围） | 待创建远端票并以出范围说明关闭 |
| [V2 执行卷镜像的备份、损坏恢复与迁移语义是什么？](issues/39-execution-volume-image-backup-and-recovery.md) | 讨论 | 已关闭（出范围） | 待创建远端票并关闭 |
| [初版范围与验收收口（对照原始需求）](issues/40-scope-and-acceptance-consolidation.md) | 讨论 | 已解决（2026-11-01，两轮 HITL） | 待创建远端票、发布结论并关闭 |
| [Git 操作面：状态、Diff、Commit、Branch、冲突检测与辅助解决的产品行为](issues/41-git-operations-surface.md) | 讨论 | 开放（前沿，未认领） | 待创建远端票 |

## 使用方式

后续技能先读地图，再修改对应票的状态、Question／Answer 和 Comments；新增决议同时更新地图索引与 SYNC.md。逐票元数据是状态来源，本表随票据更新。票的 Answer 只保留现行结论，历史靠 git（基线 `8f35b97`）。

新票从本地编号 48 继续，一票一文件；记录 `GitHub: none`，同步时再记录真实远端编号。当前活动认领：无；票 46 已关闭并清除负责人，票 47 仅发布规格、尚未认领。

本地入口由仓库 [issue tracker 配置](../../docs/agents/issue-tracker.md)指定。研究报告在主工作树 `docs/research/`；原型资产在 `prototypes/`。
