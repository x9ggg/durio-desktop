# GitHub 恢复后的同步清单

当前续记（2026-11-08）：[75 价格与汇率修订顺序](integrations/75-pricing-order-2026-11-08/README.md)已本地整合，固定产品 `1baa4951`，75 保持 open 待受影响独立复审。[第二轮固定候选独立双轴复审](deliveries/p1-coordinator/review-fixed-20261107/README.md)已归档，Standards 3／Spec 4 有重叠，均静态；[62 展示对象身份及 74 Host／资源修复](integrations/62-74-host-review-2026-11-08/README.md)已整合，均保持 open，待受影响独立复审和最终原生核验。[66 的 Keep 批准修复](integrations/66-current-keep-approval-2026-11-08/README.md)已整合，保持 open，待受影响独立复审。51／63 的[写入交接修复](integrations/51-editor-handoff-2026-11-07/README.md)已整合，保持 open，待独立复审及最终适用 74 候选的原生长 IPC 核验。73 退出修复无本票剩余发现，沿用已绑定检查与 q2 原生边界再次本地 closed／completed，清除认领，解除74 Host前置。此前“73重开／待复审”为历史状态；GitHub未写入。69／70／71 模型发送边界与 57／61 的[最终派发对象修复](integrations/57-final-dispatch-2026-11-07/README.md)已整合，相关票仍 open，待受影响独立复审。
状态：待执行。当前没有后台同步或自动重试。**2026-11-01 收口（票 40）后的补充见文末「收口补充」；本地基线 commit `8f35b97`（收口前），收口改动在后续 commit。不启用备用 GitHub 账号，等原账号恢复。**目标仓库为 `nineofoursyrup/durio-desktop`；现有票已有 GitHub 映射，不重复创建。

当前本地活动：票 48／49 已本地 accepted／completed 关闭。用户接受票 49 的整合候选 `f97abc15`（代码 `495c27f0`），按已披露边界关闭并清除认领；独立分支 `codex/p1-48-49-integration` 保留全部记录。在本轮独立评审前，P1 50–73 及 75 曾本地关闭；57 修复产品 `7511556b`／归档 `c96c8733` 与 56 两点档案已串行整合并再次关闭，见[整合记录](integrations/57-56-2026-11-07/README.md)。61 的修复产品 `01b4ce0d` 已由 fresh merger 整合至 `f9732820` 并经协调者核对再次关闭；61 与 55 的[测量／准备归档](integrations/61-55-archives-2026-11-07/README.md)已独立核对并本地整合。55 两点实际测量、probe 构造与 61 静态准备均已整合；61 十九点最终档案现已[独立整合](integrations/61-final-measurements-2026-11-07/README.md)，新增 17 行为 K 与 2 实际 E0004 compile INVALID。原 62 点当前为 51 个原位点有效 K／4 retired／6 实际 compile INVALID／1 个 m11 历史 timeout／0 待测，共 62；同一共享 helper 为 1 site／3 scopes，另计且本轮 0 新 site。实测产品仍为 `01b4ce0d`、receipt HEAD `03e330fe`，不替换为归档或当前 INT 身份。73 曾[本地技术关闭](integrations/73-window-quit-2026-11-07/README.md)并清除认领，74 资源切片已整合，当前先修缺陷，Host 仍待完成，整票 partial/open。47／76 接受与关闭交用户；不推送、不合并主线。GitHub 尚未同步，本地关闭不代表远端关闭。

当前更正（2026-11-07）：固定候选独立双轴评审后，51、53、57、59、61–71、73、75 已重开，74 保持 open；实际逐票元数据为准。待同步[评审原件及修复索引](deliveries/p1-coordinator/review-7dfd-20261107/README.md)，原关闭与适用证据保留为历史。票 74 的 Standards 9–10 资源修复已从 `fe807a39` [本地整合](integrations/74-review-assets-2026-11-07/README.md)，待同步修复与整合记录，受影响复审及 Host／实际候选验收仍待完成。53／62／63 的 Workspace 恢复边界修复已[本地整合](integrations/63-review-boundaries-2026-11-07/README.md)，三票保持 open，待受影响独立复审。59／64／65／66 的[终端与服务生命周期修复](integrations/64-review-lifecycle-2026-11-07/README.md)已本地整合，四票保持 open，待受影响独立复审。51／73 的[修复与 q2 隔离原生档案](integrations/51-review-buffers-2026-11-07/README.md)已本地整合。51 保持 open，73 已再次本地 closed／completed。74 保持 open；47／76 的接受和关闭交用户。

历史记录（2026-11-01，保留当时口径）：「第二轮交互原型」已于 2026-11-01 由用户裁定解决（七组场景），同步时发布 Answer 为 resolution 并关闭。任务票「向 Apple 申请 `com.apple.developer.endpoint-security.client` entitlement 并记录结果」曾于同日认领并备好 Submission kit，随后用户放弃 E′：票 34／36 关闭出范围、35 归档、路线票 25 第三次修订，见下表「E′ 出范围」行。README 计数为 37 已解决或关闭／1 未解决（进行中）。同日讨论票 38 关闭出范围：用户裁定 Codebase Intelligence 模块整体移出初版（Core 降为 13 个），票 02 追加范围修订，票 17／26／27／37／12／19／22／23 追加评论，ADR 0005 superseded，`docs/acceptance/` 与 GLOSSARY 同步修订；见下表「代码智能模块出范围」行。

2026-11-01 原型进度：`prototypes/28-workbench-interaction/demo.html` 已提供八组场景，覆盖与限制见同目录 README，8/8 行为检查通过，浏览器关键路径已走查。责任票新增 Prototype assets，保持 claimed／Assignee nineofour。远端仍待创建票与发布进度，不发布结论或关闭。未提交／推送、未写 GitHub；tldraw 补跑和原型目录清理未执行。

本文件是当前同步入口；原交接目录中的 pending 文件仅作历史备份。恢复后从本地票据的最新内容取值。

## 同步顺序

1. 恢复访问后，先读取地图及相关票的正文、评论、状态、负责人、父子和 blocked-by 关系。对比 [导入基线](import/github-snapshot.json)与当前本地票，保留远端并发修改；若出现互相冲突的产品决议，先明确差异，不覆盖其中一方。
2. 核对安全决议评论及关闭状态。已有评论 URL 和成功回执，不重复发同一结论。
3. 合并下表中的本地正文补充；检查隔离研究、路线选择的父子与依赖，以及部署对路线选择的依赖。这些早期关系已有成功回执，恢复后先查缺再补。本地新增的生命周期／隔离路线对文件恢复的依赖，以及 Trace／隔离路线对生命周期的依赖均尚未写入远端，需要补齐并回读。
4. 将隔离研究、文件／Git 恢复、执行生命周期、Trace／用量、项目 Verification、Evals、多 Agent 与模型服务票的 Answer 分别发布为 resolution comment。先检查是否已有同一结论；记录实际返回的评论 URL，再关闭对应票并回读。生命周期评论 URL 确认后，补齐安全／文件恢复票中的后续澄清引用。研究报告未提交、未推送，只保留如实的本地 context pointer。
5. 将地图中安全决议、隔离研究、文件／Git 恢复、执行生命周期、Trace／用量、项目 Verification、Evals、多 Agent 及模型服务的索引合并到最新远端地图；已发布答案的索引使用实际评论 URL。其他本地新增票先创建并记录真实映射，再建立原生父子与依赖。
6. 每项回读成功后，在对应票更新远端状态／评论 URL 和同步记录。全部已授权变更同步完成后，再把 docs/agents/issue-tracker.md 的默认来源切回 GitHub，并将本目录注明为归档，避免继续双写。

## 当前待办

| 内容来源                                                                                                                                                                                        | 远端操作                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                           | 完成条件                                                                                                                                |
| ----------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | ---------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | --------------------------------------------------------------------------------------------------------------------------------------- |
| [P0 骨架：Tauri＋Pi SDK＋模型中继、宿主命令与可查 Trace](issues/42-p0-skeleton.md)                                                                                                              | 创建实现票，发布完整规格（Problem Statement 至 Further Notes），添加 `ready-for-agent` 标签，保持 OPEN、无负责人、无 blocked-by，父票为地图；记录真实 GitHub 编号与 URL                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                            | 正文、标签、OPEN、映射与关系回读确认；不得把规格就绪当作实现完成而关闭                                                                  |
| [43：桌面启动与 Gateway 连接](issues/43-desktop-gateway-connection.md)                                                                                                                          | 票 42 有真实映射后创建其子票；发布交付内容、验收条件与范围，保留实现分诊标签、无负责人、无 blocked-by，记录真实编号与 URL；发布实施、修复、最终评审和 Closeout record 中用户明确的限定 CRAP 接受，再以 completed 关闭。指标未达标、仅本票接受须原样保留；未推送资产只给本地指针                                                                                                                                                                                                                                                                                                                                                                                                    | 正文、父子关系、接受评论 URL、CLOSED／COMPLETED 与映射回读确认；不得改写为 CRAP 已通过                                                  |
| [44：发送一句话，收到 Pi 回复并查看 Trace](issues/44-pi-reply-and-trace.md)                                                                                                                     | 票 43 有真实映射后创建；父票 42、原生 blocked-by 43，保留依赖边；保留实现分诊标签、无负责人。发布完整正文、Delivery record、验收更正、Review fixes 与其勘误／裁定、Review fixes round 2、最终独立复审及 Closeout record，再以 completed 关闭。保留历史 TDD 偏差、变异误报与已披露限制；未推送资产只给本地分支与提交指针                                                                                                                                                                                                                                                                                                                                                            | 正文、父子与依赖关系、接受评论 URL、CLOSED／COMPLETED 与映射回读确认；不得把假上游证据写成 P0 门槛通过                                  |
| [45：Pi 执行宿主命令并根据结果继续回复](issues/45-host-shell-tool-roundtrip.md)                                                                                                                 | 票 44 有真实映射后创建；父票 42、原生 blocked-by 44，保留依赖边并说明前置已满足；添加 `ready-for-agent`，发布完整实现票正文、Delivery record、各轮评审与 Review fixes、更正和最终外部独立复审、Closeout record；按用户已接受的本票范围以 completed 关闭、清除负责人；历史偏差、限制及可选 P3 保留，本地分支与提交只给指针（未推送）                                                                                                                                                                                                                                                                                                                                                | 正文、标签、CLOSED/completed、负责人为空、父子与阻塞关系、评论 URL 及映射回读确认；本票接受不写成 P0 真实服务门槛通过                   |
| [46：接通 OpenDesign，完成 P0 真实闭环](issues/46-opendesign-p0-acceptance.md)                                                                                                                  | 票 45 有真实映射后创建；父票 42、原生 blocked-by 45，保留依赖边并说明前置已满足；添加 `ready-for-agent`，发布完整实现票正文、Delivery record、P0 五行真实验收、独立复审与两项记录修正、Closeout record；按用户接受范围以 completed 关闭并清除负责人，本地分支与提交只给指针（未推送）                                                                                                                                                                                                                                                                                                                                                                                              | 正文、标签、CLOSED/completed、负责人为空、父子与阻塞关系、评论 URL 及映射回读确认；父票 42 保持开放，结果不扩展至其他模型／Provider／P1 |
| [47：P1 创建并运行](issues/47-p1-create-and-run.md)                                                                                                                                             | 创建本地实现父规格，发布 Problem Statement 至 Further Notes 及基线差距／18 行验收映射，添加 `ready-for-agent`，保持 OPEN、无负责人；父票为地图，原生 blocked-by 46（已完成）；记录真实 GitHub 编号与 URL                                                                                                                                                                                                                                                                                                                                                                                                                                                                           | 正文、标签、OPEN、父子／依赖关系及映射回读确认；规格发布不当成 P1 已实现或验收通过                                                      |
| [macOS 初版的首个可验证闭环、能力分期与完整 Core 验收如何确定？](issues/02-scope-and-stages.md)                                                                                                 | 保留原分期决议，追加模型服务范围修订引用                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                           | 明确本地模型不纳入初版、OpenDesign／Responses 使用路径；保留 CLOSED                                                                     |
| [权限、隔离和敏感信息保护的可执行边界如何定义？](issues/08-security-boundaries.md)                                                                                                              | 核对既有决议与关闭，并追加生命周期及初版本地模型范围澄清引用；追加路线第二次修订的验收场景拆分评论                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                 | 不重复发旧决议，后续引用指向实际新评论                                                                                                  |
| [文件编辑、Inline Diff、代码检查点与回滚如何保护用户改动？](issues/09-file-git-recovery.md)                                                                                                     | 发布 Answer 与生命周期后续引用，关闭并回读；追加质量票 23 数值已定评论                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                             | 用户决议完整，评论 URL 与 CLOSED 均确认                                                                                                 |
| [会话、任务与终端进程的暂停、终止和崩溃恢复意味着什么？](issues/10-execution-lifecycle.md)                                                                                                      | 合并输入／前置，发布 Answer、关闭并回读，追加工作台澄清评论；追加质量票 23 数值已定评论                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                            | 决议、评论 URL、CLOSED 与关系均确认                                                                                                     |
| [完整请求可查与准确 Token／成本归属的契约是什么？](issues/11-trace-and-usage.md)                                                                                                                | 合并输入／前置，发布 Answer、关闭并回读；追加质量票 23 数值已定评论                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                | 决议、评论 URL、CLOSED 与 blocked-by 均确认                                                                                             |
| [macOS 初版的进程部署、安装更新与平台适配契约如何确定？](issues/21-macos-deployment.md)                                                                                                         | 合并全部本地决议输入（含模型服务、隔离路线及当前范围）；发布 Answer（ADR 与研究链接改为本地 context pointer）、关闭并回读；票 30／31／32 创建后补齐其引用；追加研究票 31 核对结果澄清评论；追加原型票 33 实现交接事实评论；追加质量票 23 数值已定评论；追加路线第二次修订（五步启动、自检口径、拓扑回退、pnpm 锁目录、`file-link` 不变量）评论；追加票 32 签名流水线决议评论；追加 2026-11-02「帧与载荷」补充（Gateway 读取 Blob 的 Unix socket 短连接接缝，票 45 评审 R3 用户裁定）澄清评论                                                                                                                                                                                       | 决议、评论 URL、CLOSED 与既有关系均确认                                                                                                 |
| [哪些 macOS 执行隔离机制能落实已选安全边界？](issues/24-isolation-research.md)                                                                                                                  | 发布 Answer、关闭并核对父子／依赖                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                  | 评论 URL、CLOSED 和关系均回读成功                                                                                                       |
| [macOS 初版采用哪条执行隔离路线及支持矩阵？](issues/25-isolation-route.md)                                                                                                                      | 回读后合并历史候选决议及原型失败证据；发布重开理由与最新 Question／Answer 状态说明；保持或恢复 OPEN，不执行原待办的关闭；补齐原型／部署引用；追加 2026-11-01 认领、替代机制调查与待答问题 Q1–Q8 评论（研究文档为本地 context pointer）；发布 2026-11-01 修订决议为 resolution comment 并关闭；为 23 补齐对 33 的 blocked-by；为 08／13／14／19／21／22／23／28／29／32 追加澄清评论；追加研究票 35 结论澄清评论；追加原型票 33 结案澄清评论；追加质量票 23 数值已定评论；发布 2026-11-01 第二次修订（撤销执行卷）为后续评论，保持 CLOSED；为 08／13／14／19／21／22／23／28／33／34／36 追加第二次修订澄清评论；追加 2026-11-02 工具输出读取 token 与通道边界澄清评论（引用票 21） | 最新状态为 OPEN、历史与新失败证据均保留，关系回读成功                                                                                   |
| 代码智能模块出范围（2026-11-01）：[远端 embedding 服务选哪家、以何种准入条件进入 P3 语义检索？](issues/38-embedding-service-selection.md) 及受影响票                                            | 创建票 38（父票为地图）后发布 Answer 的出范围说明并关闭；票 02 追加第二条范围修订评论；票 17／26／27／37 在结论评论之后追加「模块出范围、决议归档」评论；票 12／19／22／23 追加澄清评论；地图同步 Destination／Notes 修订与 Out of scope 新条目，Decisions-so-far 四条加归档注记                                                                                                                                                                                                                                                                                                                                                                                                   | 票 38 CLOSED 且出范围说明评论 URL 确认；各澄清评论 URL 回读；地图正文回读含 13 个 Core 与新 Out of scope 条目                           |
| E′ 出范围（2026-11-01）：路线票 [macOS 初版采用哪条执行隔离路线及支持矩阵？](issues/25-isolation-route.md) 第三次修订及受影响票                                                                 | 路线票发布第三次修订为后续评论并保持 CLOSED；票 08／21／23／28／32 追加澄清评论；地图同步 Notes 修订、Decisions-so-far 两条注记、删除雾区两条 E′ 条目、Out of scope 新条目                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                         | 评论 URL 回读；地图正文回读含第三次修订与新 Out of scope 条目                                                                           |
| [durio macOS 初版：产品与架构规格决策地图](map.md)                                                                                                                                              | 补齐已解决索引和参考／Grok 调研约定，转换回远端工作流程说明                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                        | 原决议保留，十项新增索引可跳转，Notes 反映最新用户授权                                                                                  |
| [项目 Verification 的执行对象、有效证据和完成判定是什么？](issues/12-verification.md)                                                                                                           | 合并输入，发布 Answer、关闭并回读，追加工作台澄清评论；追加质量票 23 数值已定评论                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                  | 决议、评论 URL、CLOSED 与既有关系均确认                                                                                                 |
| [多 Agent 的委派、隔离、结果整合与最终验收怎样成立？](issues/14-multi-agent.md)                                                                                                                 | 合并输入，发布 Answer、关闭并回读；追加质量票 23 数值已定评论；追加路线第二次修订副本位置评论                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                      | 决议、评论 URL、CLOSED 与既有关系均确认                                                                                                 |
| [代码库智能的语言覆盖、索引一致性与检索质量如何验收？](issues/17-codebase-intelligence.md)                                                                                                      | 合并输入，发布 Answer、关闭并回读；研究票 26／27 创建后补齐其对本票的 blocked-by；追加工作台澄清评论；追加质量票 23 数值已定评论                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                   | 决议、评论 URL、CLOSED 与关系均确认                                                                                                     |
| [远端 embedding 服务与接口候选能否满足代码外发、费用与 Trace 要求？](issues/26-embedding-service-research.md)                                                                                   | 创建远端票（父票为地图、blocked-by 17），记录真实编号与 URL；研究已在本地完成，创建后将 Answer 发布为结论评论并关闭                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                | 映射、关系回读成功；结论评论 URL 确认后才标已同步                                                                                       |
| [TS／JS 符号级与解析级引擎及参考项目的代码导航做法有哪些第一方事实？](issues/27-ts-js-engine-research.md)                                                                                       | 创建远端票（父票为地图、blocked-by 17），记录真实编号与 URL；研究已在本地完成，创建后将 Answer 发布为结论评论并关闭                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                | 映射、关系回读成功；结论评论 URL 确认后才标已同步                                                                                       |
| [本地持久化的写入责任、恢复一致性与保留边界是什么？](issues/19-storage.md)                                                                                                                      | 合并输入，发布 Answer、关闭并回读；同步时在正文引用首条 ADR 的路径；追加工作台澄清评论与部署票 `.noindex` 目录命名澄清评论；追加质量票 23 数值已定评论；追加路线第二次修订拓扑回退评论                                                                                                                                                                                                                                                                                                                                                                                                                                                                                             | 决议、评论 URL、CLOSED 与既有关系均确认                                                                                                 |
| [durio 设计稿中的任务控制、改动接受与追踪查询能否形成一致交互？](issues/20-workbench-prototype.md)                                                                                              | 合并输入，发布 Answer（含原型 context pointer；私有 Artifact 链接是否写入由用户决定）、关闭并回读                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                  | 决议、评论 URL、CLOSED 与既有关系均确认                                                                                                 |
| [第二轮交互原型：编辑器审阅、无障碍流程、扩展准入、记忆、持久化对话框、代码关系与 Evals 能否沿用同一交互语言？](issues/28-workbench-prototype-round-2.md)                                       | 创建远端票（父票为地图、blocked-by 20），记录真实编号与 URL；合并隔离路线与部署输入；追加路线第二次修订（取消迁移引导与卷状态）评论；追加代码智能出范围与 E′ 出范围评论；发布 Answer 为 resolution comment（原型为本地 context pointer）并关闭                                                                                                                                                                                                                                                                                                                                                                                                                                     | 映射与关系回读成功；resolution 评论 URL 与 CLOSED 确认                                                                                  |
| [原生 Seatbelt 执行边界、受控出口与模型中继能否在 macOS 上落实已选安全契约？](issues/29-isolation-boundary-prototype.md)                                                                        | 创建远端票（父票为地图、无 blocked-by），记录真实编号与 URL；随后为质量票 23 补齐对它的 blocked-by；追加部署票澄清评论（x86_64 不适用）、研究票 31 候选核验点与文件门控失败记录；发布用户已接受的 Answer 为 resolution comment 并关闭；随后更新地图索引                                                                                                                                                                                                                                                                                                                                                                                                                            | 映射、决议评论、CLOSED 与关系均回读确认                                                                                                 |
| [Tauri WebView 平台事实验证：Monaco worker、持久 scope、TCC 拒绝与 FSEvents 网络卷在 Tauri 2 下的实际表现是什么？](issues/30-webview-platform-facts.md)                                         | 创建远端票（父票为地图、无 blocked-by），记录真实编号与 URL；创建后将 Answer 发布为结论评论（报告与数据链接改为本地 context pointer）并关闭；为票 21／22／23 追加对应澄清评论                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                      | 映射、关系回读成功；结论评论 URL 确认后才标已同步                                                                                       |
| [随包 Node／Codex 二进制的签名公证要求、Tauri 逐二进制 entitlements 与 updater 产物在 Gatekeeper 下的行为有哪些第一方事实？](issues/31-signing-and-bundled-binaries-research.md)                | 创建远端票（父票为地图、无 blocked-by），记录真实编号与 URL；研究已在本地完成，创建后将 Answer 发布为结论评论并关闭                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                | 映射、关系回读成功；结论评论 URL 确认后才标已同步                                                                                       |
| [执行卷上的原生 Seatbelt 边界、别名检测、受控出口与模型中继能否在 macOS 上落实已选安全契约？](issues/33-execution-volume-boundary-prototype.md)                                                 | 创建远端票（父票为地图、无 blocked-by），记录真实编号与 URL；随后为质量票 23 补齐对它的 blocked-by；同步认领与 V2 轮进展评论；发布用户裁定的 Answer 为 resolution comment 并关闭；随后更新地图索引；追加质量票 23 数值已定评论；追加路线第二次修订撤销 V2 入矩阵与 pnpm 12 条目的评论                                                                                                                                                                                                                                                                                                                                                                                              | 映射、决议评论、CLOSED 与关系均回读确认                                                                                                 |
| [向 Apple 申请 `com.apple.developer.endpoint-security.client` entitlement 并记录结果](issues/34-endpoint-security-entitlement-request.md)                                                       | 创建远端票（父票为地图、无 blocked-by），记录真实编号与 URL；提交与结果评论按本地记录发布；追加研究票 35 的清单补充评论；同步认领（assignee nineofour）并将 Submission kit 发布为评论（不含 Team ID 与账号信息）；追加 E′ 角色变更评论；最后发布 Answer 的出范围说明并关闭（不同步认领）                                                                                                                                                                                                                                                                                                                                                                                           | 映射回读成功，CLOSED 与出范围评论 URL 确认                                                                                              |
| [`es_new_descendants_client` 按 inode 授权文件访问、Developer ID 下受限 entitlement 的 provisioning，以及 deadline／缓存／崩溃语义有哪些第一方事实？](issues/35-descendants-client-research.md) | 创建远端票（父票为地图、无 blocked-by），记录真实编号与 URL；研究完成后将 Answer 发布为结论评论并关闭；追加 E′ 出范围归档评论                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                      | 映射回读成功；结论评论 URL 确认后才标已同步                                                                                             |
| [E′：`es_new_descendants_client` 能否在执行监督器子树内按 inode 关闭别名访问并满足构建负载？](issues/36-descendants-client-prototype.md)                                                        | 创建远端票（父票为地图、blocked-by 34、35），记录真实编号与 URL；追加研究票 35 的必纳事实评论；同步 Question 固定条件与判据改写及路线第二次修订评论；追加票 32 的 helper 交付方式评论；最后发布 Answer 的出范围说明并关闭                                                                                                                                                                                                                                                                                                                                                                                                                                                          | 映射与关系回读成功，CLOSED 确认                                                                                                         |
| [解析级 TS／JS 引擎在中型真实项目上的资源占用能否满足质量票上限，并据此选型？](issues/37-parse-level-engine-resource-prototype.md)                                                              | 创建远端票（父票为地图、无 blocked-by），记录真实编号与 URL；同步认领与「待用户裁定」评论；发布 2026-11-01 Answer 为 resolution comment 并关闭                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                     | 映射、决议评论 URL 与 CLOSED 均回读确认                                                                                                 |
| [远端 embedding 服务选哪家、以何种准入条件进入 P3 语义检索？](issues/38-embedding-service-selection.md)                                                                                         | 创建远端票（父票为地图、无 blocked-by），记录真实编号与 URL                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                        | 映射与关系回读确认                                                                                                                      |
| [V2 执行卷镜像的备份、损坏恢复与迁移语义是什么？](issues/39-execution-volume-image-backup-and-recovery.md)                                                                                      | 创建远端票（父票为地图、无 blocked-by），记录真实编号与 URL；发布出范围结论（Answer）为评论并以 not planned 关闭                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                   | 映射与关系回读确认                                                                                                                      |
| [随包 Node／Codex 的逐二进制签名流水线如何落地，登录钥匙串方案是否维持？](issues/32-bundled-binary-signing-pipeline.md)                                                                         | 创建远端票（父票为地图、无 blocked-by），记录真实编号与 URL；合并研究票 31 核对结果；追加研究票 35 的 provisioning 澄清评论；追加原型票 33 签名身份输入评论；追加质量票 23 数值已定评论；同步认领与待答评论；发布 2026-11-01 Answer 为 resolution comment 并关闭                                                                                                                                                                                                                                                                                                                                                                                                                   | 映射与关系回读成功                                                                                                                      |
| [项目打开、切换与基础编辑工作台应提供怎样的完整体验？](issues/22-project-workbench.md)                                                                                                          | 合并输入，发布 Answer、关闭并回读；同步时将研究报告链接改为本地 context pointer；追加质量票 23 数值已定评论；追加路线第二次修订（取消卷核对与迁移引导、别名交互）评论                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                              | 决议、评论 URL、CLOSED 与既有关系均确认                                                                                                 |
| [各阶段的产品质量预算、支持矩阵与整体验收如何确定？](issues/23-quality-and-acceptance.md)                                                                                                       | 合并全部本地决议输入（含模型服务、隔离路线、部署及当前范围）；原型票 29 创建后补齐 blocked-by，并新增对重开路线票 25 的 blocked-by；追加研究票 31 验收输入与文件门控失败评论；合并原型票 33 决议输入（执行卷原型决议输入节）并追加前置解除评论；同步认领与四轮待答／裁定评论；发布 2026-11-01 Answer 为 resolution comment 并关闭；追加对票 37／38／39 的创建引用；追加路线第二次修订影响评论（矩阵③撤销、数值与阶段清单修订）；追加票 32 验收项评论                                                                                                                                                                                                                               | 决议评论 URL、CLOSED 与关系均回读确认                                                                                                   |
| [Skills、MCP 与自定义工具的扩展契约和信任边界是什么？](issues/16-extensions.md)                                                                                                                 | 合并输入，发布 Answer、关闭并回读；追加质量票 23 数值已定评论                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                      | 决议、评论 URL、CLOSED 与既有关系均确认                                                                                                 |
| [项目长期记忆的来源、确认、冲突与失效规则是什么？](issues/18-project-memory.md)                                                                                                                 | 合并输入，发布 Answer、关闭并回读；追加质量票 23 数值已定评论                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                      | 决议、评论 URL、CLOSED 与既有关系均确认                                                                                                 |
| [Evals 评估什么、怎样重现，并如何裁定有效结果？](issues/13-evals.md)                                                                                                                            | 合并输入，发布 Answer、关闭并回读；追加质量票 23 数值已定评论；追加路线第二次修订副本位置评论                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                      | 决议、评论 URL、CLOSED 与既有关系均确认                                                                                                 |
| [模型服务配置、路由和能力差异如何对用户保持一致？](issues/15-model-services.md)                                                                                                                 | 合并输入与范围修订，发布 Answer、关闭并回读；追加质量票 23 数值已定评论                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                            | 决议、评论 URL、CLOSED 与既有关系均确认                                                                                                 |

## 发布内容的转换

- 实现票 42 使用规格模板与实现分诊：发布完整规格正文，不套用决策票「仅发 Question、Answer 作关闭评论」规则；按当前 `Status` 同步标签，实施完成前保持开放。
- 实现子票 43–46 发布 What to build、Acceptance criteria 与 Scope and handoff；以原生关系表达 Parent／Blocked by（不支持时保留正文引用），状态按各票最新记录同步。创建顺序为 42 → 43 → 44 → 45 → 46；编号只按本地映射解析，不假设等于远端编号。父票 42 的正文与状态不因拆票而改写或关闭。
- 本地票顶部 ID／Status／Sync 等是跟踪元数据，不直接覆盖远端正文。正文取 Question 及适用的已决策输入；答案单独发布为评论。
- 发布时将本地票链接按各文件的 GitHub 映射转换为远端 URL；Answer 链接在评论 URL 已知时指向该评论。不要把本地相对路径发布成无法访问的 GitHub 文件链接。
- 本地研究资产的绝对文件链接在远端发布时改为如实的本地 context pointer；未获授权并实际公开资产前，不生成远端报告 URL。
- 地图 Notes 中的 Tracker／决策存放说明与恢复后的工作来源保持一致；产品范围与已确认取舍不因迁移改变。
- 使用 gh 并显式指定 --repo nineofoursyrup/durio-desktop；多行正文或评论先写临时文件，再使用 --body-file。
- 同步不包含 git commit、git push、发布应用或自动公开本地报告资产。账号仍不可用时继续维护本地，保留待同步状态。

## 同步记录

- 2026-10-31：建立本地跟踪；未尝试远端写入，所有待办保留。

- 2026-10-31：文件／Git 恢复票已本地认领，当前只登记讨论进度；形成决议前不发布关闭操作。

- 2026-10-31：文件／Git 恢复票经三轮用户确认后在本地解决；答案／关闭和地图索引待同步。生命周期与隔离路线增加文件／恢复前置依赖；相关下游输入已在本地更新，远端未写入。

- 2026-10-31：部署票经三轮用户确认后在本地解决；新开任务票 30 与研究票 31（均无 blocked-by，`GitHub: none`）；票 19／25／28／29 追加本地澄清评论；地图索引、雾区与范围外条目更新；术语表与 ADR 0003 已建（主工作树，未提交／未推送）。研究票 31 由后台研究子代理处理，完成后登记。远端未写入。

- 2026-11-01：研究票 31 的后台研究子代理被用户终止，未产出报告；票回到 open／未认领，远端操作仍为「创建远端票」，不发布结论。（后经更正，见本节末条 2026-11-01 记录。）

- 2026-10-31：用户补充按需参考 Claude Code、Codex、OpenCode，可先调研；必要时允许通过 Grok CLI 使用 grok-4.7／xhigh。已更新地图 Notes 与授权边界。本次仅核对 CLI 帮助、版本和模型目录，未发起模型研究请求，未改变票状态或依赖。

  CLI 核查记录：`grok 1.0.70`；模型目录包含 `grok-4.7`，帮助提供 `--model` 和 `--reasoning-effort`。目录查询退出码为 0，但退出时报告 OTLP 遥测导出错误；真实研究请求及指定推理强度尚未通过调用验证。

- 2026-10-31：用户明确上述参考与研究约定适用于整个项目。已将唯一详细规范移至 `docs/agents/research.md`，由 `AGENTS.md` 和地图引用。恢复 Issue 同步时说明全项目适用范围；仓库文件当前仍仅本地修改，提交／推送须遵循独立授权，不在 Issue 同步中顺带执行。

- 2026-10-31：执行生命周期票已本地认领并开始参考研究／讨论；当前未形成决议，不发布关闭操作。

- 2026-10-31：生命周期票 Q1–Q11 经用户确认后本地解决，答案／关闭／索引待同步；Trace 与隔离路线增加其前置，当前本地依赖 38 条。相关下游输入及安全／文件恢复票的澄清引用已更新。参考研究已保存，Grok 请求超时限制有记录；远端未写入。

- 2026-10-31：Trace／用量票已本地认领并进入讨论；当前未形成决议，不发布关闭操作。

- 2026-10-31：Trace／用量票已登记本地研究报告与首轮待答问题；研究分支未提交／未推送。同步时保留认领与讨论状态，不能把建议或参考项目研究发布为已确认决议。

- 2026-10-31：Trace／用量票 Q1–Q3 已由用户逐项确认，部分决策已写入 Answer，术语 Trace 已补入 GLOSSARY；Q4–Q6 及后续附件／清除边界待定，本票仍为 claimed，不同步关闭动作。

- 2026-10-31：Trace／用量票 Q1–Q9 经用户确认后在本地解决，完整 Answer／关闭／地图索引待同步；相关下游输入与术语已更新，无新增决策票或依赖。当前 11 张已解决、13 张未解决、7 张可开始，38 条依赖不变。研究报告未提交／未推送，未写入 GitHub，未进行产品实现或验收。

- 2026-10-31：项目 Verification 票已本地认领并进入讨论；尚未形成决议，不发布关闭操作。

- 2026-10-31：项目 Verification 票已登记本地参考研究与首轮待答问题；保持 claimed，建议尚未确认，不同步关闭动作。

- 2026-10-31：项目 Verification 票 Q1–Q7 经用户确认后本地解决，完整 Answer／关闭／地图索引待同步；相关下游输入与领域术语已更新。无新增决策票或依赖，仍为38条依赖；当前12张已解决、12张未解决、8张可开始。参考研究未提交／未推送，未进行产品实验或远端写入。

- 2026-10-31：Evals 票已本地认领并进入讨论；尚未形成决议，不发布关闭操作。

- 2026-10-31：Evals 票已登记本地参考研究与首轮待答问题；仍为 claimed，尚无新增决议，不同步关闭动作。

- 2026-10-31：Evals 首轮 Q1–Q8 已由用户确认，部分决策写入 Answer 并补充领域术语；评分裁决、有效性分类和比较细则尚待确认，保持 claimed，不同步关闭动作。

- 2026-10-31：Evals 票 Q1–Q14 经用户两轮确认后本地解决，完整 Answer／关闭／地图索引待同步；领域术语及相关下游输入（含隔离路线／部署）已更新。无新增决策票或依赖，仍为38条依赖；当前13张已解决、11张未解决、7张可开始。研究报告未提交／未推送，未执行真实模型、付费评测、产品验收或远端写入。

- 2026-10-31：多 Agent 票已本地认领并进入讨论；尚未形成决议，不发布关闭操作。

- 2026-10-31：多 Agent 票已登记参考研究与首轮待答问题，保持 claimed；建议尚未确认，不发布关闭操作。

- 2026-10-31：多 Agent 首轮 Q1–Q8 已由用户确认，部分决策写入 Answer 并补充术语；整合时机／副本清理偏好尚待确认，保持 claimed，不同步关闭动作。

- 2026-10-31：多 Agent 票 Q1–Q10 经用户两轮确认后本地解决，完整 Answer／关闭／地图索引待同步；领域术语及相关下游输入已更新。无新增决策票或依赖，仍为38条依赖；当前14张已解决、10张未解决、6张可开始。研究报告未提交／未推送，未运行真实模型、并行写入／崩溃／清理等产品实验或远端写入。

- 2026-10-31：模型服务票已本地认领并进入讨论；尚未形成决议，不发布关闭操作。

- 2026-10-31：模型服务票已登记参考研究与首轮待答问题，保持 claimed；建议尚未确认，不同步关闭动作。

