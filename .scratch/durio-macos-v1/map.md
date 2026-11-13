# durio macOS 初版：产品与架构规格决策地图

ID: 01
Type: map
Status: open
GitHub: https://github.com/nineofoursyrup/durio-desktop/issues/1
GitHub last known: open; historical-readback
Sync: pending
Updated: 2026-11-07

当前工作来源为本地 Markdown。[进度总览](README.md)列出全部子票；[同步清单](SYNC.md)区分已发布与待发布内容。

## Destination

形成 durio 的 macOS 初版可实施、可验收的产品与架构规格，明确能力分期与决策顺序；全部 Core 模块（13 个）均有明确的行为、责任边界和验证方式，进入实现前没有未解决的关键决策。2026-11-01 经票 40 对照原始需求收口；实现起点见 `docs/handoff/implementation-start.md`。

本地图用于找到实现路线。本轮建图不实现产品，不以原型或研究结果冒充完成验收，也不在建图会话中替用户裁定 HITL 决策。

## Notes

- **范围（用户确认）**：macOS 本机单用户、多本地项目；初版 Core 为 13 个（原 14，Codebase Intelligence 由用户于 2026-11-01 移出，见 Out of scope）；分期只安排先后，不自行降为 Optional。模型服务初版只用 OpenDesign 订阅／OpenAI Responses，本地模型不纳入（[票 15](issues/15-model-services.md#answer)）；只提供 arm64、只实测 macOS 27（[票 21](issues/21-macos-deployment.md#answer)）。
- **原始需求**：2026-10-31 建图会话首条消息（14 模块清单与技术架构段）；覆盖清单转录在[票 02](issues/02-scope-and-stages.md)。2026-11-01 的收口对照见 [初版范围与验收收口（对照原始需求）](issues/40-scope-and-acceptance-consolidation.md#answer)。
- **技术输入**：Tauri 2 + Rust/Tokio + React + TypeScript；Frontend 使用 Tailwind、shadcn/ui、Monaco、xterm.js；Rust 负责桌面系统，TypeScript 负责 Agent 生态。项目长期记忆使用 SQLite。目录示例是参考，不要求为没有独立职责的模块创建空包。
- **架构输入与已决边界**：统一 Agent Gateway 与 Event Protocol；Pi SDK／Codex 为平级、可独立替换的 Agent Provider；LangGraph.js 只在 P3 作为多 Agent 编排层，不是 Provider（票 40 Q11）；Gateway 契约以[票 07](issues/07-agent-gateway.md#answer) 为准。研究事实不替代具体实现的准入证据。
- **跨平台边界**：从第一天隔离平台代码；Windows/Linux 仅规划兼容接口，当前交付与验收限 macOS。
- **UI 输入**：[durio 设计稿](https://claude.ai/artifact/7R73Ysyu6qJV8SYs5Ljta5#components) 的视觉、布局和交互作为基线；设计稿中的行为仍以运行时契约为准；页面示例不是产品实现或验收证据；初版不设无障碍验收。
- **观测要求**：项目／会话／请求级输入输出 tokens，输入参数、Prompt、request 和回复可查询；采集点＝模型中继；评测、追踪和安全审计分别有清晰语义；脱敏、采集缺口、估算、重试计费和 Provider 差异必须显式决定，不能以缺失值冒充 0。
- **隔离（现行）**：每 Run 一份 Seatbelt profile＋执行监督器＋模型中继；网络只拒本机与控制 socket；无受控出口、无别名检测、无按 inode 强制；细则见[票 25](issues/25-isolation-route.md#answer) 与 ADR 0002。
- **验收（现行）**：`docs/acceptance/` 为 3 维支持矩阵、5 个观察值、P0–P4 阶段清单；证据只分自动／手动；细则见[票 23](issues/23-quality-and-acceptance.md#answer)。
- **工作方式**：每个会话先读本地图；按 `wayfinder` 工作，领域设计使用 `domain-modeling`，讨论票使用 `grilling`，研究票使用 `research`，交互原型使用 `prototype`。凡写代码必须遵守用户指定的 `ub-mode`。用户的提交／推送授权规则优先于技能默认行为。推荐项若超出原始需求（新增门槛、新增基础设施、改变用户点名的技术角色），须在问题里显式标出并给「不做」选项（票 40 的教训）。
- **参考与调研**：沿用[仓库级研究规范](../../docs/agents/research.md)。研究报告在主工作树 `docs/research/`。
- **Tracker**：当前使用 [本地 Markdown 约定](../../docs/agents/issue-tracker.md)，从本主题 issues 目录按状态、依赖与编号选择并认领票据。原 GitHub 映射与待同步动作保留在逐票元数据和 [同步清单](SYNC.md)；GitHub 账号恢复后再同步，不启用备用账号。
- **决策存放**：问题与答案分别在逐票文件的 Question／Answer；研究资产用 context pointer。本地图只索引已解决票的结论。每个会话最多解决一张非研究票，HITL 票须有用户真实参与。
- **授权与证据**：本地有基线 commit `8f35b97`（2026-11-01，收口前）与收口后的后续 commit，均未推送；未授权推送、产品实现、发布或读取凭证明文。官方文档／源码事实与尚未运行的验证分开记录。

## Decisions so far

<!-- 索引本地已解决决策；本地完成与 GitHub 同步状态分别记录。 -->

- [LangGraph.js 的编排、持久化与恢复能保证什么？](issues/05-langgraph-runtime.md#answer): 已厘清本地编排与图状态恢复的事实边界；副作用恢复、完整 trace 和锁版本持久化仍需宿主契约及实测。

- [Pi SDK、Pi RPC 与 Codex App Server 实际暴露哪些执行和观测能力？](issues/04-provider-capabilities.md#answer): 已区分 SDK/RPC 公开能力、内部诊断与实际请求记录；完整采集及暂停恢复不能由默认事件流直接保证。

- [Tauri 2 的 macOS 宿主、权限隔离与分发有哪些真实约束？](issues/06-desktop-host.md#answer): 已确认 IPC 权限与 OS 隔离的区别，以及进程管理、运行时架构、最低系统和签名分发的版本约束。

- [macOS 初版的首个可验证闭环、能力分期与完整 Core 验收如何确定？](issues/02-scope-and-stages.md#answer): 首个闭环为从空目录创建并运行 React/TypeScript 待办应用；P0 骨架＋P1–P4；13 个 Core；不设无障碍验收，性能只记 5 个观察值。

- [Project、Workspace、Session、Task、Turn、Run 与 Request 的身份和归属是什么？](issues/03-domain-identities.md#answer): Project 可组织多个工作目录与仓库，Task／Session 独立、执行身份分层；每个子 Agent 必有独立子 Task，历史来源与去重原则已确定。

- [可切换 Agent Provider、统一 Gateway 与事件协议如何划界？](issues/07-agent-gateway.md#answer): 已确定 Pi／Codex 平级 Provider、双工具路径与严格准入；Rust 负责宿主事实，Run 固定绑定，切换、子 Agent 前置登记及幂等／重放／缺口契约明确；LangGraph 为 P3 多 Agent 编排层而非 Provider（票 40）。

- [权限、隔离和敏感信息保护的可执行边界如何定义？](issues/08-security-boundaries.md#answer): 默认受控自动开发，真实 Workspace／Git 元数据可直接改写、公网默认开放（本机默认阻止、内网初版放行）；已确定禁区、临时与保存授权、撤销及凭证脱敏边界；边界外植入的 hardlink 别名为已知残余。

- [哪些 macOS 执行隔离机制能落实已选安全边界？](issues/24-isolation-research.md): 已比较原生沙箱、macOS VM 与网络过滤的第一方证据，明确 Git／Provider 执行入口和撤销缺口；提供版本约束及最小原型计划，未选型、未完成隔离验收。

- [文件编辑、Inline Diff、代码检查点与回滚如何保护用户改动？](issues/09-file-git-recovery.md#answer): 已确定直接落盘后的版本审阅、按批次检查点、同目录 Agent 串行写入、缓冲与恢复冲突策略；代码回退保留 index，覆盖／清理边界及下游验收责任明确。

- [会话、任务与终端进程的暂停、终止和崩溃恢复意味着什么？](issues/10-execution-lifecycle.md#answer): 已明确暂停／停止、独立后台作业、Run 重连／重建、崩溃与休眠策略、写入占用交接及终端控制；执行阶段、等待／连接和资源收束分别呈现。

- [完整请求可查与准确 Token／成本归属的契约是什么？](issues/11-trace-and-usage.md#answer): 已确定全调用协议过程、真实来源与用量去重、版本价格估算、附件快照、默认保留及两类清除、导出与授权查询；逐模式准入仍需实现验证。

- [项目 Verification 的执行对象、有效证据和完成判定是什么？](issues/12-verification.md#answer): 已确定自动验证计划、被测对象与整合核验、适用证据复用、完成／人工／缺口接受、有限修复与缺测试处理；证据来源和结果覆盖须分别判断。

- [Evals 评估什么、怎样重现，并如何裁定有效结果？](issues/13-evals.md#answer): 已确定两类评测、版本化实验与独立试次、隔离副本、评分与试次分开记录、有效分母与重复口径；统计门槛与显著性结论不进初版（票 40）。

- [多 Agent 的委派、隔离、结果整合与最终验收怎样成立？](issues/14-multi-agent.md#answer): 已确定角色模板、受控自动嵌套、总预算、上下文与定向消息、真实基线及写权交接；就绪结果按依赖串行整合，临时副本仅在严格条件下自动回收；主协调者循环在 P3 以 LangGraph 图实现（票 40）。

- [模型服务配置、路由和能力差异如何对用户保持一致？](issues/15-model-services.md#answer): 已确定 OpenDesign／Responses 使用路径与初版排除本地模型、逐协议能力、选择及参数规则、配置／凭证生命周期、有界路由重试和分层计量；实际接入仍需逐模式验证。

- [Skills、MCP 与自定义工具的扩展契约和信任边界是什么？](issues/16-extensions.md#answer): 已确定技能／MCP 服务／命令工具三类进入宿主工具目录、扩展不进入控制进程、逐项准入与首次询问、秘密显式绑定、MCP 能力范围与双版本、尽力取消与不自动重发、技能格式与不遮蔽、Workspace 级连接归属及 Trace 粒度；Provider 原生扩展默认关闭，各 adapter 路径仍需逐版本准入。

- [代码库智能的语言覆盖、索引一致性与检索质量如何验收？](issues/17-codebase-intelligence.md#answer): 已确定四级检索证据及“只有已解析引用可称引用／调用图”规则、P2 文本＋符号／P3 关系＋语义分期、初版符号／解析级仅 TS／JS、Workspace 级索引与排除、磁盘版本新鲜度、受限文件不入索引、三个关系声明的证据与降级、语义检索默认关闭且开启即显式代码外发授权、工具优先无隐式 RAG、资源上限只定维度与部分索引；新开 embedding 服务与 TS／JS 引擎两张研究票。（2026-11-01：Codebase Intelligence 模块移出初版，本决议归档，不再是初版依据。）

- [远端 embedding 服务与接口候选能否满足代码外发、费用与 Trace 要求？](issues/26-embedding-service-research.md#answer): 已比较 OpenAI／Voyage／Gemini／Cohere／Mistral 的代码专用模型、用量字段、单请求上限、批处理折扣、零保留与训练默认及重试语义；Responses／订阅与 OpenDesign 未见 embedding 能力；未选型，多项限额待在账户复核。（2026-11-01：Codebase Intelligence 模块移出初版，本决议归档，不再是初版依据。）

- [TS／JS 符号级与解析级引擎及参考项目的代码导航做法有哪些第一方事实？](issues/27-ts-js-engine-research.md#answer): 已确认 tree-sitter 版本格局、错误恢复粒度与 tags 缺少 import／export 捕获，TS 7 移除 LanguageService／tsserver 而 TS ≤6 提供完整解析级能力，FSEvents 与 racy-git 的内容核对要求，以及 Claude Code／Codex／OpenCode／Cursor 的检索做法；无第一方资源数字，未选型、未运行原型。（2026-11-01：Codebase Intelligence 模块移出初版，本决议归档，不再是初版依据。）

- [项目长期记忆的来源、确认、冲突与失效规则是什么？](issues/18-project-memory.md#answer): 已确定四类记忆与派生陈述边界、项目／全局范围与项目优先、仅用户言行可作依据、空闲／Task 终态批量提取且初版无 Agent 记忆工具、待确认不注入任何 Run、预算内注入与 Trace 注入记录、冲突两条暂停与已被替换状态、N 天未注入可能过期、来源标注替代置信度、与 Trace／Task 互不级联的清除规则、随 Project 身份迁移与 JSON 导出、十条验收与八项设计偏离；数值交质量票，存储拓扑交持久化票。

- [本地持久化的写入责任、恢复一致性与保留边界是什么？](issues/19-storage.md#answer): 已确定宿主独占写入的单一核心库、内容寻址 Blob 库、每 Workspace 索引库与 Provider 私有区的拓扑，Accepted＝WAL+FULL 事务提交、(流,序号) 幂等摄取、两段式副作用记录、前向迁移与迁移前快照、手动完整备份与撤销／清除账本、损坏与磁盘满处理、宿主边界脱敏、两类清除与项目清除范围、查询聚合、FTS 范围、导出与清理作业及二十条验收；数值交质量票，首条 ADR 已建。

- [项目打开、切换与基础编辑工作台应提供怎样的完整体验？](issues/22-project-workbench.md#answer): 已确定统一打开流程与 Project／Workspace 映射、Git 识别与嵌套仓库、多 Workspace 组织与两种审阅范围、识别结果与说明文件注入、监听常开与外部修改三选、文件树与用户操作、编辑器能力分级／缓冲草稿／文件类型、快速打开／搜索替换／问题面板、逐文件审阅与双向同步等待、受管临时副本只读、无障碍流程、P1／P2 分期、验收场景与十六项设计偏离；数值交质量票，平台机制交部署票。

- [durio 设计稿中的任务控制、改动接受与追踪查询能否形成一致交互？](issues/20-workbench-prototype.md#answer): 用户确认原型中的任务控制状态分层、暂停两态与停止链、过时审批、按批次逐文件审阅与来源标注、整批暂缓出口、子智能体整合行、追踪“未返回／已知小计／部分估算／历史不完整”等交互表达可理解并定稿；状态模型与九个场景作为规格与验收输入；未覆盖的编辑器审阅、无障碍、扩展、记忆、持久化、代码关系与 Evals 界面转入第二轮原型票。

- [第二轮交互原型：编辑器审阅、无障碍流程、扩展准入、记忆、持久化对话框、代码关系与 Evals 能否沿用同一交互语言？](issues/28-workbench-prototype-round-2.md#answer): 用户确认七组场景（编辑器与审阅、键盘与焦点、扩展准入、项目记忆、备份与清除、评测与分母、启动与执行边界）的界面表达沿用票 20 交互语言且动作后果清楚，作为票 22／09／16／18／19／11／13／21／25／08 的规格与验收输入；「代码关系」随模块出范围删除；无障碍审核、VoiceOver 与真实渲染不由本票宣称。

- [macOS 初版的进程部署、安装更新与平台适配契约如何确定？](issues/21-macos-deployment.md#answer): 仅 Apple silicon 与 macOS 27；随包固定版本 Node／Codex 与独立签名监督器；单一长驻 Gateway 与 Unix socket 控制通道；初版只有 Tier A 自签名开发构建，Developer ID／公证／updater 移出（票 40）；五步启动与降级模式、日志与诊断包、rusqlite／git2／登录钥匙串。

- [随包 Node／Codex 二进制的签名公证要求、Tauri 逐二进制 entitlements 与 updater 产物在 Gatekeeper 下的行为有哪些第一方事实？](issues/31-signing-and-bundled-binaries-research.md#answer): 已核实 Node entitlements、Tauri bundler 无逐二进制配置、Apple 公证与 Gatekeeper 要求、updater 产物、Codex 的 OpenAI 签名、file-based keychain 走向弃用；Tier A 以外的事实随票 40 归档。

- [Tauri WebView 平台事实验证：Monaco worker、持久 scope、TCC 拒绝与 FSEvents 网络卷在 Tauri 2 下的实际表现是什么？](issues/30-webview-platform-facts.md#answer): 已实测 `tauri://` 下 module worker 可用且 `worker-src 'self'` 足够、三种 xterm 渲染器与输入法／粘贴正常、persisted-scope 跨重启保留、TCC 拒绝为 EPERM 且同构建不再弹窗而 reset／重建会重弹、FSEvents 在 APFS／exFAT 镜像上不丢事件但 exFAT 有 `._` 伴随事件；SMB 网络卷未验证。

- [原生 Seatbelt 执行边界、受控出口与模型中继能否在 macOS 上落实已选安全契约？](issues/29-isolation-boundary-prototype.md#answer): 用户接受 hardlink 文件门控失败结论（外部植入的别名可读写禁区 inode）；初版以已知残余处理（票 40）。

- [macOS 初版采用哪条执行隔离路线及支持矩阵？](issues/25-isolation-route.md#answer): 2026-11-01 收口后：每 Run 一份 Seatbelt profile＋执行监督器＋模型中继（唯一采集点）；文件 deny-default 加禁区清单；网络只拒本机与控制 socket；无受控出口、无别名检测、无按 inode 强制；布局 Pi SDK 控制侧、Codex／Pi RPC 边界内；历史（候选、执行卷、E′）压缩在票末「历史」。

- [`es_new_descendants_client` 按 inode 授权文件访问、Developer ID 下受限 entitlement 的 provisioning，以及 deadline／缓存／崩溃语义有哪些第一方事实？](issues/35-descendants-client-research.md#answer): 已核实受限 entitlement 须由嵌入 bundle 的 provisioning profile 授权（Tier A 自签名拿不到）、AUTH_OPEN 缓存是跨 client 的全局缓存（须一律 `cache=false`）、client 消失即 fail open（Seatbelt 基底不可替代）、子树内 setuid 程序（含 `ps`、`top`）被杀、与 Seatbelt 的判定顺序未知、三家参考项目均不用 ES、性能无第一方数据；未选型。（2026-11-01：E′ 出范围，本研究归档，不再是初版依据。）

- [执行卷上的原生 Seatbelt 边界、别名检测、受控出口与模型中继能否在 macOS 上落实已选安全契约？](issues/33-execution-volume-boundary-prototype.md#answer): 组 1、4、5、6 证据（npm 闭环、Pi 五入口与 grep／find 替换、Codex 三入口与中继认证、撤销收束）继续有效并进入矩阵 ②；组 2 别名与组 3 受控出口证据随票 40 归档。

- [各阶段的产品质量预算、支持矩阵与整体验收如何确定？](issues/23-quality-and-acceptance.md#answer): 2026-11-01 收口后：`docs/acceptance/` 为 3 维支持矩阵、5 个观察值、P0–P4 阶段清单；结果四值，证据只分自动／手动；无障碍、容量、负载剖面、L1–L4、Tier B、DNS 策略不设；模块数值改回各票「默认值」段。

- [解析级 TS／JS 引擎在中型真实项目上的资源占用能否满足质量票上限，并据此选型？](issues/37-parse-level-engine-resource-prototype.md#answer): 原型实测 ant-design 冷构建 16 s、文件级增量 0.2 s 在上限内，但 TS 6 LanguageService 的 Program 本身≈1 GB 堆、抽取后 1.75 GB 且分片等降级无效；用户裁定引擎为 TS 6 LanguageService 独占进程、内存预算修订为解析级 ≤ 2.5 GB RSS／符号级 ≤ 512 MB、磁盘与新鲜度口径明确、monorepo／project references／无类型 JS 三项改为准入（带条件与降级说明）、ant-design／documenso 登记中型样本候选、P2 符号级用 tree-sitter；tldraw 有依赖数据与 TS 7 LSP 内存记待验证。（2026-11-01：Codebase Intelligence 模块移出初版，本决议归档，不再是初版依据。）

- [随包 Node／Codex 的逐二进制签名流水线如何落地，登录钥匙串方案是否维持？](issues/32-bundled-binary-signing-pipeline.md#answer): Tier A 交付：Node／Codex 预签名经 `bundle.macOS.files` 放 `Contents/Helpers/`，Codex 保留 OpenAI 签名，Node 只带 `allow-jit`，`.node` 预签放 Frameworks，登录钥匙串只由宿主访问；公证与 updater 相关项归档。

- [初版范围与验收收口（对照原始需求）](issues/40-scope-and-acceptance-consolidation.md#answer): 无障碍验收删除、预算缩为 5 个观察值、证据只分自动／手动、支持矩阵 3 维、只做 Tier A、Evals 无统计门槛、新增 P0 骨架、P1 定为 18 行、隔离收口为 Seatbelt 单层＋中继、LangGraph 恢复为 P3 编排层、修订层清理、交接文档、研究报告归位、新开票 41、基线 commit `8f35b97`。

- [Git 操作面：状态、Diff、Commit、Branch、冲突检测与辅助解决的产品行为](issues/41-git-operations-surface.md#answer): 面板写操作限暂存／提交／分支创建与切换／进行中操作的继续与中止，不含远端、合并发起、stash 与 hunk 暂存；提交范围＝index、信息手写；切换沿 git 原生安全语义且不自动 stash；Agent 的 git 命令不设审批，靠系统指示约定与事后的 Git 效果记录；合并冲突只检测已发生事实，Agent 辅助产出待审阅批次、收尾归用户；P2 一行十五个场景、证据自动。

- [票 73：关窗继续与协调退出](issues/73-window-and-quit.md)已本地技术关闭：关窗保留活动，恢复同一视图，首次确认后未决须显式二次退出；74 的 Host 前置满足，P1 阶段验收待 76。

- [票 47：P1 创建并运行](issues/47-p1-create-and-run.md)与[票 76：P1 固定样本与阶段验收](issues/76-p1-stage-acceptance.md)已于 2026-11-10 由用户接受并本地关闭：18 行在候选 048ea270 上逐行判定均通过，结果见 [P1 阶段清单](../../docs/acceptance/stages/p1.md#结果)；跟进票 77–83 不阻塞。

## Not yet specified

- LangGraph 编排图的具体形状与 checkpoint 粒度（主协调者节点划分、子 Run 节点的输入输出、恢复点）：P3 第一张原型票前再定。
- Pi SDK 的模型调用能否改写 base URL 经模型中继：P0 验证；不能则 Trace 采集改由 Pi SDK 的 provider stream hooks 补充，票 11 需追加覆盖清单。

## Out of scope

- E′（`es_new_descendants_client` 按 inode 强制层）及其 entitlement 申请：用户于 2026-11-01 在回顾票 34 的申请缘由后裁定：放弃 E′（`es_new_descendants_client` 按 inode 强制层），不向 Apple 申请 `com.apple.developer.endpoint-security.client` entitlement；macOS 初版的执行隔离以原生 Seatbelt 边界＋别名检测与披露为准，没有按 inode 的强制层。任务票 [向 Apple 申请 `com.apple.developer.endpoint-security.client` entitlement 并记录结果](issues/34-endpoint-security-entitlement-request.md#answer) 与原型票 [E′：`es_new_descendants_client` 能否在执行监督器子树内按 inode 关闭别名访问并满足构建负载？](issues/36-descendants-client-prototype.md#answer) 关闭出范围，研究票 35 归档；路线票第三次修订。重新引入须另开规划。
- Codebase Intelligence 整个模块（AST、符号索引、引用、依赖图、语义搜索、调用图、影响分析、增量索引、混合检索、按需上下文；原始需求第 8 项）：用户于 2026-11-01 在票 38 讨论中回顾原始需求后裁定：整个 Codebase Intelligence 模块（原始需求第 8 项）不进入 macOS 初版，初版 Core 由 14 个降为 13 个。讨论票 [远端 embedding 服务选哪家、以何种准入条件进入 P3 语义检索？](issues/38-embedding-service-selection.md#answer) 因此关闭出范围；票 17／26／27／37 的决议、ADR 0005、`docs/acceptance/` 的代码智能条目与 GLOSSARY 术语同步归档或删除。Agent 的读文件／grep 等按需工具属 Agent Runtime，不受影响。重新引入须另开规划。
- 本地模型接入、模型下载／安装和本机推理进程管理：用户在[模型服务配置、路由和能力差异如何对用户保持一致？](issues/15-model-services.md#answer) 明确初版不使用本地模型，采用 OpenDesign 订阅／Responses。
- 本地图内直接实现或发布产品，以及把 14 个模块机械拆成开发工单；执行计划在决策明确后交接。
- 团队账号／多人协作、云端同步、远程执行环境：用户确认初版为本机单用户。
- Windows/Linux 的实际移植、构建分发和验收；当前只保留平台隔离与未来兼容边界。
- Browser、Computer Use、Visual Coding、GitHub/CI/CD 可选模块的完整功能规格与实现；本地图仅确定核心扩展契约，未来需要时另开规划。
- 内置断点调试、IDE 插件市场及完整专业重构工具链：用户确认由外部 IDE 承担；原始基本编辑器能力全部保留。
- 面向 Agent 的记忆读写工具、逐 Turn 实时提取与记忆导入向导：用户在[项目长期记忆的来源、确认、冲突与失效规则是什么？](issues/18-project-memory.md#answer) 确认初版采用空闲／Task 终态批量提取、手动添加与 JSON 导出，这三项列为后续选项。
- 计划（定时）备份与用户可配置的数据目录位置：用户在[本地持久化的写入责任、恢复一致性与保留边界是什么？](issues/19-storage.md#answer) 确认初版只提供迁移前快照与手动完整备份，数据目录固定在应用数据区。
- 多窗口、文件永久删除、自动保存、单击预览标签、编辑器 LSP 接入、快捷键自定义与 macOS Dock“打开最近使用”集成：用户在[项目打开、切换与基础编辑工作台应提供怎样的完整体验？](issues/22-project-workbench.md#answer) 确认初版不含；多窗口与 LSP 接入列为后续选项。
- 本机 macOS VM 隔离路线与 Network Extension 网络过滤器：用户在[macOS 初版采用哪条执行隔离路线及支持矩阵？](issues/25-isolation-route.md#answer) 确认初版采用原生 Seatbelt 执行边界；VM 保留为后备路线、Network Extension 为后续可选增强，均不在初版实现。2026-11-01 修订注明：VM 共享目录同样暴露 hardlink 别名，不作为该问题的修复。
- 专用服务用户 uid 分离与 FSKit 中介卷：用户在同一票的 2026-11-01 修订中确认初版不采用；uid 分离原为 E′ 不可得时的后备；2026-11-01 第三次修订放弃 E′ 后仍不启用，与按 inode 强制一起留待将来另开规划。
- Intel Mac 支持与 x86_64／universal 构建：用户在[macOS 初版的进程部署、安装更新与平台适配契约如何确定？](issues/21-macos-deployment.md#answer) 确认初版只提供 arm64、不支持 Intel Mac；macOS 27 以外的系统版本不实测、不列入矩阵。
- durio 管理的执行卷／稀疏 APFS 镜像及其备份、损坏恢复与迁移语义：用户在[V2 执行卷镜像的备份、损坏恢复与迁移语义是什么？](issues/39-execution-volume-image-backup-and-recovery.md#answer) 中选择不建卷的方案，路线票 2026-11-01 第二次修订撤销执行卷不变量，本票关闭出范围；E′ 获批前外部植入的 hardlink 别名以检测与披露处理。
- Mac App Store 分发、远程遥测与崩溃上报、应用自动回滚、代用户安装工具链、「使用系统 codex」开发者选项：用户在同一票确认初版不含；外部分发经 Developer ID 与 Tauri updater。
- 对外分发：Developer ID 签名、公证、staple、DMG、Tauri updater、Tier B 发行验收与预检：用户于 2026-11-01 在 [初版范围与验收收口（对照原始需求）](issues/40-scope-and-acceptance-consolidation.md#answer) Q5 裁定初版只做 Tier A 自签名开发构建；相关事实保留在票 31／32 供将来另开规划。
- 受控出口与内网默认阻止（HTTP CONNECT／SOCKS5 代理、DNS fail-closed、私网段判定；ADR 0004 作废）：票 40 Q8，初版网络只拒本机与控制 socket。
- 别名检测、禁区分层与每 Run 隔离自检：票 40 Q9；边界外植入的 hardlink 别名为已知残余，与 E′／执行卷一起留待将来另开规划。
- 无障碍验收（WCAG 2.2 AA、axe-core、VoiceOver 流程清单）：票 40 Q1；键盘可操作性只作设计约定。
- 容量声明、负载剖面与回放 Provider、L1–L4 证据层、L3 真实 Provider 判定规则、参考机声明：票 40 Q2–Q3。
- Evals 的统计门槛与显著性结论（校准集、κ、bootstrap、最少用例／试次数）：票 40 Q6。
- LangGraph 作为单 Agent 的 Provider：票 40 Q11；LangGraph 只做 P3 多 Agent 编排层。
