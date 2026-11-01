# TS／JS 符号级与解析级引擎及参考项目的代码导航做法有哪些第一方事实？

ID: 27
Type: research
Status: resolved
Assignee: none
Blocked by: 17
Parent: 01
GitHub: none
GitHub last known: none
Sync: pending
Updated: 2026-10-31

地图：[durio macOS 初版：产品与架构规格决策地图](../map.md)。本票由 [代码库智能的语言覆盖、索引一致性与检索质量如何验收？](17-codebase-intelligence.md#answer) 的证据等级、分期与语言矩阵决议新建；同步动作见 [同步清单](../SYNC.md)。

前置：[代码库智能的语言覆盖、索引一致性与检索质量如何验收？](17-codebase-intelligence.md)（已解决）。相关：[Tauri 2 的 macOS 宿主、权限隔离与分发有哪些真实约束？](06-desktop-host.md#answer)、[可切换 Agent Provider、统一 Gateway 与事件协议如何划界？](07-agent-gateway.md#answer)、[仓库级研究规范](../../../docs/agents/research.md)。

## Question

代码库智能决议已确定：检索证据分文本命中、语法符号、已解析引用、语义相似四级；P2 交付文本检索、符号索引（定义／大纲／导入）与文件级依赖图，P3 交付已解析引用、调用图、影响分析与循环依赖；初版符号级与解析级只覆盖 TypeScript／JavaScript（含 TSX／JSX），解析级按 tsconfig／jsconfig 由 TypeScript 工具链完成；索引只认磁盘版本并按内容核对新鲜度；索引在宿主后台进行、可暂停、不阻塞。

请以第一方资料（官方文档、固定版本源码、发布说明）为准，记录以下事实，不选型：

1. **符号级候选**：tree-sitter 的 TS／TSX／JS／JSX 语法支持、增量解析与错误恢复行为（决定“解析失败”状态的粒度）、Rust crate 与 Node／wasm 绑定的分发差异、在 Tauri 2 宿主中的可行放置位置（Rust 侧或 Node 侧）。
2. **解析级候选**：TypeScript 编译器 API 语言服务、tsserver 协议、typescript-language-server（LSP）各自提供的 find references／call hierarchy／definition 能力；对 tsconfig、project references、monorepo、allowJs／checkJs 无类型 JS 的行为；使用项目自带 TypeScript 版本还是内置版本的约束；内存与启动特征、增量与 watch 机制的公开说明。
3. **新鲜度核对**：按内容哈希或版本标识核对索引新鲜度的可行方式与成本；文件监听在 macOS 上的已知限制。
4. **参考项目**：按仓库研究规范记录 Claude Code、Codex CLI、OpenCode 的代码导航与检索做法（是否维护持久索引、是否接入 LSP、提供给模型的搜索工具形态），固定版本、来源与日期；可顺带记录 Cursor 代码库索引公开文档中的外发与增量机制，作为语义级参考。
5. 候选的已知事实、对 durio 的建议、待验证差异分别记录；每条标注来源、版本、查阅日期与适用限制。

报告放入仓库研究目录（沿用 `docs/research/` 现有约定），本票记录 context pointer 与未提交／未推送状态。不运行原型、不安装依赖到项目、不替代 HITL 决策；是否需要资源原型由后续决定。

## Answer

研究日期：2026-10-31。报告：[代码智能引擎参考](../../../docs/research/code-intelligence-engines-reference.md)。以下为事实层面的核心结论，来源、版本与限制见报告。

1. **tree-sitter 符号级：** TS 与 TSX 是 `tree-sitter-typescript` v0.23.2（2024-11，ABI 14）中的两个语法，JS／JSX 在 `tree-sitter-javascript` v0.25.0（ABI 15）；核心 v0.27.1 可加载 ABI 13–15。语法 crate 只依赖 `tree-sitter-language 0.1`，版本与核心不同步。
2. **错误恢复粒度：** 有语法错误时仍返回整棵树，错误以 `ERROR` 节点和零宽 `MISSING` 节点局部表示（`has_error`／`is_missing` 可查）；parse 只在未设语言或被 progress callback 取消时返回空。增量解析要求先提交与改动精确一致的 `InputEdit`，只读磁盘的索引需自行求差。
3. **符号提取现状：** 官方 tags 查询覆盖定义与少量引用，TS 依赖 JS 的 tags.scm；两者都没有 import／export 捕获，P2 的导入与文件级依赖需要自写查询。
4. **tree-sitter 分发：** Rust crate 在构建期编译 C 语法，可内嵌 Rust 宿主；Node 原生 addon `tree-sitter` 停在 0.25.1；`web-tree-sitter` 0.27.1 按语言加载 `.wasm`，官方说明在 Node 中明显慢于原生绑定，部分旧 `.wasm` 新版无法加载。Rust 侧与 Node sidecar 侧在事实上都可放置。
5. **TypeScript 版本格局：** npm `typescript` latest 已是 7.0.2（Go 原生）。该包无 `main`、无 `tsserver`，不提供 `ts.createLanguageService`；编辑器能力走 `tsc --lsp --stdio`，另有 `unstable/*` API（含按文件引用查询）。官方称新 API 预计 7.1 提供，旧 API 由 `@typescript/typescript6` 并行提供；7.0 删去部分 JS 特性（如构造函数式 expando）。
6. **TS ≤6 解析级能力：** LanguageService 与 tsserver 提供定义、引用、实现、文件引用、导航树与工作区符号、调用层级；LanguageService 由宿主提供文件版本与快照，无后台处理。`preProcessFile`／`resolveModuleName` 可做文件级 import 解析。tsserver 项目分为 configured（tsconfig／jsconfig）、external、inferred；project references 默认加载被引用项目以给出完整引用，`disableReferencedProjectLoad`／`disableSolutionSearching` 会缩小范围；`checkJs` 需 `allowJs`。
7. **typescript-language-server v6.0.2：** 它是 tsserver 上的薄 LSP 层，按“用户路径 → 工作区 TS → fallback → 自带 TS ^6.0.3”选版本，工作区 TS 无 `tsserver.js`（如 TS 7）时跳过；它要求 Node ≥22.22.2，默认把日志写到工作区 `.log`。
8. **内容核对与监听限制：** FSEvents 默认是目录级粒度，会合并事件，也可能丢弃（`MustScanSubDirs`、Kernel／UserDropped 时要求重扫）；重命名不成对；官方要求先监听再扫描。notify 把这类情况转为 `Rescan` 标志；@parcel/watcher 合并大批变化，把重命名报为 delete＋create，并提供离线快照。Git 的 racy-git 说明 stat 快路径有竞态，需要内容比较兜底。
9. **Claude Code：** 文档未提及持久代码索引。macOS 默认不提供 Glob／Grep 工具，改由 Bash 运行内嵌 `bfs`／`ugrep`。`LSP` 工具（定义、引用、类型、符号、实现、调用层级、编辑后诊断）须先装 code intelligence 插件、并由用户自装语言服务器才会激活；TS 插件使用 `typescript-language-server`。
10. **Codex CLI rust-v0.166.0：** 没有专用检索工具，模型通过 shell 检索，系统提示要求优先用 `rg`／`rg --files`；另有基于 `ignore`＋`nucleo` 的模糊文件名搜索。文件名树中未见 LSP 或代码索引实现。
11. **OpenCode：** v2（v2.2.5）官方迁移文档写明保留 `lsp` 配置但不运行语言服务器、不提供 LSP 工具或诊断，检索工具为 ripgrep 实现的 grep／glob／read。v1 的 LSP 默认关闭，TS 服务器依赖项目的 `typescript/lib/tsserver.js`；实验性 `lsp` 工具提供定义、引用、实现、符号与调用层级。
12. **Cursor（语义级参考）：** 现行文档称 Instant Grep 在本机建索引、不上传路径或代码；2026-01 的工程博客说明语义索引用 Merkle 树做差异同步，按语法块生成 embedding 并按块内容缓存，复用他人索引时以 Merkle 树作内容证明过滤结果。

### 研究资产与状态

- 报告：`docs/research/code-intelligence-engines-reference.md`。
- Context pointer：工作树 `/Users/nineofour/Durio-desktop`，branch `main`，**未提交／未推送**；下载的源码与页面在会话临时目录，不是仓库资产。
- Grok CLI：调用一次，输出模型为 `grok-4.7-build`，`xhigh` 是否生效无法从输出确认；其结论已对照原文，只采纳核对过的部分。
- 待核实：tree-sitter-typescript 对新 TS 语法的覆盖和与核心 0.27 的实际兼容性；TS 7 LSP 对 jsconfig／allowJs／checkJs／project references 编辑器选项的支持，以及 7.1 API；各候选的启动、内存、延迟（无第一方可复现数据）；Claude Code 是否有持久索引；Codex／OpenCode v2“无 LSP、无索引”目前只依据文件名树；Cursor 路径混淆机制；Apple 现行 FSEvents 文档。

本票只完成资料研究：不选型、未运行原型，不表示产品已实现或通过验收。

## Comments

- 2026-10-31：由代码库智能票决议新建（本地编号 27，`GitHub: none`）；同会话启动后台研究子代理（调用 `research` 技能），票据按启动即认领处理。
- 2026-10-31：后台研究子代理完成资料研究，报告见 docs/research/code-intelligence-engines-reference.md（未提交／未推送）；未能从第一方资料核对各候选的资源数字、TS 7 LSP 的 JS／project references 支持细节、Codex 与 OpenCode v2 源码全文（仅查文件名树）及 Cursor 路径混淆机制。
- 2026-11-01：原型票 37 用 TS 6.0.3 LanguageService 与 web-tree-sitter 0.27.1＋TS 语法 0.23.2 实测了本票「待核实」里的资源数字（ant-design：解析级 16 s／堆 1.75 GB，符号级 1.7 s／172 MB）与 0.23.2 对 JSX 文本裸 `&` 的误报；TS 7 LSP 的 JS／references 支持与 7.1 API 仍未核实。见票 37 Answer 与原型报告。
- 2026-11-01：**模块出范围。**用户于 2026-11-01 在票 38 讨论中回顾原始需求后裁定：整个 Codebase Intelligence 模块（原始需求第 8 项）不进入 macOS 初版，初版 Core 由 14 个降为 13 个（见[票 02 范围修订](02-scope-and-stages.md#answer) 与[票 38](38-embedding-service-selection.md#answer)）。本票保持 resolved，决议归档，不再是初版契约或验收依据；研究／原型资产保留为资料。远端：发布结论后追加出范围评论。