- 2026-10-31：模型服务首轮 Q1／Q3–Q8 已确认，Q2 按用户修正为初版不使用本地模型，采用 OpenDesign 订阅／Responses。部分决策写入 Answer，分期票与地图范围已同步修订；模型服务仍 claimed，不发布关闭操作，原分期票保持已解决，仅待追加范围澄清。

- 2026-10-31：模型服务票两轮决议经用户确认后本地解决，Q2 依用户修订为 OpenDesign 订阅／Responses 且初版排除本地模型；完整 Answer／关闭／地图索引待同步。分期及相关下游输入、凭证与服务术语、索引已更新。无新增决策票或依赖，仍为38条依赖；当前15张已解决、9张未解决、5张可开始。研究报告未提交／未推送，未读取凭证、调用真实模型、查询账户／账单或执行产品故障实验，未写入远端。

- 2026-10-31：扩展契约票已本地认领并进入讨论；尚未形成决议，不发布关闭操作。

- 2026-10-31：扩展契约票已登记本地参考研究（主工作树 `docs/research/extensions-reference.md`，未提交／未推送；研究分支 `research/extensions-reference` 已建、暂无内容）与首轮待答问题 Q1–Q12，保持 claimed；建议尚未确认，不同步关闭动作。本会话中途 Bash 与网页抓取被 auto mode 分类器拦截，Codex／Pi／OpenCode 扩展细节列为待核实，未写入远端。

- 2026-10-31：扩展契约票首轮 Q1–Q12 已由用户确认，部分决议写入 Answer，八个术语补入 GLOSSARY（主工作树，未提交／未推送）；第二轮 Q13–Q18 已提出待答，保持 claimed，不同步关闭动作。

- 2026-10-31：扩展契约票 Q1–Q18 经用户两轮确认后本地解决，完整 Answer／关闭／地图索引待同步；领域术语及相关下游输入（代码库智能、项目记忆、持久化、交互原型、部署、项目工作台、产品质量、隔离路线）已更新。无新增决策票或依赖，仍为 38 条依赖；当前 16 张已解决、8 张未解决、4 张可开始。参考研究暂存主工作树 `docs/research/extensions-reference.md`（未提交／未推送，研究分支已建但为空）；未运行 MCP 服务器、Provider、模型请求或隔离实验，未写入远端。

- 2026-10-31：代码库智能票已本地认领并进入讨论；尚未形成决议，不发布关闭操作。

- 2026-10-31：代码库智能票 Q1–Q14 经用户两轮确认后本地解决，完整 Answer／关闭／地图索引待同步；领域术语与下游输入（持久化、交互原型、项目工作台、产品质量）已更新。新建研究票 26／27（`GitHub: none`，blocked-by 17），本地依赖 40 条；当前 17 张已解决、9 张未解决、3 张可开始，2 张研究票已由后台研究子代理认领。未运行解析器、embedding 服务或模型，未写入 GitHub，未提交或推送。

- 2026-10-31：项目记忆票已本地认领并进入讨论；尚未形成决议，不发布关闭操作。

- 2026-10-31：研究票 26、27 由后台研究子代理完成资料研究并在本地解决（报告 `docs/research/embedding-services-reference.md`、`docs/research/code-intelligence-engines-reference.md`，均未提交／未推送）；地图索引与 Not yet specified 已更新。两票 `GitHub: none`，远端创建、结论发布与关闭均待同步。当前 19 张已解决、7 张未解决、2 张可开始、1 张讨论票认领中。未选型、未运行原型或 embedding 服务。

- 2026-10-31：项目记忆票已登记本地参考研究（`docs/research/project-memory-reference.md`，未提交／未推送）、设计稿记忆视图基线与首轮待答问题 Q1–Q12，保持 claimed；建议尚未确认，不同步关闭动作。

- 2026-10-31：项目记忆票首轮 Q1–Q12 已由用户确认，部分决议写入 Answer 并补充五个领域术语；验收条款、新术语、设计偏离与交接假设待第二轮确认，保持 claimed，不同步关闭动作。

- 2026-10-31：项目记忆票 Q1–Q16 经用户两轮确认后本地解决，完整 Answer／关闭／地图索引待同步；十四个记忆术语已入 GLOSSARY（主工作树，未提交／未推送），下游输入（持久化、交互原型、项目工作台、产品质量）已更新。无新增决策票或依赖，仍为 40 条依赖；当前 20 张已解决、6 张未解决、3 张可开始，持久化票前置已全部解决。参考研究 `docs/research/project-memory-reference.md` 未提交／未推送；未运行提取或模型、未实现产品、未写入 GitHub。

- 2026-10-31：本地持久化票已本地认领并进入讨论，首轮待答问题 Q1–Q14 登记于票内 Comments；参考研究子代理已启动，报告拟存主工作树 `docs/research/local-persistence-reference.md`（未提交／未推送）。尚未形成决议，不发布关闭操作。

- 2026-10-31：本地持久化票首轮 Q1–Q14 已由用户确认（“都按建议”），部分决议写入 Answer，九个术语补入 GLOSSARY（主工作树，未提交／未推送）；第二轮 Q15–Q25 已提出待答，保持 claimed，不同步关闭动作。参考研究子代理仍在进行。

- 2026-10-31：本地持久化票 Q1–Q25 经用户两轮确认后本地解决，完整 Answer／关闭／地图索引待同步；九个术语已入 GLOSSARY，首条 ADR `docs/adr/0001-single-core-store-and-blob-store.md` 已建（均在主工作树，未提交／未推送），下游输入（交互原型、部署、项目工作台、产品质量、隔离路线）已更新，地图 Out of scope 增加计划备份与数据目录可配置。无新增决策票或依赖，仍为 40 条依赖；当前 21 张已解决、5 张未解决、2 张可开始。参考研究子代理仍在进行，完成后登记 context pointer；未运行数据库实验、未实现产品、未写入 GitHub。

- 2026-10-31：持久化票参考研究完成并登记（主工作树 `docs/research/local-persistence-reference.md`，未提交／未推送，未建分支）；依研究修正 Answer 与 ADR 中 Accepted 耐久边界的事实陈述、记录 FTS5 trigram 限制、补充清除与应用内快照说明，部署票输入补充不采用 tauri-plugin-sql。用户确认的选择未变，不新增决策票或依赖。

- 2026-10-31：项目工作台票已本地认领并进入讨论；首轮待答问题 Q1–Q21 登记于票内 Comments；参考研究子代理已启动，报告拟存主工作树 `docs/research/project-workbench-reference.md`（未提交／未推送）。尚未形成决议，不发布关闭操作。

- 2026-10-31：项目工作台票首轮 Q1–Q21 已由用户确认（“全按建议”），部分决议写入 Answer，十六个术语补入 GLOSSARY（主工作树，未提交／未推送）；第二轮 Q22–Q30 已提出待答，保持 claimed，不同步关闭动作。参考研究子代理仍在进行。

- 2026-10-31：项目工作台票参考研究完成并登记（主工作树 `docs/research/project-workbench-reference.md`，未提交／未推送，未建分支）；与首轮已确认选择无冲突，事实修正与细化记录在票内 Comments，待第二轮确认后并入 Answer。新增待答 Q32／Q33 与 Q24 补充；保持 claimed，不发布关闭操作。

- 2026-10-31：项目工作台票 Q1–Q33 经用户两轮确认后本地解决，完整 Answer／关闭／地图索引待同步；十七个术语已入 GLOSSARY（主工作树，未提交／未推送），下游输入（交互原型、部署、产品质量、隔离路线）已更新，生命周期／Verification／代码库智能／持久化票追加澄清评论，地图 Out of scope 增加多窗口等初版排除项、Not yet specified 增加平台机制未核实项。无新增决策票或依赖，仍为 40 条依赖；当前 22 张已解决、4 张未解决、2 张可开始（交互原型票前置已全部解决）。参考研究 `docs/research/project-workbench-reference.md` 未提交／未推送；未实现产品、未运行原型或模型、未写入 GitHub。

- 2026-10-31：交互原型票（20）已本地认领并交付原型：本地 `.scratch/durio-macos-v1/prototypes/20-workbench-interaction/`（未提交／未推送），私有 Artifact https://claude.ai/artifact/SDrHRjCyva2vVcAKCczM5W（未分享，是否分享由用户决定）。尚未形成决议，保持 claimed，不发布关闭操作；同步时只发布指针与待答问题评论。未运行真实模型、文件写入或进程，未写入 GitHub。

- 2026-10-31：交互原型票（20）经用户确认（“都可以”）后本地解决，完整 Answer／关闭／地图索引待同步；新建第二轮原型票 28（`GitHub: none`，blocked-by 20），本地依赖 41 条；当前 23 张已解决、4 张未解决、2 张可开始。原型文件与 Artifact 未提交／未推送／未分享，未写入 GitHub。

- 2026-10-31：隔离路线票（25）已本地认领并进入讨论；尚未形成决议，不发布关闭操作。

- 2026-10-31：隔离路线票（25）已登记研究报告核对结果、参考研究子代理（报告拟存主工作树 `docs/research/execution-isolation-reference.md`，未提交／未推送）与首轮待答问题 Q1–Q14，保持 claimed；建议尚未确认，不同步关闭动作，未运行隔离实验。

- 2026-10-31：隔离路线票（25）首轮 Q1–Q14 已由用户确认，部分决议写入 Answer，九个术语补入 GLOSSARY（主工作树，未提交／未推送）；第二轮 Q15–Q21 已提出待答，保持 claimed，不同步关闭动作。参考研究子代理仍在进行，未运行隔离实验。

- 2026-10-31：隔离路线票（25）参考研究完成并登记（主工作树 `docs/research/execution-isolation-reference.md`，未提交／未推送，未建分支）；路线与可信组件选择不变，事实修正（嵌套沙箱不可用、受控出口须用 loopback 端口、Codex 环境策略默认不过滤密钥、Pi grep／find 须整体替换）记录在票内 Comments，待第二轮确认后并入 Answer。保持 claimed，不发布关闭操作。

- 2026-10-31：隔离路线票（25）Q1–Q22 经用户两轮确认后本地解决，完整 Answer／关闭／地图索引待同步；九个术语已入 GLOSSARY，ADR `docs/adr/0002-native-seatbelt-boundary-over-vm.md` 已建（均在主工作树，未提交／未推送），下游输入（部署、产品质量、第二轮交互原型）已更新，安全／文件恢复／生命周期／模型服务／扩展票追加澄清评论，地图 Out of scope 增加 VM 与 Network Extension。新建可行性原型票 29（`GitHub: none`，无前置），质量票 23 增加对 29 的前置，本地依赖 42 条；当前 24 张已解决、4 张未解决、3 张可开始（部署票前置已全部解决）。参考研究 `docs/research/execution-isolation-reference.md` 未提交／未推送；未运行隔离实验、未启动 sandbox／VM、未读取凭证、未写入 GitHub。

- 2026-11-01：任务票 30 已本地认领并搭建样例骨架（`prototypes/30-webview-facts/`，未提交／未推送），尚未运行、未记录事实、未形成结论；远端操作仍为「创建远端票」，不发布结论。本次在用户级安装了 Rust 工具链，未写入 GitHub。

- 2026-11-01：任务票 30 的自动可测事实已记录（`prototypes/30-webview-facts/REPORT.md` 与 `out/runs/`，未提交／未推送），票保持 claimed，Answer 待用户完成 TCC／输入法／dialog／SMB 清单后写入；远端操作仍为「创建远端票」，不发布结论。本次未写入 GitHub。

- 2026-11-01：更正本节「研究票 31 被用户终止」一条：子代理实际已完成（任务状态 completed），报告 `docs/research/macos-signing-and-bundled-binaries.md` 于 01:45 落盘（主工作树，未提交／未推送，未建分支）；核对与回报一致后票 31 本地解决，远端操作改为「创建后发布 Answer 为结论评论并关闭」。新建讨论票 32（`GitHub: none`，无 blocked-by）承接四项修正与待验证项归属；票 21 Answer 两处「由票 31 核对」加注核对结果并追加评论，票 23／29 追加验收输入与候选核验点评论，地图索引追加票 31。当前 31 张子票、26 张已解决、5 张未解决、3 张可开始、1 张认领中（票 30）。研究全程未安装、未构建、未签名、未公证、未访问证书或凭证、未运行下载的二进制；下载产物只做静态检查并留在会话临时目录。未写入 GitHub。

- 2026-11-01：任务票 30 经用户完成 dialog／输入法／TCC 操作后本地解决：Answer、地图索引、票 21／22／23 本地澄清评论已写入，SMB 网络卷与物理外接盘在 Answer 注明未验证；远端待创建票并发布结论、关闭。当前 27 张已解决（含并行会话解决的票 31）、4 张未解决、3 张可开始。未写入 GitHub，未提交或推送。

- 2026-11-01：原生 Seatbelt 执行边界可行性原型已认领并接续现有原型；先验证组 2 文件门控，尚无准入决议。仅同步工作进展，不发布关闭动作。

- 2026-11-01：原生边界可行性原型文件组取得有效失败证据（主实验 13 项符合预期／7 项边界断言失败；运行中新增 hardlink 独立复现）。原型票保持 claimed 待用户确认；路线票按已定门控重开为 open，质量票增加对路线票的前置，部署票追加影响说明。地图移除已重开票的关闭索引并记录门控状态；当前 26 张已解决、5 张未解决、3 张可开始、1 张认领中。新增本地 REPORT／README／LOG 与可复现实验资产，未修改原 profile／helper；未执行其余完整原型组、真实模型、签名／公证或产品实现，未提交／推送／写 GitHub。同步时不得执行旧的路线关闭动作。

- 2026-11-01：用户明确回复「接受」原生边界原型的失败结论，原型票已本地 resolved／Assignee none，Answer 与 resolution 记录已写入；地图增加已解决索引，README 及报告当前状态同步更新。路线票继续 open，质量票仍由路线票阻塞；未新增决策票。当前 27 张已解决、4 张未解决、3 张可开始、无认领。原型远端待创建后发布决议并关闭，路线远端保持或恢复开放。只更新文档与状态，不重跑实验、不提交／推送、不写 GitHub。

- 2026-11-01：原型票 33 已本地认领并开始 V2 镜像轮：组 2 修订判据在执行卷上取得 PASS 证据（`prototypes/33-execution-volume-boundary/experiments/runs/file-gate-W2cSEP/`），组 1／3 脚本后台运行中、组 4–6 未开始；票保持 claimed，无决议，不发布关闭动作。远端操作仍为「创建远端票」并同步进度评论。未提交／未推送，未写入 GitHub。

- 2026-11-01：原型票 33 的 V2 镜像轮六组实验全部运行完毕，报告 `prototypes/33-execution-volume-boundary/REPORT.md`（主工作树，未提交／未推送）；组 2／3／4／5／6 脚本断言全部符合预期，组 1 以 npm 通过、pnpm 12 兼容性交用户裁定。票保持 claimed、无决议，待用户裁定准入与 V2 入矩阵后才写 Answer；远端操作仍为「创建远端票」并同步进展评论，不发布关闭动作。未写入 GitHub，未提交或推送。

- 2026-11-01：用户回复「都按推荐」裁定原型票 33 六项问题，票 33 本地 resolved／Assignee none，Answer 与 resolution 记录已写入；地图追加已解决索引与一条雾区（V2 镜像备份／回收策略）；质量票 23 前置全部解决、进入前沿并新增「执行卷原型决议输入」节；部署票 21、路线票 25、签名票 32 追加澄清评论；README 更新；ADR 0002 修订轮 Consequences 追加原型结果一句。当前 30 张已解决、5 张未解决、4 张可开始、无认领。远端待创建票 33 后同步进展评论、发布 Answer 为结论评论并关闭。未提交、未推送、未写 GitHub；未向 pnpm 上游反馈；镜像 bundle 与 `/private/tmp` 残留未删除。

- 2026-11-01：质量票 23 已本地认领（用户「处理票 23」）并进入 HITL 讨论；沿用分期、部署矩阵、隔离路线与各模块已决契约。尚未形成决议，不发布关闭操作；远端操作仍为「合并正文」与同步认领评论。未提交／未推送，未写入 GitHub。

- 2026-11-01：质量票 23 经四轮 HITL（Q1–Q37，用户除 Q4「只在本机」外全按推荐）本地 resolved／Assignee none，Answer 与 resolution 记录已写入；术语九条入 `GLOSSARY.md`，ADR 0004（受控出口 DNS）建立，新建票 37（原型）／38／39（讨论，均 `GitHub: none`、无前置），主工作树生成 `docs/acceptance/`（README、support-matrix、budgets、stages/p1–p4、runs/README）；地图追加已解决索引与验收契约注记、两条雾区毕业；README 更新；票 09–19、21、22、25、32、33 追加数值已定评论。当前 38 张子票、31 张已解决、7 张未解决、6 张可开始、1 张等待前置、无认领。远端待：合并票 23 正文并发布 Answer 为结论评论后关闭，创建 37／38／39，为 16 张票追加评论。未实测任何预算、未实现、未运行模型、未提交／未推送、未写 GitHub。

- 2026-11-01：原型票 37 本地 resolved／Assignee none（用户对①–⑩「都按推荐」）；Answer 与 resolution 记录已写入；原型资产在 `prototypes/37-parse-level-engine/`（报告、日志、逐次证据；样本克隆与 node_modules 只在本地）。地图追加索引；票 17／21／23／27 追加评论；主工作树 `docs/acceptance/` 修订（budgets 票 17 行与三条修订记录、support-matrix ⑥ 语言五行、runs 原型实测记录）、ADR 0005、GLOSSARY 两条术语。远端待：创建票 37 并发布 Answer 为结论评论后关闭，为票 17／21／23／27 追加评论。未提交／未推送、未写 GitHub。

- 2026-11-01：任务票 34 已本地认领（nineofour）。本会话核对了申请入口（2025-06 起的 Capability Requests 标签与联系表单）、Account Holder 角色前置、explicit App ID 要求、提交后的 10 字符请求 ID 与状态查看方式，并在票内新增 Submission kit（字段准备与英文用途描述）；表单本身需登录未访问、字段清单仍未知。未提交申请、未登录账号、未做产品决策；票保持 claimed、无 Answer，收到 Apple 结论前不解决。远端待创建票后同步认领与 Submission kit 评论。未提交／未推送、未写 GitHub。

- 2026-11-01：讨论票 39 经两轮 HITL（Q1–Q10，用户均按推荐）本地 resolved／Assignee none，关闭出范围：用户选择不建卷的方案，路线票 25 Answer 写入「第二次修订」（撤销执行卷不变量；一级禁区改为边界内不可造别名（强制）＋外部植入别名按 inode 集合检测并停止 Run；二级只披露；E′ 为全部载体的按 inode 强制层；拓扑回退；`pnpm-store-operation-locks-<uid>` 字面授权）并追加评论；ADR 0002 追加第二次修订，GLOSSARY 删「执行卷」并改写一级禁区／二级禁区／别名检测，主工作树 `docs/acceptance/`（budgets 修订记录六行、support-matrix ③ 撤销与 ④ pnpm 行、stages/p1 与 p4）同步修订；票 08／13／14／19／21／22／23／28／33／34／36 追加澄清评论，票 36 Question 改写；地图索引、Out of scope、雾区、README 更新。当前 33 张已解决、5 张未解决（2 进行中、2 可开始、1 等待前置）。远端待：创建票 39 并以出范围关闭，为票 25 发布第二次修订评论，为上述下游票追加评论。未运行实验、未操作任何卷、未提交／未推送、未写 GitHub；原型镜像与 `/private/tmp` 残留未删除。

- 2026-11-01：讨论票 32 经一轮 HITL（Q1–Q7，用户「都是」）本地 resolved／Assignee none：交付路径 C（Node／Codex 预签名经 `bundle.macOS.files` 放 `Contents/Helpers/`，监督器仍 externalBin）、Codex 保留 OpenAI 签名、Node 只带 `allow-jit`、`.node` 预签放 Frameworks、两级维持登录钥匙串、待验证项分入 P1 Tier A／Tier B 预检与 P4／实现交接。部署票 21、质量票 23、原型票 36 追加评论；ADR 0003 Consequences 追加两段；主工作树 `docs/acceptance/`（stages/p1 新行、stages/p4 预检与路径 C 行、support-matrix ⑪ 新行、budgets 修订记录一行）同步；地图索引与雾区、README 更新。当前 34 张已解决、4 张未解决（2 进行中、1 可开始、1 等待前置）。远端待：创建票 32 并发布 Answer 为结论评论后关闭，为票 21／23／36 追加评论。未构建、未签名、未公证、未访问证书或凭证、未提交／未推送、未写 GitHub。

## 收口补充（2026-11-01，票 40）

恢复访问后按以下顺序，并限速（每分钟不超过 10 次内容创建，批次之间停顿；原账号疑因高频创建 issue 被封）：

1. 先同步「当前待办」表中已有映射的票（#2–#25）的 Answer 与关闭状态；其正文以本地现行版本为准（票 02／07／08／21／23／25／32 已在收口时改写为现行结论），历史修订不逐条发布，只在一条澄清评论里指向本仓库的 git 历史。
2. 创建本地新票 26–41 的远端票（父票为地图），记录真实编号；票 40 发布 Answer 为 resolution comment 并关闭；票 41 保持 OPEN。
3. 地图正文以本地 `map.md` 现行版本整体替换远端正文（Destination、Notes、Decisions so far、Not yet specified、Out of scope）。
4. 不发布 `docs/acceptance/`、ADR、GLOSSARY 的正文到 issue；它们随仓库 git push 一起到远端（push 需另行授权）。
5. 每步回读成功后再标已同步。

## P0 实现规格补充（2026-11-01，票 42）

用户通过 `to-spec` 明确要求整理 P0 骨架。已创建本地实现票 42（`GitHub: none`、`Status: ready-for-agent`、`Sync: pending`），同步 README 编号与实现入口，并从实现交接链接该规格。恢复远端后按「当前待办」中的票 42 行发布完整规格与标签；本地编号不预占 GitHub 编号。决策票仍为 40 张，其中 39 张已解决或关闭、票 41 开放；另有 1 张就绪实现票，无认领。此记录仅表示规格已发布到本地跟踪器；未实现产品、未运行产品测试或真实模型、未提交／推送／写入 GitHub。

## P0 子票发布（2026-11-01，票 43–46）

用户调用 `to-tickets` 并回复「合适，确认」，批准四个纵向切片及串行阻塞边。已创建本地票 43／44／45／46，均为 `Type: task`、`Parent: 42`、`Status: ready-for-agent`、`Assignee: none`、`GitHub: none`、`Sync: pending`；阻塞分别为 none／43／44／45。总览已登记 1 张父规格与 4 张子票，下一本地编号为 47，当前实现前沿为票 43；父票 42 与地图正文、P0 验收清单保持不变。恢复 GitHub 后按上方逐票动作创建、建立关系并回读。本次仅发布本地任务，未开始产品实现或运行模型，未提交／推送／写入 GitHub。

## 票 43 本地实施（2026-11-01）

用户调用 `implement`＋`ub-mode` 实施票 43。新建分支 `codex/p0-43-desktop-gateway`（自 `main` `e7c47be5`），落地 Tauri 宿主、核心库 Project／Workspace、TS Gateway、控制通道握手、协议类型生成、平台接缝 ①② 与 `pnpm check` 检查入口；六项验收在本机 `tauri dev` 实测通过，证据与上游差异记在票 43 Delivery record。票 43 保持 `ready-for-agent` 与开放，Assignee 记本地会话；父票 42、地图、P0 阶段清单未改；票 44–46 未开始。上方「当前待办」票 43 行已补实施评论要求。代码与本地记录均未提交、未推送、未写 GitHub。

## 票 43 评审修复（2026-11-02）

用户要求按独立评审记录（`/private/tmp/durio43-review-k25bc18s/REPORT.md`，8 项）修复。修复内容为：应用数据区独占锁、UI 状态按序号合并、整组收束判定、解析错误不回显 token、spawn 失败时清理 socket、Gateway 收帧校验、平台操作收回接缝、日志单写入者。修复后 `pnpm check` 通过（49 个测试），Tauri 实机完成启动、第二实例拒绝、退出与再次启动检查。逐项证据、工具结果与剩余缺口记在票 43 的 Review fixes。上方「当前待办」票 43 行已补发布 Review fixes。票 43 保持开放，父票 42 未改，票 44–46 未开始；代码与本地记录均未提交、未推送、未写 GitHub。

## 票 43 第二轮复审修复（2026-11-02）

用户要求按第二轮复审记录（`/private/tmp/durio43-review2-_g9qmmdk/REPORT.md`）修复剩余 3 项：进程组探测的 EPERM 不再算作已收束（新增「未确认」收束结果）；认证通过、但元数据含控制 token 的 Hello 被拒绝；收帧验证器先校验类型，不再因转换未知对象而抛异常。修复后 `pnpm check` 通过（51 个测试），Tauri 实机完成启动、状态显示、⌘Q 退出与再次启动检查。逐项证据、工具结果、对上一轮变异等价表述的更正和剩余缺口记在票 43 的 Review fixes round 2。上方「当前待办」票 43 行已补发布该节。票 43 保持开放，父票 42 未改，票 44–46 未开始；代码与本地记录均未提交、未推送、未写 GitHub。

## 票 43 第三轮评审与本地收尾（2026-11-02）

第三轮独立 Standards／Spec 评审确认剩余 3 项闭合，新增实质发现均为 0。用户随后要求「进行收尾」；已将最终评审报告、候选清单、两张实机截图及校验值归档于 [票 43 交付目录](deliveries/43-desktop-gateway/README.md)，在票 43 追加 Closeout record 并更新总览。复用最终 51 项测试及已有实机证据，产品源码不变，不为收尾重跑检查。

CRAP 指标仍未满足且尚未取得明确的带缺口接受；票 43 保持开放，票 44 阻塞关系保留，不改父票 42、P0 清单或全局 tracker 规则。上方逐票同步动作已反映该边界。本次未暂存、提交、推送、合并或写 GitHub。

## 票 43 限定接受并本地关闭（2026-11-02）

用户明确接受票 43 已列明的五个函数的 CRAP 缺口，并要求以后修改这些函数时结合真实行为补测试或重构；接受只适用于本票，不修改全局 `ub-mode`，指标仍记未达标。本票已记 `State: closed`、`Resolution: accepted-with-gaps`，清除当前负责人，`Status` 保留实现分诊角色；详细原文与范围只在票 43 Closeout record 维护。

票 44 的前置已满足，仍保留对票 43 的依赖边，未认领、未实施；实现前沿更新为 44。交付目录说明及回执已更新，原始评审报告、候选清单和截图不改写。父票 42、票 45／46、P0 清单、全局 tracker 与 `ub-mode` 均不变。恢复远端后按上表发布接受记录并关闭票 43，回读后才标已同步；本次未写 GitHub、未暂存、提交、推送或合并。

## 本地提交（2026-11-02）

用户明确授权在当前分支按任务分别做本地 Git 提交，仍禁止 push、merge、发布和写 GitHub。已保存规划与拆票提交 `fbe3a2c5560024684fda7f27410eb515a12a8dae`、票 43 实现提交 `19266db1895a80bd84f6ecdbd19886f25614f071`；票 43 的实施、验收、限定接受、交付资产及票 44 前置已满足的记录随后单独提交。早期日志中的“未提交”保留为发生时的事实；当前以本节及逐票提交引用为准。

提交前核对 53 个产品文件与第三轮评审候选完全一致，复用已通过的 51 项测试及实机证据。自动生成的协议类型保留 4 处既有行尾空格，已在实现提交说明记录；其余产品文件空白检查通过。未开始票 44，无远端操作，`Sync` 仍为 pending；本地 commit 不等于 GitHub 已同步。

## 票 44 本地实施（2026-11-02）

用户调用 `implement`＋`ub-mode` 实施票 44，允许本地提交、禁止推送与写 GitHub。自 `7d64299e` 新建分支 `codex/p0-44-pi-reply-trace`，本地提交 `07ee12d8`、`f956947f`、`8e73a485`、`4b55374a`、`95fcc019`、`f427e13a` 及本记录提交。固定版本 Pi SDK 1.4.0 的 base URL 已经由宿主中继跑通，未启用 hooks 备选，票 11 无需补覆盖清单。`pnpm check` 通过（122 项），两轮 `tauri dev` 实机确认输入、回复与持久 Trace 详情；只用假上游与合成凭证，未调用真实模型。逐项证据、质量工具结果、评审处理与待用户确认事项记在票 44 Delivery record，截图归档于 `deliveries/44-pi-reply-trace/`。

票 44 保持 OPEN、待用户验收；父票 42、票 43 记录与 P0 阶段清单未改，票 45／46 未开始。上方逐票动作已补发布实施记录。未推送、合并、发布或写 GitHub。

## 票 44 评审修复（2026-11-02）

原执行会话因上下文占满退出，另一 Claude Code 本地会话按 `implement`＋`ub-mode` 接手独立评审修复。起点核对：分支 `codex/p0-44-pi-reply-trace`，HEAD＝已评审候选 `a45891f2`，工作区干净。本地提交 `c7126774`（R1：SP1、SP4、ST1、ST2）、`caeb94a0`（R2：SP2）、`ec8d8102`（R3：SP3）、`6a585f95`（补测试、修测试夹具竞态）、`78b8307e`（代码评审处理）及本记录提交。`pnpm check` 在 `78b8307e` 上通过（136 项）；`tauri dev` 在 `6a585f95` 上实机确认部分 usage、凭证回显脱敏与空流中断，截图 44-05～44-07 归档。只用假上游与合成凭证，未调用真实模型。

用户已接受的五项取舍、对原验收结论的更正（第 5、6 条在原候选上不成立，原文与证据保留）及待用户裁定项（拒绝含凭证的模型 ID）记在票 44。票 44 保持 OPEN、待独立复审；父票 42、票 43、P0 阶段清单未改，票 45／46 未开始。上方逐票动作已补发布内容。未推送、合并、发布或写 GitHub。

## 票 44 第二轮复审修复（2026-11-02）

新的 Claude Code 本地会话按 `implement`＋`ub-mode` 接手第二轮独立复审修复。起点核对：分支 `codex/p0-44-pi-reply-trace`，HEAD＝已评审候选 `2b063736`，工作区干净。本地提交 `e93ef568`（F1＝SP-R1／ST-R1：含凭证模型 ID 的拒绝原因不再带出凭证）、`5683e530`（F2＝SP-R2：只有 2xx 加 Responses 结果对象才算完成）、`9725ddf1`（补足区分用例）及本记录提交。`pnpm check` 在 `9725ddf1` 上通过（137 项）。本轮没有界面布局改动，未重新实机截图；只用假上游与合成凭证，未调用真实模型。

票 44 中 Review fixes 映射表的 SP4／ST1 对调已更正并留勘误；含凭证模型 ID 的拒绝按用户决定保留，已移出待裁定。票 44 保持 OPEN、待独立复审；父票 42、票 43、P0 阶段清单未改，票 45／46 未开始。上方逐票动作已补发布内容。未推送、合并、发布或写 GitHub。

## 票 44 最终独立复审与本地收尾（2026-11-02）

固定范围 `2b06373699f9fee22ae0971888cc43e7e8690c49 → 27e4a3271d5ef06230189bcea97c3fd9bb5b6f28` 的独立 Standards／Spec 复审均为 0 项当前缺陷、0 项可选建议，F1／F2 与编号勘误闭合。用户在收到结论后要求「进行收尾」，据此在本票范围内接受候选并本地关闭票 44，清除当前负责人；详细接受范围与限制只在责任票 Closeout record 维护。

最终复审汇总、103 文件候选清单及 F1／F2 原始 RED、最终 137 项检查和质量工具输出已按原字节归档至 `deliveries/44-pi-reply-trace/`，由 artifact-receipt.json 记录来源与哈希。旧截图、旧失败和 TDD 偏差不改写，不把变异工具原误报当作真实杀死，也不把旧截图升级为最终 SHA 的新实机观察。本次只改本地记录和归档，复用产品检查，产品代码与测试不变。

票 45 前置已满足，仍保留 blocked-by 44，未认领、未实施；票 46 仍等待票 45。父票 42、票 43 和 P0 阶段清单不变。沿用本地提交授权，未推送、合并、发布、写 GitHub 或调用真实模型；GitHub 尚未创建票 44，Sync 仍为 pending。恢复远端后按上表发布并关闭，回读后才标已同步。

## 票 45 本地实施（2026-11-02）

用户调用 `implement`＋`ub-mode` 实施票 45，允许本地提交，禁止推送、合并、发布与写 GitHub。自 `5706fa78` 新建分支 `codex/p0-45-host-shell-roundtrip`，本地提交 `dc22a07d`、`73767d45`、`db644ad1`、`221020e8`、`c600f3c3`、`ee29ddce`、`4d216602`、`9c4c4748`、`eba86ff6`、`ead9152a`，评审修复 `26bf9ff1`、`14d2adf3`、`e92a57c2`、`ff6ff748`，及本记录提交。新增 `crates/supervisor`、核心库迁移 5／6、控制协议 v3；Pi SDK 1.4.0 的唯一工具 `bash` 经宿主与每 Run 执行监督器执行。`pnpm check` 174 项通过；`tauri dev` 演示（`eba86ff6`）与评审修复后复验（`e92a57c2`），本机开发数据区迁移前均已复制备份。三轮全新上下文独立评审的发现已处理或说明不采纳。只用假上游与合成凭证，未调用真实模型。

票 45 保持 OPEN、待用户验收；父票 42、票 43／44 记录与 P0 阶段清单未改，票 46 未开始。上方逐票动作已更新。未推送、合并、发布或写 GitHub。

## 票 45 第二轮独立评审修复（2026-11-02）

Claude Code 本地会话按 `implement`＋`ub-mode` 接手已评审候选 `18ded536`（工作区干净、无漂移），修复 R1（ST-01、SP-01／ST-05）、R2（SP-02／ST-02）、R3（ST-03）；ST-04 历史 TDD 偏差保留披露。本地提交 `a2303745`、`3a7bc711`、`0ca2da41`、`e5476967`、`e6bdd9ad`、`d0ab9a54`、`3c876d08`、`2209d4ca`（流程内 code-review 候选）、`8e5bc416`（处理评审后的代码候选）及本记录提交。核心库第 7 条迁移、控制协议 v4。R3 读取接缝由用户裁定（同一 Unix socket 地址上的读取短连接、每 Run 读取 token），已补入票 21「帧与载荷」与票 25「Provider 布局与凭证」，两票保持 CLOSED，上表已登记澄清评论。`pnpm check` 195 项通过；流程内全新上下文 code-review（Standards／Spec）已处理；`tauri dev` 复验（开发数据区 v6→v7，迁移前备份）。只用假上游与合成凭证，未调用真实模型。

票 45 保持 OPEN、待独立复审与用户验收；父票 42、票 43／44 与 P0 阶段清单未改，票 46 未开始。上方逐票动作已更新。未推送、合并、发布或写 GitHub。

## 票 45 独立复审 F1／F2 修复（2026-11-02）

Claude Code 本地会话按 `implement`＋`ub-mode` 接手已评审候选 `04dafc1f`（产品代码 `8e5bc416`；HEAD 一致、工作区干净、无漂移），修复 F1（SP-R01／ST-R01：Run 停止／结束与最终派发串行化，边界先于核心库记录）与 F2（SP-R02／ST-R02：握手失败保留已收到的停止请求）。本地提交 `20932834`、`fc59c606`（流程内 code-review 冻结候选）、`5b05e15d`（处理 Spec P2）、`ca39df83`（补测，最终代码候选）及本记录提交。`pnpm check` 203 项通过；流程内全新上下文 code-review（Standards／Spec）已处理；未做 `tauri dev` 复验（理由见票 45）。中继自身检测到的缺口仍先写核心库再移动派发边界，作为剩余限制交独立复审／用户裁定。只用假上游与合成凭证，未调用真实模型。

票 45 保持 OPEN、待独立复审与用户验收；父票 42、票 43／44 与 P0 阶段清单未改，票 46 未开始。上方逐票动作已更新。未推送、合并、发布或写 GitHub。

## 票 45 第二次独立复审剩余 F1 修复（2026-11-02）

