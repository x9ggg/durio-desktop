# GitHub 恢复后的同步清单

状态：待执行。当前没有后台同步或自动重试。**2026-11-01 收口（票 40）后的补充见文末「收口补充」；本地基线 commit `8f35b97`（收口前），收口改动在后续 commit。不启用备用 GitHub 账号，等原账号恢复。**目标仓库为 `nineofoursyrup/durio-desktop`；现有票已有 GitHub 映射，不重复创建。

当前本地活动：无认领中的票。「第二轮交互原型」已于 2026-11-01 由用户裁定解决（七组场景），同步时发布 Answer 为 resolution 并关闭。任务票「向 Apple 申请 `com.apple.developer.endpoint-security.client` entitlement 并记录结果」曾于同日认领并备好 Submission kit，随后用户放弃 E′：票 34／36 关闭出范围、35 归档、路线票 25 第三次修订，见下表「E′ 出范围」行。README 计数为 37 已解决或关闭／1 未解决（进行中）。同日讨论票 38 关闭出范围：用户裁定 Codebase Intelligence 模块整体移出初版（Core 降为 13 个），票 02 追加范围修订，票 17／26／27／37／12／19／22／23 追加评论，ADR 0005 superseded，`docs/acceptance/` 与 GLOSSARY 同步修订；见下表「代码智能模块出范围」行。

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

