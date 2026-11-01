# 解析级 TS／JS 引擎在中型真实项目上的资源占用能否满足质量票上限，并据此选型？

ID: 37
Type: prototype
Status: resolved
Assignee: none
Blocked by: none
Parent: 01
GitHub: none
GitHub last known: not-created
Sync: pending
Updated: 2026-11-01

地图：[durio macOS 初版：产品与架构规格决策地图](../map.md)。导入依据与状态含义见 [来源说明](../IMPORT.md)；同步动作见 [同步清单](../SYNC.md)。

前置：无。输入：[TS／JS 符号级与解析级引擎及参考项目的代码导航做法有哪些第一方事实？](27-ts-js-engine-research.md)（TS 7 移除 LanguageService／tsserver，TS ≤6 提供完整解析级能力；无第一方资源数字）；[各阶段的产品质量预算、支持矩阵与整体验收如何确定？](23-quality-and-acceptance.md)（票 17 维度数值）。

## Question

代码智能票把「已解析引用」定为唯一可称引用／调用图的证据等级，初版只对 TS／JS 提供解析级能力；研究票 27 确认 TS ≤6 的 LanguageService 可提供该能力而 TS 7 已移除，但没有任何第一方可复现的启动、内存与时延数据。质量票已给出上限：排除规则后 50,000 文件、500 MB；中型样本冷构建解析级 ≤ 5 分钟（后台）、构建内存峰值 ≤ 1 GB（计入活动内存预算）、单文件变更到索引更新 ≤ 2 s（P50）／5 s；每 Workspace 索引库 ≤ 2 GB。

本票用最小原型回答：以 TS ≤6 LanguageService（按项目 `tsconfig` 解析）为引擎，在一个 1k–5k 源文件的 pinned 开源 TS／React 项目上，冷建立解析级索引的时长、进程内存峰值、单文件变更后的增量时延与索引磁盘占用是否落在上述上限内；monorepo／project references／无类型 JS 三类「需逐项验证」条目在该引擎下的行为；以及 tree-sitter 符号级与 LanguageService 解析级的分工边界。结果作为引擎选型建议交用户裁定，并把实测数值交质量票的验收记录与支持矩阵。

**固定条件：** 参考机（MacBookPro18,1、macOS 27.2）；样本仓库与 commit 在本票开始时冻结并记录；独立于产品代码的脚本原型，放 `.scratch/durio-macos-v1/prototypes/37-parse-level-engine/`；不调用模型、不实现产品。写代码遵守 `ub-mode`。

**门控：** 任一上限超出且无可行降级（如按包分片、按需解析）即回代码智能票重议解析级分期；上限内则给出选型建议。准入由用户裁定。

相关上下文：

- [代码库智能的语言覆盖、索引一致性与检索质量如何验收？](17-codebase-intelligence.md)
- 研究报告：`docs/research/code-intelligence-engines-reference.md`（主工作树，未提交／未推送）

## Answer

2026-11-01，用户对原型结果的待裁定项①–⑩回复「都按推荐」。本文按推荐原文落笔；原型资产在 `prototypes/37-parse-level-engine/`（[报告](../prototypes/37-parse-level-engine/REPORT.md)、[日志](../prototypes/37-parse-level-engine/LOG.md)、逐次证据 `experiments/runs/`），样本与依赖只在本地。原型不是产品，数值是参考机上的原型实测，不是验收运行。

### 实测事实（主样本 ant-design @ `0d9dc4690e4a`，3,098 源文件＋node_modules，Program 6,544 文件）