Claude Code 本地会话按 `implement`＋`ub-mode` 接手已评审候选 `7f23fa7e`（产品代码 `ca39df83`；HEAD 一致、工作区干净、无漂移），修复第二次独立复审判定的剩余 F1（SP-R01／ST-R01，P1）：中继自身检测到的缺口改为先同步撤销派发资格（宿主与中继共享 `DispatchGate`），再关端点、写缺口、发通知。本地提交 `f96f4321`（最终代码候选）及本记录提交。`pnpm check` 207 项通过；流程内全新上下文 code-review（Standards／Spec）无需改代码；未做 `tauri dev` 复验（理由见票 45）。F2 与此前已闭合项未重做。只用假上游与合成凭证，未调用真实模型。

票 45 保持 OPEN、待独立复审与用户验收；父票 42、票 43／44 与 P0 阶段清单未改，票 46 未开始。上方逐票动作已更新。未推送、合并、发布或写 GitHub。

## 票 45 最终独立复审与本地收尾（2026-11-02）

固定范围 `7f23fa7e77914f5507ac277c39a65d767da14f0e → a63a33a3ad0b4908cb21fe990c6768749ee86e54` 的外部独立 Standards／Spec 复审确认剩余 F1（SP-R01／ST-R01）闭合。Standards 0 项硬违规、1 项可选命名 P3；Spec 0 项，无阻塞。用户收到结论后回复「进行收尾」，据此接受候选 `a63a33a3`（产品代码 `f96f4321`）并本地关闭票 45，清除负责人；详细接受范围、历史偏差与保留限制只在票 45 Closeout record 维护。

第十轮外部评审、123 文件候选清单与归档回执已归入 `deliveries/45-host-shell-roundtrip/`；复用已核对的 207 项通过记录和既有原始证据，本次只改本地文档与归档，产品代码、测试、原始输出及截图不变。旧截图不升级为最终候选实机证据；无效夹具运行原始输出未保存的事实与变异工具误报保留。

票 46 前置已满足，保留 blocked-by 45，未认领、未实施、未配置实际服务或发起真实调用。父票 42、票 43／44、决策地图与 P0 阶段验收表不变。沿用本地提交授权，未推送、合并、发布或写 GitHub；票 45 的 GitHub 状态仍为 not-created、Sync 为 pending。恢复远端后按上表创建、发布并关闭，回读后才标已同步。

## 票 46 本地认领（2026-11-02）

用户调用 `implement`＋`ub-mode` 实施票 46，允许本地提交，禁止推送、合并、发布与写 GitHub。自 `11ceca2c` 新建分支 `codex/p0-46-opendesign-acceptance`，本地会话认领（`Assignee` 已记）。票 46 保持 `ready-for-agent`、`Blocked by: 45`、父票 42；父票 42 与 P0 阶段清单此时未改。上方逐票动作待补发布认领与实施记录。未推送、合并、发布或写 GitHub。

## 票 46 本地实施与真实验收（2026-11-03）

本地提交 `076de917`（中继启用 native-tls 以连接 https 上游；传输错误记录原因链；假上游可选 https 监听）及本记录提交。`pnpm check` 208 项通过。用户提供 env 文件并要求启动时 `source`（内容未读取），`tauri dev` 中完成一次真实 Run（`01a19d18-cd09-75fd-93a1-5868f2cf0cca`，OpenDesign · `deepseek-v4.1-flash`，经本机中继，含工具往返两次 ModelRequest）。`docs/acceptance/stages/p0.md` 结果表登记五行通过，`support-matrix.md` 更新对应两条。票 46 保持 `ready-for-agent`、开放，待独立复审与用户验收；父票 42 未改。上方逐票动作待补发布 Delivery record 与 P0 结果。未推送、合并、发布或写 GitHub。

## 票 46 最终独立复审、记录修正与本地收尾（2026-11-03）

固定范围 `11ceca2c1cc418d057aae98271b30518b94fa7db → 47b4ab38de402aa04f60cc4537cc29ad7d339286` 的两路独立复审未发现产品实现缺陷；Standards 0 项，Spec 的截图说明 P3 与主审补充的当前状态 P3 已在收尾修正。用户同意修正并回复「可以，帮我收尾吧」，据此接受 `47b4ab38`（产品代码 `076de917`），票 46 本地记 closed／completed，清除负责人；详细接受范围只在责任票 Closeout record 维护。

复审、134 文件候选清单与归档回执保存于 `deliveries/46-opendesign-p0-acceptance/`。复用已核对的 208 项通过和 2026-11-03 的真实 Run；本次只改文档与归档，P0 表只更正截图引用，产品代码、依赖、测试、原始检查、真实回读与截图均不变。最初 RED 输出未归档的证据缺口、开发环境继承凭证等已披露限制保留；未再次调用模型或读取 env。

P0 四张子票均已本地接受关闭，父票 42 保持开放，P1 未启动。上方票 46 远端动作已更新，但本次未推送、合并、发布或写 GitHub；GitHub 状态仍为 not-created、Sync 为 pending，恢复后按清单发布并回读。

## P1 实施规格发布（2026-11-03，票 47）

用户调用 `to-spec`，要求基于 `ea2f5b476cbb3ca5d4707e85a0babd9bfc46528b`，依据票 02、票 40、实现交接与 P1 阶段清单，核对现有实现与 P1 的差距并发布本地规格。已创建 [47：P1 创建并运行](issues/47-p1-create-and-run.md)，标 `ready-for-agent`、State open、Assignee none、GitHub none、Sync pending；父票为地图、Blocked by 46（已完成），不以开放的 P0 父规格票 42 或 P2 Git 讨论票 41 增加前置。

规格复用 P0 的 Pi／Gateway、HTTPS 中继、宿主 shell、持久 Trace、同步停止和检查资产；明确工作台、文件保护、权限／Seatbelt、终端与开发服务器、Verification、恢复及 Tier A 的差距，映射既有 18 行 P1 验收。采用票 40 当前收口，不恢复无障碍门槛、执行卷、受控出口、别名检测、Tier B 或额外性能验收。现有原型和 P0 证据按适用范围复用，不作为 P1 已通过。

README 增加 P1 入口、下一编号改为 48，并更正尾部遗留的票 46 活动认领说明；实现交接补 P1 规格链接及 P0 已验证事实。没有创建实现子票、开始产品实现、运行产品测试或真实模型、读取凭证、修改父票 42／已关闭 P0 票、修改 P1 阶段清单或作出新产品选择。本次只写本地规格与索引，未提交、未推送、未写 GitHub。

## 环境维护与入口整理（2026-11-03，retro 1–4）

用户授权优化检查证据、并发回归、文档检查与本地 hook、状态／聊天回读。README 当前状态压缩为事实与链接，票 43–46 的原始交付目录、评审及接受记录保持不变；P1 29 张子票仅为待确认草案，未发布、未实施。本轮不修改任何远端状态；后续同步索引时采用当前摘要，历史继续引用责任票与交付目录。此前普通 Prettier 命令忽略 Markdown 的问题由独立文档检查入口纠正，过去的 exit 0 不追认为实际检查过文件。

## P1 子票 48–76 本地发布（2026-11-03）

用户确认按 29 张票的方案发布本地子票并更新索引／SYNC，同时限定父票 47 不变、不开始实现、不推送或写 GitHub。本次已按下表一票一文件发布，全部为 `Type: task`、`Status: ready-for-agent`、`State: open`、`Assignee: none`、`Parent: 47`、`Stage: P1`、`GitHub: none`、`GitHub last known: not-created`、`Sync: pending`。没有认领、实施、验收、关闭或远端操作。

恢复远端后依当次同步授权执行：先核对父票 47 的真实映射，再按编号顺序创建／复用各子票，发布完整正文与标签，保持 OPEN、无负责人，建立原生父子关系和下表直接 blocked-by 边；不补传递重复边。逐项回读正文、标签、状态、负责人、映射及关系后才标记同步，重试复用已创建映射。父票 47 的正文和开放状态不因子票发布被改写或关闭；本次本地文件保持原字节。

| 本地子票                                                                         | 父票 | 直接 Blocked by                                                                                                         | 远端待办                     |
| -------------------------------------------------------------------------------- | ---- | ----------------------------------------------------------------------------------------------------------------------- | ---------------------------- |
| [48：升级数据前自动快照](issues/48-upgrade-snapshot.md)                          | 47   | none                                                                                                                    | 待创建／映射、正文与关系回读 |
| [49：打开目录进入工作台](issues/49-open-workspace.md)                            | 47   | none                                                                                                                    | 待创建／映射、正文与关系回读 |
| [50：打开、编辑并保存文件](issues/50-edit-and-save.md)                           | 47   | [49](issues/49-open-workspace.md)                                                                                       | 待创建／映射、正文与关系回读 |
| [51：保护脏缓冲与外部修改](issues/51-buffer-and-external-changes.md)             | 47   | [48](issues/48-upgrade-snapshot.md)、[50](issues/50-edit-and-save.md)                                                   | 待创建／映射、正文与关系回读 |
| [52：文件树操作与项目搜索](issues/52-file-tree-and-search.md)                    | 47   | [51](issues/51-buffer-and-external-changes.md)                                                                          | 待创建／映射、正文与关系回读 |
| [53：建立写入前基线与 Change Batch](issues/53-change-batch-baseline.md)          | 47   | [48](issues/48-upgrade-snapshot.md)、[49](issues/49-open-workspace.md)                                                  | 待创建／映射、正文与关系回读 |
| [54：登记项目工具链](issues/54-register-toolchain.md)                            | 47   | [48](issues/48-upgrade-snapshot.md)、[49](issues/49-open-workspace.md)                                                  | 待创建／映射、正文与关系回读 |
| [55：在授权范围内隔离执行命令](issues/55-authorized-seatbelt-command.md)         | 47   | [53](issues/53-change-batch-baseline.md)、[54](issues/54-register-toolchain.md)                                         | 待创建／映射、正文与关系回读 |
| [56：重复提交与重连不重复执行](issues/56-durable-command-replay.md)              | 47   | [55](issues/55-authorized-seatbelt-command.md)                                                                          | 待创建／映射、正文与关系回读 |
| [57：处理越界审批与保存规则](issues/57-scoped-approvals.md)                      | 47   | [56](issues/56-durable-command-replay.md)                                                                               | 待创建／映射、正文与关系回读 |
| [58：暂停与明确继续](issues/58-pause-and-resume.md)                              | 47   | [57](issues/57-scoped-approvals.md)                                                                                     | 待创建／映射、正文与关系回读 |
| [59：撤销授权与停止进程树](issues/59-revoke-and-stop-tree.md)                    | 47   | [57](issues/57-scoped-approvals.md)                                                                                     | 待创建／映射、正文与关系回读 |
| [60：同一任务多轮对话与上下文快照](issues/60-turn-context-snapshots.md)          | 47   | [52](issues/52-file-tree-and-search.md)、[56](issues/56-durable-command-replay.md)                                      | 待创建／映射、正文与关系回读 |
| [61：Pi 完成真实编码工具循环](issues/61-pi-coding-tools.md)                      | 47   | [58](issues/58-pause-and-resume.md)、[59](issues/59-revoke-and-stop-tree.md)、[60](issues/60-turn-context-snapshots.md) | 待创建／映射、正文与关系回读 |
| [62：按实际版本审阅与接受改动](issues/62-version-bound-review.md)                | 47   | [51](issues/51-buffer-and-external-changes.md)、[55](issues/55-authorized-seatbelt-command.md)                          | 待创建／映射、正文与关系回读 |
| [63：按检查点拒绝与恢复改动](issues/63-checkpoint-restore.md)                    | 47   | [59](issues/59-revoke-and-stop-tree.md)、[62](issues/62-version-bound-review.md)                                        | 待创建／映射、正文与关系回读 |
| [64：使用交互终端运行命令](issues/64-interactive-terminal.md)                    | 47   | [59](issues/59-revoke-and-stop-tree.md)                                                                                 | 待创建／映射、正文与关系回读 |
| [65：启动开发服务器并打开浏览器](issues/65-development-server.md)                | 47   | [64](issues/64-interactive-terminal.md)                                                                                 | 待创建／映射、正文与关系回读 |
| [66：将服务接管为 Background Job](issues/66-background-job-handoff.md)           | 47   | [65](issues/65-development-server.md)                                                                                   | 待创建／映射、正文与关系回读 |
| [67：生成并执行 Verification Plan](issues/67-verification-plan.md)               | 47   | [61](issues/61-pi-coding-tools.md)                                                                                      | 待创建／映射、正文与关系回读 |
| [68：判断完成、复用证据与有限修复](issues/68-verification-and-bounded-repair.md) | 47   | [63](issues/63-checkpoint-restore.md)、[67](issues/67-verification-plan.md)                                             | 待创建／映射、正文与关系回读 |
| [69：持久配置模型服务与 Keychain 凭证](issues/69-model-settings-keychain.md)     | 47   | [48](issues/48-upgrade-snapshot.md)、[49](issues/49-open-workspace.md)                                                  | 待创建／映射、正文与关系回读 |
| [70：配置变更、重试与发送边界生效](issues/70-model-send-policy.md)               | 47   | [59](issues/59-revoke-and-stop-tree.md)、[69](issues/69-model-settings-keychain.md)                                     | 待创建／映射、正文与关系回读 |
| [71：重开后查询历史与完整 Trace](issues/71-history-and-trace.md)                 | 47   | [60](issues/60-turn-context-snapshots.md)、[70](issues/70-model-send-policy.md)                                         | 待创建／映射、正文与关系回读 |
| [72：崩溃后核对活动并明确恢复](issues/72-crash-reconciliation.md)                | 47   | [66](issues/66-background-job-handoff.md)、[71](issues/71-history-and-trace.md)                                         | 待创建／映射、正文与关系回读 |
| [73：关窗继续与协调退出](issues/73-window-and-quit.md)                           | 47   | [72](issues/72-crash-reconciliation.md)                                                                                 | 待创建／映射、同步及关闭回读 |
| [74：交付可双击的 Tier A 开发构建](issues/74-tier-a-development-build.md)        | 47   | [73](issues/73-window-and-quit.md)                                                                                      | 待创建／映射、正文与关系回读 |
| [75：展示有来源的费用与结果率](issues/75-usage-cost-and-results.md)              | 47   | [68](issues/68-verification-and-bounded-repair.md)、[71](issues/71-history-and-trace.md)                                | 待创建／映射、正文与关系回读 |
| [76：完成 P1 固定样本与阶段验收](issues/76-p1-stage-acceptance.md)               | 47   | [74](issues/74-tier-a-development-build.md)、[75](issues/75-usage-cost-and-results.md)                                  | 待创建／映射、正文与关系回读 |

索引中的 18 行验收分配只对应既有 P1 清单，没有修改门槛或登记产品通过。当前结构性前沿为 48、49；下一本地编号为 77。父票 42、47、既有 P0 交付证据及本轮开始前的环境维护代码不在本次修改范围。

## 环境优化本地提交（2026-11-03，retro 1–4）

用户授权将 retro 优化、P1 规格和子票按任务分别做本地提交，禁止推送与写 GitHub，当前会话不实施票 48。本项只提交检查证据工具、真实中继并发测试夹具、Markdown 检查／本地 hook、紧凑状态入口与聊天摘要投影及其维护材料。P1 规格、实现子票由后续独立提交保存。

检查与独立复核见[维护记录](../retro-2026-11-03/README.md)；用户级 retro 不在 Git 仓库，安装后的两份 Markdown 原字节和哈希快照纳入本次归档，详见[本地提交说明](../retro-2026-11-03/local-commit.md)。原有失败、旧候选、P0 证据和限制保留；本地提交不代表远端同步或 P1 实施。

## P1 规格的本地提交（2026-11-03）

按用户本轮明确授权，将父规格票 47、实现交接和对应索引独立本地提交。父票 47 保持发布时原字节，未认领或开始实现；上一节“未提交”为规格发布时的历史状态。P1 子票由下一独立提交保存；不推送、不写 GitHub。

## P1 子票的本地提交（2026-11-03）

按用户明确授权，保存 48–76 的 29 张本地实现子票、直接依赖与索引／同步清单，和前两项任务分别提交：retro 为 `048e195aec3b747a836317fcc99e70f233717a41`，P1 父规格为 `faf6fbad626705f762e41afc2603ed242b125dcd`；本节随第三个子票提交保存，其 SHA 以 Git 历史和最终交接回读为准。父票 47 原字节不变，全部子票仍 ready-for-agent／open、无负责人、未实施。

retro 代码提交的本地 pre-commit 已运行 `pnpm check`，232 项通过；规格和子票为纯文档提交，hook 检查实际暂存内容及格式配置。原始测试日志／review.diff 中的行尾空格及结尾空行按原字节保留；源码和受维护文档的差异检查通过，不清洗原始证据。较早“未提交”记录继续表示各阶段发生时的状态。

当前会话仅准备票 48 的执行交接，不认领或开始实现；未推送、未写 GitHub，所有 Sync 保持 pending。本地提交与任务实现、独立复审、用户验收、关闭和远端同步分别记录。

## 票 48 本地实施（2026-11-03）