| 内容来源 | 远端操作 | 完成条件 |
| --- | --- | --- |
| [P0 骨架：Tauri＋Pi SDK＋模型中继、宿主命令与可查 Trace](issues/42-p0-skeleton.md) | 创建实现票，发布完整规格（Problem Statement 至 Further Notes），添加 `ready-for-agent` 标签，保持 OPEN、无负责人、无 blocked-by，父票为地图；记录真实 GitHub 编号与 URL | 正文、标签、OPEN、映射与关系回读确认；不得把规格就绪当作实现完成而关闭 |
| [43：桌面启动与 Gateway 连接](issues/43-desktop-gateway-connection.md) | 票 42 有真实映射后创建其子票；发布交付内容、验收条件与范围，添加 `ready-for-agent`，保持 OPEN、无负责人、无 blocked-by，记录真实编号与 URL | 正文、标签、OPEN、父子关系及映射回读确认 |
| [44：发送一句话，收到 Pi 回复并查看 Trace](issues/44-pi-reply-and-trace.md) | 票 43 有真实映射后创建；父票 42、原生 blocked-by 43，添加 `ready-for-agent`，保持 OPEN、无负责人，发布完整实现票正文并记录映射 | 正文、标签、OPEN、父子与阻塞关系及映射回读确认 |
| [45：Pi 执行宿主命令并根据结果继续回复](issues/45-host-shell-tool-roundtrip.md) | 票 44 有真实映射后创建；父票 42、原生 blocked-by 44，添加 `ready-for-agent`，保持 OPEN、无负责人，发布完整实现票正文并记录映射 | 正文、标签、OPEN、父子与阻塞关系及映射回读确认 |
| [46：接通 OpenDesign，完成 P0 真实闭环](issues/46-opendesign-p0-acceptance.md) | 票 45 有真实映射后创建；父票 42、原生 blocked-by 45，添加 `ready-for-agent`，保持 OPEN、无负责人，发布完整实现票正文并记录映射 | 正文、标签、OPEN、父子与阻塞关系及映射回读确认 |
| [macOS 初版的首个可验证闭环、能力分期与完整 Core 验收如何确定？](issues/02-scope-and-stages.md) | 保留原分期决议，追加模型服务范围修订引用 | 明确本地模型不纳入初版、OpenDesign／Responses 使用路径；保留 CLOSED |
| [权限、隔离和敏感信息保护的可执行边界如何定义？](issues/08-security-boundaries.md) | 核对既有决议与关闭，并追加生命周期及初版本地模型范围澄清引用；追加路线第二次修订的验收场景拆分评论 | 不重复发旧决议，后续引用指向实际新评论 |
| [文件编辑、Inline Diff、代码检查点与回滚如何保护用户改动？](issues/09-file-git-recovery.md) | 发布 Answer 与生命周期后续引用，关闭并回读；追加质量票 23 数值已定评论 | 用户决议完整，评论 URL 与 CLOSED 均确认 |
| [会话、任务与终端进程的暂停、终止和崩溃恢复意味着什么？](issues/10-execution-lifecycle.md) | 合并输入／前置，发布 Answer、关闭并回读，追加工作台澄清评论；追加质量票 23 数值已定评论 | 决议、评论 URL、CLOSED 与关系均确认 |
| [完整请求可查与准确 Token／成本归属的契约是什么？](issues/11-trace-and-usage.md) | 合并输入／前置，发布 Answer、关闭并回读；追加质量票 23 数值已定评论 | 决议、评论 URL、CLOSED 与 blocked-by 均确认 |
| [macOS 初版的进程部署、安装更新与平台适配契约如何确定？](issues/21-macos-deployment.md) | 合并全部本地决议输入（含模型服务、隔离路线及当前范围）；发布 Answer（ADR 与研究链接改为本地 context pointer）、关闭并回读；票 30／31／32 创建后补齐其引用；追加研究票 31 核对结果澄清评论；追加原型票 33 实现交接事实评论；追加质量票 23 数值已定评论；追加路线第二次修订（五步启动、自检口径、拓扑回退、pnpm 锁目录、`file-link` 不变量）评论；追加票 32 签名流水线决议评论 | 决议、评论 URL、CLOSED 与既有关系均确认 |
| [哪些 macOS 执行隔离机制能落实已选安全边界？](issues/24-isolation-research.md) | 发布 Answer、关闭并核对父子／依赖 | 评论 URL、CLOSED 和关系均回读成功 |
| [macOS 初版采用哪条执行隔离路线及支持矩阵？](issues/25-isolation-route.md) | 回读后合并历史候选决议及原型失败证据；发布重开理由与最新 Question／Answer 状态说明；保持或恢复 OPEN，不执行原待办的关闭；补齐原型／部署引用；追加 2026-11-01 认领、替代机制调查与待答问题 Q1–Q8 评论（研究文档为本地 context pointer）；发布 2026-11-01 修订决议为 resolution comment 并关闭；为 23 补齐对 33 的 blocked-by；为 08／13／14／19／21／22／23／28／29／32 追加澄清评论；追加研究票 35 结论澄清评论；追加原型票 33 结案澄清评论；追加质量票 23 数值已定评论；发布 2026-11-01 第二次修订（撤销执行卷）为后续评论，保持 CLOSED；为 08／13／14／19／21／22／23／28／33／34／36 追加第二次修订澄清评论 | 最新状态为 OPEN、历史与新失败证据均保留，关系回读成功 |
| 代码智能模块出范围（2026-11-01）：[远端 embedding 服务选哪家、以何种准入条件进入 P3 语义检索？](issues/38-embedding-service-selection.md) 及受影响票 | 创建票 38（父票为地图）后发布 Answer 的出范围说明并关闭；票 02 追加第二条范围修订评论；票 17／26／27／37 在结论评论之后追加「模块出范围、决议归档」评论；票 12／19／22／23 追加澄清评论；地图同步 Destination／Notes 修订与 Out of scope 新条目，Decisions-so-far 四条加归档注记 | 票 38 CLOSED 且出范围说明评论 URL 确认；各澄清评论 URL 回读；地图正文回读含 13 个 Core 与新 Out of scope 条目 |
| E′ 出范围（2026-11-01）：路线票 [macOS 初版采用哪条执行隔离路线及支持矩阵？](issues/25-isolation-route.md) 第三次修订及受影响票 | 路线票发布第三次修订为后续评论并保持 CLOSED；票 08／21／23／28／32 追加澄清评论；地图同步 Notes 修订、Decisions-so-far 两条注记、删除雾区两条 E′ 条目、Out of scope 新条目 | 评论 URL 回读；地图正文回读含第三次修订与新 Out of scope 条目 |
| [durio macOS 初版：产品与架构规格决策地图](map.md) | 补齐已解决索引和参考／Grok 调研约定，转换回远端工作流程说明 | 原决议保留，十项新增索引可跳转，Notes 反映最新用户授权 |
| [项目 Verification 的执行对象、有效证据和完成判定是什么？](issues/12-verification.md) | 合并输入，发布 Answer、关闭并回读，追加工作台澄清评论；追加质量票 23 数值已定评论 | 决议、评论 URL、CLOSED 与既有关系均确认 |
| [多 Agent 的委派、隔离、结果整合与最终验收怎样成立？](issues/14-multi-agent.md) | 合并输入，发布 Answer、关闭并回读；追加质量票 23 数值已定评论；追加路线第二次修订副本位置评论 | 决议、评论 URL、CLOSED 与既有关系均确认 |
| [代码库智能的语言覆盖、索引一致性与检索质量如何验收？](issues/17-codebase-intelligence.md) | 合并输入，发布 Answer、关闭并回读；研究票 26／27 创建后补齐其对本票的 blocked-by；追加工作台澄清评论；追加质量票 23 数值已定评论 | 决议、评论 URL、CLOSED 与关系均确认 |
| [远端 embedding 服务与接口候选能否满足代码外发、费用与 Trace 要求？](issues/26-embedding-service-research.md) | 创建远端票（父票为地图、blocked-by 17），记录真实编号与 URL；研究已在本地完成，创建后将 Answer 发布为结论评论并关闭 | 映射、关系回读成功；结论评论 URL 确认后才标已同步 |
| [TS／JS 符号级与解析级引擎及参考项目的代码导航做法有哪些第一方事实？](issues/27-ts-js-engine-research.md) | 创建远端票（父票为地图、blocked-by 17），记录真实编号与 URL；研究已在本地完成，创建后将 Answer 发布为结论评论并关闭 | 映射、关系回读成功；结论评论 URL 确认后才标已同步 |
| [本地持久化的写入责任、恢复一致性与保留边界是什么？](issues/19-storage.md) | 合并输入，发布 Answer、关闭并回读；同步时在正文引用首条 ADR 的路径；追加工作台澄清评论与部署票 `.noindex` 目录命名澄清评论；追加质量票 23 数值已定评论；追加路线第二次修订拓扑回退评论 | 决议、评论 URL、CLOSED 与既有关系均确认 |
| [durio 设计稿中的任务控制、改动接受与追踪查询能否形成一致交互？](issues/20-workbench-prototype.md) | 合并输入，发布 Answer（含原型 context pointer；私有 Artifact 链接是否写入由用户决定）、关闭并回读 | 决议、评论 URL、CLOSED 与既有关系均确认 |
| [第二轮交互原型：编辑器审阅、无障碍流程、扩展准入、记忆、持久化对话框、代码关系与 Evals 能否沿用同一交互语言？](issues/28-workbench-prototype-round-2.md) | 创建远端票（父票为地图、blocked-by 20），记录真实编号与 URL；合并隔离路线与部署输入；追加路线第二次修订（取消迁移引导与卷状态）评论；追加代码智能出范围与 E′ 出范围评论；发布 Answer 为 resolution comment（原型为本地 context pointer）并关闭 | 映射与关系回读成功；resolution 评论 URL 与 CLOSED 确认 |
| [原生 Seatbelt 执行边界、受控出口与模型中继能否在 macOS 上落实已选安全契约？](issues/29-isolation-boundary-prototype.md) | 创建远端票（父票为地图、无 blocked-by），记录真实编号与 URL；随后为质量票 23 补齐对它的 blocked-by；追加部署票澄清评论（x86_64 不适用）、研究票 31 候选核验点与文件门控失败记录；发布用户已接受的 Answer 为 resolution comment 并关闭；随后更新地图索引 | 映射、决议评论、CLOSED 与关系均回读确认 |
| [Tauri WebView 平台事实验证：Monaco worker、持久 scope、TCC 拒绝与 FSEvents 网络卷在 Tauri 2 下的实际表现是什么？](issues/30-webview-platform-facts.md) | 创建远端票（父票为地图、无 blocked-by），记录真实编号与 URL；创建后将 Answer 发布为结论评论（报告与数据链接改为本地 context pointer）并关闭；为票 21／22／23 追加对应澄清评论 | 映射、关系回读成功；结论评论 URL 确认后才标已同步 |
| [随包 Node／Codex 二进制的签名公证要求、Tauri 逐二进制 entitlements 与 updater 产物在 Gatekeeper 下的行为有哪些第一方事实？](issues/31-signing-and-bundled-binaries-research.md) | 创建远端票（父票为地图、无 blocked-by），记录真实编号与 URL；研究已在本地完成，创建后将 Answer 发布为结论评论并关闭 | 映射、关系回读成功；结论评论 URL 确认后才标已同步 |
| [执行卷上的原生 Seatbelt 边界、别名检测、受控出口与模型中继能否在 macOS 上落实已选安全契约？](issues/33-execution-volume-boundary-prototype.md) | 创建远端票（父票为地图、无 blocked-by），记录真实编号与 URL；随后为质量票 23 补齐对它的 blocked-by；同步认领与 V2 轮进展评论；发布用户裁定的 Answer 为 resolution comment 并关闭；随后更新地图索引；追加质量票 23 数值已定评论；追加路线第二次修订撤销 V2 入矩阵与 pnpm 12 条目的评论 | 映射、决议评论、CLOSED 与关系均回读确认 |
| [向 Apple 申请 `com.apple.developer.endpoint-security.client` entitlement 并记录结果](issues/34-endpoint-security-entitlement-request.md) | 创建远端票（父票为地图、无 blocked-by），记录真实编号与 URL；提交与结果评论按本地记录发布；追加研究票 35 的清单补充评论；同步认领（assignee nineofour）并将 Submission kit 发布为评论（不含 Team ID 与账号信息）；追加 E′ 角色变更评论；最后发布 Answer 的出范围说明并关闭（不同步认领） | 映射回读成功，CLOSED 与出范围评论 URL 确认 |
| [`es_new_descendants_client` 按 inode 授权文件访问、Developer ID 下受限 entitlement 的 provisioning，以及 deadline／缓存／崩溃语义有哪些第一方事实？](issues/35-descendants-client-research.md) | 创建远端票（父票为地图、无 blocked-by），记录真实编号与 URL；研究完成后将 Answer 发布为结论评论并关闭；追加 E′ 出范围归档评论 | 映射回读成功；结论评论 URL 确认后才标已同步 |
| [E′：`es_new_descendants_client` 能否在执行监督器子树内按 inode 关闭别名访问并满足构建负载？](issues/36-descendants-client-prototype.md) | 创建远端票（父票为地图、blocked-by 34、35），记录真实编号与 URL；追加研究票 35 的必纳事实评论；同步 Question 固定条件与判据改写及路线第二次修订评论；追加票 32 的 helper 交付方式评论；最后发布 Answer 的出范围说明并关闭 | 映射与关系回读成功，CLOSED 确认 |
| [解析级 TS／JS 引擎在中型真实项目上的资源占用能否满足质量票上限，并据此选型？](issues/37-parse-level-engine-resource-prototype.md) | 创建远端票（父票为地图、无 blocked-by），记录真实编号与 URL；同步认领与「待用户裁定」评论；发布 2026-11-01 Answer 为 resolution comment 并关闭 | 映射、决议评论 URL 与 CLOSED 均回读确认 |
| [远端 embedding 服务选哪家、以何种准入条件进入 P3 语义检索？](issues/38-embedding-service-selection.md) | 创建远端票（父票为地图、无 blocked-by），记录真实编号与 URL | 映射与关系回读确认 |
| [V2 执行卷镜像的备份、损坏恢复与迁移语义是什么？](issues/39-execution-volume-image-backup-and-recovery.md) | 创建远端票（父票为地图、无 blocked-by），记录真实编号与 URL；发布出范围结论（Answer）为评论并以 not planned 关闭 | 映射与关系回读确认 |
| [随包 Node／Codex 的逐二进制签名流水线如何落地，登录钥匙串方案是否维持？](issues/32-bundled-binary-signing-pipeline.md) | 创建远端票（父票为地图、无 blocked-by），记录真实编号与 URL；合并研究票 31 核对结果；追加研究票 35 的 provisioning 澄清评论；追加原型票 33 签名身份输入评论；追加质量票 23 数值已定评论；同步认领与待答评论；发布 2026-11-01 Answer 为 resolution comment 并关闭 | 映射与关系回读成功 |
| [项目打开、切换与基础编辑工作台应提供怎样的完整体验？](issues/22-project-workbench.md) | 合并输入，发布 Answer、关闭并回读；同步时将研究报告链接改为本地 context pointer；追加质量票 23 数值已定评论；追加路线第二次修订（取消卷核对与迁移引导、别名交互）评论 | 决议、评论 URL、CLOSED 与既有关系均确认 |
| [各阶段的产品质量预算、支持矩阵与整体验收如何确定？](issues/23-quality-and-acceptance.md) | 合并全部本地决议输入（含模型服务、隔离路线、部署及当前范围）；原型票 29 创建后补齐 blocked-by，并新增对重开路线票 25 的 blocked-by；追加研究票 31 验收输入与文件门控失败评论；合并原型票 33 决议输入（执行卷原型决议输入节）并追加前置解除评论；同步认领与四轮待答／裁定评论；发布 2026-11-01 Answer 为 resolution comment 并关闭；追加对票 37／38／39 的创建引用；追加路线第二次修订影响评论（矩阵③撤销、数值与阶段清单修订）；追加票 32 验收项评论 | 决议评论 URL、CLOSED 与关系均回读确认 |
| [Skills、MCP 与自定义工具的扩展契约和信任边界是什么？](issues/16-extensions.md) | 合并输入，发布 Answer、关闭并回读；追加质量票 23 数值已定评论 | 决议、评论 URL、CLOSED 与既有关系均确认 |
| [项目长期记忆的来源、确认、冲突与失效规则是什么？](issues/18-project-memory.md) | 合并输入，发布 Answer、关闭并回读；追加质量票 23 数值已定评论 | 决议、评论 URL、CLOSED 与既有关系均确认 |
| [Evals 评估什么、怎样重现，并如何裁定有效结果？](issues/13-evals.md) | 合并输入，发布 Answer、关闭并回读；追加质量票 23 数值已定评论；追加路线第二次修订副本位置评论 | 决议、评论 URL、CLOSED 与既有关系均确认 |
| [模型服务配置、路由和能力差异如何对用户保持一致？](issues/15-model-services.md) | 合并输入与范围修订，发布 Answer、关闭并回读；追加质量票 23 数值已定评论 | 决议、评论 URL、CLOSED 与既有关系均确认 |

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