| 维度 | 上限（票 23） | 实测 |
| --- | --- | --- |
| 解析级冷构建 | ≤ 5 分钟 | 16–17 s（Program 3.3 s＋逐文件抽取 12 s）；documenso 16 项目 51 s、tldraw 53 项目 62 s、ToolJet jsconfig 28 s |
| 构建内存峰值 | ≤ 1 GB | GC 后 heap 0.97 GB（Program）→ 1.75 GB（抽取后）；V8 堆上限 1,024／1,280／1,536 MB 均 OOM，2,048 MB 通过（RSS 2.17 GB）；`types: []`、hash 分片、按目录分片、按需查询都压不到 1 GB 以下；ToolJet 1.6 GB、documenso 最大项目 1.7 GB（2 GB 上限 OOM）；tldraw 无第三方依赖 0.5 GB |
| 索引磁盘 | ≤ 源码 × 2、≤ 2 GB | 全量引用库 28.6 MB＝已索引 TS／JS 源码 3.8×、仓库检出 0.37×；只存跨文件引用 22.7 MB |
| 单文件变更到索引更新 | ≤ 2 s／5 s | 被改文件自身：P50 0.2 s、最差 0.6 s；同步连带直接依赖者：3.0 s／6.0 s（枢纽文件 1,202 个依赖者；任何编辑后 checker 重热约 3–5 s，与依赖者数量无关） |
| 符号级（tree-sitter） | ≤ 60 s | 1.7 s、峰值 172 MB |

引用质量：1.12% 标识符无法解析（映射类型成员、索引签名、`as const`），调用 99.6% 解析，索引计数与 `findReferences` 一致；参照 `tsc --noEmit`（TS 6.0.3）3.8 GB RSS、TS 7.0.2 原生 5.1 GB。

### 裁定

1. **引擎选型**：初版解析级引擎为 TypeScript 6（`typescript@6.0.3` 或等价的 `@typescript/typescript6`）的 `createLanguageService`，由 durio 的 Node sidecar 独占一个引擎进程，宿主只送磁盘版本；项目自带 TS 为 7（tldraw 已是）或无 TS 时用内置 6.0.x，索引状态记录「实际引擎版本≠项目版本」。不采用 tsserver／typescript-language-server 包装层，不采用 TS 7（无 LanguageService，`tsgo --noEmit` 内存更高）。
2. **内存预算修订**：票 17「构建内存峰值 ≤ 1 GB」改为「解析级构建进程 ≤ 2.5 GB RSS（V8 堆上限 2 GB），符号级（文本＋tree-sitter）构建 ≤ 512 MB，两者都计入活动内存预算；解析级构建只在空闲且可用内存充足时启动，可暂停、可按 Workspace 禁用」，经 `docs/acceptance/budgets.md` 修订记录生效（仍在验收运行开始前）。备选「维持 1 GB、解析级推迟」未采纳。
3. **磁盘口径**：「索引磁盘 ≤ 源码体积 × 2」的「源码体积」＝Workspace 检出中被纳入索引的全部文件的字节数（含非代码文件），保留「每 Workspace ≤ 2 GB」；解析级索引存全量引用（定义、跨文件与文件内引用、调用、import），不裁剪为只存跨文件引用。
4. **新鲜度口径与跨文件后果**：「单文件变更到索引更新 ≤ 2 s／5 s」定义为被改文件自身重抽取完成；跨文件后果按票 17 新鲜度机制：symbol 以稳定键（文件＋限定名）标识，直接依赖者的跨文件引用在变更后标「过期」，由后台去抖批量重抽取（checker 重热不计入指标）；内容哈希相同只改 mtime 不触发重建。
5. **monorepo**：支持矩阵条目改为准入：Workspace 内每个 `tsconfig.json`／`jsconfig.json`（排除规则外）是一个解析级项目，按项目顺序建 Program、文件去重、逐项目释放；内外部按真实路径判定（经 node_modules 符号链接到 Workspace 内的仍是内部，不信 `isExternalLibraryImport`）；索引状态显示项目数与各项目文件数；内存峰值按最大单项目计。依据 documenso：16 项目、6,702 条跨包 import 全部落到源码。
6. **project references**：改为准入（附条件）：递归加载被引用项目并启用 source-of-project-reference 重定向，依赖图取 Program 重定向后的源文件（`program.getSourceFile`，不用 `getResolvedModule` 报的输出路径）；构建产物（`.tsbuild/`、`dist/`）不存在时也须能解析（tldraw 实测 2,134 条跨包 import 全部落到 `packages/*/src`，0 条落 `.tsbuild`）。每个 app／template 重复拉入公共包闭包是时间问题（53 项目 Program 共 21 s），不是内存问题。
7. **无类型 JS**：改为准入（带降级说明）：jsconfig／`allowJs` 项目正常建解析级索引；.js／.jsx 文件 7–13% 标识符与 .js 文件约 30% 调用因无类型对象记「未知」，不记「无引用」；索引状态按文件类型显示未解析比例；内存与 TS 项目同量级；jsconfig 与 tsconfig 并存时都建项目、文件去重。
8. **中型样本候选**：ant-design @ `0d9dc4690e4ace97d9402fca684d40eb98357e68`（npm、单项目、React）与 documenso @ `503cd1aa1c7507ef8cadf476a7998bec7673f6d2`（npm 11 workspaces monorepo）登记为质量票「中＝指定真实项目」的候选，P2 验收准备时最终冻结；本票数值写入 `docs/acceptance/runs/` 作「原型实测，非验收运行」。
9. **符号级**：P2 符号级用 tree-sitter（wasm 或 Rust crate，版本固定 tree-sitter-typescript 0.23.2／tree-sitter-javascript 0.25.0）；「解析失败」＝未产出树，`ERROR`／`MISSING` 只标「部分解析」（JSX 文本裸 `&` 即为 0.23.2 误报）；import／export 语句用自写 query；文件级依赖图的路径解析（`paths`、`exports`、references 重定向、环境模块）由 LanguageService 的模块解析提供（Program 创建 3.3 s，内存≈1 GB 堆）；若 P2 不能承担该内存，P2 依赖图退回「相对路径＋`paths` 自写规则」并标明覆盖。
10. **待验证（不阻塞本票）**：tldraw 有第三方依赖时的完整数据（本会话工具权限拒绝 pnpm 安装；按原型 README 的命令重新克隆 tldraw @ `9e700c63f66c` 并 `pnpm install --ignore-scripts` 后重跑即可）、TS 7 LSP／API 常驻内存、压力样本与 > 1 MB 文件、FSEvents 到版本 bump 的链路；记入支持矩阵「待验证」与质量票验收清单。