用户调用 `implement`＋`ub-mode` 实施票 48，允许本地实现与提交，禁止推送、合并、发布与写 GitHub，完成后交回独立复审与用户验收、不关闭本票、不改父票 47。自 `a2672fa7` 新建分支 `codex/p1-48-upgrade-snapshot`，本地提交 `1f54500f`（票外：证据工具把 cargo 测试失败误判为编译错误的修复）、`92cfd743`、`15e0f6a4`、`0ed428cc`、`6b29e14c`、`900f8f2b` 及本记录提交。实现迁移前 `VACUUM INTO` 快照、单事务迁移、较新 schema 只读拒绝、异常退出标记与 `quick_check`、阻止启动与启动诊断面板；协议新增 `StartupReport` 等类型（控制通道协议版本不变）。`pnpm check` 253 项通过；隔离 `HOME` 下实机观察升级、强杀重开与较新 schema 阻止。只用临时数据区与合成记录，未触碰真实数据区、凭证或模型。逐项证据、质量工具、限制见[票 48 Delivery record](issues/48-upgrade-snapshot.md#delivery-record2026-11-03本地提交未推送待独立复审与用户验收)与[交付目录](deliveries/48-upgrade-snapshot/README.md)。

恢复远端后：在创建／映射票 48 的基础上发布 Delivery record，保持 OPEN 与认领人，回读后标记同步。代码提交不随同步授权推送。

## 票 48 review-1 修复（2026-11-03）

用户调用 `implement`＋`ub-mode`，按独立复审 review-1 修复票 48 的两项产品缺陷与一项图注问题，允许本地实现与提交，禁止推送、合并、发布与写 GitHub，不关闭票 48、不改父票 47。自 `4baa8241` 本地提交 `645bf36b`（评审材料归档）、`4a412656`（R1：退出标记整体替换，锁文件不再改写）、`8142ee9f`（R2：`WriteOpenFailed` 保留已完成的核对、版本与快照）、`abdb7001`（CRAP 整理）、`3de03a83`（变异存活补断言）及本记录提交。最终代码候选的 `pnpm check` 260 项通过。逐项触发、修复、闭合证据与剩余问题见[票 48 Review fixes](issues/48-upgrade-snapshot.md)与[交付目录](deliveries/48-upgrade-snapshot/README.md#review-1-修复材料)。

恢复远端后：随票 48 的 Delivery record 一并发布 Review fixes，保持 OPEN 与认领人，回读后标记同步。代码提交不随同步授权推送。

## 票 48 review-2 残留修复（2026-11-03）

用户调用 `implement`＋`ub-mode`，按独立复审 review-2 修复 R2 相邻分支丢失已完成核对的两种触发（异常退出后的已有空库；核对之后版本读取／解释失败），并更正 review-1 中「无法诚实触发」的判断；允许本地实现与提交，禁止推送、合并、发布与写 GitHub，不关闭票 48、不改父票 47。自 `b277a814` 本地提交 `731701fe`（评审材料归档）、`fdc0bbdc`（`inspect` 分别返回核对结果与既有库；新增 `StoreStartup::VersionUnreadable`）、`059becf6`（视图：异常退出的新数据区不再说「上次正常退出」，超出两条分支、单独提交）、`cc27fb32`（CRAP 整理）、`5824968c`（变异存活补边界用例）及本记录提交。最终代码候选 `pnpm check` 267 项通过。逐项触发、修复、闭合证据与剩余问题见[票 48 Review fixes（review-2）](issues/48-upgrade-snapshot.md)与[交付目录](deliveries/48-upgrade-snapshot/README.md#review-2-残留修复材料)。

恢复远端后：随票 48 的 Delivery record 与 review-1 Review fixes 一并发布 review-2 记录，保持 OPEN 与认领人，回读后标记同步。代码提交不随同步授权推送。

## 票 48 review-3 收尾（2026-11-03）

独立复审 review-3（范围 `b277a814`→`176c206e`）：Standards 0 项；Spec 确认 A／B 已闭合、无剩余产品缺陷，唯一 P3 为 `059becf6` 超出 review-2 限定范围。用户于 2026-11-03 明确接受保留 `059becf6`（只接受「无核心库文件＋异常退出」时的核对说明修正）；这是事后接受，不是整票验收，也不授权关闭、合并或发布。Claude Code 本地会话按 `implement`＋`ub-mode` 自 `176c206e` 只做记录与归档：review-3 材料原样复制到[交付目录 review-3](deliveries/48-upgrade-snapshot/README.md#review-3-材料)，结论与接受记录见[票 48 Review-3 收尾](issues/48-upgrade-snapshot.md#review-3-收尾2026-11-03)。代码候选仍为 `5824968c`，没有产品、测试、依赖或构建配置改动；复用该候选 `pnpm check` 267 项 PASS 与 review-3 报告，本轮只运行文档与差异检查。票 48 仍 open，父票 47 未改；未推送、合并或写 GitHub。

恢复远端后：随票 48 既有记录一并发布 Review-3 收尾与用户接受记录，保持 OPEN 与认领人，回读后标记同步。代码提交不随同步授权推送。

## 票 48 本地接受与关闭（2026-11-03）

用户在 review-3 的 P3 范围接受已登记、`c82c121b` 纯记录提交核对通过后要求「进行收尾」。接受绑定 `c82c121b6ffccec787840fe3b8a22961dab0f89c`，产品代码仍为 `5824968c5779a53f463d4c25239fa986547067fc`。本地票 48 已设为 `closed／completed`、清除负责人；五项验收按既有证据映射接受，未验证项及历史缺口保留，不等于整个 P1 通过。详见[票 48 Closeout record](issues/48-upgrade-snapshot.md#closeout-record2026-11-03本地接受与关闭)及[收尾核对报告](deliveries/48-upgrade-snapshot/closeout-review/REPORT.md)。本轮只更新记录与归档，沿用本地提交授权；未推送、合并、发布或写 GitHub，父票 47 原字节不变，票 49 独立 worktree 不动。

**后续同步以本节为票 48 的最新状态：** 前文要求保持 OPEN 的段落保留为当时历史。远端恢复并获同步授权后，创建票 48 的真实映射（当前仍为 `GitHub: none`），发布 Delivery record、review-1／review-2 修复、review-3 原评审、`059becf6` 事后范围接受和本次 Closeout record，再以 completed 关闭并回读。父票 47 保持开放；不以同步授权推送代码或合并票 49。

## 票 49 本地实施（2026-11-03）

用户调用 `implement`＋`ub-mode` 实施票 49，允许在独立 worktree 新建分支、本地实现与提交，禁止推送、合并、发布与写 GitHub；完成后交回独立复审与用户验收，不关闭本票、不改父票 47、不修改票 48 的实现与记录。自 `4baa8241` 新建分支 `codex/p1-49-open-workspace`（worktree `/Users/nineofour/.codex/worktrees/durio-p1-49-open-workspace/Durio-desktop`），本地提交 `674af331`、`02e14940`、`a69479f1`、`ee449c18`、`b253772b`、`0b602a0b`、`1d6897fa` 及本记录提交。实现系统目录面板打开流程、禁区与目录可用性核对、当前 Workspace（核心库迁移 8）、受理 Run 前的目录核对与工作台界面；协议新增 `WorkspaceView` 等类型（控制通道协议版本不变），新增依赖 `rfd`。`pnpm check` 通过（宿主 171、前端 48 等）；隔离 `HOME` 下实机确认面板选择与取消、重复打开、拒绝、重启后保留当前 Workspace、目录移走后宿主拒绝 Run，以及 TCC 拒绝与重新选择后的恢复（面板与授权窗由用户手动操作）。只用临时数据区、合成目录与不可达的合成模型配置，未触碰真实数据区内容、凭证或模型。逐项证据、质量工具、限制与整合注意见[票 49 Delivery record](issues/49-open-workspace.md#delivery-record2026-11-03本地提交未推送待独立复审与用户验收)。本节是票 49 分支上的记录，整合时须与票 48 分支对本文件的并发更新合并保留。

恢复远端后：在创建／映射票 49 的基础上发布 Delivery record，保持 OPEN 与认领人，回读后标记同步。代码提交不随同步授权推送。

## 票 49 复审修复（2026-11-03）

协调者对票 49 候选 `edae5e18`（代码 `1d6897fa`）的独立复审提出 3 项 P2、1 项 P3：同路径新目录继承旧身份（F1）、基础历史登记失去生产查询入口（F2）、核对完成到写库之间目录失效仍登记为成功（F3）、主题 README 仍称 49 未认领（F4）。用户授权在原 worktree 修复并本地提交，禁止推送、合并、发布与写 GitHub，不关闭本票、不改父票 47、不动票 48。本地提交 `0d615c0d`（归档复审材料）、`882fde21`（F1：目录身份与迁移 9）、`942dc938`（F2：只读 `list_workspaces`）、`4417b07c`（F3：写库前再确认）、`84d2288e`（平台身份测试补充）、`ff1ca78e`（协议注释，最终代码候选）及本记录提交。最终 `pnpm check` 通过；本轮无新的实机观察。逐项证据、目录身份方案、旧记录处理、勘误与整合注意见[票 49 Review-1 fixes](issues/49-open-workspace.md#review-1-fixes2026-11-03本地提交未推送待复审)。本节是票 49 分支上的记录，整合时须与票 48 分支对本文件的并发更新合并保留。

恢复远端后：随票 49 的 Delivery record 一并发布 Review-1 fixes，保持 OPEN 与认领人，回读后标记同步。代码提交不随同步授权推送。

## 票 49 第二轮复审修复（2026-11-03）

协调者对票 49 候选 `065b043b`（代码 `ff1ca78e`）的 review-2 提出 3 项 P2，F2、F4 已闭合：

- R1：只改时间，同一目录就被认成「被替换」。
- R2：同一挂载路径换挂另一个卷后，沿用了旧 Workspace。
- R3：写库前目录已不可读，仍登记成功。

用户授权在原 worktree 修复并本地提交，禁止推送、合并、发布与写 GitHub，不关闭本票、不改父票 47、不动票 48 与主工作区。本地提交：

- `2b5dbcb4`：归档复审材料。
- `a6698771`：R3，写库前确认可读性，并呈现这次读取的结果。
- `70b35333`：R1／R2，目录身份改为卷 UUID＋对象编号，迁移 10 只加列，最终代码候选。
- 本记录提交。

用户裁定：不提供持久对象编号的卷（exFAT、FAT 等）上的目录，打开时拒绝。旧记录（v7／v8，以及新增的 v9）重开必建新 Workspace 的 AC2 兼容例外仍待用户接受。本轮没有新的实机观察。逐项证据、身份方案、剩余风险与整合注意见[票 49 Review-2 fixes](issues/49-open-workspace.md#review-2-fixes2026-11-03本地提交未推送待复审)。本节是票 49 分支上的记录，整合时须与票 48 分支对本文件的并发更新合并保留。

恢复远端后：随票 49 的 Delivery record、Review-1 fixes 一并发布 Review-2 fixes，保持 OPEN 与认领人，回读后标记同步。代码提交不随同步授权推送。

## 票 49 第三轮复审收尾（2026-11-03）

review-3 固定范围 `065b043b → 386451bf`，代码 `70b35333`；R1–R3 闭合，无新增产品缺陷。用户后续明确接受 v7／v8／v9 旧记录的 AC2 兼容例外，保留当前实现，并要求直接收尾。Standards 保留已披露、非阻塞的 P3；详细裁定与边界只维护在[票 49 Review-3 closeout](issues/49-open-workspace.md#review-3-closeout)，[交付归档](deliveries/49-open-workspace/review-3/README.md)保留两路原报告与后续接受记录。

恢复远端后追加发布本节对应的 Review-3 closeout，保留历史报告的待接受结论及后续明确接受的时间关系，保持 OPEN 与现有认领人；回读后再标记同步。本次仅本地记录提交，不推送代码、不合并、不发布、不写 GitHub，也不构成整票验收或父票 47 改动。本节属于票 49 分支，整合时保留票 48 分支的并行更新。

## 票 48／49 本地整合与验收准备（2026-11-03）

用户明确授权在独立 worktree 用 implement 整合、验证和准备票 49 验收，允许本地提交，不推送、不合并主线、不启动票 50，完成后交用户验收。来源固定为票 48 `1450807e` 与票 49 `6b505dc5`。票 48 的 completed 关闭及票 49 的旧记录兼容接受均保留；票 49 本轮保持 open，父票 47 不变。材料见[整合记录](integrations/48-49-2026-11-03/README.md)。

恢复远端后按两票各自记录顺序同步历史，再追加本次整合材料入口；本轮不执行远端同步或自动关闭票 49。

本次整合交付补记：代码候选 `495c27f0`，原始全量检查 331 passed（SOURCE_CHANGED 的 Git 身份变化已单独审计）、显式镜像 2 passed，独立 Standards／Spec 均无新增发现；验收入口与 6 张当前构建截图已保存。票 48 保持 closed/completed，票 49 保持 open、等待用户验收，票 50 未启动。详细结果仅维护在上方整合材料与票 49 追加记录。

## 票 49 本地接受与关闭（2026-11-03）

用户明确接受整合候选 `f97abc15e5da99888b39c47c2acbd944107b7d06`（代码 `495c27f0`），按已披露边界完成票 49 本地收尾与关闭，允许本地提交；不推送、不合并主线、不启动票 50。当前票 49 为 closed/completed、Assignee none；详细范围及保留项只维护在[票 49 Closeout record](issues/49-open-workspace.md#closeout-record)。上方 open／待验收记录保留为当时事实，以此处后续明确接受更新当前状态。

恢复远端且获授权后，依序发布全部实施、复审、兼容接受、整合与本次 Closeout record，随后以 completed 关闭并回读，清除负责人；这取代历史阶段的“保持 OPEN”动作，不删除那些阶段的原始记录。票 48 的既有关闭不变；父票 47 与票 50 不改。当前不执行任何远端同步。

## P1 剩余票 50–76 实施启动（2026-11-03）

用户授权在新集成分支 `codex/p1-remaining`（基线 `d8b8edea`）完成 50–76 的实现、整合与验证，取代此前「不启动票 50」的阶段限制。首批认领 50、53、54，每票独立分支与 worktree。仅本地记录：未推送、未写 GitHub；恢复远端后按逐票记录发布认领、实施与收尾，再同步状态并回读。父票 47 不改。

## 票 54 本地实施、整合与关闭（2026-11-03）

票 54 实施（`be9c1279`..`81edd161`，记录 `3ad5c9fa`）经快进合入集成分支（`35a005ae`，合并树 `pnpm check` 通过），协调者核对后本地 closed／completed、清除认领；交接事项登记于票 55、74。恢复远端后发布认领、实施、Closeout record，再以 completed 关闭并回读。未推送、未写 GitHub。

## 票 53 整合与票 55 认领（2026-11-03）

票 53 实施（`b5510963`..`6157146b`，记录 `514bd3de`）经合并 `8bf5359d` 进入集成分支（`47d8c59f`），因缺原生观察保持 open。票 55 据已整合接口认领实施，53 关闭前 55 不关闭。仅本地记录，未推送、未写 GitHub。

## 票 50 整合与关闭、票 51 认领（2026-11-03）

票 50 实施（`4c60415c`..`ae0ea6c4`，记录 `fd4d9239`）经合并 `1a3e8de7` 进入集成分支（`1e5a75e0`），协调者核对后本地 closed／completed、清除认领；交接登记于 51、52、62。票 51 前置齐备后认领。仅本地记录，未推送、未写 GitHub。

## 票 69 整合（2026-11-03）

票 69 实施（`e0708541`..`2808c9c9`，记录 `cebf7053`）经合并 `2924af5c` 进入集成分支（`bd10f59a`，迁移第 13 条）。用户倾向执行真实登录钥匙串验收 A／B（含一次本机假上游闭环），先要求完成脚本修正、目标核对与固定对象，再正式授权；票 69 保持 open。仅本地记录，未推送、未写 GitHub。

## 票 51 关闭、票 54 重新打开、票 52 认领（2026-11-03）

票 51 经合并 `caed4949` 进入集成分支（`8b8f8ab8`）后本地 closed／completed，交接登记于 60、61、63。协调者 TS CRAP 扫描发现票 54 组件超标，票 54 重新打开（原关闭记录保留），修复后再核对关闭。票 52 认领实施。仅本地记录，未推送、未写 GitHub。

## Gateway 日志回归修复；票 53、55 补证与关闭；票 56 认领（2026-11-03）

回归修复 `codex/p1-fix-gateway-log-flush`（`66ddaabb`）经合并 `c5c79693` 进入集成分支（`acad1ea9`），无对应票号，记录见 `deliveries/p1-fix-gateway-log-flush/`。票 53、55 的原生补证经合并 `37ff96cd` 并入后，两票本地 closed／completed、清除认领；55 的 pnpm 产品路径风险登记于 76。票 56 认领实施。仅本地记录，未推送、未写 GitHub。

## 面板组件 CRAP 修复；票 54 再次关闭（2026-11-03）

指标修复 `codex/p1-fix-panel-crap` 经合并 `a9e7a76a` 进入集成分支（`acd6ad9c`），记录见 `deliveries/p1-fix-panel-crap/`。协调者复扫后票 54 再次本地 closed／completed；重开与修复过程保留。票 69 的同类修复已在其中，69 仍待钥匙串授权。仅本地记录，未推送、未写 GitHub。

## 票 52 整合与关闭（2026-11-03）

票 52 实施（`ce7e289b`..`eb41a77c`，记录 `9048c71b`）经合并 `7e616a46` 进入集成分支（`25be35f7`，迁移第 16 条），协调者核对后本地 closed／completed、清除认领；交接登记于 60、61。仅本地记录，未推送、未写 GitHub。

## 票 62 整合与关闭（2026-11-03）

票 62 实施（`b03a0323`、`6814626c`，记录 `6c7b939a`）经合并 `cfcb63f0` 进入集成分支（`e9e95edd`，迁移第 17 条），协调者核对后本地 closed／completed、清除认领；交接登记于 63。仅本地记录，未推送、未写 GitHub。

## 票 56 整合与票 57 认领（2026-11-03）

票 56 实施（`5d02b49b`、`88b563b1`，记录 `81a17a3a`）经合并 `71ffd28f` 进入集成分支（`79747451`，迁移第 18 条，协议 v5），因缺原生观察保持 open；交接登记于 72、73。票 57 据已整合接口认领，56 关闭前 57 不关闭。仅本地记录，未推送、未写 GitHub。

## 两项生命周期回归修复（2026-11-03）

`codex/p1-fix-gateway-shutdown-log`（`2ee85347`：Gateway 关机在进程组确认消失后等日志写完）经合并 `fccb8ad9` 进入集成分支（`43cbbeb1`）；`codex/p1-fix-supervisor-stop-flake`（`a7cd1ca3`：监督器重复 killpg 收束 fork 中的子进程、等全部命令任务结束）经合并 `70414580` 进入集成分支（`359487d6`）。均无票号，记录见各自交付目录；同类停止路径交接登记于 59，监督器日志退出收束登记于 73。仅本地记录，未推送、未写 GitHub。

## 票 56 补证与关闭、票 60 认领（2026-11-04）

票 56 原生补证（`5e0557a9`）并入集成分支（`1bcb9c64`）后本地 closed／completed、清除认领；票 57 的关闭前提（56 关闭）已满足。票 60 前置齐备后认领。仅本地记录，未推送、未写 GitHub。

## 票 57 关闭、58／59 认领、孤儿夹具修复与 76 方案（2026-11-04）

孤儿假 Gateway 夹具修复 `codex/p1-fix-orphan-gateways`（`025bc70b`）经合并 `3c0763ad` 进入集成分支（`7e7c46e2`）；票 76 阶段验收方案草稿 `7a543b1d`（纯记录，未认领）。票 57 经合并 `0257d8e6` 进入集成分支（`3bbf1082`，迁移第 19 条）后本地 closed／completed，交接登记于 58、59、64、66。票 58、59 认领实施。仅本地记录，未推送、未写 GitHub。

## 票 76 方案修订、票 58 关闭（2026-11-04）

用户对票 76 方案 R1 与 D1–D7 作出裁定（只裁定方案，不授权执行），方案与 checklist 按裁定修订（`d5fc37b8`），票 76、23 追加澄清。票 58 经合并 `2511273f` 进入集成分支（`5ab1cf9b`，迁移第 20 条）后本地 closed／completed、清除认领，交接登记于 61、72，并直接通知 59 实施者。仅本地记录，未推送、未写 GitHub。

## 票 60 整合与补证、票 59 关闭、63／64 认领（2026-11-04）

票 60 经合并 `b07e85f3` 进入集成分支（`7767e7fd`，迁移第 21 条，协议 v6），合并构建原生补证 `7eddac4b` 快进并入；因合并时票 58 暂停用例偶发失败正在诊断，60 暂保持 open。票 59 经协调者退回修复（停止后界面仍显示暂停）后，经合并 `4711f51a` 进入集成分支（`b3ee51c4`，迁移第 22 条）并本地 closed／completed，交接登记于 63、64、70、72。票 63、64 认领实施。仅本地记录，未推送、未写 GitHub。

## 暂停用例偶发修复、票 60 关闭、61 认领（2026-11-04）

回归诊断 `codex/p1-fix-pause-flake`（`4792edc0`）确认票 58 暂停用例偶发失败根因在测试支撑（子测试进程重建监督器），非产品缺陷；经合并 `0b2ea416` 进入集成分支（`0ff9ffaf`），票 58 追加事实、不重开。票 60 本地 closed／completed、清除认领，交接登记于 61、71。票 61 前置齐备后认领。仅本地记录，未推送、未写 GitHub。

## 票 63 关闭（2026-11-04）

票 63 经合并 `b604df72` 进入集成分支（`f63fdf2f`，迁移第 23 条）后本地 closed／completed、清除认领；恢复后 Verification 重判交接登记于 68。仅本地记录，未推送、未写 GitHub。

## 票 59 重开（2026-11-04）

负载偶发诊断确认票 59 引入的产品缺陷（停止时组长处于内核退出阶段，真实退出被报成未知），修复 `85a3a812` 在 `codex/p1-fix-load-flakes`；票 59 追加事实并重开，原关闭记录保留。另修票 44 测试缺陷（假 Gateway 探针文件半写）。仅本地记录，未推送、未写 GitHub。

## 负载偶发修复合入、票 59 再次关闭（2026-11-04）

回归修复 `codex/p1-fix-load-flakes`（`a0950a22`）经合并 `12428e66` 进入集成分支（`00ff0dfd`）：票 59 组长退出窗口产品缺陷、票 44 假 Gateway 探针半写及两处票 59 测试缺陷。票 59 核对后再次本地 closed／completed。仅本地记录，未推送、未写 GitHub。

## 票 64 关闭、65 认领（2026-11-04）

票 64 经协调者退回修复五项后，经合并 `af3ef993` 进入集成分支（`4b6af8a0`，迁移第 24 条）并本地 closed／completed，交接登记于 65、72。票 65 认领实施。仅本地记录，未推送、未写 GitHub。

## 票 59 第二次重开（2026-11-04）

第二轮偶发诊断确认票 59 引入的轻度产品缺陷（取消与握手失败同时可见时未执行原因随机记错），修复 `c93ea168` 在 `codex/p1-fix-flakes-2`，另修票 55 测试缺陷；票 59 追加事实并重开。仅本地记录，未推送、未写 GitHub。

## 第二轮偶发修复合入、票 59 再次关闭（2026-11-04）

回归修复 `codex/p1-fix-flakes-2`（`3e26cc63`）经合并 `5e6f79db` 进入集成分支（`5c0f6882`）：票 59 取消×握手竞态（`biased`）与票 55 授权用例首次 exec 预热。票 59 核对后再次本地 closed／completed。仅本地记录，未推送、未写 GitHub。

## 票 61 关闭、67 认领（2026-11-04）

票 61 经协调者退回补齐三项后，经合并 `31e4c532` 进入集成分支（`93c85e91`，迁移第 25 条，控制协议 v7）并本地 closed／completed，交接登记于 67、68、76。票 67 认领实施。仅本地记录，未推送、未写 GitHub。

## 票 65 用户裁定、票 67 关闭、68 认领（2026-11-04）

用户就票 65 设计问题裁定：新增宿主工具 `dev_server`；监听例外走票 57 审批；就绪／失败／60 s 返回；「保留」入口归 66、65 只收束。票 67 快进进入集成分支（`b42c11ba`，迁移第 26 条）后本地 closed／completed，交接登记于 68。票 68 认领实施。仅本地记录，未推送、未写 GitHub。

## 票 69 A 执行、68 关闭、67 重开（2026-11-05）

票 69 经用户授权执行 A（通过、清理确认）；B 首次因 `product-item.sh` locale 缺陷、再次因协调者把假上游 stdin 接到 /dev/null 而停止，均无副作用，待用户再次授权。`codex/p1-fix-setup-crap` 经合并 `b831d6c0` 进入集成分支。票 68 经合并 `4b9e56ba` 进入集成分支（`4008abec`，迁移第 27 条）并本地 closed／completed；票 67 因变异证据不成立重开。仅本地记录，未推送、未写 GitHub。

## Rust mutator 口径缺陷（2026-11-05）

票 67 重开修复（`795aa5e6`）查明：Rust mutator 工作副本不链接 `target`、每个副本冷编译，时限约「基线 × 5」，超时一律记 KILLED，本轮各票以默认口径得到的 Rust 杀死率可能含误报（经手工复核的除外）。协调者安排按修正口径（共享 `CARGO_TARGET_DIR`、`--timeout-factor 60`、`--max-workers 1`）对本轮 Rust 改动做复核扫描，按结果对受影响的已关闭票追加事实并重开。票 67 保持 open。仅本地记录，未推送、未写 GitHub。

## 票 69 B 通过并整合、65 接手（2026-11-05）

票 69 的 B 第三轮在用户授权下通过：原现场续发一条消息后命中 echo 场景，界面只显示 `[REDACTED]`；脱敏检查无命中；合成条目已删除并确认不存在，本轮隔离目录已清理。验收准备与真实执行记录经合并 `02dc52d8` 进入集成分支（`211fa636`），没有新迁移。A、B 均已通过，票 69 保持 open，待 Rust 变异全轮复核后再决定关闭。票 65 的前任 agent 失联，确认其已停止写入后，由新 agent 在原 worktree 接手（HEAD `9d35ab40`），继续实施已裁定的方案 A。仅本地记录，未推送、未写 GitHub。

## 票 65 关闭（2026-11-05）

票 65 由接手 implementer 完成方案 A 的补测与记录，经合并 `de90a83d` 进入集成分支（`53b2474f`），迁移为第 28、29 条，`PROTOCOL_VERSION` 为 8。协调者核对通过，票 65 本地 closed／completed。票 66 的前置已满足。应用退出时 Run 的一次性命令会残留，此事实交给票 73。仅本地记录，未推送、未写 GitHub。

## 票 69 关闭、夹具孤儿清理（2026-11-05）

票 69 的修正口径变异修复经合并 `78561ae8` 进入集成分支（`3e4bd17f`）：15/15 KILLED，手工抽样全部成立。协调者核对通过，票 69 本地 closed／completed，票 70 的前置已满足。经用户授权，逐 PID 用 TERM 结束了 28 个已确认的 Durio 测试夹具孤儿；7 个 `bash durio-probe.sh` 身份不明，予以保留。`toolchain::tests` 的两条登录 shell 用例在高负载下偶发失败，记入最终评审。仅本地记录，未推送、未写 GitHub。

## 票 66 关闭、票 64 重开（2026-11-05）

票 66 已实施 HITL 裁定（`dev_server keep` 审批卡片；撤销时停止请求写不下也照样停止），经合并 `ff874b24` 进入集成分支（`040bf626`）。迁移为第 30 条，`PROTOCOL_VERSION` 为 9。协调者核对通过，票 66 本地 closed／completed。票 64 重开：`run_manager.rs` 的 `UiEvent::into_event` 带覆盖率测得 CRAP 14.3，原因是票 64 提交改动了该函数；原 Closeout 保留，待修复。仅本地记录，未推送、未写 GitHub。

## 票 67 再次关闭（2026-11-05）

票 67 按修正口径复核出 12 个存活变异，处理结果为：11 个补断言后被杀死，1 个判定为等价变异，产品代码未改。修复经合并 `6aeae9ef` 进入集成分支（`333a11f5`）。协调者核对通过，票 67 再次本地 closed／completed，两轮重开与证伪的记录均原样保留。票 64 仍处于重开状态，`into_event` 的 CRAP 修复正在进行。仅本地记录，未推送、未写 GitHub。

## 票 64 再次关闭（2026-11-05）

票 64 的 CRAP 修复只补了测试：`into_event` 从 14.3 降到 8.0。经合并 `ec506b5a` 进入集成分支（`fb006f5a`）。协调者核对通过，票 64 再次本地 closed／completed，重开记录保留。本轮修复（69、67、64）均已整合，下一步重新排期剩余的修正口径全轮复核批次。仅本地记录，未推送、未写 GitHub。

## 票 70 关闭（2026-11-05）

票 70 已整合：经合并 `702f75f5` 进入集成分支（`319a5eed`），迁移为第 31 条，`PROTOCOL_VERSION` 为 10。原生验收在用户授权下使用合成钥匙串条目与本机假上游完成，期间第 7 步因工具链未登记停止一次，续跑后通过；条目已删除并确认不存在。协调者核对通过，票 70 本地 closed／completed，票 71 的前置已满足。仅本地记录，未推送、未写 GitHub。

## 票 71 关闭（2026-11-06）

票 71 已按 HITL 裁定实施：迟到 usage 单列，遗留 Attempt 在启动时记为未记录，`deliver_output` 改为校验读取，并补做了原生观察。集成分支由协调者快进至 `ce845980`，迁移为第 32 条，`PROTOCOL_VERSION` 为 11。协调者核对通过，票 71 本地 closed／completed。票 72 需要 66、71 两个前置，现已全部满足。仅本地记录，未推送、未写 GitHub。

## 票 75 关闭，票 72 继续（2026-11-06）

75 的实施及 Q1–Q3 裁定从 `056f99be` 快进至 `1d17fb81`；新增迁移第 33 条。五项验收与最终代码检查已核对，本地 closed／completed，清除认领。72 的崩溃与重启核对在独立票树中继续；73 等待 72，74 等待 73，76 等待 74 的 Tier A 构建与当次授权。真实动作与阶段通过情况分别按票 76 方案记录。GitHub 待同步。

## 修正口径复核重开票 52（2026-11-06）

已完成的 sweep 批次暴露快速打开在恰好达到文件数上限时的覆盖缺口。票 52 保留原关闭记录，本地重新设为 open 并认领；复核范围与原始批次见责任票。GitHub 待同步。

## Rust 变异复核重开 50–51（2026-11-06）

- 票 50：有效手工对照显示 WebP 标记与 NUL 二进制分类的变异存活。核对依据见责任票，已保留原关闭记录。
- 票 51：有效手工对照显示草稿恢复的混合换行标志及 Workspace 切换监听的变异存活。核对依据见责任票，已保留原关闭记录。

GitHub 待同步。

- 2026-11-06：50 认领复核修复；50／51 的原始对照已随 sweep 归档 `70c82114` 在 `a0b5bd0e` 合入。51 按直接依赖等待 50。

## Rust 变异复核重开 58（2026-11-06）

- 票 58：暂停请求的空键及超长幂等键校验变异存活。核对依据见责任票，已保留原关闭记录。

GitHub 待同步。

## Rust 变异复核重开 62（2026-11-06）

- 票 62：版本审阅入口对空批次或 File 范围多文件的请求形状缺少回归覆盖。核对依据见责任票，已保留原关闭记录。

GitHub 待同步。

- 2026-11-06：58 认领复核修复。保留首轮 6 处存活和 4 个超时标签，由专属 implementer 核对。

## Rust 变异复核重开 63（2026-11-06）

- 票 63：与捕获时刻同毫秒的恢复写入来源标志缺少回归覆盖。核对依据见责任票，已保留原关闭记录。

GitHub 待同步。

## Rust 变异复核重开 59（2026-11-06）

- 票 59：已复现进程成员列表短暂为空且探测被拒时误报收束。核对依据见责任票，已保留原关闭记录。

GitHub 待同步。

## 50 再次关闭，51 认领（2026-11-06）

50 的 7 个原存活均已核验 KILLED；修复 `88aeb5e8` 整合到 `574a185d`，沿用相同产品输入下的原生证据和最终代码 hook。50 本地 closed／completed、清除认领，51 开始修复。62／63 的 `review.rs` 完整 33 个变异已随 `f94cb3d2` 在 `f51b6f16` 归档，含 26 个真实失败与 7 个存活；其他文件另行复核。GitHub 待同步。

## 58 再次关闭，59 认领（2026-11-06）

58 重开修复已在 `b7e6d1f9` 整合，9 个 KILLED、1 个用户入口不可达的错误计数 SURVIVED；合并 hook 与定向检查通过，58 再次本地 closed／completed。59 按已保存的产品误报收束 RED 及 sweep 记录认领；51、62、63 的重开状态保留。GitHub 待同步。

## 72 默认数据区事件交接（2026-11-06）

73、74、76 已追加原生自动重启与 v33 分叉的交接。后续对真实数据区的操作须按候选和数据对象单独授权；以隔离副本验证结果保留在 72 事件记录。三张票保持 open。

## Rust 变异复核重开 54（2026-11-06）

- 票 54：工具链资源目录与控制数据路径的双向包含检查缺少覆盖。核对依据见责任票，已保留原关闭记录。

GitHub 待同步。

## 51 再次关闭（2026-11-06）

票 51 重开修复整合至 `a92b22cd`，当前受影响行为的定向比较与合并 hook 全部通过。首轮 Gateway 退出断言失败及删除前的两个返回值存活记录保留。51 本地 closed／completed 并清除认领，52 的前置再次满足。GitHub 待同步。

## 52 再次关闭，54 认领（2026-11-06）

52 的补测已整合到 `a3058453`；8 个原存活和 1 个抽样 KILLED，余下两个仍为 SURVIVED 并有具体适用限制。按五项验收本地再次关闭。54 工具链完整文件复核证据已在 `2b3713ef` 整合，54 认领修复。GitHub 待同步。

## Rust 变异复核重开 53（2026-11-06）

- 票 53：写前基线在文件恰为 50,000,000 字节时的可捕获边界缺少覆盖。核对依据见责任票，已保留原关闭记录。

GitHub 待同步。

## 59 修复整合，62 认领（2026-11-06）

59 的已知错误收束修复已在 `ded0cc42` 整合并通过定向和完整检查。剩余修正口径位点待补，59 暂保留 open；原始 RED 和首次合并前 hook 失败保留。62 已按 51、55 两项前置认领修复。GitHub 待同步。

## 54 工具链补测再次关闭（2026-11-06）

54 的两个可观察存活已捕获，修复整合于 `bbcedd68`。按全部 44 个归属位点的复核和既有验收，本地再次关闭；等价变异与 SIGSEGV INVALID 分开保留。72 可独立整合已核验部分，不推进未裁定的解除入口，也不解除 73 的阻塞。GitHub 待同步。

## 59／62 的 Gateway 退出交叉验证（2026-11-06）

62 的完整 hook 在真实 Gateway 退出测试失败；实际返回未确认权限而非预期强杀收束。保留首失败，59 接管消费者边界诊断；62 的提交等待该路径修复。72 独立整合时又复现第二次重开丢失 Workspace 写入归属，待 MERGE 中的票树留下 RED 和交接后修复，不快进失败候选。GitHub 待同步。

## 53 认领修复（2026-11-06）

53 的全 46 位点归档已在 `43e596a8` 集成，按两个可观察边界认领。72 的连续重开占用缺陷已在票树 `dc4d1227` 修复，独立 Gateway 消费者修复整合后再做最终 merger。72 保持 open。GitHub 待同步。

## 53 再次关闭（2026-11-06）

写前捕获两处边界已整合至 `53ba3178`，真实回归和完整合并 hook 通过，53 本地再次 closed／completed、清除认领。首失败、环境及无效结果继续保留。62 已在独立票树用新 Gateway 完成完整检查，等待 merger。GitHub 待同步。

## 62 再次关闭，63 独立准备（2026-11-06）

62 的补测已在 `e9cb8cbd` 整合，真实失败、暂停及恢复材料保留，本地再次关闭。63 先准备与59未完复核独立的版本与存储边界，严格保持 open 和前置阻塞关系，完整验收在前置满足后判断。GitHub 待同步。

## 72 独立整合继续保持阻塞（2026-11-06）

连续重开的写锁修复已在票树验证；最终整合时发现 Pending 仍在却能接受旧结果的新回归，首RED和原通过结果分开保留，新的专属修复者接手。集成分支未接入有该已知缺陷的72候选。手动解除策略仍待用户，73继续等待。GitHub待同步。

## Rust 变异复核重开 64（2026-11-06）

- 票 64：只读查询自身会话时，真实 PID 0 被误当调用者会话成员并触发 EPERM。核对依据见责任票，已保留原关闭记录。

GitHub 待同步。

## 2026-11-06：枚举复现归档与 64 独立认领

第 12 批原始证据 `299672ad` 已合入集成 `9cad3565`。票 64 已认领独立枚举修复与剩余 49 位点验证，完整关闭仍等待 59。枚举探针仅只读，按已核对的具体路径选择有限寿命夹具。所有本地历史与未验证范围保留，待 GitHub 恢复后同步。

## 2026-11-06：68 与 71 定向核对后重开

68 的需求确认后条目固定显示未验证，真实视图入口 RED 已保存；71 的最终 usageRows 实测 CRAP 为 10，当前源码与已有测量一致。两票原关闭记录保留，待定向修复与整合核对。证据见 `deliveries/p1-coordinator/review-preflight-2026-11-06/`。68 独立 UI 准备不解除 63 前置。

## 2026-11-06：72 已有实现整合与 59 余项认领

72 最终整合至 `ba1c29bf`，原始失败和误启动默认开发数据区记录保留。产品源码与通过完整 hook 的 `593148ee` 相同，独立核对复用相关检查；Pending 的 Review／Restore 缺口已修。72 因 A/B 未裁定继续开放，73 未启动。59 从此候选另建独立树补剩余覆盖。仅本地变更待同步。

## 2026-11-06：63 独立补测整合与 71 认领

63 经 `57bd8c4f` 合并，集成至 `ed7f19e0`，联合 46 项检查通过，当前候选完整 hook 759 PASS／18 ignored。迁移顺序与 72 新门控保留，63 整票关闭仍等待 59。71 从该集成候选独立认领 usageRows 行为保持的指标修复。原始证据及所有开放条件保留。

## 2026-11-06：64 整合与 75 稳定身份缺陷重开

64 经 `826d3bad` 整合至 `0affe984`，完整 hook 在 RUST_TEST_THREADS=4 下通过（desktop 769 PASS／18 ignored），输入与提交树绑定。保留 ESRCH 安全覆盖缺口、限定存活说明与原无效记录，整票关闭仍待前置和协调者接受。68、71 修复已各自通过完整检查，等待整合；76 证据清单脚本已独立准备修复，尚未运行真实验收。75 独立预审证实服务名串价，已重开并指派稳定 service_id 修复，原始审计已归档。仅本地变更，未同步远端。

## 2026-11-06：用户明确裁定 72-A

用户选择显式确认相关进程已停止后解除 Workspace 写入占用，记录对象、时间与说明，并显示用户确认／未经核对。此入口的信号发送数为零。72 保持 open，待功能实施、71 前置与独立整合核对；73 随后推进。对具体运行对象的确认仍须通过该入口完成，当前裁定没有指定实际运行对象。原始未知事实与默认开发数据区事件保留。

## 2026-11-06：59、63、64 复核收口

集成 c03d483e 包含64隔离自身session与共享errno分类修复。协调者按已授权技术交付核对，59→63／64依赖顺序本地 closed／completed、清除认领。复用当前适用的独立整合及正常完整hook证据，原始首次失败、存活／无效分类及边界保留。68／71继续待整合，75修复中，72-A已获裁定并验证中；47／76继续开放，GitHub待同步。

## 2026-11-06：50、71 补修整合与 59 新失败调查

集成676479fe仅纳入通过正常完整hook的50／71补修，71核对后再次本地closed／completed。68合并门禁的继承supervisor EPERM首失败已归档，准备树保留并正常中止合并；59作为责任票重开调查，原因尚未确定。76计划脚本的迟到目录发布RED同时归档，fresh修复已交回待独立整合。75主体完整门禁通过、72-A继续验证。历史关闭、失败与未验证边界保留，GitHub待同步。

## 2026-11-06：75 与 76 修复独立整合

候选 `ee0bae94` 已包含75稳定服务身份修复及76证据清单精确发布修复。75完整正常hook通过，协调者核对源文件与原始证据哈希、提交tree一致；68仍开放，75继续open。76文档hook通过，16项脚本行为结果按相同源码复用，等待Tier A及当次授权。同步当前总览的59／63／64／68／71／75／76状态，保留原关闭、重开和首失败记录。GitHub待同步。

## 2026-11-06：59修复再次关闭、10点测量与73准备

59真实退出观察修复经独立整合01053e7f核对通过，本地closed／completed并清除认领。首失败、合成准备快照的限制、真实C来源链与所有INVALID保留。sweep14仅285份新增测量归档合入80bd2a25，18份回执与10项比较已独立核对。73追加只读原生退出准备和73-A/B待裁定问题，保持open／未认领。68、72后续检查与75前置关系继续保留，47／76由用户接受，GitHub待同步。

## 2026-11-06：68与75再次本地关闭

68需求显示修复在已修复59的候选上独立正常合入ee47848f，完整hook通过907项Rust及328／48／106项Node检查；源码、原件与提交tree绑定已回读。63／67前置及原整票证据成立，68再次closed／completed。75稳定服务身份修复此前已整合，68／71前置现均完成，75再次closed／completed。历史失败、未覆盖的原生范围与迁移TDD偏差保留。72–74继续按图推进，73未决退出策略待用户，47／76仍由用户接受，远端待同步。

## 2026-11-06：用户确认73-A

用户选择在收束到期仍有未决资源时保持应用打开并展示对象，只有再次选择“仍然退出”才结束宿主，未决事实留待重启核对。问题与答案已登记在73，当前仍等待72前置并保持open／未认领。该产品决议与72逐对象确认解除分别处理。

## 2026-11-06：74只读准备及启动计数问题

74的独立准备报告和源码快照已归档，绑定a4e346d4；未实施或执行构建、签名、凭证、TCC及真实数据动作。首次Gateway启动“最多3次”与“间隔1、2、4s”的计数问题已写入74并交用户裁定，未据此实现策略。74保持open／未认领，仍等待73；真实默认区影响未核验或修复，原限定证据与授权边界保留。

## 2026-11-06：用户确认74-A

用户明确选择首次失败后最多重试3次，间隔1、2、4s，共最多4次启动尝试；每次既定5s握手上限不变。模型请求与运行中崩溃的重试预算分别保持。现行答案已登记在74；未启动其实施，前置73与后续专项真实动作授权仍需满足。

## 2026-11-06：72／72-A 最终独立整合核对

最终来源9a569dbe、产品93e596a9从最新集成a54f5b3a建立fresh merger分支，正常合入集成无新差异；原六条AC与新增用户确认入口已逐项核对。306产品条目与完整hook绑定，复用Node336／48／106与Rust922 PASS／0 FAIL／25 ignored，仅正常文档归档后本地FF。66／71已关闭，72继续open由协调者结算，73不由merger启动。旧Gateway survivor／无效强停、历史无效frontend-coverage-1两份raw与旧receipt哈希失配的完整性限制、原生debug壳／合成账户范围及真实默认数据区事故未知影响均保留，未用于放宽验收。详见72责任票和final-user-release-merge-20261106-1；未同步远端。

## 2026-11-06：72／72-A本地关闭，认领73

72产品93e596a9、来源9a569dbe经fresh merger核对并FF为13692fdb，原六条AC与新增A均有适用证据，66／71前置满足。协调者核对后本地closed／completed，清除认领，登记73的fresh implementer认领与已定73-A。完整hook Node336／48／106、Rust922／0／25ignored按相同306产品条目复用；旧无效run两份raw哈希失配与其他历史限制明确保留，不冒称全部证据完整或P1通过。原默认开发数据事故影响未核验／修复，47／76接受仍交用户；未推送、未合主线、未写GitHub。

## 2026-11-06：51 Workspace草稿归属回归

在未修改的集成9a7e产品复现切换Workspace后旧缓冲put/drop错误地采用新Workspace身份，精确RED及原始产物已保存。51重新打开、原关闭保留；73实施须核对交叉，74只先行不依赖退出接口的资源准备，整票仍受前置约束。未写远端。

51草稿归属由fresh `fix51_workspace_owner` 在独立工作树认领；单一归属修复由该代理负责，73保留并核对自己的草稿串行和退出版本屏障。

## 2026-11-06：57 approved六点归档整合

来源`721ae547`的297份新增归档（准备79、当前72产品绑定85、approved执行133）由fresh merger本地整合；8份receipt、24份原始产物、6份compare、306产品源绑定及全部新旧归档清单已核对。实际执行Git为`9adbb068`，复制产品源来自9a569dbe／93e596a9，与9a7e产品相同；不把旧sweep产品树称为当前集成。新baseline与最终恢复PASS，六点均由同一指定目标的自然断言失败有效KILLED，正常Fx.shutdown后的真实派发Collected forced=false与归属supervisor不live证明保留，未派发持久业务状态独立保留。

剩余33 Fx（57五、56二、61二十四、55二）及55 home1尚未执行；旧4 compile INVALID与m11 LEGACY_INVALID、所有旧raw、释放Rust窗口后归档写入ENOSPC失败原件均保留。此次只运行文档检查与正常docs hook，未重跑Rust／full／native、未改产品，也未关闭51／73／74。README的51表行同步既有重开及责任人，旧接受历史保留；未推送、未合主线、未写GitHub。完整核对与原始日志见[final-approved-merge-20261106-1](deliveries/p1-coordinator/mutator-sweep-1/checks/final-approved-merge-20261106-1/RESULT.md)。

74由fresh implement74_tier_a在独立工作树认领资源/打包脚本与Node验证；73前置和具体候选真实操作授权边界保留。待同步本地认领与部分实施范围，不标74整票完成。

## 2026-11-07：51 Workspace草稿归属修复已整合，等待关闭核对

来源 `6c57712f00d85c6a5511920d9d30f32230c7ef32`（代码 `0ac2dbd645e5f958e030666a19ed5a14617d460f`）由fresh merger从固定集成 `44e162b2` 正常FF合入；六份源码与正常hook暂存树／代码提交、55份receipt的165份原始产物及18份手工compare独立核对通过。保留全部首FAIL／INCOMPLETE／SURVIVED及平台缓存污染原件；最终完整hook Node353／48／106、Rust923／0／25ignored按相同产品、配置与依赖复用。本轮只运行归档核对及文档检查，不访问target或真实默认data/cache。跨层证据限真实前端请求回放到Buffers/CoreStore并重开，不代表原生WebView验收。

51仍open，等待协调者核对关闭；73／74认领、父47正文和既有18行验收均不变。51与73交叉清单原样带入，由73核对draftTask队列、close／quit屏障。GitHub待同步，未推送或合主线。详见[独立整合报告](deliveries/51-buffer-and-external-changes/workspace-owner-20261106/merge-20261107-1/RESULT.md)。

## 2026-11-07：51 Workspace归属修复再次本地关闭

协调者核对独立整合 `02d27359`、代码 `0ac2dbd6` 与来源 `6c57712f` 的身份、原始检查/质量适用性及来源保留后，51再次closed/completed并清除认领。原重开、关闭、失败与缓存污染证据全部保留；正常平台完整hook适用结果复用，本次只更新记录并运行文档门槛。73继续执行已带入的owner/draftTask/quit交叉清单，不宣称其退出验收或Tier A/P1阶段通过。父47及既有18行不变，47/76接受关闭交用户；未推送、合主线或写GitHub。

## 2026-11-07：合成HTTPS测试证书专项授权

用户明确允许本轮既有本机HTTPS夹具反复生成临时CA/localhost证书，仅测试客户端信任、内存和子进程环境传递；不写Keychain/系统信任库、不用于应用签名、不连真实Provider。此前检查使用该机制的事实已说明，发现后暂停、获答后恢复，不追认历史时点授权。详见[授权及实际调用范围](deliveries/p1-coordinator/synthetic-tls-authorization-20261107.md)；真实环境和默认开发区限制继续保持，未同步远端。

## 2026-11-07：57审批结束记录失败回归重开

两项真实baseline在Stale/Expired写入失败后留下ToolCall Running，虽然零派发且Run已停止，界面仍会映射“执行中”；原件及源绑定已复制到57重开目录。57重新open、原关闭保留，等待fresh修复并核对结果记录自身失败；未执行a08/a09 mutant。sweep候选d1e56df9另含3有效K、基线/恢复PASS与2实际业务失败，完整158份新归档尚待独立整合，实际执行Git721ae与当前产品适用性分开记录。余30 Fx+home1；不以旧K掩盖新缺口。父47不变，其他独立工作继续，未同步GitHub。

57已由fresh fix57_recording_failure认领记录失败回归；当前仅本地实施，Rust窗口串行协调，原关闭/失败依据保留，完成后独立整合再核对关闭。

## 2026-11-07：74独立资源切片与57剩余五点档案整合

fresh merger独占集成树，从干净`a6b1f45d0ac33e521cb16290d403ce41e1537602`正常FF至74来源`cf40cb3efefa1b6e902495713bfc936624c5fa29`（产品`4ff3d2069bae71c152271e16b140470921653282`）。31份产品文件与原正常hook暂存树、代码提交、最终来源及工作区SHA一致；Host/main、crates和Gateway src无产品差异。[74实施报告](deliveries/74-tier-a-development-build/implementation-20261106/RESULT.md)中的181份receipt及543份raw摘要、保留的desktop binary/dep-info/fingerprint、300项unsigned资源与真实helper SHA `352bd2896697118259a2d04df25b20a4544927b5fba98e651d394cc662261875`已独立离线核对。正常hook实际exit0，前端353／Gateway48／fixtures125、Rust desktop791通过+21ignored（812 running）／platform89+4ignored／protocol5／supervisor38均0失败；289输入前后字节相等。外层收据仍保留SOURCE_CHANGED，不改写为receipt PASS，也不为正常commit推进HEAD重跑full。

质量原67点的结论仍为62有效K+5 INVALID_BUILD；alias修复后的两路径函数使用新5点有效K，其余12个stage函数及3份源码按字节相同复用。独立核对[函数适用范围](deliveries/74-tier-a-development-build/implementation-20261106/quality/scope-applicability-alias.json)及新旧实际比较／receipt哈希，不重复相加重叠点。74整票继续partial/open；73、Host资源定位、74-A首次四次握手预算、五步启动、诊断、单实例、Tier A原生与稳定签名验收仍未完成。

随后正常merge/commit将57来源`d1e56df9251d424dd0cb1ce68976332e17f01f1d`（父`721ae547d43d4a3b73355fa5969adfce592d52a5`）合入为`3d3f2c6bfa630102f9a7e15b822756829129a32d`。相对来源父提交仅158个新增.scratch档案，父提交已在集成祖先中；合并树是当前74树与这158项的精确并集，无冲突，前后全部329份非.scratch文件字节相等。正常archive hook退出0、门槛返回SKIP（没有受维护内容），未执行产品检查。[剩余五点结果](deliveries/p1-coordinator/mutator-sweep-1/checks/approvals57-9a56/RESULT-remaining5.md)的11份receipt／33份raw、3份compare及恢复源绑定均独立核对；a03真实有限cat/echo派发一次、Exited(0)与Collected forced=false，a10/a11零派发，三点均baseline PASS→KILLED→恢复PASS。两项记录失败仍是实际phase green的业务TEST_FAILED／BASELINE_FAILED_NEEDS_REVIEW：ToolCall Running、Run终态且gap、零派发与资源证明有效；a08/a09从未运行，不能计K或技术INVALID。

实际执行Git HEAD `721ae547`、冻结产品源9a56/M36与集成pin9a7e保留历史绑定；当前51 owner六文件及74资源31文件差异分别披露，审批生产RunManager源码字节仍一致，仅复用该精确测量入口，不把sweep旧产品或完整检查冒称当前集成。306+helper恢复记录保留，未重开worker/runtime或触碰其HEAD。合成TLS授权只向后生效，不追认既有证书使用时点。57仍open且保持fresh fix57_recording_failure认领；余30 Fx+home1不变（57两项等待修复、61二十四、56二、55二及home1）。

本次仅运行离线Git／档案／自有sidecar摘要核对及正常文档门槛；未重跑Rust、full、native或fixture，未访问共享target缓存、真实默认开发data/cache、Keychain、系统信任、签名、TCC或真实Provider。旧72默认dev自动重开／迁移影响未知、两项历史raw hash mismatch及old binary overwritten限制继续保留；所有原Closeout、接受、失败与父47原正文保留。README／SYNC只更新当前状态，47／76接受与关闭仍交用户；未推送、合主线或写GitHub。

## 票 74 Host 与资源校验本地交付（2026-11-08）

产品 `6196eec0` 已在独立分支通过组合 66 的正常产品门槛。待独立整合、复审及实际 Tier A 资格核验，74 保持 open。远端恢复后同步 Host、资源、验证范围及其余原生条件，保留旧原件。见[交付记录](deliveries/74-tier-a-development-build/host-and-assets-20261107/RESULT.md)。

无锁启动诊断在组合票 62 后随 `bf9015da` 本地通过正常产品门槛。等待独立整合及最终候选的原生复核。 [后续交付](deliveries/74-tier-a-development-build/host-and-assets-20261107/blocked-startup-20261108/RESULT.md)

## 2026-11-07：51 模型身份复用回归重开

本地51重新打开并认领fresh fix51_model_identity，保留原owner修复与关闭。原两项Node RED/作用域/完整复制SHA见51交付model-identity-20261107；fresh基于当前集成重现后修复，当前无新GREEN/原生结论。README同步，47/76及其他原件不变；待GitHub恢复后同步，不代表已远端更新。

## 2026-11-07：61 F1 四点实际补证已本地整合

fresh merger已通过7106b1439af5d3d9414b858c01f2fd07a8973524将codex/p1-61-f1-measurement本地合入INT，保留来源0eadc1b0dae2e4431b6fb213c50c3ec0911747e2和98636da6db396fd93192c603a626d6eea47808f0两个提交。incoming总计477个纯档案新增（准备提交143、后续档案提交334），不能只核后者。合并后原有22752个tree entry逐项mode/object相同；477项新增与来源及实体SHA逐项匹配，产品tree、父47和旧raw原件保留。

[本次RESULT](deliveries/p1-coordinator/mutator-sweep-1/checks/61-f1-private-runtime-20261107-1/RESULT.md)保留真实baseline PASS、r30/r32/r33/r34四个有效K、restored PASS；merger独立复核6receipt/18raw、4份KILLED compare及同目标资源/编译产物绑定。实际测量Git HEAD仍为0eadc1b0、产品pin仍为a8b290b3；合并/收尾HEAD不替代测量身份。相对整合前55028e68，关键Rust/协议/Gateway/fake路径无差异，74的UI/构建资产不用于该精确headless场景，51新修复尚未整合。

独立冻结Node/Pi运行时manifest登记21999文件/602链接；继承的38份历史JSON及准备manifest仅按原范围保留，不冒充本次整包manifest。共享安装树漂移的早期拒绝、首次stderr未落盘和未永久保留每个中间mutant binary的限制保留。本次merger只核验归档，未重跑旧seal、预检、Rust或测量执行。仅61 F1四点归档已整合，仍余26 Fx+home1；51/57保持重开，73实施中，74整票partial/open，其他未测/失败点不覆盖。不关闭任何票，不代表全票变异、P1、Tier A或真实模型通过，GitHub待同步。

## 2026-11-07：51模型生命周期身份修复再次本地关闭

51产品b59a254dcf991c16483cfde7345e537ea5a0080f、完整来源2847f584c16ae495067d942389e8accb0c233bde经fresh merger正常FF进入集成，旧档案与父47保留。正常hook完整Node367/48/125、Rust923/0/25ignored通过；九源/71输入、42receipt/126raw/30最终compare核对一致。root按现有授权再次closed/completed并清认领，原重开/失败/S/INVALID及无新真实WebView/native的边界保留，73必须继续模型身份与草稿队列交叉核验。待GitHub恢复后同步重开、修复、整合和再次关闭记录，不声称远端已更新；47/76保持open，18行不改。

## 2026-11-07：57 修复与 56 两点档案串行整合

57 正常代码 `7511556b0ad9dca8beea66c043e0fa7a6c8e6989`、最终归档 `c96c8733944c8a8dc941116ad77ca27b99897775` 已从 INT `017b0a5b` 快进；随后以 `e0ee7fa92c7dae8487917e82bae3720c0a1ae1a2` 合入 56 纯测量档案 `cba5e8c7a55145459bb50e42c85976490624d032`。两份原始子树完整保留，receipt 的历史 Git 身份未改写；[独立核对与正常 hook 原始记录](integrations/57-56-2026-11-07/README.md)已归档。

57 保持 open，本次 merger 不代 root 作最终技术关闭；47／76 原正文与 open 状态保持，73／74 的部分交付状态不变。同步时按最终责任票回读，不能把本次整合记录当作用户接受或远端已更新。

原 62 点台账当前为 32 个原位点有效 K（此前 30＋56 两点）；57 原两个错误出口已删除归并，共享 helper 的 1 site／2 scopes K 单列，不计作旧两 site 新 K。22 Fx（61 二十＋55 两）及 home/probe 1 尚未实测；原 4 compile INVALID 与 m11 历史 timeout 保留。61／55 基于 `7511556b` 的静态准备不算测量，61 仍保持关闭；后续实际结果由 root 独立协调。

## 2026-11-07：57记录失败修复核对并再次关闭

协调者接受整合候选 `8bd6e7c19ef51aa194109e19f4b46ddf1ee89046`，产品 `7511556b`、来源 `c96c8733` 的身份、normal hook及独立merger证据已核对；57再次closed/completed并清除认领。原关闭、重开、失败、缓存来源及原生/TDD限制全部保留，详见[责任票](issues/57-scoped-approvals.md#recording-failure-closeout2026-11-07再次本地关闭)。只运行文档门槛并复用仍适用的产品检查；剩余22 Fx/home-probe、73/74及76当次授权不因57关闭而完成。父47/76原文和open不变；未推送、合主线或写GitHub，恢复同步时须回读最终责任票。

## 2026-11-07：61缓冲门控记录失败回归重开

真实Pi write只遇到buffer_decision INSERT故障，零派发且Run保留gap，但ToolCall Running未终结；精确测试自然101、261输入稳定、资源审计RESOURCE_VALID。协调者核对[原件](deliveries/61-pi-coding-tools/gate-record-failure-20261107/README.md)后重新打开61并交fresh fix61_gate_record_failure修复。首空间guard拒绝保留INCOMPLETE/INVALID，无F2变异结论；原关闭及所有历史证据不改写。57仍closed，73/74和其余已授权工作继续；父47/76及18行不改，未推送/合主线/写GitHub。完整测量归档后续与修复独立整合，receipt仍绑定执行时229/产品751。

## 2026-11-07：61 与 55 测量／准备归档本地串行整合

fresh merger 从 INT `99edfcf906edec5732c31428c414ce54d534ae72` 依次普通合入 61 归档 `021a6d84a73faf7fd389efd2a96e1af88398c07d`（合并 `b5851c0e405931a19b7fe948ffbc7c3a34ff3247`）和 55 归档 `8c7127242fe2e156d57121ab4db54416976d9667`（合并 `f54d1506b34346e6780bff76f04da29651c131f0`）。完整 incoming 分别是指定归档子树内的 903／199 项；全部 Git blob、实体 SHA／mode 与来源一致。两次合并树均为旧树与来源归档的精确并集，产品仍与 `7511556b` 相同；普通归档 hook 均为 SKIP／exit 0，不是产品测试 PASS。[独立整合证据](integrations/61-55-archives-2026-11-07/README.md)保存原始 Git／hook 回执与限制。

61 F2 的实际 receipt HEAD 仍为 `229a53008f6554df0dfdcfb5ee80db7832a734e6`，产品 pin 为 `7511556b`，不能以归档或合并 HEAD 替代。baseline-2 是唯一精确 FQN 的 TEST_FAILED／exit 101，261 输入稳定、RESOURCE_VALID、signals 0；正常 Fx 清理与已捕获 owned 身份结束先于业务断言，normal_stop_requests／buffer_answers 均为空。只注入 buffer_decision INSERT 失败，真实 Pi write 未派发、marker 未变、上游 1，Run failed 保留原 gap，而 ToolCall 仍 Running／无结束／pid／grant。实际失败二进制 gzip 与解压 SHA 已独立核对。baseline-1 的 Cargo 前空间 guard 拒绝继续保留 INCOMPLETE／INVALID；本次是业务 RED，不产生变异 K／S。61 其余 18 行为点＋2 编译控制只静态扩展、未 seal／未运行，须按修复后产品重新绑定。

55 当前为 bound-7511556b-3，只准备 a66／a79 两个有限 case、6 plans／2 compare；首次 schema 错误及三个 task-state metadata 的准备失败均保留。私有 Node／Pi 逐 SHA 的原始声明和 manifest 已回读，runtime_authorized=false、记录的 gate exit 125，零 Rust／fixture／baseline／mutant。probe 仍未测，Tokio bind→into_std→原 accept 只属待审建议。merger 没有重新 hash 当前 runtime 树，也未进入 worker 或访问共享 target。

原 62 点台账仍为 32 个原位点有效 K；57 新 helper 的 1 site／2 scopes K 单列；22 Fx 及 home/probe 1 仍未完成。57 closed、61 open／fresh 修复、73／74 partial/open、47／76 open 与原正文及既有 18 行均不变。历史 dated 段落保留，GitHub 待恢复后按最终责任票同步；本次未推送、合主线或写 GitHub，没有真实模型、Keychain、签名、TCC 或默认开发数据操作。

## 2026-11-07：61缓冲门控记录失败修复候选

恢复GitHub后，按[责任票61](issues/61-pi-coding-tools.md#buffer-gate-recording-failure-fix-candidate2026-11-07本地待独立整合)同步代码候选 `01b4ce0d593543a70d7c121e54b92dca05ebcc98` 与[原始证据](deliveries/61-pi-coding-tools/gate-record-failure-20261107/fix/README.md)：两个真实Pi永久RED→GREEN、5项focused GREEN、CRAP1.0/DRY0.8、57既有helper同一位点新增第3个gate scope实际K及恢复（原stale/expiry两scope保留，site增量0）、正常提交hook完整PASS。Node367/48/125、Rust931/0/25ignored。首空间拒绝、首CLI入口未物化INVALID均保留，不计K；r29 retired不算原位点新K，61原20中r29 retired后当前剩19（17行为点＋2尚未实际编译控制），旧20目录/历史描述保留；其余工作未自动完成。

当前仍open/reopened并保留认领，待协调者fresh merger核对及关闭，不以候选自关或冒充P1整体接受。旧接受/关闭/重开/所有历史失败及界限保留，父47/76与18行不改；GitHub未写、未推送或合主线，恢复后以最终责任票回读状态。

## 2026-11-07：61 修复独立整合与再次关闭

同步 [61 关闭记录](issues/61-pi-coding-tools.md#buffer-gate-closeout2026-11-07本地核对与再次关闭)：产品 `01b4ce0d`／来源 `2ab91774` 已独立整合，协调者按源候选完整 hook、真实回归与变异/恢复证据再次本地 closed/completed 并清除认领；旧接受、重开及失败原件保留。55 controller v2 与61余量 pending-map 也已整合，均不冒称已实际测量。整合来源、普通归档 hook、一次依赖准备及 ignored metadata 证明边界见[整合记录](integrations/61-55-controller-2026-11-07/README.md)。

当前原62点为32 K、3 retired、21 Fx、probe1、4旧compile INVALID、m11历史timeout；同一共享helper为1 site/3 scopes，不增加独立site。73/74仍partial/open，47/76与18行原定义不变；真实动作继续按具体候选另行授权，不以技术关票代替P1用户接受。未推送、合并主线或写GitHub。

## 2026-11-07：55 两点实际测量与 61 新绑定静态归档

从 INT `50ce3a7a` 依次普通合入 55 来源 `93ac6d4f`（合并 `fa48e11c`）和 61 来源 `f8eeb577`（合并 `65a0e442`）。172／255 份新增归档的 Git blob、实体 SHA／mode 与来源逐项一致；实际合并树均与无冲突预测一致，既有原件未改。普通归档 hook 均为 SKIP／exit 0，产品仍与 `01b4ce0d` 相同；见[本轮整合记录](integrations/55-61-bound-2026-11-07/README.md)。

55 的 [a66／a79 实测](deliveries/p1-coordinator/mutator-sweep-1/checks/55-remaining-prep-20261107/actual-measurement-20261107/README.md)各为 PASS→精确业务断言失败→PASS，六个 exact、两个有效 K、正常资源收束与 signals 0。产品 scope 仍绑定 `7511556b`，actual receipt HEAD 仍为 `1927b9d4`；协调者已核对最终 `01b4ce0d` 的有限适用性，不能改称整个新产品树的测量。bound4 缺 SendSeam import 的 COMPILE_ERROR／INVALID 与最初 artifact 名称假设失败保留；bound5 只补 fixture import。私有 ignored artifact 留在来源工作树，不清理。

61 的[当前 checkpoint](deliveries/p1-coordinator/mutator-sweep-1/checks/61-remaining-prep-20261107/CHECKPOINT-01b4ce0d-20261107.md)指向 controller-2：19 active／11 精确 FQN／49 plans，只是静态准备；runtime=false，Cargo／rustc 身份仍 null，无新 K／S／compile INVALID。固定 scope 与动态 lease 原字节／SHA 审计、worker_head 绑定及激活要求原样保留；后续独占执行由 root 调度，未把静态标签当作实测。

原 62 点当前为 34 个原位点有效 K（原 32＋55 两点）、3 retired、19 Fx（61）、home/probe 1、4 旧 compile INVALID 与 m11 历史 timeout；同一 helper 仍是 1 site／3 scopes，不增加独立位点。61 保持本地 closed/completed，73／74 partial/open，47／76 与原 18 行定义和用户接受权不变。本轮没有 Cargo／full／native／fixture 或共享 target 操作；原源码检查只复用适用证据。前轮 pnpm 自动准备及 ignored metadata 的证明边界保留，未声称当前 ignored 依赖整体稳定。未推送、合主线或写 GitHub。

## 2026-11-07：55 隔离自检构造独立整合

从 INT `3fc708e9` fast-forward 至归档 `ed8bf905`。产品 `a6f4986d` 对应暂存树 `9cca90fe843410ee424da664dfa6f031b442273c`，仅改自检 listener 构造和对应测试。独立核对指定子树 230 份原件（5,844,673 字节）的 Git blob、实体 SHA 与 mode，以及精确用例、质量检查和正常提交钩子的原始输出。正常 `pnpm check` 退出 0，Desktop／Gateway／脚本夹具各通过 367／48／125 项，Rust 932 通过、0 失败、25 忽略。首轮 Gateway socket `EINVAL`、逐 PID TERM、诊断命令的强制退出选项和后续正常收束均保留。见[独立整合回执](integrations/55-probe-nonblocking-2026-11-07/README.md)。

原 62 点台账更新为 34 个原位点有效 K、4 retired、19 Fx（61）、4 旧 compile INVALID 与 m11 历史 timeout。同一共享 helper 为 1 site／3 scopes。55 旧 probe 位点退休，真实 scan 为 0 位点，计 0 新 K。[票 55](issues/55-authorized-seatbelt-command.md#隔离自检构造补证2026-11-07本地整合)维持 closed／completed，补证待同步。73／74 保持 partial/open，47／76 及原 18 行验收口径沿用既有责任票。

## 2026-11-07：61 十九点最终实测档案独立整合

从干净 INT `36ea3c89` 普通合入来源 `1bb1ac27`，生成双亲提交 `d1a0d4d2`；实际树 `54f79c2aa5ff0e2978d7d72c45e22288eb7fbcff` 与旧 INT 加新增档案的独立预测精确一致。两个 incoming 提交的 106 份预检＋481 份最终档案共 587 份（16,822,716 bytes）逐项核对 Git blob／mode／实体 SHA；137 份 `0600` checkout 权限已恢复。原件及 INT 现有 55 产品改动均保留。[整合回执与适用限制](integrations/61-final-measurements-2026-11-07/README.md)

11 份精确 baseline PASS、17 份行为 K 和 rm56／rm57 两个实际 E0004 compile INVALID 已独立核对，涵盖 30 receipt／90 raw／30 leases／28 artifact audits／17 comparisons／19 精确恢复；编译控制测试未启动，计 0 K。每个恢复记录核对 339 份源的字节／大小／mode，引用仍适用 baseline，没有新跑 restored 测试。全部 receipt 实际 HEAD 是 `03e330fe`，产品 pin 是 `01b4ce0d`。当前相关三份产品源码不变，55 probe 构造的独立 BEFORE／AFTER／full 按原范围复用，不宣称整个新 INT 树已完整变异测量。

原 62 点总账更新为 **51 个原位点有效 K／4 retired／6 实际 compile INVALID／m11 一份历史 timeout／0 待测**；同一共享 helper 为 **1 site／3 scopes**，另计且本轮 0 新 site。61 维持本地 closed／completed，本轮无新产品修复或重开；55 状态保留，73／74 partial/open，47／76 与原 18 行正文及用户接受权不变。普通归档 hook 为 SKIP／exit 0；本轮只做归档与维护文档检查，不运行 Cargo／full／fixtures／native、不进入执行 worker／私有 runtime／shared target 或 cache。首 root 授权因 false 占位 assert 的未执行准备错误及未独立归档的工具输出、组间 3.57 GiB 暂停／续跑、无法归因的自由空间波动和中间二进制保留限制均在整合说明中保留。未推送、合主线或写 GitHub；同步时发布本次限定测量补充，不重复关闭 61 或关闭父 47／76。

## 2026-11-07：73 关窗继续与协调退出本地关闭

从干净 INT `f7f7e4b4` 普通快进到 `7dfd0a07`；产品 `28ef9f08` 普通产品 hook 通过，合流后无产品输入差异。协调者按五条验收核对后，73 本地 closed／completed 并清除认领。恢复远端时同步实施、限制和 Closeout record，关闭后回读。[整合报告与原件](integrations/73-window-quit-2026-11-07/README.md)

74 的 73 前置满足，余下 Host 切片可以推进，74 整票仍 partial/open；76 等待 Tier A 候选与当次真实动作授权。47／76 的接受和关闭由用户决定，既有 18 行不变。未写 GitHub。

## 票 53／62／63 Workspace 恢复边界修复整合（2026-11-07）

Spec 1、Standards 1–2 的修复由来源 `codex/p1-review-fix63`（`7188f154`，产品 `bf9a9d4f`）正常快进进入 `codex/p1-remaining`。受影响行为及 178 个路径、16 份回执、48 份原件和复用的普通 hook 见[整合记录](integrations/63-review-boundaries-2026-11-07/README.md)。迁移只追加第 37 条，旧身份 NULL 保留；协议仍为 v11。53／62／63 实现已整合、待受影响独立复审，维持 open。GitHub 恢复后同步重开、修复与整合记录，保留既有关闭和首失败档案；目前无远端状态变动。

## 票 59／64／65／66 终端与服务生命周期修复整合（2026-11-07）

Spec 3–5、Standards 3 的修复从 `5d049b58` 普通快进至 `d0126703`，产品 `aca3edff`。终端最终派发与删规则排序，新建／重启保留原 Workspace 和实例身份，Stop 与 Keep 按真实归属及停止登记排序，未确认的结果继续报告未决。[整合记录](integrations/64-review-lifecycle-2026-11-07/README.md)绑定 191 个传入路径、9 份回执及 27 份计划／stdout／stderr，并注明旧基点变异与组合候选检查各自的适用范围。

四票保持 open，待受影响独立复审。恢复 GitHub 后按最终票据同步重开、修复与整合记录，保留原关闭记录和无效变异原件。

## 票 51／73 缓冲与退出草稿修复整合（2026-11-07）

Spec 6 从来源 `6c3bd019`（产品 `51298c75`）本地整合至 `codex/p1-remaining`。复用正确平台组合的普通 hook、定向 LLVM 和窄变异。历史串用产物按原限制留档。后续已合入 q2 原生档案：实际运行仍绑定固定产品 `51298c75`，来源 `ebe20794` 含原生与维护两次提交，集成产品未改。51／73 保持 open，待受影响独立复审。GitHub 恢复后同步重开、修复及限定范围的原生观察，保留历史验收和失败原件。见[整合报告](integrations/51-review-buffers-2026-11-07/README.md)。

## 票 67／68 Verification 证据边界修复整合（2026-11-07）

Spec 9、Standards 5–7 从来源 `f6508c1a`（产品 `3febaaad`）本地整合至 `codex/p1-remaining`。最终组合复用 85 项 LLVM 通过与普通完整 hook，实际 Desktop／Supervisor 平台库链接已绑定。历史 Node 定向回执及首次 LLVM 编译失败按原范围归档。67／68 保持 open，待受影响独立复审。恢复 GitHub 后同步重开、修复与整合记录，保留原关闭记录和首轮失败。见[整合报告](integrations/67-68-review-evidence-2026-11-07/README.md)。

## 票 57／61 最终派发对象修复认领（2026-11-07）

fresh `repair57_review_dispatch` 从最新 INT 独立认领 Spec 2，先准备批准对象在最终 ToolCall 派发前被替换的真实回归，按共享窗口执行 Rust。两票仍 open，已有关闭、测量和失败记录保留；GitHub 恢复后合并同步认领、重开及后续实际修复结果，不提前关闭。51／73 原生补验、其他修复组及 47／76 接受边界不变。

## 票 69／70／71 模型发送边界修复整合（2026-11-07）

Spec 7–8、Standards 4 从来源 `0613960b`（产品 `5b54693f`）本地整合至 `codex/p1-remaining`。合并保留 INT 的协调档案，产品字节与原普通完整 hook 一致。M39 记录 Attempt 的非秘密凭证观察版本，凭证写入与发送登记排序，Trace 记录首个 3xx。复用普通完整 hook 和组合 91 项 LLVM，并保留首轮夹具失败及最终夹具定向证据。69／70／71 保持 open，待受影响独立复审。GitHub 恢复后同步重开、修复和本地整合记录，保留原关闭与验收档案。见[整合报告](integrations/70-review-send-2026-11-07/README.md)。

## 票 57／61 最终 ToolCall 对象修复整合（2026-11-07）

Spec 2 修复产品 `b4b4dd72` 及来源档案 `f42b7d49` 已从 `65a8695f` 本地快进整合。五项业务 RED、22 项 GREEN、四个定向 KILLED 与普通完整 hook 按实测输入复用；[整合记录](integrations/57-final-dispatch-2026-11-07/README.md)保留适用边界。两票仍 open，待受影响独立复审。恢复后同步修复和整合记录，按当时实际状态回读。

## 票 51／63 编辑器写入交接修复整合（2026-11-07）

产品 `83011382`、来源 `5ab6e1a5` 已从 `868b2d11` 快进整合。两项宿主业务 RED、组合 20 项 GREEN、Node 覆盖矩阵、真实 Chromium F2 与普通产品 hook 按已核对的输入复用。两票保持 open。等待受影响独立复审及最终适用 74 候选的真实 Tauri/WebView 长 IPC 核验。恢复 GitHub 后同步修复和整合记录，保留旧 q2 的限定观察与失败原件，再按实际状态回读。[整合报告](integrations/51-editor-handoff-2026-11-07/README.md)

## 票 66 重试 Keep 批准修复整合（2026-11-08）

产品 `1cfe57ac` 和来源档案 `63cd55a5` 从 `5dd165f2` 快进整合。接管使用本次 ToolCall 获得的批准，撤销该批准触发对应作业收束。复用业务 RED、作业 16 项 GREEN、定向 KILLED 和第二轮普通产品 hook；首轮既有夹具失败及同产物单例结果均保留。66 保持 open，待受影响独立复审。恢复 GitHub 后同步修复与整合，保留原关闭和重开历史，按实际状态回读。[整合报告](integrations/66-current-keep-approval-2026-11-08/README.md)

## 票 62 展示对象身份与票 74 Host／资源修复整合（2026-11-08）

来源 `a5d7f501` 含票 62 产品 `c627f2c1` 和档案 `b8daa5b6`，最终组合产品为 `bf9015da`。两票已本地整合并保持 open，待受影响独立复审和最终原生核验。恢复 GitHub 后同步修复、原始证据和适用范围，保留既有关闭／重开历史及各轮失败，再按实际状态回读。[整合报告](integrations/62-74-host-review-2026-11-08/README.md)

## 票 75 价格与汇率修订顺序整合（2026-11-08）

产品 `1baa4951`、来源档案 `ede720a1` 已本地整合。M40 固定 Attempt 最终发送时可用的价格和汇率修订顺序，保留旧数据的未知依据。普通产品 hook 及同次 LLVM／V8 实测按来源绑定复用，首轮类型错误与次轮夹具目录缺失的原始失败随来源保存。75 保持 open，待受影响独立复审。恢复 GitHub 后同步修复、证据与适用范围，保留原关闭及重开历史，按实际状态回读。[整合报告](integrations/75-pricing-order-2026-11-08/README.md)

## 票 51／53／61 另存为目标与首次写前基线修复整合（2026-11-08）

产品 `453b7826`、来源档案 `639afe5b` 已从 `c84e0ce3` 本地整合。保留两项业务 RED、大小写别名 RED、空占位对照、最终 4 项 GREEN、两轮普通产品 hook 与同次覆盖证据。三票保持 open，待受影响独立复审及 51／63 最终原生核验。恢复 GitHub 后同步修复和证据限制，保留原关闭、重开及失败历史，按实际状态回读。[整合报告](integrations/51-53-61-save-as-target-2026-11-08/README.md)

## 票 69／70 凭证用途与设置提交修复整合（2026-11-08）

产品 `c1d5e72d` 已从 `6d8f9a1a` 本地整合。五项业务 RED、普通产品 hook、同轮 LLVM／V8 与质量报告按候选绑定复用。两票保持 open，待受影响独立 Spec／Standards 复审。恢复 GitHub 后同步修复、原始证据及适用范围，保留既有真实 Keychain／原生验收、关闭和重开的历史，再按实际状态回读。[凭证用途与设置提交整合](integrations/69-70-credential-purpose-2026-11-08/README.md)

## 62／74 重命名审阅和 Tier A 后续修复整合（2026-11-08）

组合产品 `af5b1966` 已从 `4a30d04e` 本地整合，包含 74 产品 `4b4e0db9`。保留两组 RED／GREEN、普通产品 hook、实际编译绑定、覆盖与首轮失败。两票保持 open，等待受影响独立 Spec／Standards 复审和最终原生核验。恢复 GitHub 后同步修复、兼容边界与证据范围，保留原关闭和重开历史，按实际状态回读。[整合报告](integrations/62-74-final-repairs-2026-11-08/README.md)

## 票 69 受理残留修复与 53 发布／捕获归档整合（2026-11-09）

69 产品 `5bdf4c00` 已从 `fa714c1b` 本地快进整合，同时带入 53 产品 `beab473c` 和归档 `13811a94`。非 `.scratch/` 字节和执行位与 `5bdf4c00` 一致，53 的 59 项归档哈希已复核匹配。69 最终检查原件没有找到可恢复副本，该缺口已如实记录。51、53、61、69 保持 open。恢复 GitHub 后同步修复、整合、53 残余 P1 和 69 证据缺口，保留原关闭、重开及失败历史，再按实际状态回读。[整合记录](integrations/69-53-admission-2026-11-09/README.md)

## 票 74 日志按记录时间保留修复整合（2026-11-09）

74 产品 `43b1621d` 经合并提交 `1976336d`（父 `3e2a5861`、`e52036b9`）本地整合，INT 快进到该提交。合并后普通 hook 与独立 `pnpm check` 证据均通过，产品字节与执行位已核对。74 保持 open，待受影响独立复审与原生核验；既有 `RollingLog::write` CRAP 11.0 待处理。恢复 GitHub 后同步修复、整合与待处理项，保留原失败与重开历史，再按实际状态回读。[整合记录](integrations/74-log-retention-2026-11-09/README.md)

## 票 70 认证用途与请求目标同一解析修复整合（2026-11-09）

70 产品 `9c1996fa` 经合并提交 `e5a62ee0`（父 `053f8f4b`、`6a25861b`）本地整合，INT 快进到该提交。合并后普通 hook 与独立 `pnpm check` 证据均通过，产品字节与执行位已核对。协调者决定 v1 记录不升 v2（用户可推翻），query／fragment 超出本票。70 保持 open，待受影响独立复审。恢复 GitHub 后同步修复、整合与两项决定，保留原关闭与重开历史，再按实际状态回读。[整合记录](integrations/70-url-target-2026-11-09/README.md)

## 票 53／62 批次来源与 Agent 写入范围修复整合，附原生／76 静态准备（2026-11-09）

53／62 交付 `8cb9509b` 经合并提交 `c66b8f92`（父 `8cb9509b`、`b60ea3eb`）本地整合，INT 快进到该提交，随后合入原生／76 静态准备 `50167533`，得到 `7ac84e3e`。合并后普通 hook 与独立 `pnpm check` 第二次证据均通过，第一次的偶发失败已保留。产品字节与执行位已核对。协调者裁定：范围外改动作为保留项写入既有 `restore_item` 表的 JSON 结局列，不新增迁移；三条已知限制不改；两处 Dryer 候选不阻塞。51、53、61、62 保持 open，待最终独立复审。恢复 GitHub 后同步修复、整合与裁定，保留原关闭、重开及失败历史，再按实际状态回读。[整合记录](integrations/53-62-provenance-2026-11-09/README.md)

## a9928e98 最终复审缺陷修复整合，票 51／53／61／62／70／74（2026-11-09）

产品 `8b15659e` 与交付记录 `8b14d6d6` 从 `a9928e98` 本地快进整合。产品字节与执行位已核对，与 `8b15659e` 一致，来源普通 hook PASS 按字节绑定复用。协调者裁定：接受 D2 偏离（含已知秘密的真实路径不登记目标、按整根处理）；接受 S1 选用时判定不可用；第 10 项只改进可诊断性，gateway-loss 偶发失败根因未确认。两轴评审原文与诊断已归档。六票保持 open。恢复 GitHub 后同步修复、整合与裁定，保留原关闭、重开及失败历史，再按实际状态回读。[整合记录](integrations/review-fix-a9928e98-2026-11-09/README.md)

## b55db383 受影响 Spec 复审修复整合，票 53／62（2026-11-09）

产品 `d530c3b2` 与交付记录 `72438546` 从 `b55db383` 本地快进整合。产品字节与执行位已核对，与 `d530c3b2` 一致，来源普通 hook PASS 按字节绑定复用。协调者裁定：接受 `user_saves` 与文件树共用同一个 `USER_WRITE_WINDOW`。复审原文已归档。两票保持 open。恢复 GitHub 后同步修复、整合与裁定，保留原关闭、重开及失败历史，再按实际状态回读。[整合记录](integrations/review-fix-b55db383-2026-11-09/README.md)

## 最终记账与本地关票，票 50／51／53／57／59／61–71／73–75（2026-11-09）

INT 快进到原生证据 `f6f6c36b`（只改 `.scratch/`），产品 tree 与最终候选 `78ce373d`／`d530c3b2` 一致。本地 closed／completed 并清除认领：57、59、64、65、66、51、53、61、67，各票追加逐项证据的 Closeout record。保持 open 并写明缺口与继续条件：62、63、68、69、70、71、74、75；76、47 交用户。50、73 的 Comments 追加最终候选原生复核 PASS，不改关闭状态。53、62 追加已知限制 C-1；63 追加 OutsideAgentReach 说明；74 追加 Go to Folder 观察项。review-72438546 原文、关票审计与协调者日志已归档到 `deliveries/p1-coordinator/`。恢复 GitHub 后按各票最新本地状态同步关闭／评论，保留原关闭、重开及失败历史，再回读；本地关闭不代表远端关闭，也不代表 P1 整体通过。[当前接续](deliveries/p1-coordinator/CURRENT.md)

## K1 合成 Keychain 与本地关票，票 69／70／71／75（2026-11-09）

用户在聊天中原话授权「授权 K1，开始合成 Keychain A/B 测试」（2026-11-09），只覆盖 K1。K1 证据 `64397ee0`（只改 `.scratch/`）本地快进整合，产品字节与 `d530c3b2` 一致。69 追加 K1 结果评论（A／B 每步 PASS、无系统提示、清理回验通过、授权原文、5bdf4c00 当前候选补证），随后 69、70、71 依次本地 closed／completed 并清除认领，各票追加逐项证据的 Closeout record；70 记「v1 不升 v2」待用户确认。75 追加复判，仍待 68，保持 open。恢复 GitHub 后按各票最新本地状态同步评论与关闭，保留原关闭、重开、失败及最终记账历史，再回读；本地关闭不代表远端关闭，也不代表 P1 整体通过。[当前接续](deliveries/p1-coordinator/CURRENT.md)

## 74 Codex 入包布局修复与 R3 部分签名证据整合，票 74／32（2026-11-09）

产品 `8b0db90c`（`scripts/tier-a/` 3 个文件）经 `3ec4c3fb` 快进进入 INT，R3 证据 `cd303b98`（只改 `.scratch/`）以 `--no-ff` 并入，非 `.scratch/` 与 `8b0db90c` 逐字节一致。74、32 各追加一条 Comments（Codex 布局改为 Mach-O 在 `Helpers`、非代码文件在 `Resources/durio/codex`、包根相对符号链接指向 `codex-package.json`；原因 R3 外层签名失败；Tauri 2.12.4 实测保留符号链接；正文相关表述以该条为准），`Sync:` 更新为 pending；74 保持 open，32 状态不变。P76-PLAN §5 追记全部用户授权。恢复 GitHub 后为 74、32 同步这两条评论并回读；未同步不代表远端已更新。[整合记录](integrations/repair74-codex-layout-2026-11-09/README.md)

## 74 Codex 布局复审修复第二次整合，票 21／32／74（2026-11-09）

复审修复产品 `d347ecba`（`scripts/tier-a/` 3 个文件）经修复分支 `b5d98ea9` 以 `--no-ff` 并入 INT，非 `.scratch/` 与 `d347ecba` 逐字节一致。21、32 各追加一条 Comments（Codex 布局裁定：Mach-O 在 `Helpers`，非代码文件在 `Resources/durio/codex`，包根一个相对符号链接；Stage 只精确放行该链接，`--verify` 按磁盘强制 `Helpers` 只含 Mach-O；21:109、32:43 原表述以此为准），74 追加复审修复结果；三票 `Sync:` 为 pending，74 保持 open，21、32 状态不变。恢复 GitHub 后为 21、32、74 同步这些评论并回读；未同步不代表远端已更新。[整合记录](integrations/repair74-codex-layout-2026-11-09/README.md#第二次整合)

## Tier A 签名身份改为 Apple Development，票 21／32／74（2026-11-09）

R3／K2／T1 证据 `3a2cf242`（只改 `.scratch/`）本地快进整合，非 `.scratch/` 与 `d347ecba` 逐字节一致。用户选择「改用 Apple Development（推荐）」：ADR 0003 修订为 Tier A 以本机 Apple Development 身份（Team `4WSZ5T33CY`）签名，GLOSSARY「开发构建」同步；验收与交接文档只追加注记。21、32、74 各追加一条 Comments（身份变更、Durio Dev 下 K2 FAIL／T1 PASS、Apple Development 下 K2／T1 PASS、证据指针；正文「Durio Dev」表述以该条为准），`Sync:` 为 pending；74 保持 open，21、32 状态不变。恢复 GitHub 后为 21、32、74 同步这些评论并回读；未同步不代表远端已更新。[整合记录](integrations/signing-identity-2026-11-09/README.md)

## R7／R2 与 76 Tier A 样本运行，票 64 重开，票 74／76 评论（2026-11-09）

证据 `da074c12`（只改 `.scratch/`）以 `--no-ff` 本地并入 INT，产品代码与 `d347ecba` 一致。64 重开：State 改为 open，原 Closeout record 与证据保留，Comments 追加智能破折号改写终端命令的事实及修复分支 `codex/p1-repair64-smart-dash`。74、76 的 Comments 追加 R7（v34 迁移被拒回滚、快照、归档分叉、v40 首启）与 R2 结果；76 追加样本运行摘要（S1–S14、31／31 超限及上限取消、18 行未验证、R8 PASS），74、76 记「打开文件夹」面板问题待复现。三票 `Sync:` 为 pending，74、76 保持 open。恢复 GitHub 后为 64 同步重开状态与评论、为 74、76 同步评论并回读；未同步不代表远端已更新。[R7／R2 交付](deliveries/r7-r2-2026-11-09/README.md) · [76 运行](deliveries/76-run-2026-11-09/README.md)

## repair64 智能破折号修复整合，票 50／51／67 重开，票 64 评论，票 74／76 更正（2026-11-09）

修复分支 `codex/p1-repair64-smart-dash` `1664d014` 以 `--no-ff` 本地并入 INT（合并 `0ecbe7ad`），非 `.scratch/` 与 `7c6fdd20` 逐字节一致。50、51、67 重开：State 改为 open，原 Closeout record 与证据保留，Comments 追加 WebKit 文本检查替换 `--` 与引号的缺陷、修复 `7c6fdd20`（共享 `LITERAL`、扫描测试）及继续条件（最终 76 重跑时完成原生步骤 7、8）。64 Comments 追加两轮修复结果，保持 open。74、76 Comments 追加更正：「打开文件夹」面板问题撤回，非产品缺陷。六票 `Sync:` 为 pending；68、75 不变。恢复 GitHub 后为 50、51、67 同步重开状态与评论，为 64、74、76 同步评论并回读；未同步不代表远端已更新。[整合记录](integrations/repair64-smart-dash-2026-11-09/README.md)

## R3 final 与 76 最终重跑整合，票 50／51／64／67 再次关闭，票 62／63／68／74／75／76 追加（2026-11-09）

证据 `82a69de1`、`9ebaf99f`（只改 `.scratch/`）本地快进整合，非 `.scratch/` 与 `7c6fdd20` 一致。50、51、64、67：State 改为 closed，追加 Closeout record（76 最终重跑在签名 A 上原生步骤 1–8 全部通过），原关闭、重开与证据保留。62、63、68、75 追加 76 最终重跑核对，保持 open；74、76 的 Comments 追加最终 R3 与 76 最终重跑结果，保持 open。十票 `Sync:` 为 pending，47 未改。恢复 GitHub 后为 50、51、64、67 同步关闭状态与记录，为其余六票同步评论并回读；本地关闭不代表远端关闭，也不代表 P1 整体通过。[整合记录](integrations/76-final-2026-11-09/README.md)

## 四分支合并与新候选 60014fae，票 62／63 关闭，票 64／68／75／15／76 追加（2026-11-09）

`codex/p1-62-label-evidence` `53df1c61` 快进，`codex/p1-fix-mono-dash` `08bfc9fb`、`codex/p1-fix-r5-offline` `25e2bb45`、`codex/p1-fix-s6-command-match` `4116eb9e` 依次 `--no-ff` 并入 INT（合并 `c1456b54`、`edbf6861`、`60014fae`），无冲突；合并后完整 `pnpm check` PASS。62：State 改为 closed，追加 Closeout record（两种来源标签原生补证，逐项映射）。63：前置 62 关闭后复核，State 改为 closed。64 追加 mono-dash 合入；68 追加 S6 修复与复判，保持 open（待新 A 上 S6 原生复验）；75 复判保持 open；15 Comments 与 76 Comments 追加用户裁定 R5 重试间隔维持票 15 现状。七票 `Sync:` 为 pending，47 未改。恢复 GitHub 后为 62、63 同步关闭状态与记录，为其余票同步评论并回读；本地关闭不代表远端关闭，也不代表 P1 整体通过。[合并与签名记录](deliveries/final-60014fae-2026-11-09/README.md)

## 候选 60014fae 原生复核整合，票 68／75 关闭，票 74／64／15／76 追加（2026-11-10）

`codex/p1-native-60014fae` `70fbbd07`（只改 `.scratch/`）本地快进整合，非 `.scratch/` 与 `60014fae` 一致。68：S6 在签名 A `bace8705…` 上原生通过，State 改为 closed，追加 Closeout record（逐项映射）。75：前置 68 关闭后复核，State 改为 closed。74 追加空数据区首次使用逐项结果，保持 open（Go to Folder、Tier A 诊断导出／隔离降级未复核）；64 追加 mono-dash 原生 PASS（保持 closed）；15 Comments 追加 R5 原生 PASS；76 Comments 追加事实与两项观察，保持 open。六票 `Sync:` 为 pending，47 未改。恢复 GitHub 后为 68、75 同步关闭状态与记录，为其余票同步评论并回读；本地关闭不代表远端关闭，也不代表 P1 整体通过。[原生复核](deliveries/native-60014fae-2026-11-10/README.md)

## 两分支合并与候选 048ea270 签名，票 62／68／76 追加（2026-11-10）

`codex/p1-fix-plan-row-stale` `cf2e079c` 快进进入 INT，随后 `codex/p1-fix-review-card-layout` `a63c45e8` 以 `--no-ff` 合入，得到 `048ea270`（tree `69d5ffa9`），无冲突。合并后完整 `pnpm check` PASS。A、B 已构建并签名，均未启动。68、62 各追加修复合入记录，保持 closed。76 Comments 追加事实，保持 open。三票 `Sync:` 为 pending，47 未改。恢复 GitHub 后为这三票同步评论并回读。[合并与签名记录](deliveries/final-048ea270-2026-11-10/README.md)

## 候选 048ea270 原生复核整合，票 74 关闭，票 76 追加（2026-11-10）

`codex/p1-native-048ea270` `ec42d0ea`（只改 `.scratch/`）本地快进整合，非 `.scratch/` 与 `048ea270` 一致，复用 048ea270 的 `pnpm check` 收据。74：Tier A 诊断导出与隔离降级通过，六项验收逐项有证据，State 改为 closed，清除认领，追加 Closeout record（含 Go to Folder 观察与 Escape 更正，原记录不改）。76 Comments 追加事实、四项异常（其一为可能的跨 Workspace 发送目标缺陷，未复现，提请用户）与 E0 前置复算（50–75 全部 closed），保持 open。两票 `Sync:` 为 pending，47 未改。恢复 GitHub 后为 74 同步关闭状态与记录，为 76 同步评论并回读；本地关闭不代表远端关闭，也不代表 P1 整体通过。[原生复核](deliveries/native-048ea270-2026-11-10/README.md)

## 候选 048ea270 两轴复审归档、18 行阶段判定与跟进票 77–83（2026-11-10）

用户裁定「都按你建议」后，协调者归档 `fa714c1b...1ee2fa12` 的[独立两轴复审](deliveries/p1-coordinator/review-048ea270-20261110/README.md)（无阻断项，附 SHA256SUMS），在候选 `048ea270` 上逐行绑定判定 47 的 18 行均通过并登记到 `docs/acceptance/stages/p1.md` 结果表（[阶段判定](deliveries/76-stage-judgment-2026-11-10/README.md)）。76、47 Comments 追加判定事实，保持 open，接受与关闭交用户；53、62、67、68、70、74 各追加「两轴复审处置」小节，保持 closed；新建跟进票 77–83（`Sync: pending`，本地编号不预占远端）。截图目录 `manual/r5/offline-try1-noaction/` 保留，不改写历史。恢复 GitHub 后：为 47、76 同步评论，为六张 closed 票同步追加小节，为 77–83 创建 Issue 并记录真实编号与 URL；本地判定不代表远端状态，P1 的用户接受另行处理。未推送、未合 main、未写 GitHub。

## 用户接受 P1 阶段判定，票 47／76 本地关闭（2026-11-10）

用户回复「接受并关闭 47／76」。47、76 的 State 改为 closed、Resolution completed，各追加 Closeout record；76 的七项验收逐项映射证据并勾选，47 正文与 18 行映射未改。`docs/acceptance/stages/p1.md` 追加用户接受一句，README、map、CURRENT 同步。两票 `Sync:` 为 pending。恢复 GitHub 后：为 47、76 发布 Closeout record 并以 completed 关闭、回读；77–83 另行创建。本地关闭不代表远端关闭，也不代表完整 V1 验收。未推送、未合 main、未写 GitHub。

## main 历史瘦身并合入 P1 成果（2026-11-10）

用户授权后，在独立克隆中从历史去掉 9 个超过 50 MB 的对象（含一个超过 GitHub 100 MB 上限的 200 MB 文件），`main` 从 `e7c47be5` 快进到瘦身后的 `f118f47c`。847 个提交一一对应，434 个 SHA 改变，产品代码逐提交相同；原分支 `codex/p1-remaining` 仍为 `bee5d1d6`，离线备份保存原始历史。恢复 GitHub 后推送的是 `main`；记录中的旧 SHA 按[提交映射](deliveries/p1-coordinator/history-slim-20261110/README.md)换算。未推送、未写 GitHub。

## 跟进票 77–83 集成（2026-11-10）

- 83：`codex/p1-fu-83` `8fd07766` 并入 `codex/p1-followups-77-83`（合并提交 `3302c8af`），`pnpm check` PASS；两项验收有证据，State closed、`Sync: pending`。恢复 GitHub 后创建 Issue 并以 completed 关闭、同步实施／合并／Closeout 记录。
- 77：`codex/p1-fu-77` `0855c28a` 并入 `codex/p1-followups-77-83`（合并提交 `eedea72f`），`pnpm check` PASS；逻辑与宿主拒收有证据，界面表现与签名 A `open -a` 复核未验证，State 保持 open、`Sync: pending`。恢复 GitHub 后创建 Issue 并同步实施／合并记录；原生复核通过后再关闭。
- 81：`codex/p1-fu-81` `733021be` 并入 `codex/p1-followups-77-83`（合并提交 `bdf61bee`），`pnpm check` PASS；两项验收有证据，但按协调者例外 State 保持 open、`Sync: pending`，待集成 code-review 核对「宿主反解析 Pi 包装的中继错误字符串」是否改为中继处直接记录原因。恢复 GitHub 后创建 Issue 并同步实施／合并记录；核对通过后再关闭。
- 78：`codex/p1-fu-78` `0585eaa6` 并入 `codex/p1-followups-77-83`（合并提交 `ae4f7496`），`pnpm check` PASS；取消提示逻辑与 WebKit 布局有证据，原生保存面板、blocked 场景复核与签名 A 上 Return 收起 Go to Folder 未验证，State 保持 open、`Sync: pending`；`DiagnosticsExport` CRAP 20 经协调者裁定暂接受，留待集成 code-review。恢复 GitHub 后创建 Issue 并同步实施／合并记录；原生验收通过后再关闭。
- 80：`codex/p1-fu-80` `f6d3e22e` 并入 `codex/p1-followups-77-83`（合并提交 `cb319d8e`），`pnpm check` PASS；宿主层降级退出不再残留 `activate.sock` 有 RED／GREEN／变异证据，修复按同一根因同时覆盖正常退出与「仍然退出」路径（协调者接受）；签名 A 上 D1 降级实例 ⌘Q 后回读 `run/` 未验证，State 保持 open、`Sync: pending`。恢复 GitHub 后创建 Issue 并同步实施／合并记录；原生验收通过后再关闭。
- 79：`codex/p1-fu-79` `601e6717` 并入 `codex/p1-followups-77-83`（合并提交 `a26a03ee`），`pnpm check` PASS（Rust 1128／26 ignored）；合并后 WebKit 布局夹具 24/24，两项验收按票面以夹具为证据，State closed、`Sync: pending`；`Facts` 为运行卡共用、运行卡事实值随之中文词不拆，经协调者接受。恢复 GitHub 后创建 Issue 并以 completed 关闭、同步实施／合并／Closeout 记录。
- 82：`codex/p1-fu-82` `1d0c535e` 并入 `codex/p1-followups-77-83`（合并提交 `fbfd9bbf`），`pnpm check` PASS（Rust 1129／26 ignored）；按用户裁定方案 1，拒绝留在 `Endpoint::parse`、不迁移旧修订，保存拒绝与读取路径特征均有证据，State closed、`Sync: pending`。恢复 GitHub 后创建 Issue 并以 completed 关闭、同步裁定评论／实施／合并／Closeout 记录。
- 集成 code-review 修复：`codex/p1-fu-review` `fdc001e5`（F1–F4）并入 `codex/p1-followups-77-83`（合并提交 `cd4b43d9`），`pnpm check` PASS（Rust 1129／26 ignored）；81 两项验收有证据、协调者对 `transport_error` 的裁定已记录，State closed、`Sync: pending`；77、78、80 保持 open 待签名 A 原生验收；79、82、83 State 不变。恢复 GitHub 后为 81 以 completed 关闭并同步评审修复／合并／Closeout 记录，77、80 同步评审修复与合并记录。
- 签名 A 与原生复核，77／78／80 关闭：集成 HEAD `a38eaf6b3` 构建并签名 A（外层 CDHash `f82df176…b576`，按授权只出 A，[构建与签名记录](deliveries/final-a38eaf6b-2026-11-10/README.md)）；原生记录分支 `codex/p1-native-a38eaf6b` `c2d75e26b`（只改 `.scratch/`）快进进入 `codex/p1-followups-77-83`，复用 `a38eaf6b3` 的检查回执（[原生复核](deliveries/native-a38eaf6b-2026-11-10/README.md)）。77（未点发送，实际续作与刷新前再发送只有自动化证据）、78（取消、Go to Folder Return、正常与 blocked 导出）、80（降级与正常退出后 `run/` 为空；强退与下次启动清理未原生复核）各追加原生复核与 Closeout record，State closed、`Sync: pending`。77–83 均已本地关闭。恢复 GitHub 后为三票创建 Issue 并以 completed 关闭、同步实施／合并／评审修复／原生复核／Closeout 记录。

## 77–83 并入 main、票 84／85 新建（2026-11-10）

用户调用 code-review 后裁定「按建议做」。并入前对 `b8fccb7c3...7a39f0337` 做两轴评审：Standards 无硬违规、7 条判断项，Spec 无阻断项、6 条记录。`codex/p1-followups-77-83` `7a39f0337` 快进并入 `main`，没有产生新的产品代码，签名 A `a38eaf6b` 的原生证据仍对应当前产品代码。用户接受票 81 的取舍，记录在该票。77、80、81 各追加并入与评审记录，State 不变。新建[票 84](issues/84-relay-reason-by-stage-review-followups.md)（评审跟进四项）与[票 85](issues/85-composer-narrow-buttons.md)（发送区按钮挤压），均 open、`GitHub: none`、`Sync: pending`。README 跟进票表格的状态列按逐票元数据更正为 closed。恢复 GitHub 后：为 84、85 创建 Issue 并记录真实映射；77、80、81 的追加记录随各票同步。未推送、未写 GitHub。

## 票 84 本地实施（2026-11-10）

分支 `codex/84-relay-reason-by-stage` 从 `main` 开出，实施四项，详见[票 84 Implementation record](issues/84-relay-reason-by-stage-review-followups.md#implementation-record2026-11-10)。`pnpm check` exit 0，两轴评审无阻断项。State 保持 open，待接受；产生了新的产品代码，签名 A `a38eaf6b` 的原生证据不再对应当前产品，是否重签与原生复核交协调者判断。恢复 GitHub 后，随 84 的创建一并同步实施记录。未推送、未合 main、未写 GitHub。

## 票 84／85 集中验收准备（2026-11-14）

保留票 84 提交 `7eae4d735` 的全部产品实现；票 85 在同一分支上增加一行按钮防收缩／换行样式，未提交。真实 RunsPanel 的 WebKit 夹具 7/7（含票 84 受理窗口与再次发送），既有审阅卡夹具 24/24；候选身份、项目检查与原生复核步骤见 [集中验收包](deliveries/84-85-acceptance-2026-11-14/README.md)。两票 State 保持 open，待用户集中接受；未重签、未运行本轮签名 A 原生验收。恢复 GitHub 后随两票创建同步本轮实施／证据记录，不能据此同步关闭。未推送、未合 main、未写 GitHub。

## 票 84／85 新 A 集中原生复核（2026-11-14）

用户明确授权构建、签名并完成集中原生复核。候选为 `7eae4d735` 加已评审的 #85 未提交补丁，以 342 个源码哈希冻结；新 A CDHash `5dc67827fde5759064901d19ce05a4d10840542a`，strict 验签与旧 A 指定要求校验通过。1100×760 原生长说明／按钮布局、新任务与复选、Workspace 往返通过；正常退出后进程和运行 socket 清空，Run／ModelRequest／Attempt 仍为 5／23／25。#84 短刷新窗口及后端行为复用既有自动化／WebKit，不声明新增真实 Provider 验收。完整构建、签名、失败记录及原生证据见 [本轮交付](deliveries/native-84-85-2026-11-14/README.md)。两票保持 open 待用户集中接受；恢复远端时同步本条及逐票评论，不同步关闭。未提交、未推送、未合 main、未写 GitHub。

## 票 84／85 用户接受与本地关闭（2026-11-14）

用户原话：「接受 #84／#85 的集中验收结果，关闭两票，并本地提交实现和验收证据，暂不推送。」84、85 设置 `closed／completed`，各追加 Closeout record；README 当前状态、验收包与原生报告同步接受事实。已接受候选及源码／签名哈希不变，既有自动化、WebKit、原生证据及限制全部保留。本地提交仅包含两票实现和相关证据／记账，不合 main、不推送、不写 GitHub。恢复远端后为两票创建真实映射，发布实现、评审、集中验收和用户接受记录，再以 completed 关闭并回读；此前各节的 open 是对应时间点的历史状态。

## 票 84／85 本地合入 main（2026-11-14）

用户明确授权本地合入 `main`、暂不推送。`main` 从 `042e74c6a` 快进到 `codex/84-relay-reason-by-stage` 的 `33d58189b`，完整包含两票实现、集中验收与用户接受／关闭记录。产品树未变，复用已通过检查与原生证据，见 [合入回读](deliveries/native-84-85-2026-11-14/main-merge.json)。逐票及 README／CURRENT 已追加事实，旧的「不合 main」是当时授权范围，不覆盖本次新授权。恢复远端后随两票同步本条；当前未推送、未写 GitHub，两票仍为本地 closed／completed。

## 票 41 Git 操作面本地解决（2026-11-14）

用户显式启动 grilling 讨论，三轮 Q1–Q9 均回复「都按推荐」。票 41 设 `resolved`、清除认领，完整决议在其 Answer；新增术语「合并冲突」「进行中的 Git 操作」「Git 效果」写入 `GLOSSARY.md`；P2 阶段清单补「Git 操作面」行，支持矩阵补两条已知限制，地图索引、README 与实现交接同步。恢复远端后为票 41 创建真实映射（父票为地图），发布 Answer 为 resolution comment 并关闭、回读；此前「票 41 保持 OPEN」的待办以本条为准。未实现产品、未提交、未推送、未写 GitHub。

## 票 86 P2 Git 实施规格发布（2026-11-14）

用户调用 `to-spec`，确认测试接缝为三处现有接缝、范围为票 41 加票 22 的 Git 入口。已创建本地实现票 [86：P2 Git](issues/86-p2-git-operations.md)（`GitHub: none`、`Status: ready-for-agent`、State open、Assignee none、`Sync: pending`），父票为地图、无前置；README 与票 41 的下游责任已指向它。恢复远端后发布完整规格与标签并记录真实编号；本地编号不预占 GitHub 编号。此记录仅表示规格已发布到本地跟踪器；未实现产品、未运行产品测试或真实模型、未提交／推送／写入 GitHub。

## 票 86 拆分为实施票 87–100（2026-11-14）

用户调用 `to-tickets` 并确认拆分方案。已创建本地实现票 87–100 共 14 张（`Parent: 86`、`GitHub: none`、`Status: ready-for-agent`、State open、`Sync: pending`），依赖边记在逐票 `Blocked by`，README 新增「P2 Git 实施规格与子票」一节；父票 86 正文未改。恢复远端后先创建票 86 的真实映射，再按依赖顺序创建 14 张子票、设置父子与阻塞关系并回读；本地编号不预占 GitHub 编号。未实现产品、未提交、未推送、未写 GitHub。

## 2026-11-14：P2 Git 本轮初始化

- 票 86 仅追加本轮集成启动 Comments；父票与 87–100 均保持 open，未新增远端映射。
- 主题 README 增加当前执行入口，授权、任务图和日志位于 [86-p2-git](deliveries/86-p2-git/README.md)。GitHub 待恢复并另行授权后同步；本轮仅本地提交，不推送、不写 GitHub。

## 票 89 本地集成与技术关闭（2026-11-14）

89 来源 `ticket/89-editor-conflict-blocks`／`ff0a5bb7d99d5f0f9973f38a4b79a81a4d2f6e32` 已快进进入 `int/p2-git-86`；State closed，Resolution `completed（技术关闭，待用户接受）`，Assignee none。有效 RED／GREEN、度量、变异与两侧集成检查成立，见 [merger 记录](deliveries/86-p2-git/89/MERGER.md)。主题 README 与交付任务图已同步；86 只追加 Comments，41／P2 场景及结果未改。票 worktree 已在证据保全且无占用／未提交内容后删除，来源分支保留。

恢复 GitHub 并获同步授权后，为 86／89 创建真实映射，发布实现、证据、限制及本地技术关闭事实；按届时用户接受状态同步，不把本地记录称作已远端关闭。其他子票仍 open，99 仍等待 95、96；无推送、合 main 或远端写入。

## 票 87 第二次本地集成与技术关闭（2026-11-14）

87 来源 `ticket/87-git-environment-and-agent-convention`／`7e022bd321f8e954dfc07f979693bd3e0281378f` 已快进进入 `int/p2-git-86`；State closed，Resolution `completed（技术关闭，待用户接受）`，Assignee none。三组有效 RED、产品度量与变异、逐项自动验收及并入后稳定 GREEN 36/36 成立；完整 hook 复用输入一致的 PASS，外层 SOURCE_CHANGED 保留。历史单次缺输出失败仍未定因，不声称修复；见 [merger 记录](deliveries/86-p2-git/87/MERGER.md)。来源 worktree 已在原件保全、干净且无占用后正常回收，分支保留。

README／任务图／SCENARIOS 已同步；场景 15 自动通过，场景 6 的完整面板失败语义仍待 96。96 的前置 87 已满足但仍等待 93；其余依赖不变。父票 86 只追加 Comments 并保持 open，41 与 P2 场景及结果未改。恢复 GitHub 并获同步授权后创建真实映射，发布实现、失败原件、限制和本地技术关闭事实，按届时用户接受状态处理远端关闭并回读；当前未推送、未合 main、未写 GitHub。

## 票 88 本地集成与技术关闭（2026-11-14）

88 来源 `ticket/88-git-identification-and-tree-status`／`87ee8bc315ee75952bf650284628d222d4c815cf` 先同步最新 INT，再以合并提交 `2a239255dd28f86ea0f587d7f4df9097ea38c60c` 正常快进进入 `int/p2-git-86`；State closed，Resolution `completed（技术关闭，待用户接受）`，Assignee none。八项自动验收、有效 RED／GREEN、CRAP／dryer／76 有效 K 与并入后 35/35＋13/13 GREEN 成立，组合完整 hook PASS；[merger 记录](deliveries/86-p2-git/88/MERGER.md)保留原始失败和适用限制。24 份 ignored 原件与覆盖二进制已保全，来源 worktree 干净无占用后正常回收，分支保留。

主题 README、任务图与 SCENARIOS 已同步；场景 3 自动通过，场景 2 只有状态读取切片，Diff 仍待 90。90／91／92 前置已满足并保持 open；90、92 已分派实施，91 待协调者分派。86 只追加 Comments 并保持 open，41 与 P2 场景及结果未改。恢复 GitHub 并获授权后创建真实映射，发布实现、证据、失败原件及本地技术关闭事实，按届时用户接受状态同步并回读；当前未推送、未合 main、未写 GitHub。

## 票 91 本地集成与技术关闭（2026-11-14）

91 来源 `ticket/91-batch-capture-head-and-restore-precheck`／`9c1e579425a9176e0fe990fb399b4d6e0686c335` 已先同步最新 INT（无新增差异），再正常快进进入 `int/p2-git-86`；State closed，Resolution `completed（技术关闭，待用户接受）`，Assignee none。六项自动验收、8 组有效 RED、22 函数 CRAP <10、dryer／17 当前有效 K 与两侧宿主各 125 passed／1 原有 ignored、前端各 7 passed 成立；完整 hook 产品输入仍适用。首次旧夹具失败及显式列名修复原件保留；[merger 记录](deliveries/86-p2-git/91/MERGER.md)。17 份 ignored 原件与覆盖二进制保全后，来源 worktree 在干净且无占用时正常回收，分支保留。

主题 README、任务图与 SCENARIOS 同步；场景 9 只通过恢复切片，缓冲／审阅刷新仍等待 97，整场景不记 PASS。90／92 仍独立实施，后续共享 ReviewPanel 与迁移夹具顺序指针保留。86 只追加 Comments 并保持 open，41 与 P2 场景及结果未改。恢复 GitHub 并获授权后创建真实映射，发布实现、证据、历史失败与本地技术关闭事实，按届时用户接受状态同步并回读；当前未推送、未合 main、未写 GitHub。

## 票 93 面板写通路实施记录（2026-11-14）

93 A1 在独立票树从集成产品 `4541715f4f0ee3c176d297c80b6c63fef9c9fe9b` 开始实现，State open。当前只登记初始化、两段式记录和暂存切片的有效 RED／GREEN，不代表整票完成；其余验收、度量与集成仍待完成。责任票 Comments 与[实施日志](deliveries/86-p2-git/93/ACTIONS.md)保存自主裁定和证据指针。GitHub 未写入；恢复后以最终交付记录同步，保留阶段性失败原件，不把当前进展当作技术关闭。

93 A1 后续已完成八项自动验收、15 组有效 RED／GREEN、107 个变更函数 CRAP <10（最大 9.0011）、84 个当前接受 K（66 工具＋18 语义），保留四条历史存活/非接受及覆盖率失败原件。完整说明、范围证明与持久证据指针见[93 交付](deliveries/86-p2-git/93/README.md)。本地正常完整 hook 提交准备中，State 仍 open；当前未同步 92／94／95 集成变化，后续由 merger 处理共享迁移与薄接线，再验证并决定技术关闭。原生界面与用户接受未验证；无推送、合 main 或 GitHub 写入。

93 A1 产品现已正常本地提交为 `78961c09ffce7135ec21e72ee0f189b643386e6a`。第二次完整 hook 的 `pnpm check` PASS，首次协议夹具失败原件保留；外层 SOURCE_CHANGED 仅为提交改变 HEAD，输入内容一致的精确证明已归档。票据 Delivery record 已更新，State 仍 open，等待 merger 同步当前 INT 并验证；不得把本次实现交回记成技术关闭或原生用户接受。

## 票 90 本地集成与技术关闭（2026-11-14）

90 来源 `ticket/90-uncommitted-changes-and-diff-targets`／`a5da9770f799ff9d727a1a22ca474753eeb9e3b9` 先同步当前 INT，合并提交 `4541715f4f0ee3c176d297c80b6c63fef9c9fe9b` 正常快进进入 `int/p2-git-86`；State closed，Resolution `completed（技术关闭，待用户接受）`。七项自动验收、19 组有效 RED／GREEN、CRAP／dryer／109 K＋1 等价存活、来源正常完整 hook 与并入后 148 passed／1 原有 ignored＋76 passed 成立；[merger 记录](deliveries/86-p2-git/90/MERGER.md)保留全部原始失败与适用限制。31 份 ignored 原件及合并后 28 份副本均已保全，来源树干净、已集成且无占用后正常回收，分支保留。

主题 README／任务图／SCENARIOS 已同步；场景 1、2 自动通过，93／94／95 的前置满足，93 已由协调者分派。父规格 86 只追加 Comments 并保持 open，41 与 p2.md 未改。恢复 GitHub 并获授权后创建真实映射，发布实现、证据、历史失败及技术关闭事实；按届时用户接受状态同步并回读。当前未推送、未合 main、未写 GitHub，不宣称 P2 Git 整体或原生 UI 验收通过。

## 2026-11-14：92 本地集成与技术关闭（待用户接受）

92 来源 `ticket/92-git-effects-on-tool-calls`／冻结 `374204aa751d2ae3d5288d7acf7daa6773ca8916` 先同步最新 INT，再以 `17bed633badc6ed1aa1ce361ee83d89a99534ba8` 正常快进集成；State closed，Resolution `completed（技术关闭，待用户接受）`，Assignee none。七项自动验收、13 组有效 RED、36 函数 CRAP<10、dryer 与 44 有效 K＋1 等价存活成立。正常完整 hook PASS，INT 稳定 339 passed／4 原有 ignored＋41 passed；首轮计划遗漏筛选的 INCOMPLETE 及全部历史失败保留。迁移顺序维持 91→92，旧 schema 回归通过；[merger 记录](deliveries/86-p2-git/92/MERGER.md)。343 份 ignored 原件／刷新副本保全后正常回收来源 worktree，分支保留。

主题 README／任务图／SCENARIOS 同步；场景 13 的 ToolCall 记录与 14 的未采集切片通过，历史跳转／面板并发归属仍待 100，整场景未完成。100 的前置 92 已满足，仍等待 94、96；93／95 独立实施，94 等待分派。86 只追加 Comments 并保持 open，41 和 p2.md 不改。恢复 GitHub 并获授权后创建真实映射，发布实现、证据、历史失败与技术关闭事实，按届时用户接受状态同步并回读；当前未推送、未合 main、未写 GitHub，不宣称 P2 Git 整体或原生 UI 验收通过。

## 2026-11-14：94 提交历史本地实施

94 从 `c665fb5669e56d5ffc9e404f7a846e61784f7304` 在 `ticket/94-commit-history` 实施，责任票追加分页与 Workspace 范围的自主裁定；[交付与自动证据](deliveries/86-p2-git/94/README.md)。State 仍 open，未完成整合关闭；恢复 GitHub 并获授权后发布对应实现、证据与限制，创建真实映射并回读。原生 UI、真实模型、推送和 main 合并不在本票当前执行范围。

94 产品已本地提交 `0a73ba82fbe112fdc25fa2870fdeea0bdf68a38b`，正常完整 `pnpm check` PASS；验收、RED／GREEN、CRAP／dryer／43 有效 K 及历史失败原件已登记。State 仍 open，等待 merger 同步 INT 并核验后技术关闭；远端发布与回读仍待恢复和授权。

## 2026-11-14：95 本地集成与技术关闭（待用户接受）

95 来源 `ticket/95-merge-conflict-detection`／`de33f62aa349c8ee19ba16b552d3870ca5124057` 先同步当前 INT，再以 `34422e317d3a338024f864c9876b60dd5ac3459b` 正常快进集成；State closed，Resolution `completed（技术关闭，待用户接受）`，Assignee none。六项自动验收、有效 RED、17函数 CRAP<10、dryer 与50项适用K成立（38项当前全部输入一致＋12项透明Box明确复用）。完整hook的382项输入仍适用；INT新回归27宿主／22视图全通过。1695原件及9530份ignored原件保全后正常回收来源树，分支保留；首次Clippy失败、正常完整重试及历史无效记录保留，见[merger记录](deliveries/86-p2-git/95/MERGER.md)。

主题README／任务图／SCENARIOS同步；场景10自动通过，98前置满足，99仍等待96。93／94仍独立实施。86只追加Comments并保持open，41和p2.md不改。恢复GitHub并获授权后创建真实映射，发布实现、证据、历史失败和技术关闭事实，按届时用户接受状态同步并回读；当前未推送、未合main、未写GitHub，不宣称P2 Git整体或原生UI验收通过。

## 2026-11-14：94 本地集成与技术关闭（待用户接受）

94 来源 `ticket/94-commit-history`／`736224491ab13da046e3f0fdea3371e87e1caa63` 先同步当前 INT，再以 `76047883df11f1e7432bc6057b56d27dd305f655` 正常快进集成；State closed，Resolution `completed（技术关闭，待用户接受）`，Assignee none。六项自动验收、9 组有效 RED、CRAP／dryer、43 项有效 K 和原件核验成立；来源完整 hook Rust1198／0／26既有ignored＋491／48／145通过，INT 35宿主＋48视图全过。40函数原字节复用，组合协议函数实际刷新 CRAP3／覆盖率100%。3240份ignored原件／刷新副本保全后正常回收来源树，票分支保留；[merger记录](deliveries/86-p2-git/94/MERGER.md)。历史INVALID索引保留17条，当前16条仍无receipt，另1条过早历史分类已有独立有效K且在43项内，活跃记账已更正。

主题 README／任务图／SCENARIOS 同步；只读提交历史切片通过，场景13仍待100的标记与跳转，100前置92／94已满足而96未完成。93／98独立实施，96仍等93，99仍等96。86只追加Comments且保持open，41与p2.md不改。恢复GitHub并获授权后创建真实映射、发布实现与证据／历史限制／技术关闭事实并回读；当前未推送、未合main、未写GitHub，不宣称P2整体或原生UI通过。

## 票93本地集成与技术关闭（2026-11-14）

93来源 `ticket/93-panel-git-operations-init-and-staging`／`ef071c93f302448ae0d3e5ca2c1d93f9c2d51aff` 先同步当前INT，再以 `ff5eeda2e6e283b605885abf4fb831d229b44023` 正常快进进入 `int/p2-git-86`；State closed，Resolution `completed（技术关闭，待用户接受）`，Assignee none。八项自动验收、15组有效RED、107函数CRAP<10和84唯一有效K成立；来源正常完整hook1220／0／26＋502／48／145、INT稳定30监督器＋127宿主＋83视图全部通过。保留SOURCE_CHANGED外层原判、历史失败与四条未接受变异。12244份ignored原件保全，来源clean无占用后正常回收，分支保留；[merger记录](deliveries/86-p2-git/93/MERGER.md)。

主题README、任务图和SCENARIOS同步；96／97前置满足，99／100仍等待96，场景4只通过外部部分暂存保持前提。86只追加Comments并保持open，41和p2.md不改。远端恢复并获授权后创建真实映射、发布实现/证据/限制/技术关闭事实并回读；当前未推送、未合main、未写GitHub，不宣称原生UI、用户接受或P2整体通过。

## 2026-11-18：98 本地集成与技术关闭（待用户接受）

98 来源 `ticket/98-agent-assisted-conflict-resolution`／`15cefb658cb7f37eac3df79b25f55d7a3f481d66`（产品 `ed1084fac`）先合入当前 INT `12b200af3`，合并提交 `2fe439f6aca2fcfcd65a078f7a6283f93a971855`（tree `f280f47dd247c7f95bbfe33a6b417a663219a8ba`）经正常完整 hook PASS，再正常快进 `int/p2-git-86`；State closed，Resolution `completed（技术关闭，待用户接受）`，Assignee none。七条自动验收、5 份有效 RED、18 函数 CRAP 最高 6、30 项当前唯一有效 K 成立；INT 完整 `pnpm check` Rust1225／0／26既有ignored＋505／48／145通过。面板冲突双方保留，协议 TS 由 Rust 源重新生成；首次 hook 的 `dscl` 环境失败原件保留。ignored 原件保全后正常回收来源树，分支保留；[merger记录](deliveries/86-p2-git/98/MERGER.md)。

主题 README／任务图／SCENARIOS 同步；场景12自动通过。96／97 仍在实施，99／100 仍等待 96。86 只追加 Comments 并保持 open，41 与 p2.md 不改。恢复 GitHub 并获授权后创建真实映射、发布实现／证据／限制／技术关闭事实并回读；当前未推送、未合 main、未写 GitHub，不宣称 P2 整体或原生 UI 通过。

## 2026-11-18：97 本地集成（保持 open，待 96）

97 来源 `ticket/97-branch-create-and-switch`／`00fd256b59bd27c8ddf5c5d1ae156a3b6f7e8163`（产品 `d39a7302f`）已先合入当前 INT `6961343`，合并提交经正常完整 hook（`pnpm check` exit 0，Rust1235／0／26既有ignored＋514／48／145）验证；随后正常快进 `int/p2-git-86`，INT tree `a0f637825540aa485d6badcb904d6cd46e45c81a` 与 hook 验证的 stagedTree 相同，按哈希复用该完整检查。**State 保持 open**：「游离 HEAD 时可以提交」的提交动作依赖尚未并入的 96，96 并入后补自动用例再审计关票（协调者裁定，记于责任票 Comments）。ignored 原件保全后正常回收来源树，分支保留；[merger记录](deliveries/86-p2-git/97/MERGER.md)。

主题 README／任务图／SCENARIOS 同步；场景7、9自动通过，场景8切换部分通过、「中止」待99。96 仍在实施，99／100 仍等待 96。86 只追加 Comments 并保持 open，41 与 p2.md 不改。恢复 GitHub 并获授权后创建真实映射并发布实现／证据／限制；当前未推送、未合 main、未写 GitHub，不宣称 P2 整体或原生 UI 通过。

## 2026-11-18：96 本地集成并技术关闭

96 来源 `ticket/96-commit`／`86c05ad5c6fde0fa06a9eac15def53b4f090a86a`（产品 `5b1bd7d66`，同步 INT `a45751dce` 的合并提交 `06a64d85e` 正常完整 hook PASS）已正常快进进入 `int/p2-git-86`；State closed，Resolution `completed（技术关闭，待用户接受）`，Assignee none。INT tree 与 hook 验证的 tree 不同（多一笔交付文档），在 INT 经 heavy.sh 重跑完整 `pnpm check`，exit 0（Rust1243／0／26既有ignored＋518／48／145）。八条验收逐项自动证据、9 份有效 RED、CRAP<10、41 K＋2 等价存活经 merger 审计成立；见 [merger记录](deliveries/86-p2-git/96/MERGER.md)。ignored 原件保全后正常回收来源树，分支保留。

主题 README／任务图／SCENARIOS 同步；场景4、5、6自动通过。99、100 已解锁，97 待补游离 HEAD 提交用例。86 只追加 Comments 并保持 open，41 与 p2.md 不改。恢复 GitHub 并获授权后创建真实映射并发布；当前未推送、未合 main、未写 GitHub，不宣称 P2 整体或原生 UI 通过。

## 2026-11-18：97 关票审计并技术关闭

97 接续提交 `ticket/97-branch-create-and-switch`／`ed84a45859dc7d97cf04d93b3ee9647ea0605985`（只加了宿主用例 `committing_on_a_detached_head_stays_detached_at_the_new_commit`，起点 INT `0c3accb68`）已正常快进进入 `int/p2-git-86`。State closed，Resolution `completed（技术关闭，待用户接受）`，Assignee none。该提交的完整 hook 没有 stagedTree 记录，因此在 INT 经 heavy.sh 重跑完整 `pnpm check`：exit 0（Rust1244／0／26既有ignored＋518／48／145）。八条验收逐项有自动证据（第八条两半都有）；8 份有效 RED 及对应 GREEN；第八条只有 GREEN（裁定 A3）。CRAP 最高 9.0；TS 变异逐站点审计结论为当前站点 29 K、3 等价存活，1 个 INVALID 原件保留；Rust 11 K。见 [merger 记录](deliveries/86-p2-git/97/MERGER.md)。

主题 README／任务图／SCENARIOS 已同步；场景7、9自动通过，场景8切换部分通过、「中止」待99。99、100 实施中。86 只追加 Comments 并保持 open，41 与 p2.md 不改。GitHub 恢复并获授权后，创建真实映射并发布；当前未推送、未合 main、未写 GitHub，不宣称 P2 整体或原生 UI 通过。

## 2026-11-18：100 并入并技术关闭

100 来源 `ticket/100-durio-commit-marks-and-operation-log`／`1c46de26b827cf1fd58d91ef07366b8d84e02b9f`（产品 `414ece7d7`，正常完整 hook 通过；合入 INT `42fa0f33e` 的合并提交 `f6afbe281` 另经 heavy.sh 完整 `pnpm check` 通过）已正常快进进入 `int/p2-git-86`。State closed，Resolution `completed（技术关闭，待用户接受）`，Assignee none。INT tree 与已验证的合并树不同（多两份交付文档），因此在 INT 经 heavy.sh 重跑完整 `pnpm check`：exit 0（Rust1247／0／26既有ignored＋529／48／145）。 七条验收逐项有自动证据；5 份有效 RED；40 个变更函数 CRAP 最高 9.01；变异 41 K，每个都有 receipt 和 KILLED compare。限制 A4 经审计属于验收范围外的已披露限制。见 [merger 记录](deliveries/86-p2-git/100/MERGER.md)。

主题 README／任务图／SCENARIOS 已同步；场景 13、14 自动通过。只剩 99 仍在实施。86 只追加 Comments 并保持 open，41 与 p2.md 不改。GitHub 恢复并获授权后，创建真实映射并发布；当前未推送、未合 main、未写 GitHub，不宣称 P2 整体或原生 UI 通过。

## 2026-11-18：99 并入并技术关闭

99 来源 `ticket/99-resolve-continue-and-abort`／`4c36d99399b4de71708d7806b617fe8188734910`（产品 `99c8ccc21`、合入 INT `a05b065ab` 的合并提交 `01caa266b` 均正常完整 hook 通过）已正常快进进入 `int/p2-git-86`。State closed，Resolution `completed（技术关闭，待用户接受）`，Assignee none。INT tree 与已验证的合并树不同（多交付文档与 Comments），因此在 INT 经 heavy.sh 重跑完整 `pnpm check`：exit 0（Rust1255／0／26既有ignored＋537／48／145）。八条验收逐项有自动证据；9 份计入的有效 RED，其中继续／中止两组为事后换入桩源取得，记为过程偏差 R1；41 个变更函数 CRAP 最高 9.0；变异 74 K＋4 等价。见 [merger 记录](deliveries/86-p2-git/99/MERGER.md)。

主题 README／任务图／SCENARIOS 已同步；场景 8、11 自动通过，15 个场景均自动通过。14 张子票全部技术关闭，下一步为固定候选、独立评审与最终完整检查。86 只追加 Comments 并保持 open，41 与 p2.md 不改。GitHub 恢复并获授权后，创建真实映射并发布；当前未推送、未合 main、未写 GitHub，不宣称 P2 整体或原生 UI 通过。

## 2026-11-18：P2 Git 87–100 用户接受并本地合入 main

用户回复「接受，合并」。87–100 共 14 张子票改为 `Resolution: completed（2026-11-18 用户接受）`；P2「Git 操作面」行在 p2.md 记为通过（自动证据，无原生 UI 验收）。`main` 从 `02d829fcc` 快进到 `int/p2-git-86` 的 `7a33cf319`，产品树与通过完整检查的候选 `b20e2293b` 相同，见 [合入回读](deliveries/86-p2-git/main-merge.json)。此前同日的第二轮评审修复与用户裁定见 [交付报告](deliveries/86-p2-git/README.md) 第 11、12 节。86 保持 open。恢复远端并获授权后，为 86–100 创建真实映射并同步实现、验收、裁定与关闭记录；当前未推送、未写 GitHub。

## 2026-11-18：P2 Git 原生界面验收

用户要求后，在开发构建 `main` `fd6ab757a` 上完成十五个场景的原生界面验收，记录见 [native-20261118](deliveries/86-p2-git/native-20261118/README.md)；p2.md 结果表追加一行。九条界面现象未修、未开票。恢复远端后随 86–100 一并同步；当前未推送、未写 GitHub。

## 2026-11-18：P2 Git 原生验收跟进票 101–109 本地新建

用户要求把原生验收的九条观察都开票。新建 101–109（`Parent: 86`，`GitHub: none`），编号按协调者推荐、用户批准的处理顺序；101、102、105、109 为 `needs-triage`，108 为 `needs-info`，其余 `ready-for-agent`。均未实施。恢复远端并获授权后创建真实映射；当前未推送、未写 GitHub。

## 2026-11-18：跟进票 101、102、105、109 裁定

用户回复「待裁定的都按你推荐，不开始实施」。四张票各写入裁定一节并改为 `ready-for-agent`：101 普通文件内容一致时允许恢复；102 环境前提类拒绝留「未启动」记录、输入校验类不留；105 提交前提示缺身份，宿主的预检与记录保留；109 `seq` 不改、标题补 Run 标识。108 仍为 `needs-info`。全部未实施。随 101–109 一并同步；当前未推送、未写 GitHub。

## 2026-11-18：107 本地实现并入跟进集成分支

`impl/107`（`4649c5363`）以 `--no-ff` 并入 `int/p2-followups-101-107`，合入 `pnpm check` 通过。107 State 为「已实现，待用户接受」，两条验收仅自动化覆盖、原生界面未验证；成功提交后刷新出错时保留信息一项待裁定。详见[票 107](issues/107-commit-message-cleared-after-commit.md)。未同步：随 101–109 一并同步；当前未推送、未写 GitHub。

## 2026-11-18：106 本地实现并入跟进集成分支

`impl/106`（`cfd5f11a9`）以 `--no-ff` 并入 `int/p2-followups-101-107`，合入 `pnpm check` 通过。106 State 为「已实现，待用户接受」：只修头部状态读取路径，diff、面板、冲突读取遇短 index 仍报「no longer exists」，是否扩展待裁定；原生界面未复验。详见[票 106](issues/106-git-read-failure-reason-text.md)。未同步：随 101–109 一并同步；当前未推送、未写 GitHub。

## 2026-11-18：103 本地实现并入跟进集成分支

`impl/103`（`2dacb5406`）以 `--no-ff` 并入 `int/p2-followups-101-107`，合入 `pnpm check` 通过。103 State 为「已实现，待用户接受」：验收条目 2 只部分满足（同一分支上的 HEAD 移动看不出来），另有调用抛错／HEAD 未采集结果的隐藏范围、被拒恢复回落到顶部显示三项待裁定；原生界面未验。详见[票 103](issues/103-stale-panel-result-text.md)。未同步：随 101–109 一并同步；当前未推送、未写 GitHub。

## 2026-11-19：102 本地实现并入跟进集成分支

`impl/102`（`6d449909d`）以 `--no-ff` 并入 `int/p2-followups-101-107`，合入 `pnpm check` 通过。102 State 为「已实现，待用户接受」：四条验收自动化覆盖，环境前提类拒绝登记「未启动」、输入校验类不留记录，判定只在 `git_panel.rs::recorded_refusal`，规则同日写入票 100 Comments（票 100 State 不变）；`dispatch` CRAP 19 留到评审修复；原生界面未验。详见[票 102](issues/102-panel-refusals-in-operation-log.md)。未同步：随 101–109 一并同步；当前未推送、未写 GitHub。

## 2026-11-19：101 本地实现并入跟进集成分支

`impl/101`（`a88212888`）以 `--no-ff` 并入 `int/p2-followups-101-107`，合入 `pnpm check` 通过。101 State 为「已实现，待用户接受」：验收 2–4 自动化覆盖；验收 1 只对修改类改动满足，内容相同、身份不同的新建／重命名文件仍暂缓（原因改为 Replaced），待用户裁定；协议 `Restored` 新增 `replaced`、新增 `RestoreConflict::Replaced`；原生界面未验。详见[票 101](issues/101-restore-after-branch-round-trip.md)。未同步：随 101–109 一并同步；当前未推送、未写 GitHub。

## 2026-11-19：104 本地实现并入跟进集成分支

`impl/104`（`2ea1de4fe`）以 `--no-ff` 并入 `int/p2-followups-101-107`，合入 `pnpm check` 通过。104 State 为「已实现，待用户接受」：四条验收自动化覆盖；落点按动作划分，成功／失败结果文字随之移到 BranchPicker 或改动列表，commit／init／continue／abort 仍在 CommitBox 下；从文件树右键菜单暂存时结果显示在改动列表，在「本会话批次改动」标签时暂时看不到；工具链不可执行期间派发前被拒的结果在工具链可执行后一并清除；`publishPanel` CRAP 11.1 留到评审修复；原生界面未验。详见[票 104](issues/104-panel-refusal-placement.md)。未同步：随 101–109 一并同步；当前未推送、未写 GitHub。

## 2026-11-19：105 本地实现并入跟进集成分支

`impl/105`（`4682232b5`）以 `--no-ff` 并入 `int/p2-followups-101-107`，合入 `pnpm check` 通过。105 State 为「已实现，待用户接受」：四条验收自动化覆盖；身份判定只在 `git_read::commit_identity` 一处，经 `commitUnavailable` 在点击前下发，派发预检复用同一判定，「未启动」记录不变；窗口聚焦时重读 Git 状态以反映 `~/.gitconfig` 变化，重读期间保留当前状态；`FilesPanel.tsx` 接线行无自动化覆盖；原生界面未验。详见[票 105](issues/105-commit-identity-reason-before-click.md)。未同步：随 101–109 一并同步；当前未推送、未写 GitHub。

## 2026-11-19：评审修复并入

集成分支 `46a52d921` 的评审发现（清单原文 `.scratch/checks/review-fix/review-findings.md`）在 `impl/review-fix`（`ea46d284d`）上修复，以 `--no-ff` 并入 `int/p2-followups-101-107`（合并 `b46761e13`），合入 `pnpm check` 通过：Rust 1269 通过／0 失败／26 ignored（比 105 合入时的 1267 多 S2 新增的 2 条 `git_read` 用例），Node 748。修复 S1、S4、T4（104），S2（106），S3、T1（107），T3（102／105），T4、T5、T6（103），各票 Comments 已记录；T2 未修：需新错误类型与 NotStarted 字段的协议改动，且会推翻 104 备注③已接受的取舍。各票 State 不变。未同步：随 101–109 一并同步；当前未推送、未写 GitHub。

## 2026-11-20：跟进票 101–107 原生界面验收

在集成分支 `38e9bc2b8` 的开发构建上（`durio-desktop` sha256 `18e027903b2c1a79a91fb159b707d4d14b53fc65de9618f40004c8280c9da03b`，`durio-supervisor` `ae4b5017f2ed7d605d24e9046e8f5be59b262c8a70af80a443efffa948593a32`）完成 101–107 的原生界面验收，记录见 [native-20261120](deliveries/p2-followups-101-107/native-20261120/README.md)，证据清单 sha256 `a3f6abe7ded057accb0b0e31ca1250da7bf503187a904f0bf95545f1492df84e`。101–107 各追加一条验收 Comment，已勾选条目的「原生界面未验」注记改为实际结论；票 100、102、105 各追加一条更正 Comment：判定函数 `recorded_refusal` 在评审修复 T3 后已不存在，现为 `git_panel.rs` 的 `Environment::hand_over`。各票 State 不变。未同步：随 101–109 一并同步；当前未推送、未写 GitHub。

## 2026-11-23：跟进票 101–107 用户接受并本地合入 main；新开 110、111

用户回复「都按推荐」。101–107 本地 closed／completed；`main` 从 `78b5fb917` 以 `git merge --ff-only` 快进到 `int/p2-followups-101-107` 的 `462964546`，[合入回读](deliveries/p2-followups-101-107/main-merge.json)。裁定记入 101（备注①维持暂缓）、103（待裁定项①转票 110）、104（T2 维持现状）的 Comments；108、109 各追加一条批准记录（108 复现尝试，109 开始实施）。本地新建 [票 110](issues/110-panel-result-outlives-its-repository-state.md)、[票 111](issues/111-unreadable-index-reason-text.md)，`GitHub: none`，只开票、未批准实施。待同步：101–107 的实现／验收／关闭，108、109 的 Comments，110、111 的创建与父子关系（Parent 86）。当前未推送、未写 GitHub。

同日追加：用户回复「106 那条也并进 111 的验收」，票 106 实现者备注①并入票 111 的验收，106 追加一条裁定 Comment，接受不变。待同步内容随之更新。

## 2026-11-23：跟进票 108、109 本地实现、集成与原生界面验收

`impl/109`（`e693f75e8`）与 `impl/108`（`38818b9dc`）以 `--no-ff` 并入 `int/p2-followups-108-109`（`9777aafa7`），合入 `pnpm check` 通过。108 的 Status 由 `needs-info` 改为 `ready-for-agent`（调查后用户裁定按缺陷修，并追加分支与提交历史重读的裁定）；108、109 State 为「已实现，待用户接受」。原生界面验收两轮，记录见 [native-20261123](deliveries/p2-followups-108-109/native-20261123/README.md)。待同步：108、109 的裁定、实现、验收 Comments。尚未并入 `main`；当前未推送、未写 GitHub。

## 2026-11-23：跟进票 108、109 用户接受并本地合入 main；新开 112

用户回复「都按建议，继续」。108、109 本地 closed／completed；`main` 从 `57d2ef127` 以 `git merge --ff-only` 快进到 `int/p2-followups-108-109` 的 `875361b68`，[合入回读](deliveries/p2-followups-108-109/main-merge.json)。裁定记入 108（面板操作之后的刷新转票 112；读取失败恢复后新分支名丢失不做）与 109（Run 列表跨会话的轮次重号不做）的 Comments。本地新建[票 112](issues/112-panel-operation-reread-keeps-git-status.md)，`GitHub: none`，已批准实施。待同步：108、109 的裁定、实现、验收与关闭，112 的创建与父子关系（Parent 86）。当前未推送、未写 GitHub。

## 2026-11-23：跟进票 112 本地实现与原生界面验收

`impl/112`（`9a7e8ef42`）实现票 112，提交 hook 的完整 `pnpm check` 通过；State 为「已实现，待用户接受」。原生界面验收记录见 [native-20261123](deliveries/p2-followups-112/native-20261123/README.md)。待同步：112 的创建、实现与验收 Comments。尚未并入 `main`；当前未推送、未写 GitHub。

## 2026-11-24：跟进票 112 用户接受并本地合入 main；票 110 范围增加一种情形

用户回复「都按推荐，继续」。112 本地 closed／completed；`main` 从 `69e4a2f57` 以 `git merge --ff-only` 快进到 `impl/112` 的 `0ea09fe6e`，[合入回读](deliveries/p2-followups-112/main-merge.json)。[票 110](issues/110-panel-result-outlives-its-repository-state.md) 增加第 4 种情形与一条验收（手动刷新之后旧结果文字仍在），仍只开票。待同步：112 的创建、裁定、实现、验收与关闭，110 的正文变更。当前未推送、未写 GitHub。

## 2026-11-24：批准实施 111、110

用户回复「按推荐，先做 111 再做 110」。111、110 各追加一条批准记录。待同步：两票的 Comments。当前未推送、未写 GitHub。

## 2026-11-24：跟进票 110、111 本地实现与原生界面验收

`impl/111`（`ba8f2bf3f`）实现票 111，`impl/110`（`18e870f93`，以 `impl/111` 为起点）实现票 110；两票 State 为「已实现，待用户接受」。原生界面验收记录见 [native-20261124](deliveries/p2-followups-110-111/native-20261124/README.md)。待同步：110、111 的实现与验收 Comments。尚未并入 `main`；当前未推送、未写 GitHub。

## 2026-11-26：跟进票 110、111 用户接受并本地合入 main；新开 113

用户在提问框中选择接受。110、111 本地 closed／completed；`main` 从 `9763698b4` 以 `git merge --ff-only` 快进到 `impl/110` 的 `3f2d98606`，[合入回读](deliveries/p2-followups-110-111/main-merge.json)。裁定记入 110、111 的 Comments。本地新建[票 113](issues/113-open-diff-follows-repository-state.md)，`GitHub: none`，只开票、未批准实施。待同步：110、111 的实现、验收与关闭，113 的创建与父子关系（Parent 86）。当前未推送、未写 GitHub。

## 2026-11-26：票 113 在 impl/113 实现

用户以 `/implement #113` 启动。实现在 `impl/113` 的 `95f78853a`（基于 `main` 的 `308b9e78a`），只改前端；提交 hook 的完整 `pnpm check` exit 0。记录在[票 113](issues/113-open-diff-follows-repository-state.md) 的 Comments，证据在 `.scratch/checks/113/`。State 仍为 open，待原生界面验收与用户接受。待同步：113 的创建、父子关系（Parent 86）与实现记录。当前未推送、未写 GitHub。

## 2026-11-26：P2 缺口盘点与规格票 114

本地新增 [P2 缺口盘点](p2-gap-audit-2026-11-26.md)（`8ebbb3a5b`），是协调记录，不对应远端票。本地新建[票 114](issues/114-p2-near-pass-rows.md)（P2 近通过行收尾的实施规格），`GitHub: none`，`ready-for-agent`，未拆票、未批准实施。`GLOSSARY.md` 增加「快照恢复」「暂缓」两条。待同步：114 的创建、正文与 Comments。当前未推送、未写 GitHub。

## 2026-11-26：票 113 协调者评审与处理

Standards 与 Spec 两路并行评审 `308b9e78a...4947c4982`：无硬违规、无缺失、无范围蔓延。用户回复「判断按你推荐，然后收尾」：「是否读 Git」收为一处判定，提交 `643c3f0e6`，提交 hook 的完整 `pnpm check` exit 0；手动刷新先清空、重读持续被取代两条不修。记录在[票 113](issues/113-open-diff-follows-repository-state.md) 的 Comments，证据在 `.scratch/checks/113/`。State 仍为 open，待原生界面验收与用户接受。待同步：随 113 的实现记录一并同步。当前未推送、未写 GitHub。

## 2026-11-26：规格 114 拆为子票 115–122

用户确认拆票方案。本地新建票 115–122，`GitHub: none`，`Parent: 114`，`ready-for-agent`，未批准实施；116 被 115 阻塞，其余无前置。父票 114 正文未改。待同步：八张子票的创建、正文、父子关系（Parent 114）与阻塞关系（116 ← 115）。当前未推送、未写 GitHub。

## 2026-11-26：规格 114 的子票 115–122 本地实现并并入集成分支

用户调用 `implement-spec`。115–122 在 `int/p2-near-pass-114` 上实现并逐一并入，再按 xhigh 评审修复，评审报告与裁定记在[票 114](issues/114-p2-near-pass-rows.md#comments)。八张票的 State 记为「已实现，待用户接受」。原生验收因会话里没有界面驱动，用户裁定记为未验证。尚未并入 `main`，P2 结果表未登记。待同步：八张票的认领、实现、合并、评审修复与协调者 Comments，以及 114 的 Comments。当前未推送、未写 GitHub。

## 2026-11-26：规格 114 的子票 115–122 用户接受并本地合入 main

用户回复「接受」。115–122 本地 closed／completed；`main` 从 `1cd08564e` 以 `git merge --ff-only` 快进到 `int/p2-near-pass-114` 的 `ee52a74dc`，[合入回读](deliveries/114-p2-near-pass/main-merge.json)。补写的[场景索引](deliveries/114-p2-near-pass/SCENARIOS.md)是协调记录，不对应远端票。P2 结果表四行登记为通过（`docs/acceptance/stages/p2.md`）。父规格 114 保持 open。待同步：八张子票的认领、实现、合并、评审修复、接受与关闭，114 的 Comments 与接受记录。当前未推送、未写 GitHub。

## 2026-11-27：票 113 与规格 114 原生验收补做；113 用户接受并本地合入 main；新开 123、124

2026-11-26～27 在 cmux 里补做原生界面验收，构建 `impl/113` `303fb1a6e`。票 113 B-1～B-5 通过，记录见 [113 原生验收](deliveries/p2-followup-113/native-20261126/README.md)。规格 114：A-1～A-4、C-2 通过；A-5 迁移进度失败（票 117）；C-1 的 index 字节存疑，整批拒绝后 Git 面板不自动刷新（票 121）。记录见 [114 原生验收](deliveries/114-p2-near-pass/native-20261126/README.md)。用户在提问框中全部选了推荐项：

- 接受 113：本地 closed／completed，`main` 从 `f0c3fe356` 以 `git merge --ff-only` 快进到 `impl/113` 的 `303fb1a6e`，[合入回读](deliveries/p2-followup-113/main-merge.json)。
- 本地新建[票 123](issues/123-migration-progress-reaches-the-start-page.md)（迁移进度送达启动页，`ready-for-agent`）与[票 124](issues/124-index-writer-and-git-panel-refresh-after-restore.md)（诊断票，`needs-triage`），`GitHub: none`，`Parent: 114`。
- 115、116、117、120、121 追加原生验收评论，保持 closed，Resolution 不改。114 追加原生验收与裁定评论，保持 open。
- P2 结果表追加 2026-11-27 四行：迁移行改回未登记通过（见 123），既有项目改动保护行维持通过、注 index 存疑（见 124）。

待同步：113 的原生验收、接受与关闭；115、116、117、120、121、114 的新评论；123、124 的创建与父子关系（Parent 114）。当前未推送、未写 GitHub。

## 2026-11-27：规格票 125（数据生命周期）与子票 126–132

两轮设计访谈后，本地新建[票 125](issues/125-data-lifecycle.md)（数据生命周期的实施规格），`GitHub: none`，`ready-for-agent`。用户确认拆票方案，本地新建子票 126–132，`GitHub: none`，`Parent: 125`，`ready-for-agent`，未批准实施。阻塞关系：127、128 ← 126；129 ← 126、132；130 ← 127、129；131 ← 132。规格第 6 节记录了一处对票 19 Q16 的偏离：两类清除都写账本。待同步：125 的创建、正文与 Comments；七张子票的创建、正文、父子关系（Parent 125）与阻塞关系。当前未推送、未写 GitHub。

## 2026-11-29：规格 125 的子票 126–132 与票 123 本地实现并并入集成分支；新开 133–137

用户调用 `implement-spec`，并把票 123 并入这一轮。123、126–132 在 `int/data-lifecycle-125`（起点 `main` `dd21ea0ef`）上实现并逐一并入，再按 Fable 5.2 high 评审修复；实施中的裁定按用户 2026-11-28 的要求交给 GPT 6.2 Astra，评审报告、裁定与待确认的现状记在[票 125](issues/125-data-lifecycle.md#comments)。八张票的 State 记为「已实现，待用户接受」。原生验收还没有做，要在 cmux 里做，记为未验证。本地新建跟进票 [133](issues/133-cleanup-preview-lock-time.md)、[134](issues/134-count-selected-runs-without-materializing.md)、[135](issues/135-erased-evidence-conclusion-from-host.md)、[136](issues/136-snapshot-name-parsing-in-one-place.md)、[137](issues/137-one-predicate-for-unfinished-pinned-restoring.md)，`GitHub: none`，`Parent: 125`，未批准实施。尚未并入 `main`，P2 结果表未登记。待同步：八张票的认领、实现、合并、评审修复与协调者 Comments；125 的 Comments；133–137 的创建、正文与父子关系。当前未推送、未写 GitHub。

## 2026-11-29：规格 125 原生验收；133 改为 ready-for-agent；新开 138

在 cmux 里做了规格 125 的原生界面验收（被测 `int/data-lifecycle-125` `13de23360`），记录见 [125 原生验收](deliveries/125-data-lifecycle/native-20261129/README.md)。观察交给 GPT 6.2 Astra 裁定：票 130 的逐选拒绝文案要在接受前改；票 132「2 秒内可以操作」要补做原生复验；[票 133](issues/133-cleanup-preview-lock-time.md)写入实测并改为 `ready-for-agent`；本地新建[票 138](issues/138-quit-with-a-million-ended-runs.md)（100 万条已结束的 Run 时能正常退出），`GitHub: none`，`Parent: 125`，未批准实施。123、126–132 的 State 仍是「已实现，待用户接受」。待同步：各票的原生验收评论；133 的状态与评论；138 的创建与父子关系；125 的 Comments。当前未推送、未写 GitHub。

## 2026-11-29：票 130 拒绝文案修复并入；票 132、130 原生补做通过

`impl/130-refusal-line`（`df3f5c1c3`）以 `--no-ff` 并入 `int/data-lifecycle-125`（合并 `f304ab36e`，集成分支 `32cae9aca`），完整 `pnpm check` 通过。同日在 cmux 里补做原生复验：票 132「进入主界面后 2 秒内可以操作」与票 130 的逐选拒绝文案都通过，记录见 [125 原生验收的补做一节](deliveries/125-data-lifecycle/native-20261129/README.md)。123、126–132 的 State 仍是「已实现，待用户接受」，等用户接受后并入 `main` 并登记 P2 结果表。待同步：130、132、125 的新评论。当前未推送、未写 GitHub。

## 2026-11-29：用户接受 123、126–132，本地合入 main；新开 139

用户在提问框中选择「接受并快进 main」。123、126–132 本地 closed／completed；`main` 从 `dd21ea0ef` 以 `git merge --ff-only` 快进到 `int/data-lifecycle-125` 的 `87a9c2d44`，[合入回读](deliveries/125-data-lifecycle/main-merge.json)。P2 结果表追加 2026-11-29 四行：Trace 管理通过；Git 能力与恢复补检查点保留与清理；迁移（开发构建内）重新登记通过；持久化 P2 仍未登记通过。本地新建[票 139](issues/139-erasure-title-when-the-whole-pick-is-refused.md)，`GitHub: none`，`Parent: 125`，未批准实施。125 保持 open。待同步：八张票的实现、评审修复、原生验收、接受与关闭；125 的 Comments；133–139 的创建与父子关系。当前未推送、未写 GitHub。

## 2026-11-30：审计急修与跟进票 133–139 集成分支（待用户接受）

从 `main`（`09e824e4a`）新建集成分支 `int/audit-fixes-20261130`，将五条经独立核验通过的分支以 `--no-ff` 无冲突并入：`swarm/rust-sec-fix`（`3fd7f380c`，合并 `6581802f5`，`verifier-rust` #34）、`swarm/gateway-fix`（`e12266c54`，合并 `60592a8de`，`verifier-ts` #25）、`swarm/frontend-cleanup`（`c19ee27a8`，合并 `3ddf5c682`，`verifier-ts` #23）、`swarm/p2-followups`（`4c7aa119b`，合并 `3bedece9b`，`verifier-rust` #35）与 `swarm/tooling-docs`（`55ac31d85`，合并 `3708b74b8`，`verifier-ts` #22）。跟进票 [133](issues/133-cleanup-preview-lock-time.md)–[139](issues/139-erasure-title-when-the-whole-pick-is-refused.md) 的 State 更新为「已实现，待用户接受」，各票追加来源提交、核验记录与待补项（133／134／138 的 da-E 百万 Run 计时／原生复验及 139 原生界面复核按需补做；137 写入 SQLite CHECK 等价证明）。诊断票 [124](issues/124-index-writer-and-git-panel-refresh-after-restore.md) 追加根因诊断与最小修复方案评论，保持 `State: open`、`Status: needs-triage` 待用户分诊。`main` 维持在 `09e824e4a` 未改动。待同步：124 的诊断评论；133–139 的实现与核验评论。当前未推送、未写 GitHub。

## 2026-11-30：用户接受审计急修与跟进票 133–139，本地快进合入 main

用户回复「全按推荐推进」，接受 `int/audit-fixes-20261130`（`e716914c4`，完整 `pnpm check` exit 0：Node／TS 890 通过、Rust 1432 通过／0 失败／26 ignored、`build:check` 通过）。跟进票 [133](issues/133-cleanup-preview-lock-time.md)–[139](issues/139-erasure-title-when-the-whole-pick-is-refused.md) 本地置为 `closed`／`completed`，`main` 从 `09e824e4a` 以 `git merge --ff-only` 快进到 `e716914c4`（来源分支 `int/audit-fixes-20261130` 保留）。父规格 125 保持 open；诊断票 124 保持 open 待进入修复实施。待同步：133–139 的接受与关闭评论及状态变更；124 的诊断评论。当前未推送、未写 GitHub。

## 2026-11-30：规格票 141（多项目与多 Workspace 底座）与子票 142–149

用户回复「全按推荐推进」确认 Q1–Q7 全部推荐默认后，本地新建父规格[票 141](issues/141-multi-project-and-multi-workspace.md)（多项目与多 Workspace 底座，基线 `062e77882`，`GitHub: none`，`Parent: 01`，`Stage: P2`，`ready-for-agent`）及 8 张子实现票 [142](issues/142-project-workspace-schema-and-multi-project-host.md)–[149](issues/149-workspace-removal-and-project-erasure.md)（`GitHub: none`，`Parent: 141`，`Stage: P2`，`ready-for-agent`，`State: open`，未批准实施；本地编号 140 预留给票 124 修复）。阻塞关系（5 波次 DAG）：143、144、145 ← 142；146、147 ← 145；148 ← 146、147；149 ← 144、148。待同步：141 的创建、正文与 Comments（含 Q1–Q7 裁定）；八张子票的创建、正文、父子关系（Parent 141）与阻塞关系。当前未推送、未写 GitHub。

## 2026-11-30：票 124 结案、票 140 与 Biome 护栏集成（待用户接受）

从 `main`（`062e77882`）新建 Wave-2 集成分支 `int/wave2-20261130`，将三条经独立核验通过的分支以 `--no-ff` 无冲突并入：`swarm/fix-140`（`48d0af6cb`，合并 `e45e43ba5`，`verifier-ts` #53 ＋ `verifier-rust` #55）、`swarm/biome-linter`（`36115776e`，合并 `cb82207dd`，`verifier-ts` #56）与 `swarm/p2-spec-141`（`1c4b53061`，合并 `e520a75c6`，`verifier-ts` #49）。诊断票 [124](issues/124-index-writer-and-git-panel-refresh-after-restore.md) 本地置为 `closed`／`completed`（问题 1 确认源自外部验收脚本执行 porcelain `git diff`，非 Durio 缺陷；问题 2 及防御纵深转修复票 140）；本地新建修复票 [140](issues/140-git-panel-refresh-and-watch-load-after-restore.md)（`GitHub: none`，`Parent: 114`，`State: 已实现，待用户接受`），完成前端 4 步修复与宿主锁／扫描优化及防御纵深，中样本原生 C-1 复验留待原生验收；接入 `@biomejs/biome` 2.6.9 静态 lint 护栏（`lint:ts` 并入 `pnpm check`）并将 `documents.mjs` 的 `GIT_MAX_BUFFER` 提至 64 MiB；父规格 [141](issues/141-multi-project-and-multi-workspace.md) 与子票 [142](issues/142-project-workspace-schema-and-multi-project-host.md)–[149](issues/149-workspace-removal-and-project-erasure.md) 保持 `ready-for-agent`／`open`（待批准实施）。`main` 维持在 `062e77882` 未改动。待同步：124 的诊断结案评论与关闭状态；140 的创建、正文、实现评论与父子关系（Parent 114）；141–149 的创建、正文与关系。当前未推送、未写 GitHub。

## 2026-11-30：用户接受 Wave 2（140、Biome、141–149）并合入 main；批准实施 142–149

用户回复「接受合入 main，顺带 gc，然后直接按波次推进 #142–#149」，接受 `int/wave2-20261130`（`c0c0d80ce`，完整 `pnpm check` exit 0：Node／TS 903 通过、Rust 1436 通过／0 失败／26 ignored、Biome `lint:ts` 232 文件 0／0／0、`build:check` 通过）。`main` 从 `062e77882` 以 `git merge --ff-only` 快进到 `c0c0d80ce`（来源分支 `int/wave2-20261130` 保留）。修复票 [140](issues/140-git-panel-refresh-and-watch-load-after-restore.md) 本地置为 `closed`／`completed`（中样本原生 C-1 复验条目保持未勾选，留待原生验收）；用户批准按 5 波次在 `int/p2-multi-workspace-141` 上推进子票 [142](issues/142-project-workspace-schema-and-multi-project-host.md)–[149](issues/149-workspace-removal-and-project-erasure.md) 实施，并清理已合并的 Wave-2 `swarm/*` 分支与执行无损 `git gc`。待同步：140 的接受与关闭状态及评论；141–149 的批准实施记录。当前未推送、未写 GitHub。

## 2026-11-30：规格 141 子票 142–149 五波次集成于 int/p2-multi-workspace-141（待用户接受）

在基于 `main`（`da6290dab`）的集成分支 `int/p2-multi-workspace-141` 上完成父规格[票 141](issues/141-multi-project-and-multi-workspace.md)全部 8 张子票 [142](issues/142-project-workspace-schema-and-multi-project-host.md)–[149](issues/149-workspace-removal-and-project-erasure.md)的 5 波次实施、双路独立核验与跨波次集成（产品提交止于 `ff1168a79`）：Wave 1 票 142（`ticket/142-multi-project-schema-host` @ `3efaa57d1`，`verifier-rust` #70）；Wave 2 票 143（`ticket/143-project-sidebar-tabs` @ `e8f4306da`，合并 `67ca587b4`，`verifier-ts` #86）、票 144（`ticket/144-project-identification` @ `f9249ee57`，合并 `7ef9957ed`，`verifier-rust` #80 ＋ `verifier-ts` #82）＋ Wave-2 接线 `6475b6c46`、票 145（`ticket/145-multi-workspace-host` @ `71024c537`，合并 `d38e77732`，`verifier-ts` #89 ＋ `verifier-rust` #94）；Wave 3 票 146（`ticket/146-multi-root-files-editor-search` @ `3bc6ea528`，合并 `1dbd5ef76`，`verifier-ts` #114 ＋ `verifier-rust` #118）、票 147（`ticket/147-multi-ws-terminals-git-review` @ `039c49ec6`，合并 `654507d97`，`verifier-ts` #119 ＋ `verifier-rust` #121）＋ Wave-3 接线 `b84bddf73`；Wave 4 票 148（`ticket/148-cross-workspace-task-instructions` @ `6196261b7`，线性快进，`verifier-ts` #136 ＋ `verifier-rust` #137）；Wave 5 票 149（`ticket/149-workspace-removal-project-erasure` @ `ff1168a79`，线性快进，`verifier-ts` #147 ＋ `verifier-rust` #148）。父规格 141 保持 `State: open`，子票 142–149 均保持 `Status: ready-for-agent`、`State: open（已实现于 int/p2-multi-workspace-141，待用户接受）`（均未关闭），验收条目标为已核验并写入各票 Comments。原生界面验收尚未执行，P2 结果表与 Q7 `p2.md` 收口留待用户接受后执行；`main` 维持在 `da6290dab` 未改动。待同步：141 的五波次集成汇总评论；142–149 的验收勾选、实现与双路核验评论及待接受状态（尚未同步至 GitHub）。当前未推送、未写 GitHub。

## 2026-11-30：双轴代码评审通过、用户接受规格 141 与子票 142–149 并本地快进合入 main

集成分支 `int/p2-multi-workspace-141` 完成两轮独立双轴 `code-review` 修复提交 `934e28684` 与 `d1aa8a4ee`（完整 SHA `d1aa8a4eecd043ba23381536d39f09f9c39f455c`），经终审批准：`review-spec` 0 findings（#166）、`review-standards` 0 hard violations（#172），完整 `pnpm check` exit 0（JS／TS 986 通过、Rust 1,508 通过／0 失败／26 ignored）。按用户授权（「没问题就合入」），`main` 从 `da6290dab` 以 `git merge --ff-only` 快进至 `d1aa8a4ee`（来源分支 `int/p2-multi-workspace-141` 保留，已合并的 `ticket/142-*`–`ticket/149-*` 分支以 `git branch -d` 清理）。父规格[票 141](issues/141-multi-project-and-multi-workspace.md)与全部子票 [142](issues/142-project-workspace-schema-and-multi-project-host.md)–[149](issues/149-workspace-removal-and-project-erasure.md) 本地置为 `closed`／`completed`；原生界面验收与 P2 结果表登记留待后续执行。待同步：141–149 的双轴评审与接受关闭评论及 `closed` 状态（尚未同步至 GitHub）。当前未推送、未写 GitHub。

## 2026-11-30：规格票 150（持久化 P2 收尾）与子票 151–153

在基于 `main`（`b006bf57d`）的新建集成分支 `int/p2-persistence-closing-150` 上，本地新建父规格[票 150](issues/150-persistence-p2-closing.md)（持久化 P2 收尾：完整备份恢复、核心库损坏移旁与 FTS5 检索，基线 `b006bf57d`，`GitHub: none`，`Parent: 01`，`Stage: P2`，`Status: ready-for-agent`，`State: open`，`Sync: pending`，正文与 Comments 明确记录确认采纳的 D1–D3 实现级默认收口）及 3 张子实现票 [151](issues/151-full-backup-restore-and-revocation-ledger.md)（完整备份、从备份恢复与撤权账本补全）、[152](issues/152-core-store-corruption-sideline-and-recovery.md)（核心库损坏检测、移旁、启动恢复门禁与 Blob 损坏视图用例）、[153](issues/153-core-store-fts5-and-cleanup-sync.md)（核心库 FTS5 全文检索与清除联动，唯一 Schema 迁移 v54 → v55），三张子票均为 `GitHub: none`、`Parent: 150`、`Stage: P2`、`Status: ready-for-agent`、`State: open`、`Sync: pending`。阻塞关系（2 波次 DAG）：Wave 1 为 `151` ∥ `153`（均 `Blocked by: none`）；Wave 2 为 `152` ← `151`。`main` 维持在 `b006bf57d` 未改动。待同步：150 的创建、正文与 Comments（含 D1–D3 确认默认）；三张子票 151–153 的创建、正文、父子关系（Parent 150）与阻塞关系（152 ← 151）。当前未推送、未写 GitHub。

## 2026-12-01：规格 150 子票 151–153 两波次集成于 int/p2-persistence-closing-150（待用户接受）

在基于 `main`（`b006bf57d`）的集成分支 `int/p2-persistence-closing-150` 上完成父规格[票 150](issues/150-persistence-p2-closing.md)全部 3 张子票 [151](issues/151-full-backup-restore-and-revocation-ledger.md)–[153](issues/153-core-store-fts5-and-cleanup-sync.md)的两波次实施、双路独立核验与跨票接缝验证（产品提交止于 `409489c04`，`SCHEMA_VERSION = 55`）：Wave 1 票 151（`ticket/151-full-backup-restore-revocation-ledger` @ `f693de32d`，合并 `94225e506` ＋ 跨票 FTS 账本重放接缝测试 `77c23b359`，`verifier-ts` #206 ＋ `verifier-rust` #207）、票 153（`ticket/153-core-store-fts5-cleanup-sync` @ `573cc0631`，合并 `ac5b1efbd` ＋ 跨票 FTS 账本重放接缝测试 `77c23b359`，唯一 Schema 迁移 v54 → v55，`verifier-ts` #201 ＋ `verifier-rust` #202）；Wave 2 票 152（`ticket/152-core-store-corruption-recovery` @ `409489c04`，线性快进，`verifier-ts` #222 ＋ `verifier-rust` #228）。最终产品提交 `409489c04` 通过完整 `pnpm check` exit 0（JS／TS 1,011 通过、Rust 1,540 通过／0 失败／26 ignored，0 失败、0 警告）。父规格 150 保持 `Status: ready-for-agent`、`State: open`，子票 151–153 均保持 `Status: ready-for-agent`、`State: open（已实现于 int/p2-persistence-closing-150，待用户接受）`（均未关闭），验收条目标为已核验并写入各票 Comments。原生界面验收尚未执行，[P2 阶段清单](../../docs/acceptance/stages/p2.md)「持久化 P2（票 19）」结果登记留待用户接受后执行；`main` 维持在 `b006bf57d` 未改动。待同步：150 的两波次集成汇总评论；151–153 的验收勾选、实现与双路核验评论及待接受状态（尚未同步至 GitHub）。当前未推送、未写 GitHub。

## 2026-12-01：双轴代码评审通过、用户接受规格 150 与子票 151–153 并快进合入 main；持久化 P2 登记通过

集成分支 `int/p2-persistence-closing-150` 完成独立双轴 `code-review` 修复提交 `b6d5634c4`（完整 SHA `b6d5634c49d1bb2dcfe7c9ce233a6c7e444e4d15`），经终审批准：`review-150-spec` 0 findings（#241）、`review-150-std` 0 hard violations（#242），完整 `pnpm check` exit 0（1,013 JS／TS [desktop 795、Gateway 63、fixtures 155] ＋ 1,542 Rust／0 失败／26 既有 ignored）。用户 2026-12-01 接受选项 1，`main` 从 `b006bf57d` 以 `git merge --ff-only` 快进至 `b6d5634c4`（来源分支 `int/p2-persistence-closing-150` 保留，已合并的 `ticket/151..153` 分支以 `git branch -d` 清理）。父规格[票 150](issues/150-persistence-p2-closing.md)与全部子票 [151](issues/151-full-backup-restore-and-revocation-ledger.md)–[153](issues/153-core-store-fts5-and-cleanup-sync.md) 本地置为 `closed`／`completed`，并在 [P2 阶段清单](../../docs/acceptance/stages/p2.md#结果)追加 2026-12-01 行登记「责任：持久化 P2（票 19）」通过（如实注明 151–153 当前依赖自动证据、尚未做专项原生 UI 冒烟）。待同步：150–153 的双轴评审与接受关闭评论及 `closed` 状态（尚未同步至 GitHub）。当前未推送、未写 GitHub。

## 2026-12-01：规格票 154（工作台 P2 收尾）评审修订、子票 155–160 发布与术语表清理

经第一轮设计访谈（Q1–Q7，用户回复「全按推荐」）及 Codex（`gpt-6.2-astra` high，`durio-spec-review`）只读源码对照评审并由调度者逐条复核作最终裁定，在 `main`（`4e0fe0e10`，`SCHEMA_VERSION = 55`）工作区本地新建并修订父规格[票 154](issues/154-workbench-p2-closing.md)（工作台 P2 收尾：全局指令与规则文件、全局替换与文件操作、工作台命令与克隆仓库，`GitHub: none`，`Parent: 01`，`Stage: P2`，`Status: ready-for-agent`，`State: open`，`Sync: pending`，正文与 Comments 记录 Q1–Q7 与 Codex 评审吸纳的全部硬化裁定），同步发布 6 张垂直实现子票 [155](issues/155-global-instructions-and-instruction-management.md)（C1，v55→v56）、[156](issues/156-rule-files-and-path-matched-injection.md)（C2，←155）、[157](issues/157-global-replace-checkpoint-and-undo.md)（D1，v56→v57，←155、158）、[158](issues/158-file-tree-move-and-batch-operations.md)（D2，无迁移）、[159](issues/159-system-git-clone-repository.md)（E1，v57→v58，←157）、[160](issues/160-quick-open-workbench-commands.md)（D3，←155、157、159），均设 `GitHub: none`、`Parent: 154`、`Stage: P2`、`Status: ready-for-agent`、`State: open`、`Sync: pending`，并按 Q7 清理 [GLOSSARY.md](../../GLOSSARY.md)「快速打开」中过期的「符号」字样。尚未批准实施、未修改产品代码，已作为纯文档提交至 `main`，未推送、未写 GitHub。待同步：154 的创建、正文与 Comments；155–160 的创建、正文、父子关系（Parent 154）与阻塞关系。

## 2026-12-02：规格 154 子票 155–160 四波次集成与双轴 code-review 于 int/p2-workbench-closing-154（待用户接受）

在基于 `main`（`9c8a8d0b4`）的集成分支 `int/p2-workbench-closing-154` 上完成父规格[票 154](issues/154-workbench-p2-closing.md)全部 6 张子票 [155](issues/155-global-instructions-and-instruction-management.md)–[160](issues/160-quick-open-workbench-commands.md)的四波次实施、各票独立核验与双轴 `code-review` 终审（产品提交止于 `8bdf40c9d`，`SCHEMA_VERSION = 58`、`PROTOCOL_VERSION = 14`）：Wave 1 票 158（`ticket/158-file-tree-move-and-batch` @ `c219e9797`，合并 `625b9139d`，`verifier-ts` #25 ＋ `verifier-rust` #26）、票 155（`ticket/155-global-instructions-and-management` @ `e9167623c`，合并 `82654e608`，Schema v55→v56，`verifier-rust-2` #36 ＋ `verifier-ts` #42）；Wave 2 票 156（`ticket/156-rule-files-path-injection` @ `69403edfb`，合并 `dbef007a0`，`PROTOCOL_VERSION = 14`，`verifier-ts` #74 ＋ `verifier-rust` #75）、票 157（`ticket/157-global-replace-checkpoint-undo` @ `5fb57727c`，合并 `fa200da6c`，Schema v56→v57，`verifier-rust-157` #85 ＋ `verifier-ts-157` #86）；Wave 3 票 159（`ticket/159-system-git-clone` @ `5e2b3973d`，合并 `a5efd6e03`，Schema v57→v58，`verifier-ts` #109 ＋ `verifier-rust` #110）；Wave 4 票 160（`ticket/160-quick-open-workbench-commands` @ `20b71ea25`，合并 `750cbe166`，纯前端，`verifier-ts` #121）；双轴 `code-review` 评审（`review-154-std` #126 ＋ `review-154-spec` #127）修复 4 项阻塞缺陷并补齐跨票 Seam A/B/C 测试与 2 处清理于 `fix/154-code-review` @ `8bdf40c9d`（线性快进至集成分支），终审通过：`review-154-std` 0 hard violations（#141）、`review-154-spec` 0 findings（#142）。最终产品提交 `8bdf40c9d` 通过完整 `pnpm check` exit 0（**2,674 通过** [desktop TS 846、Gateway TS 65、fixtures 155、Rust workspace 1,608]／0 失败／26 ignored／0 警告）。父规格 154 保持 `Status: ready-for-agent`、`State: open`，子票 155–160 均保持 `Status: ready-for-agent`、`State: open（已实现于 int/p2-workbench-closing-154，待用户接受）`（均未关闭），验收条目标为已核验并写入各票 Comments。原生界面验收尚未执行，[P2 阶段清单](../../docs/acceptance/stages/p2.md)与 [P3 阶段清单](../../docs/acceptance/stages/p3.md)收口登记留待用户接受后执行；`main` 维持在 `9c8a8d0b4` 未改动。待同步：154 的四波次集成与双轴 `code-review` 汇总评论；155–160 的验收勾选、实现与核验评论及待接受状态（尚未同步至 GitHub）。当前未推送、未写 GitHub。

## 2026-12-02：规格 154 cmux 原生界面验收（Round 1 修复 + Round 2 通过，待用户接受）

在 cmux 内对集成分支 `int/p2-workbench-closing-154` 完成规格[票 154](issues/154-workbench-p2-closing.md)（子票 [155](issues/155-global-instructions-and-instruction-management.md)–[160](issues/160-quick-open-workbench-commands.md)）两轮原生界面验收，组合覆盖 S0–S4 共 13/13 场景通过，交付记录见[规格 154 原生界面验收报告](deliveries/154-workbench-p2-closing/native-20261202/README.md)：Round 1（`91768d302`／产品 `8bdf40c9d`，`~/Durio-artifacts/p2-154-native/`，126/126 项校验通过）跑完 S0–S4，11/13 通过、检出 2 项缺陷（票 156 S1.2 无效规则勾选态；票 159 S3.2 取消克隆遇 macOS `Operation not permitted` 保留暂存目录）；随后在 `fix/154-native-findings` @ `eaf5cacc3`（完整 SHA `eaf5cacc36f9c4d3a5977283fb90532930c134c9`，线性快进至 `int/p2-workbench-closing-154`）修复 `crates/platform/src/group.rs`、`apps/desktop/src-tauri/src/clone.rs` 与 `apps/desktop/src-tauri/src/instructions/rules.rs`，获独立双轴复审 `review-native-fix`（#151）0 findings（Standards 0／Spec 0）与全量 `pnpm check` exit 0（**2,680 通过** [desktop TS 846、Gateway TS 65、fixtures 155、Rust workspace 1,614]／0 失败／26 ignored／0 警告）；重打包（ad-hoc deep-sealed debug，非 Tier A）后在 Round 2（`eaf5cacc3`，`~/Durio-artifacts/p2-154-native-r2/`，33/33 项校验通过且 Round 1 126/126 仍全部通过）定向复验 R2-S0、R2-S1.2、R2-S3.2、R2-S4 4/4 全通。父规格 `154` 保持 `Status: ready-for-agent`、`State: open`，子票 `155`–`160` 均保持 `Status: ready-for-agent`、`State: open`（未关闭），[P2 阶段清单](../../docs/acceptance/stages/p2.md)与 [P3 阶段清单](../../docs/acceptance/stages/p3.md)未改动，`main` 维持在 `9c8a8d0b4` 未改动。待同步：154、156、159 新增的 cmux 原生验收与修复评论及交付报告指针（尚未同步至 GitHub）。当前未推送、未写 GitHub。

## 2026-12-02：用户接受规格 154（155–160）并快进合入 main；工作台 P2 登记通过并按 Q7 移交第 18 项至 P3

用户显式确认按选项 1 接受父规格[票 154](issues/154-workbench-p2-closing.md)与全部 6 张子票 [155](issues/155-global-instructions-and-instruction-management.md)–[160](issues/160-quick-open-workbench-commands.md)（最终产品提交 `eaf5cacc3`，完整 SHA `eaf5cacc36f9c4d3a5977283fb90532930c134c9`，`SCHEMA_VERSION = 58`、`PROTOCOL_VERSION = 14`）：完整 `pnpm check` exit 0（**2,680 通过** [desktop TS 846、Gateway TS 65、fixtures 155、Rust workspace 1,614]／0 失败／26 ignored／0 警告），双轴 `code-review`（`review-154-std` #141、`review-154-spec` #142）与原生修复独立双轴复审（`review-native-fix` #151）均 0 findings，两轮 cmux 原生界面验收组合 S0–S4 共 **13/13 场景通过**（见[规格 154 原生界面验收报告](deliveries/154-workbench-p2-closing/native-20261202/README.md)）。父规格 `154` 与子票 `155`–`160` 本地置为 `closed`／`completed`；同步更新 [P2 阶段清单](../../docs/acceptance/stages/p2.md)登记「责任：工作台 P2 能力（票 22）」通过，并按规格 141／154 Q7 裁定自 `p2.md` 移除原第 18 项「受管临时副本列表」移交 [P3 阶段清单](../../docs/acceptance/stages/p3.md)（随多 Agent 子 worktree [票 14](issues/14-multi-agent.md#answer) 一并交付）。`main` 从 `9c8a8d0b4` 以 `git merge --ff-only` 快进至 `int/p2-workbench-closing-154`（保留集成分支 `int/p2-workbench-closing-154`，已合并的 `ticket/155-global-instructions-and-management`、`ticket/156-rule-files-path-injection`、`ticket/157-global-replace-checkpoint-undo`、`ticket/158-file-tree-move-and-batch`、`ticket/159-system-git-clone`、`ticket/160-quick-open-workbench-commands`、`fix/154-code-review` 与 `fix/154-native-findings` 均以 `git branch -d` 清理）。待同步：154–160 的接受与关闭评论及 `closed` 状态（尚未同步至 GitHub）。当前未推送、未写 GitHub。

## 2026-12-02：规格票 161（桌面前端 UI 壳层与设计稿对齐）与子票 162–169

经第一轮基础边界确认（A1–A4）及 Codex（`gpt-6.2-astra` high，`durio-ui-astra`）只读源码对照评审并由调度者逐项复核源码作出最终裁定（Q5–Q10），基于 `main`（`171db2df6`，`SCHEMA_VERSION = 58`、`PROTOCOL_VERSION = 14`）本地新建父规格[票 161](issues/161-desktop-ui-shell-alignment.md)（桌面前端 UI 壳层与设计稿对齐，`GitHub: none`，`Parent: 01`，`Stage: P2`，`Status: ready-for-agent`，`State: open`，`Sync: pending`，正文与 Comments 完整记录 A1–A4 与 Q5–Q10 裁定）及 8 张垂直实现子票 [162](issues/162-ui-primitives-tokens-and-theme-foundation.md)（Wave 1）、[163](issues/163-macos-overlay-shell-routing-and-global-gates.md)（Wave 2，←162）、[164](issues/164-shared-run-host-and-project-session-tree.md)（Wave 3，←163）、[166](issues/166-editor-split-terminal-drawer-and-theme-sync.md)（Wave 3，←163）、[167](issues/167-standalone-settings-project-and-history-views.md)（Wave 3，←163）、[165](issues/165-chat-stream-composer-runbar-and-trace-view.md)（Wave 4，←164）、[168](issues/168-right-panel-tabs-single-verification-and-commands.md)（Wave 5，←165、166、167）、[169](issues/169-webkit-layout-and-cmux-native-shell-acceptance.md)（Wave 6，←168），均设 `GitHub: none`、`Parent: 161`、`Stage: P2`、`Status: ready-for-agent`、`State: open`、`Sync: pending`，硬边界为仅替换前端壳层、自建零依赖 `src/ui/` 原语库与视图组织（严格冻结 51 个 `*View.ts` 与 Rust 宿主／协议／Schema，仅允许 `163` 修改 `tauri.conf.json` 与 `capabilities/default.json` 启用 macOS Overlay 顶栏）并守住既有 2,680 条测试。尚未批准实施、未修改产品代码、未推送、未写 GitHub。待同步：161 的创建、正文与 Comments；162–169 的创建、正文、父子关系（Parent 161）与阻塞关系。

## 2026-12-03：规格 161（162–169）六波次集成、两轮双轴评审、Track A WebKit 验收通过与 Track B 原生交接打包（待用户接受）

在基于 `main`（`b019f0993`）的集成分支 `int/desktop-ui-shell-161` 上完成父规格[票 161](issues/161-desktop-ui-shell-alignment.md)全部 7 张实现子票 [162](issues/162-ui-primitives-tokens-and-theme-foundation.md)–[168](issues/168-right-panel-tabs-single-verification-and-commands.md)与[票 169](issues/169-webkit-layout-and-cmux-native-shell-acceptance.md) Track A 的集成、两轮双轴代码评审与 Track B 原生交接打包（钉死产品候选 `4269fce6f`，WebKit 夹具与回执并入 `b93b55ee6`，`SCHEMA_VERSION = 58`、`PROTOCOL_VERSION = 14`，详见[交付与双轨验收报告](deliveries/161-desktop-ui-shell/README.md)）：Wave 1 票 `162`（`d141c0647`，合并 `4a470a455`）、Wave 2 票 `163`（`e0ca043a5`，合并 `1a0b74397`）、Wave 3 票 `164`（`db3f7d8c0`，合并 `9cc512ee8`）／票 `166`（`49108bd12`，合并 `a8c46f605`）／票 `167`（`71f09d078`，合并 `1adc71db5`）＋ Wave 3 接线 `ba140b9c1`、Wave 4 票 `165`（`fc6e8ef45`，合并 `09dae37f0`）、Wave 5 票 `168`（`f7061b5fc`，合并 `97e4e7145`）；Round 1 双轴评审（`review-161-spec` #29 ＋ `review-161-std` #30，6 项阻塞）修复于 `fix/161-code-review`（`95a5a6c59`，合并 `d1dfba99f`）并通过复审（`review-161-spec` #36 = 0、`review-161-std` #37 = 0）；Track A Playwright WebKit Round 1 RED（`d1dfba99f`，`.scratch/checks/169/webkit-acceptance/`）检出 4 项真实布局／焦点缺陷并修复于 `fix/169-webkit-defects`（`8a34f62f6`，合并 `4269fce6f`），获 Round 2 双轴复审 0 findings（`review-169-spec` #47 = 0、`review-169-std` #49 = 0）与 Track A Round 2 GREEN **9/9 通过、0 缺陷**（`.scratch/checks/169/webkit-acceptance-r2/`，夹具与回执并入 `b93b55ee6`）；Track B cmux 原生 `.app` 宿主 6 组场景因当前 Herdr 会话缺少 `mcp__cmux-cua__*` 如实标为**未验证（待 cmux 会话执行）**，已在 `4269fce6f` 上构建并 ad-hoc deep-seal 真实 debug `durio.app`（`codesign --verify --deep --strict --verbose=4` 退出 0，非 Tier A）并备好交接包于 `~/Durio-artifacts/ui-shell-161/native/`（`kit-sha256.txt` SHA-256 `8e43b7f10d405fb5ddd0b93d0d1c92ad0807412c67d91016b845c79818a37446`）。最终完整 `pnpm check` exit 0（**2,777 通过** [Desktop TS 943、Gateway TS 65、Fixtures 155、Rust workspace 1,614]／0 失败／26 ignored），累计受禁边界 diff 为空。全部票据 `161`–`169` 保持 `Status: ready-for-agent`、`State: open`（待 Track B cmux 执行与用户接受）；`main` 维持在 `b019f0993` 未改动。待同步：161–169 的实现、双轴评审、Track A WebKit 验收与 Track B 待执行状态及交付报告指针（尚未同步至 GitHub）。当前未推送、未写 GitHub。

## 2026-12-04：规格 161（162–169）S5 根修闭环、Track A WebKit R3 与 Track B cmux 原生三轮组合通过（待用户接受）

集成分支 `int/desktop-ui-shell-161` 完成 Track B cmux 原生验收三轮闭环与 S5 根修（最新钉死产品候选 **`464d03847`**，`SCHEMA_VERSION = 58`、`PROTOCOL_VERSION = 14`，详见[交付与双轨验收报告](deliveries/161-desktop-ui-shell/README.md)）：Round 1（旧构建 `4269fce6f`，`~/Durio-artifacts/ui-shell-161/native/`，209/209 OK，清单 SHA-256 `6b32f2496d1538262a47b34180bd155712c78cc01b700ae66dd3749272fd1750`）实测 S0/S1 主路径/S2/S4/S6 部分通过、S5 失败；经原生 `WKWebView` 与 WebKit 双重复现定位并在用户局部授权下于 `apps/desktop/src-tauri/src/native_menu.rs` + `main.rs`（+3 行）与 `apps/desktop/src/editor/editHistoryMenu.ts` 根修 macOS `Edit -> Undo/Redo` 菜单拦截，补齐 `TerminalPanel.tsx`/`terminalLifecycle.ts` `visibilitychange -> visible` 刷新（`fix/169-native-s5` → `52e9a7e09`；S5 复审整改 `fix/169-native-s5-review` → **`464d03847`**），获 S5 双轴复审 Round 2 均 0 findings（`review-169-s5-r2-std` #67 = 0、`review-169-s5-r2-spec` #68 = 0）；Track A Playwright WebKit Round 3（`ticket/169-webkit-s5-r3` → `98c21f0e1`，`webkit-r3/` 25/25 OK）新增第 10 组 S5 回归实测 **10/10 PASS**；基于 `464d03847` 重建并 ad-hoc deep-seal 的同一份 `durio.app`（`601,124 KiB`，非 Tier A，零重构建）在 Round 2（`native-r2/`，121/121 OK，清单 SHA-256 `e6f3c9f4ff9d8835d58414836e40dbdce322190dc3fe41b788dd5025129f2d1d`）验证 `R2-S0` 与 **`R2-S5` 全项 PASS**，并在 Round 3（`native-r3/`，90/90 OK，清单 SHA-256 `118cd95d8252beea6765749e8900d246695fd580d99e1caa92d5cdae64d0f7db`）按清除活跃 WAL/SHM 修订口径验证 **`R3-S3` PASS**、**`R3-S6` PASS** 与 **`R3-S7` PASS**，三轮组合全覆盖 S0–S7。最终完整 `pnpm check` exit 0（**2,791 通过** [Desktop TS 951、Gateway TS 65、Fixtures 155、Rust workspace 1,620]／0 失败／26 ignored）；其余全部受禁边界 diff 为空。全部票据 `161`–`169` 保持 `Status: ready-for-agent`、`State: open（已实现于 int/desktop-ui-shell-161，待用户接受）`；`main` 维持在 `b019f0993` 未改动。待同步：161、169 的 S5 根修、WebKit R3 与 cmux 原生三轮组合通过评论及交付报告指针（尚未同步至 GitHub）。当前未推送、未写 GitHub。

## 2026-12-04：用户按选项 1 接受规格 161（162–169）并本地快进合入 main

用户显式确认按选项 1 整批接受父规格[票 161](issues/161-desktop-ui-shell-alignment.md)与全部 8 张子票 [162](issues/162-ui-primitives-tokens-and-theme-foundation.md)–[169](issues/169-webkit-layout-and-cmux-native-shell-acceptance.md)（最终产品候选 **`464d03847`**，完整 SHA `464d03847cf234c7d2dc593390da06f06150fa7f`，`SCHEMA_VERSION = 58`、`PROTOCOL_VERSION = 14`）：完整 `pnpm check` exit 0（**2,791 通过** [Desktop TS 951、Gateway TS 65、Fixtures 155、Rust workspace 1,620]／0 失败／26 ignored），Shell R1/R2 与 S5 原生修复双轴复审 R2 均 0 findings，Track A Playwright WebKit R3 **10/10 PASS**，Track B cmux 原生三轮组合（Round 1 209/209、Round 2 121/121、Round 3 90/90）全覆盖 S0–S7 **PASS**（见[交付与双轨验收报告](deliveries/161-desktop-ui-shell/README.md)）。父规格 `161` 与子票 `162`–`169` 本地置为 `closed`／`completed`；`main` 从 `b019f0993` 以 `git merge --ff-only` 快进至 `int/desktop-ui-shell-161`（保留集成分支 `int/desktop-ui-shell-161`，已合并的 `ticket/162-ui-primitives-theme`、`ticket/163-overlay-shell-routing-gates`、`ticket/164-shared-run-host-and-session-tree`、`ticket/165-chat-stream-composer-runbar-trace`、`ticket/166-editor-split-terminal-drawer-theme`、`ticket/167-standalone-settings-project-history`、`ticket/168-right-panel-tabs-and-commands`、`ticket/169-webkit-layout-harness`、`ticket/169-webkit-s5-r3`、`fix/161-code-review`、`fix/169-webkit-defects`、`fix/169-native-s5`、`fix/169-native-s5-review` 均以 `git branch -d` 清理）。待同步：161–169 的接受与关闭评论及 `closed` 状态（尚未同步至 GitHub）。当前未推送、未写 GitHub。

## 2026-12-04：规格 161 合入后独立双轴复审整改与快进合入 main（`4ffd8370d`）

在 `main`（`232793b56`）上完成[票 161](issues/161-desktop-ui-shell-alignment.md)合入后全量双轴评审的 Swarm 三切片整改与交叉接线（`fix/161-review-fixes` 合并 `fix/161-ui-slice` @ `15edf5366`、`fix/161-runs-slice` @ `84da2c162`、`fix/161-shell-slice` @ `7cfa799da` 及 `328ebb8ac`，经 Round 1 独立复审 `#25`/`#26` 整改后定稿产品提交 **`4ffd8370d`**，完整 SHA `4ffd8370d886d6f3b0d7c40e721fa1cefe170833`）：经 Round 2 独立双轴复审通过（`review-std-r2` #32：**PASS — 0 hard violations**；`review-spec-r2` #33：**PASS — 0 findings**），真实 pre-commit 完整 `pnpm check` exit 0（**2,809 通过** [Desktop TS 969、Gateway TS 65、Fixtures 155、Rust workspace 1,620]／0 失败／26 ignored／0 警告），Playwright WebKit **10/10 PASS**，受禁边界 diff 全空（`src-tauri/` 仅改动 `native_menu.rs`），并勘误交付报告中 Trace 工作目录筛选残留详情的根因归属（实为 `runSelection.ts`/`useRunHost.ts`/`TraceView.tsx` 且已于 `4ffd8370d` 修复）。`main` 从 `232793b56` 以 `git merge --ff-only` 快进至 `4ffd8370d`（保留 `int/desktop-ui-shell-161`，已合并的 `fix/161-review-fixes`、`fix/161-ui-slice`、`fix/161-runs-slice`、`fix/161-shell-slice` 以 `git branch -d` 清理）。待同步：161 的合入后复审整改评论及交付报告第 6 节指针（`Sync: pending`，尚未同步至 GitHub）。当前未推送、未写 GitHub。

## 2026-12-05：规格票 170（执行生命周期全量闭环与跨模块接管 P2）与子票 171–177（经 Codex 复审硬化）

经全仓代码审计、用户全按推荐确认 Q1–Q6 决议及独立 Codex（`durio-desktop-codex`，请求 `durio-desktop-a5a0c8`）只读源码对照复审并全部采纳 P0-1–P0-9 与 6 项硬化建议后，基于 `main`（`983f7b1a5`／产品 `4ffd8370d`，`SCHEMA_VERSION = 58`、`PROTOCOL_VERSION = 14`，2,809 条自动检查通过／26 ignored）本地新建修订版父规格[票 170](issues/170-p2-execution-lifecycle-closing.md)（执行生命周期全量闭环与跨模块接管（P2），`GitHub: none`，`Parent: 01`，`Stage: P2`，`Status: ready-for-agent`，`State: open`，`Sync: pending`，正文与 Comments 完整记录 Q1–Q6 与 P0-1–P0-9 硬化裁定）及 7 张垂直实现子票 [171](issues/171-disk-full-gate-and-storage-errors.md)（Wave 1）、[172](issues/172-pause-boundary-and-write-lease-handover.md)（Wave 1，`v58→v59`，`p14→p15`，顺序集成 `171→172`）、[173](issues/173-run-queue-concurrency-and-followup-turns.md)（Wave 2，`v59→v60`，`p15→p16`，←171、172）、[174](issues/174-task-stop-caps-managed-jobs-and-suspend.md)（Wave 3，`v60→v61`，`p16→p17`，←171、173）、[175](issues/175-heartbeat-disconnect-and-macos-sleep-wake.md)（Wave 4，`p17→p18`，←172、173、174）、[176](issues/176-detached-background-job-crash-reattach.md)（Wave 5，`v61→v62`，`p18→p19`，←174、175）、[177](issues/177-execution-lifecycle-fault-and-native-acceptance.md)（Wave 6，←171–176），均设 `GitHub: none`、`Parent: 170`、`Stage: P2`、`Status: ready-for-agent`、`State: open`、`Sync: pending`，范围覆盖 [P2 阶段清单](../../docs/acceptance/stages/p2.md)「执行生命周期全部（票 10）」与「跨模块：宿主崩溃、休眠、Background Job 接管（票 23）」两道门槛行并补齐票 09 G5。尚未批准实施、未修改产品代码、未推送、未写 GitHub。待同步：170 的创建、正文与 Comments；171–177 的创建、正文、父子关系（Parent 170）与阻塞关系。

## 2026-12-08：规格票 170 与子票 171–177 用户接受、本地关闭并快进合入 `main`

用户于 2026-12-08 显式确认接受父规格[票 170](issues/170-p2-execution-lifecycle-closing.md)及全部 7 张子实现票 [171](issues/171-disk-full-gate-and-storage-errors.md)–[177](issues/177-execution-lifecycle-fault-and-native-acceptance.md)（集成分支 `int/p2-execution-lifecycle-170`，最终产品提交 `fbeb75f3b8ddf7706ab0262b6d614d89a70b9503`，`SCHEMA_VERSION = 62`、`PROTOCOL_VERSION = 19`；全量 `heavy.sh pnpm check` exit 0 共 **2,979 通过** [Desktop TS 991、Gateway TS 77、Fixtures 155、Rust workspace 1,756]／0 失败／27 ignored；四轮独立双轴 `code-review` 均 0 Blocking；3 卷真实 `hdiutil` 磁盘满与 20 项 `check:evidence` 复合 OS 故障全过、Playwright WebKit 11/11 PASS、`SHA256SUMS.txt` 93/93 OK；两轮 [cmux 原生 `.app` 验收](deliveries/170-p2-execution-lifecycle/native-20261208/README.md) [ad-hoc deep-sealed debug、非 Tier A] 组合覆盖 S0–S5 及 R2-S1.3b 全项 PASS [R1 65/65 OK、R2 34/34 OK]；用户在场 142s 真机休眠／唤醒手动实测独立 PASS [19/19 OK]）。`main` 从 `95674f638` 以 `git merge --ff-only` 快进至 `int/p2-execution-lifecycle-170`（保留 `int/p2-execution-lifecycle-170`，已合并的 `feat/171..177` 与 `fix/*` 分支以 `git branch -d` 清理）；[票 170](issues/170-p2-execution-lifecycle-closing.md)–[票 177](issues/177-execution-lifecycle-fault-and-native-acceptance.md) 全部本地置为 `closed`／`completed`；[P2 阶段清单](../../docs/acceptance/stages/p2.md)登记「责任：执行生命周期全部（票 10）」与「跨模块：宿主崩溃、休眠、Background Job 接管（票 23）」两道门槛行**通过**（同时补齐票 09 G5）。待同步：170–177 的创建、实施／评审／交付／原生与真机休眠评论、交付报告指针及 `CLOSED/completed` 状态（`Sync: pending`，尚未同步至 GitHub）。当前未推送、未写 GitHub。

## 2026-12-08：规格票 178（桌面前端内层组件、交互密度与设计稿全量精修对齐）与子票 179–186 及术语表边界补充

经 `/grill-with-docs` 两轮设计访谈（Q1–Q6、Q7–Q13，用户均确认「都按建议」）、按 `domain-modeling` 同步增补 [GLOSSARY.md](../../GLOSSARY.md)「项目归档」（`_Avoid_` 增加「从列表里移除、工作目录移除」）与「工作台」（`_Avoid_` 增加「调用追踪视图」）两处边界，并经 `/to-spec` 规范化合成父规格正文后，基于 `main`（`531fddd38`／产品 `fbeb75f3b`，`SCHEMA_VERSION = 62`、`PROTOCOL_VERSION = 19`，2,979 条自动检查通过／27 ignored）本地发布父规格[票 178](issues/178-desktop-ui-inner-components-and-design-alignment.md)（桌面前端内层组件、交互密度与设计稿全量精修对齐，`GitHub: none`，`Parent: 01`，`Stage: P2`，`Status: ready-for-agent`，`State: open`，`Sync: pending`）及 8 张垂直实现子票 [179](issues/179-radius-isolation-composite-primitives-and-markdown.md)（Wave 1）、[180](issues/180-titlebar-session-nav-and-flat-banners.md)（Wave 2，←179）、[181](issues/181-chat-stream-folding-runbar-pop-and-single-bar-composer.md)（Wave 3，←180）、[182](issues/182-filetree-pop-menu-editor-bars-and-terminal-drawer.md)（Wave 3，←180）、[183](issues/183-settings-de-nesting-project-history-and-global-dialogs.md)（Wave 3，←180）、[184](issues/184-right-panel-four-tabs-design-system-alignment.md)（Wave 4，←181、182）、[185](issues/185-trace-observability-datatable-and-request-detail.md)（Wave 4，←181、183）、[186](issues/186-cross-view-polish-webkit-visual-audit-and-cmux-acceptance.md)（Wave 5，←182、183、184、185），均设 `GitHub: none`、`Parent: 178`、`Stage: P2`、`Status: ready-for-agent`、`State: open`、`Sync: pending`。尚未批准实施、未修改产品代码、未提交、未推送、未写 GitHub。待同步：178 的创建、`/to-spec` 正式规格正文与 Comments（Q1–Q13 裁定）；179–186 的创建、正文、父子关系（Parent 178）与阻塞关系。