### 门控结论

时间全部在上限内；内存超出且本票试过的降级（`types: []`、hash 分片、按目录分片、按需查询）均无效，用户选择修订预算（裁定 2）而非回代码智能票重议分期；磁盘与新鲜度按裁定 3、4 明确口径后在上限内。解析级分期维持票 17 的 P3，引擎按裁定 1 选定。

### 下游责任

- 质量票 [各阶段的产品质量预算、支持矩阵与整体验收如何确定？](23-quality-and-acceptance.md)：`docs/acceptance/budgets.md` 票 17 行与修订记录（裁定 2、3、4），`support-matrix.md` ⑥ 语言（裁定 5、6、7），`runs/` 原型实测记录（裁定 8）。
- 代码智能票 [代码库智能的语言覆盖、索引一致性与检索质量如何验收？](17-codebase-intelligence.md)：引擎与稳定 symbol 键、过期传播、解析级项目作为索引单位（裁定 1、4、5）；实现时按本票报告 §7、§8 的事实设计。
- 研究票 [TS／JS 符号级与解析级引擎及参考项目的代码导航做法有哪些第一方事实？](27-ts-js-engine-research.md)：其「待核实」中的资源数字、tree-sitter 0.23.2 兼容性（JSX `&`）由本票给出；TS 7 LSP 细节仍未核实。
- 部署票 [macOS 初版的进程部署、安装更新与平台适配契约如何确定？](21-macos-deployment.md)：引擎进程为随包 Node 的 sidecar、`--max-old-space-size=2048`，归入进程树内存口径。
- ADR：`docs/adr/0005-parse-level-engine-typescript6-language-service.md`；术语「解析级项目」「稳定符号键」入 `GLOSSARY.md`。

本次未实现产品、未调用模型、未提交／未推送、未写 GitHub。

## Comments

- 2026-11-01：由质量票 23 结案时从地图雾区「解析级引擎的资源原型」毕业创建；`GitHub: none`，远端创建待同步。
- 2026-11-01：本地会话认领本票（prototype，HITL）：Assignee nineofour。计划：冻结样本仓库与 commit，在 `prototypes/37-parse-level-engine/` 以 TypeScript 6.0.3 LanguageService 建解析级索引原型并实测四项数值与三类逐项验证条目；跑完后把待裁定项列为编号推荐交用户，决议未形成前不改地图。
- 2026-11-01：原型跑完（资产 `prototypes/37-parse-level-engine/`，报告 `REPORT.md`，日志 `LOG.md`，逐次证据 `experiments/runs/`）。主样本 ant-design @ `0d9dc4690e4a`（3,098 源文件＋node_modules）：解析级冷构建 16–17 s（上限 5 分钟）；GC 后 heap 1.75 GB、1 GB／1.25 GB／1.5 GB 堆上限均 OOM、2 GB 通过（RSS 2.17 GB，上限 1 GB，**超出**）；索引 28.6 MB＝已索引源码 3.8×（上限 2×，但只占仓库检出 0.37×、2 GB 绝对上限的 1.4%）；单文件变更文件级 P50 0.2 s／最差 0.6 s（上限 2 s／5 s），同步连带直接依赖者 3.0 s／6.0 s。`types: []`、hash 分片、按目录分片、按需查询都压不进 1 GB（Program 本身≈1 GB 堆）。documenso（npm workspaces）与 ToolJet（jsconfig 无类型 JS）heap 同为 1.6–1.7 GB；tldraw（references，未装依赖）0.5 GB。tree-sitter 符号级 1.7 s／172 MB。tsc 6 完整检查 3.8 GB RSS、TS 7 原生 5.1 GB。**待用户裁定（报告 §12，每项附推荐）**：① 引擎＝TS 6 LanguageService 独占引擎进程；② 内存预算改为解析级构建进程 ≤ 2.5 GB RSS（堆 2 GB）、符号级 ≤ 512 MB，经 `budgets.md` 修订记录；③ 磁盘口径「源码体积」＝纳入索引的全部文件字节数，解析级存全量引用；④ 新鲜度指标＝被改文件自身重抽取，跨文件后果走稳定 symbol 键＋依赖者标过期＋后台去抖重抽取；⑤ monorepo 准入（每个 tsconfig 一个项目、串行、去重、逐项目释放、按真实路径判内外）；⑥ project references 准入（附条件：重定向到源文件，无需先构建）；⑦ 无类型 JS 准入（带降级说明：.js／.jsx 7–13% 标识符、.js 约 30% 调用记未知）；⑧ ant-design／documenso 登记为中型样本候选；⑨ P2 符号级用 tree-sitter、`ERROR` 只标部分解析、依赖图路径解析由 LanguageService 提供（内存≈1 GB）；⑩ tldraw 有依赖数据、TS 7 LSP 内存、压力样本等记待验证不阻塞关闭。决议未形成前不改地图。
- 2026-11-01：**resolution**：用户对①–⑩「都按推荐」；Answer 已写入，票本地 resolved／Assignee none。地图追加索引；票 17／23／27／21 追加评论；`docs/acceptance/` 按裁定 2–8 修订（budgets 修订记录、support-matrix ⑥、runs 原型记录）；ADR 0005 与术语两条。远端待发布 Answer 为 resolution comment 并关闭。未提交／未推送、未写 GitHub。
- 2026-11-01：用户确认 tldraw 有依赖数据非必须、样本克隆与 node_modules 无用并指示删除：已删 `prototypes/37-parse-level-engine/samples/`（7.2 GB）与 `vendor/ts7/node_modules`，证据 `experiments/runs/`（1.0 GB）与原型自身依赖保留；重建命令在原型 README。
- 2026-11-01：**模块出范围。**用户于 2026-11-01 在票 38 讨论中回顾原始需求后裁定：整个 Codebase Intelligence 模块（原始需求第 8 项）不进入 macOS 初版，初版 Core 由 14 个降为 13 个（见[票 02 范围修订](02-scope-and-stages.md#answer) 与[票 38](38-embedding-service-selection.md#answer)）。本票保持 resolved，决议归档，不再是初版契约或验收依据；研究／原型资产保留为资料。远端：发布结论后追加出范围评论。
- 2026-11-01：ADR 0005 status 改为 superseded（无后继 ADR，决策随模块出范围失效），`docs/acceptance/runs/2026-11-01-prototype-37-parse-level-engine.md` 加历史资料说明。

- 2026-11-01：资产清理（用户确认，模块已出范围）：删除 `experiments/runs/*/index*.sqlite` 等索引库文件（约 1.0 GB）与 `node_modules`（78 MB）；各 run 的 `result.json`、`events.jsonl`、日志与 REPORT 保留，验收记录引用的数值仍可核对。重建命令见原型 README。
