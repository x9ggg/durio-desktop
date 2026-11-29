# 代码智能引擎参考：TS／JS 符号级与解析级候选、新鲜度与参考项目的第一方事实

调查日期：2026-10-31（UTC 10:50–11:40；Asia/Shanghai 当日）。供 [TS／JS 符号级与解析级引擎及参考项目的代码导航做法有哪些第一方事实？](../../.scratch/durio-macos-v1/issues/27-ts-js-engine-research.md) 使用，承接 [代码库智能决议](../../.scratch/durio-macos-v1/issues/17-codebase-intelligence.md#answer)。本文只记录事实、推论和待验证项，**不选型**、不构成支持矩阵或验收结论；未运行任何原型或基准。

存放说明：写在主工作树 `/Users/nineofour/Durio-desktop`（branch `main`）的 `docs/research/`，**未提交、未推送**。克隆的源码与抓取的页面放在会话临时目录 `/private/tmp/claude-501/-Users-nineofour-Durio-desktop/213a8dbc-8b00-4e11-ab15-88e6763fd6dc/scratchpad/`（`src/`、`web/`），不是仓库资产，会随会话清理。

## 基线与证据等级

| 对象                              | 本次固定基线                                                                                                                                                                                   | 获取方式与限制                                                                                                                                           |
| --------------------------------- | ---------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | -------------------------------------------------------------------------------------------------------------------------------------------------------- |
| tree-sitter 核心                  | tag `v0.27.1`，commit `10eb5ac119eec9cb4267a8e035066473983f5f3a`（2026-10-08）；crates.io `tree-sitter` 0.27.1、npm `web-tree-sitter` 0.27.1                                                   | blobless 稀疏克隆 `docs/`、`lib/include`、`lib/binding_rust`、`lib/binding_web`                                                                          |
| tree-sitter-typescript            | tag `v0.23.2`，commit `f975a621f4e7f532fe322e13c4f79495e0a7b2e7`（2024-11-10）；npm 最新同为 0.23.2                                                                                            | 读 `Cargo.toml`、`package.json`、`tree-sitter.json`、`queries/`、`typescript/src/parser.c` 头部                                                          |
| tree-sitter-javascript            | tag `v0.25.0`，commit `44c892e0be055ac465d5eeddae6d3e194424e7de`（2025-09-01）；crates.io／npm 最新 0.25.0                                                                                     | 同上                                                                                                                                                     |
| TypeScript 6（JS 实现，“Strada”） | tag `v6.0.3`，commit `050880ce59e30b356b686bd3144efe24f875ebc8`（npm 发布 2026-04-16）                                                                                                         | 读 `src/services/types.ts`、`src/server/protocol.ts`、`src/services/{services,preProcess}.ts`                                                            |
| TypeScript 7（Go 原生，“Corsa”）  | npm `typescript@7.0.2`（`latest`，2026-07-08），`gitHead` = microsoft/typescript-go tag `typescript/v7.0.2` commit `2bd066d87f5bafd315be9f40889d0a60b9e58e0b`；另有 `7.1.0-beta`（2026-10-20） | 稀疏克隆 `cmd/tsgo`、`internal/{lsp,ls,api,project,fswatch}`、`CHANGES.md`、README；npm registry 元数据；官方博客                                        |
| TypeScript wiki／tsconfig 参考    | wiki commit `66ff1e4cb40a8749dfaf07d6b22dc0c0da3771dd`（2026-10-06）；TypeScript-Website 分支 v2 commit `205122bb73dcbf6f3b373de5bdb0d9fa5434d015`                                             | 读 Using-the-Language-Service-API、Standalone-Server-(tsserver)、Performance；tsconfig 选项页                                                            |
| typescript-language-server        | tag `v6.0.2`，commit `7b28f104e741feba092045550738e8549e4ccb11`（2026-10-09）                                                                                                                  | 读 README、CHANGELOG、`docs/configuration.md`、`src/lsp-server.ts`、`src/tsServer/versionProvider.ts`                                                    |
| notify（Rust）                    | tag `notify-8.2.1`，commit `7f6995de25f07bf28ab513c64375d94b4ccd08a1`；notify-debouncer-full 0.7.0                                                                                             | 读 `notify/src/{lib,fsevent}.rs`、`notify-types/src/event.rs`、debouncer-full 文档注释                                                                   |
| chokidar                          | tag `6.0.0`，commit `4130839be8ca2dd05692837cde3145276f58f8bf`（2026-10-19）                                                                                                                   | README                                                                                                                                                   |
| @parcel/watcher                   | tag `v2.6.0`，commit `01c4add59ea39d45adda980bc952b524f87e2466`（2026-07-19）                                                                                                                  | README                                                                                                                                                   |
| Apple FSEvents                    | File System Events Programming Guide（archive，页面标注 Updated 2012-12-13）；本机 `MacOSX27.2.sdk` 的 `FSEvents.h`                                                                            | 归档文档较旧；头文件是本机 SDK 内容                                                                                                                      |
| Git                               | `v2.56.0` 的 `Documentation/technical/racy-git.adoc`                                                                                                                                           | 仅作内容核对做法参考                                                                                                                                     |
| Tauri                             | tauri-docs 分支 v2 commit `ec113a503f1c195e3ccfda705f3f5cfe608093bd`：`develop/sidecar.mdx`、`learn/sidecar-nodejs.mdx`                                                                        | 宿主细节另见 [06 桌面宿主票](../../.scratch/durio-macos-v1/issues/06-desktop-host.md#answer)                                                             |
| Claude Code                       | `code.claude.com/docs/en/*.md` 滚动版本，抓取 2026-10-31 10:55 UTC                                                                                                                             | tools-reference、plugins/code-intelligence、plugins-reference、how-claude-code-works、costs                                                              |
| Codex CLI                         | `rust-v0.166.0`，commit `6ff1e1ca3b30fc8b914720681fcf5fe62e95f856`                                                                                                                             | 版本基线 **复用** [Provider 能力研究](provider-capabilities.md)；本次另读 `codex-rs/core/src/tools/handlers/`、`file-search/`、prompt 文件与全量文件名树 |
| OpenCode                          | `v2.2.5`，commit `9bbb8ce18c80f099e0e448775f59d965ead40a21`（2026-10-30）；对照 `v1.19.5`，commit `810c0eba1a7348036f8bdf61e6632d0c36c6876c`                                                   | 稀疏读工具与配置源码、仓库内文档；官网 `opencode.ai/docs/*`（v1）与 `opencode.ai/v2/docs/*`                                                              |
| Cursor（语义级参考）              | 文档 `cursor.com/docs/agent/tools/search.md`（`/docs/context/codebase-indexing` 现跳转至此）；工程博客 `cursor.com/blog/secure-codebase-indexing`（datePublished 2026-01-27）                  | 抓取 2026-10-31                                                                                                                                          |

证据标记：**事实**＝本次读到的第一方正文或固定版本源码；**源**＝固定 commit 的实现观察（可能随版本变化，非稳定契约）；**复用**＝引用既有固定版本研究；**推论**＝由列明事实推出；**待核实**＝未读到原文或仅为 Grok／二手材料，不能当事实。

**Grok CLI 使用记录：** 调用一次 `grok --model grok-4.7 --reasoning-effort xhigh --output-format json -p …`（grok 1.0.70），核对三个疑点（TS 7 是否保留 `createLanguageService`／tsserver、OpenCode v2 是否保留 LSP、Cursor 文档是否仍写 Merkle 树）。输出 `modelUsage` 键为 `grok-4.7-build`；输出不回显推理强度，**`xhigh` 是否实际生效无法确认**。Grok 指出的 `opencode.ai/v2/docs/migrate-v1/` 与 Cursor 博客已由本文直接抓取原文核对，以下事实只以原文为据；Grok 提到的 unpkg 文件列表、opencode issue 状态未核对，不写入事实。

## 一、符号级候选：tree-sitter

### 已知事实

1. **语法仓库与版本。** TypeScript 与 TSX 是 `tree-sitter-typescript` 里的两个独立语法（`typescript`、`tsx`，`tree-sitter.json` 分别声明 `file-types: ts` 与 `tsx`）；JavaScript（含 JSX，仓库带 `queries/highlights-jsx.scm`）在 `tree-sitter-javascript`。TS 语法的 highlights／locals／tags 查询声明为“本仓库查询＋`node_modules/tree-sitter-javascript/queries/*`”叠加。[ts-ts-json]
2. **版本不同步。** tree-sitter-typescript 最新 tag 仍为 v0.23.2（2024-11-10），生成的 `parser.c` 为 `LANGUAGE_VERSION 14`；tree-sitter-javascript v0.25.0 为 ABI 15；核心 v0.27.1 定义 `TREE_SITTER_LANGUAGE_VERSION 15`、`MIN_COMPATIBLE 13`，ABI 文档表列出 `>=0.25` 可加载 13–15。两个语法 crate 都只依赖 `tree-sitter-language = "0.1"`，不绑定核心版本。[ts-api-h]、[ts-abi]、[ts-ts-cargo]、[ts-js-cargo]
3. **错误恢复粒度。** 解析遇到无法识别的文本时在树中生成 `ERROR` 节点；能通过插入缺失 token 恢复时生成零宽 `MISSING` 节点（作为终结符属性，不被 `(ERROR)` 查询捕获，需另查 `(MISSING)`）。API 提供 `ts_node_has_error`（节点本身或其子树含语法错误）、`ts_node_is_missing`、`ts_node_is_error`。项目自述“在存在语法错误时也足够稳健，能给出有用结果”。[ts-query-syntax]、[ts-api-h]、[ts-index]
4. **何时“解析失败”。** `ts_parser_parse` 只在两种情况返回 NULL：未设置语言、或 progress callback 返回 true 取消解析。有语法错误时仍返回整棵树。[ts-api-h]
5. **增量解析的前提。** 复用旧树须先用 `ts_tree_edit`（Rust `Tree::edit`）提交与源码改动**精确一致**的 `InputEdit`（字节与行列的起点、旧终点、新终点），再把旧树传给 parse；`ts_tree_get_changed_ranges` 可比较新旧树。[ts-api-h]、[ts-adv-parsing]、[ts-rust-readme]
6. **符号提取的现成约定。** 代码导航以 tags 查询表达：`@definition.<kind>`／`@reference.<kind>` 加 `@name`，可选 `@doc`；GitHub 的“基于搜索的代码导航”是示例应用。TS 仓库 `queries/tags.scm` 只有函数签名、方法签名、抽象类、module、interface、类型注解引用、`new` 引用等少量规则，其余依赖 JS 的 tags.scm（类、函数、方法、箭头函数赋值、`call_expression` 引用等）。两个仓库的 tags.scm **都没有 import／export 捕获**。[ts-codenav]、[ts-ts-tags]、[ts-js-tags]
7. **Rust 与 Node／wasm 分发差异。**
   - Rust crate `tree-sitter`：C 运行时随 crate 编译；语法 crate 用 `cc` 在构建期编译 `parser.c`／`scanner.c`。可选 `wasm` feature 依赖 `wasmtime-c-api-impl` 48.0.1 以加载 wasm 语法。[ts-lib-cargo]、[ts-ts-cargo]
   - npm `tree-sitter`（Node 原生 addon）最新 0.25.1（2026-07-28），落后核心；语法 npm 包用 `node-gyp-build`＋`prebuildify` 预编译，`peerDependencies: tree-sitter ^0.21.0`（TS 语法）。[npm-meta]、[ts-ts-pkg]
   - `web-tree-sitter`（wasm）0.27.1：每个语言是单独 `.wasm`，可从 npm 包、GitHub release 获取或用 `tree-sitter build --wasm` 生成（0.26.1 起自动下载 wasi-sdk）；README 警告部分预编译 `.wasm` 使用旧动态链接格式，新版无法加载；并明言“在 Node.js 中执行 `.wasm` 明显慢于 Node 原生绑定”。[ts-web-readme]

### 对 durio 的建议（推论）

- “解析失败”宜分两层：**解析未产出树**（未设语言、超时／取消）才是文件级“解析失败”；**树含 ERROR／MISSING** 应作为“部分解析”记录错误范围，符号提取可继续但需标记受影响区间，以免把整文件降级为纯文本。最终粒度留给质量／验收讨论。
- 索引只读磁盘且按内容核对，一般拿不到编辑器式精确 `InputEdit`；要用增量解析需自行由新旧内容求差。初版按“内容变化即整文件重解析”更符合事实约束，是否值得做增量由资源原型决定。
- P2 的“导入”和文件级依赖图需要自写 import／export 查询，tags.scm 不覆盖；TS 语法发布节奏慢于核心，需单独固定版本并验证 ABI。
- 放置：Rust 宿主内嵌（与“Rust 负责桌面系统事实”一致，免 Node 运行时）和 Node sidecar（原生 addon 或 wasm）在事实上都可行；Node 侧原生 addon 版本滞后、wasm 在 Node 中较慢。

### 待验证差异

- tree-sitter-typescript 0.23.2（ABI 14）与核心 0.27.x 的实际兼容性、对 TS 5.x／6.x／7.x 新语法（如 `satisfies`、`using`、`accessor`、`import defer` 等）的覆盖，本次未逐条核对 grammar.js 或测试语料。
- 大文件解析时间、内存、错误恢复对符号提取准确率的影响，须原型测量。

## 二、解析级候选：TypeScript 工具链

### 2.1 版本格局（对全部解析级候选都成立）

1. **npm `typescript` 的 `latest` 已是 7.0.2（Go 原生）。** 7.0.2 的 `package.json` 没有 `main`，`bin` 只有 `tsc`（无 `tsserver`），`exports["."]` 指向 `./lib/version.cjs`，另有 `./unstable/{sync,async,ast,fs,proto,…}`；依赖 20 个平台二进制包 `@typescript/typescript-<os>-<arch>`。6.0.3 仍是 `main: ./lib/typescript.js`、`bin: tsc, tsserver`。7.1.0-beta 把 `unstable/` 前缀去掉（`./sync`、`./async` 等），并新增 `./vscode`。[npm-meta]
2. **官方博客：** TS 7 编辑器支持基于 LSP，可多线程处理并发请求；7.0 不带新 API，“预计 7.1 带来新的（且不同的）API”；需要编程访问编译器的工具可并行使用 6.0，为此发布兼容包 `@typescript/typescript6`（提供 `tsc6`、再导出 6.0 API，建议用 npm alias `typescript@npm:@typescript/typescript6`）。7.0 采用 6.0 新默认值，对 6.0 中弃用的标志与构造直接报错。[ts7-blog]
3. **JS 支持有意收缩。** typescript-go `CHANGES.md`：JS 支持目标是“以 JS 语法暴露 TS 特性”，删去大部分 Closure 特性，**不再支持构造函数式 expando（constructor functions）**，JSDoc 若干语义改变（`@class`／`@constructor` 不再使函数成为构造器等），CommonJS 语法亦有变化。[tsgo-changes]
4. typescript-go README（同一 tag）功能表仍写“Language service (LSP) in progress”“API not ready”“Watch mode prototype”，与博客“全新重建的 --watch”表述不一致；README 可能未随发布更新。[tsgo-readme]、[ts7-blog]

### 2.2 TypeScript ≤6 语言服务 API（`ts.createLanguageService`）

- **事实：** `LanguageService` 提供 `getDefinitionAtPosition`／`getDefinitionAndBoundSpan`／`getTypeDefinitionAtPosition`／`getImplementationAtPosition`、`findReferences`／`getReferencesAtPosition`、`getFileReferences`（引用某文件的位置）、`getNavigationTree`（大纲）、`getNavigateToItems`（工作区符号）、`prepareCallHierarchy`／`provideCallHierarchyIncomingCalls`／`provideCallHierarchyOutgoingCalls`、`findRenameLocations`、`getEditsForFileRename`。[ts6-types]
- **事实：** 宿主驱动：`LanguageServiceHost` 由宿主提供 `getScriptFileNames`、`getScriptVersion`、`getScriptSnapshot`、可选 `getProjectVersion`、`getProjectReferences`；wiki 说明语言服务按需计算、“不期望有异步事件或后台处理”，线程由宿主管理，文件集合与监视由宿主负责；一个 LanguageService 对应一个项目，多项目可共享 `DocumentRegistry` 以共享 SourceFile 节省内存。[ts6-types]、[ts-wiki-ls]
- **事实：** 文件级依赖：`ts.preProcessFile(sourceText, readImportFiles, detectJavaScriptImports)` 只靠扫描器提取 import 与三斜线引用，不需完整解析；`ts.resolveModuleName(moduleName, containingFile, compilerOptions, host, cache?, redirectedReference?, mode?)` 按编译选项解析为文件。[ts-wiki-ls]、[ts6-preprocess]、[ts6-modres]
- **约束：** 只存在于 TS ≤6 的 JS 包（含 `@typescript/typescript6`）；TS 7.0 的 npm 包不导出它。[npm-meta]、[ts7-blog]

### 2.3 tsserver 协议（TS ≤6）

- **事实：** Node 可执行文件，以 JSON 协议暴露编译器与语言服务；命令表 `ts.server.protocol.CommandTypes` 含 `definition`、`definitionAndBoundSpan`、`implementation`、`references`、`fileReferences`、`navto`、`navtree`、`prepareCallHierarchy`、`provideCallHierarchyIncomingCalls`／`OutgoingCalls`、`projectInfo`、`reloadProjects`、`watchChange` 等。[ts-wiki-tsserver]、[ts6-protocol]
- **事实：项目系统。** Configured（`tsconfig.json` 或 `jsconfig.json` 定义根与选项）＞External（宿主提供文件表，目前仅 VS 使用）＞Inferred（文件所在目录及各级父目录都无 tsconfig／jsconfig 时创建，使用推断项目默认选项）；新 tsconfig 出现时文件会从 inferred 迁入 configured。[ts-wiki-tsserver]
- **事实：project references／monorepo。** `disableReferencedProjectLoad`：多项目时默认把所有可用项目载入内存以给出准确的 Find All References，开启后按打开文件动态加载；`disableSolutionSearching`：让项目不参与编辑器的查找引用／跳转定义；`disableSourceOfProjectReferenceRedirect`：退回 3.7 前以 `.d.ts` 为模块边界。wiki 建议 monorepo 每个包一个项目、镜像依赖图，经验上 5–20 个项目合适；语言服务内存不足时可配合前两个开关限制加载。[tsref-drpl]、[tsref-dss]、[tsref-dsoprr]、[ts-wiki-perf]
- **事实：无类型 JS。** `allowJs` 允许 TS 项目导入 `.js`；`checkJs` 需配合 `allowJs`，等同于在所有 JS 文件顶部加 `// @ts-check`。[tsref-allowjs]、[tsref-checkjs]
- **约束：** TS 7.0 不再提供 `tsserver` 可执行文件。[npm-meta]

### 2.4 typescript-language-server（LSP 包装 tsserver）

- **事实：** 定位为 tsserver 之上的“薄 LSP 接口”；README 自述 TS 7 自带 LSP，“有望取代本项目”。初始化能力声明 `definitionProvider`、`referencesProvider`、`implementationProvider`、`typeDefinitionProvider`、`documentSymbolProvider`、`workspaceSymbolProvider`、`renameProvider`；客户端支持且 TS ≥3.8 时声明 `callHierarchyProvider`。[tsls-readme]、[tsls-server]
- **事实：TS 版本选择顺序：** `tsserver.path` 用户设置 → 工作区 `node_modules` 中的 TypeScript → `tsserver.fallbackPath` → 自带版本（v6.0.2 依赖 `typescript ^6.0.3`）。工作区 TypeScript 没有 `tsserver.js` 时跳过并通知（6.0.0 加入“notify when typescript with no tsserver API found”）；初始化后发 `$/typescriptVersion`，`source` 为 `workspace`／`user-setting`／`bundled`。[tsls-server]、[tsls-changelog]、[tsls-readme]
- **事实：** v6.0.0 要求 Node.js ≥22.22.2；`maxTsServerMemory` 设定 V8 old space 上限（默认由 Node 动态决定）；`tsserver.useClientFileWatcher` 可改用客户端文件监视（需工作区 TS ≥5.4.4）；默认把 tsserver 日志写到工作区 `.log` 目录（可用 `logDirectory` 改）。[tsls-changelog]、[tsls-config]
- **推论：** 项目使用 TS 7 时，本包会落到自带的 TS 6，解析结果按 6.0 语义，与项目 `tsc` 可能不一致；默认日志目录写入工作区，与“索引不进入 Workspace 目录”的决议冲突，若采用须改配置。

### 2.5 TypeScript 7 原生 LSP 与新 API

- **源：** `tsc --lsp --stdio`（仅支持 stdio）；`tsc --api` 启动 API 服务器（stdio 或 `--pipe` Unix socket，`--async` 用 JSON-RPC，否则 MessagePack，`--callbacks` 可把 readFile 等文件系统操作回调给客户端）。[tsgo-main]、[tsgo-lsp-go]、[tsgo-api-go]
- **源：** LSP 服务器注册 definition、typeDefinition、sourceDefinition、implementation、references、documentSymbol、workspace/symbol、prepareCallHierarchy、callHierarchy incoming／outgoing 等处理器；`internal/ls` 含 `crossproject.go`、`findallreferences.go`、`callhierarchy.go`。客户端不支持 `workspace/didChangeWatchedFiles` 动态注册、且后端支持高效递归监视（Windows 或 FSEvents）时，服务器启用内置文件监视器。[tsgo-server]
- **源：** API 协议（`internal/api/proto.go`）提供 `updateSnapshot`、`parseConfigFile`、`getDefaultProjectForFile`、符号／类型查询，以及 `getReferencesToSymbolInFile`、`getReferencedSymbolsForNode`、`getSignatureUsages`；npm 7.0.2 以 `unstable/*` 子路径导出。[tsgo-proto]、[npm-meta]
- **事实：** 内置监视器 `internal/fswatch` 是 @parcel/watcher 的纯 Go 移植，macOS 默认 FSEvents、可选 kqueue。博客称 TS 7 一般 8–12 倍速、整体内存更少，并给出若干公司案例（第三方转述，非可复现数据）。[tsgo-fswatch]、[ts7-blog]

### 对 durio 的建议（推论）

- “项目自带 vs 内置 TS”现在是三选一的事实格局：项目 TS ≤6（有 JS API／tsserver）、项目 TS 7（只有 LSP 与 unstable API）、项目无 TS（只能用内置版本，属 inferred／jsconfig 语义）。解析级结果应记录实际所用 TS 版本与来源（与 tsls 的 `$/typescriptVersion` 同理），版本不一致时标明。
- 若需要按 durio 自己的调度（暂停、后台、只读磁盘）驱动，TS ≤6 的 LanguageService 由宿主掌控文件版本，最贴合“只认磁盘版本＋内容核对”；LSP 服务器（tsls、TS 7）自带项目加载与文件监视，durio 需把“只读磁盘、不送未保存缓冲”落实为不发 didChange、只发磁盘内容。
- 调用图与引用结果的“范围”应来自项目配置：project references 下默认会加载被引用项目，开启 `disableReferencedProjectLoad`／`disableSolutionSearching` 会缩小范围，结果需标明。

### 待验证差异

- TS 7 LSP 对 `jsconfig.json`、`allowJs`／`checkJs`、project references、`disableReferencedProjectLoad` 等编辑器选项的实际支持；`CHANGES.md` 删除的 JS 特性对无类型 JS 引用解析的影响。
- 7.1 API 稳定前，`unstable/*` 的 references 方法能否替代 `findReferences`／调用层级。
- tsserver／tsls／TS 7 LSP 在 durio 典型仓库上的启动时间、常驻内存、首次引用查询延迟，均无第一方可复现数字，须原型测量。
- 本次未读 TS 6 `watchPublic.ts` 中 watch API 细节、tsserver 自身文件监视策略。

## 三、新鲜度核对与文件监听

### 已知事实

1. **内容哈希的现成做法。** Git 索引记录 lstat 信息（mode、mtime、ctime、uid、gid、ino、size）用于快速判断，但存在“racy git”：同一秒内原地改写且大小不变时 stat 信息不变；Git 的应对是对 mtime 不早于索引文件时间戳的条目再比较内容。[git-racy]
2. **@parcel/watcher** 提供 `writeSnapshot`／`getEventsSince`，可查询程序未运行期间的变化；事件在大批改动（如 `git checkout`、`npm install`）时节流合并，最后一次性通知；每文件只报一条（先建后改只报 create，先建后删不报）；重命名报为旧名 delete＋新名 create。后端优先级：macOS FSEvents → Watchman（若安装）→ …，kqueue 可作 macOS 备选。[pwatcher]
3. **notify（Rust）8.2.1：** macOS 默认 FSEvents（feature `macos_kqueue` 改 kqueue）。已知问题：网络文件系统可能无事件（改用 PollWatcher）；FSEvents 安全模型使不属于当前用户的文件部分事件难以观察；不同编辑器保存方式（截断或新建替换）导致事件差异大；监听目录自身被删需监听父目录。FSEvents 带 `MustScanSubDirs`（及 user／kernel dropped）时 notify 发出 `Flag::Rescan`，文档要求维护内存文件系统表示的应用“直接从文件系统刷新”。notify-debouncer-full 合并重命名 From／To，并可跟踪文件 ID 把 macOS FSEvents 的重命名拼接起来。[notify-lib]、[notify-fsevent]、[notify-event]、[notify-debouncer]
4. **chokidar 6.0.0（2026-10）** 为完全重写，macOS／Windows 改用 `fs.watch(recursive)`，要求 Node 22+；README 称原始 `fs.watch` 会把许多变化报为不透明的 `rename`、一次变化可触发两次；提供 `atomic`（临时文件＋rename 合并为一次 change）、`awaitWriteFinish`。v4 起移除 fsevents 依赖与 glob 支持。[chokidar]
5. **Apple FSEvents（归档指南，2012）：** 默认通知粒度为目录级，只说明目录内有变化；同一目录短时间内的通知会合并，保证最后一次变化后至少有一条通知；目录与子目录几乎同时有事件时可能合并为带 `MustScanSubDirs` 的事件，须递归重扫；内核与用户态守护进程通信出错时出现 `KernelDropped`／`UserDropped`，须全量扫描；被监听的根目录被删或移动需用 `WatchRoot`；**应先开始监听再扫描**，扫描期间被修改的子目录要重扫；FSEvents 可看到应用未运行期间的变化；监视单个文件更适合 kqueue。[apple-overview]、[apple-using]
6. **FSEvents.h（MacOSX27.2.sdk）：** `kFSEventStreamCreateFlagFileEvents`（macOS 10.7+）请求文件级事件，头注释称“会产生显著更多事件”；`ItemRenamed`、`ItemModified` 等标志只在使用 FileEvents 时设置；`ItemRenamed` 只标注“该路径上的对象被重命名”。[fsevents-h]

### 对 durio 的建议（推论）

- 决议已定“监听只触发重建，查询时按内容核对”。事实支持此取向：FSEvents 会合并、可丢弃、重命名不成对，Git 也证明 stat 快路径有竞态。可行的两段式：stat 元组快速筛选＋内容哈希确认（对与上次扫描同一时间粒度内修改的文件强制比内容）。哈希算法与成本留给原型。
- 收到 `Rescan`／`MustScanSubDirs`／dropped 时，把对应子树（或全部）标“过期”，而不是推断“未变”；启动时可用 FSEvents 历史或 @parcel/watcher 快照补齐离线期间的变化，但仍以内容核对为准。
- 重命名应按“旧路径删除＋新路径新增”处理，内容哈希相同时可复用派生数据。

### 待验证差异

- notify 与 @parcel/watcher 在大仓库（`node_modules` 被排除、Git 分支切换）下的事件量、延迟、丢弃频率；FileEvents 模式的资源开销。
- APFS 时间戳精度对“racy”窗口的影响；本次未读 Apple 当前版 FSEvents 文档（新版符号页摘要为空）。

## 四、参考项目的代码导航与检索

| 项目／版本                          | 持久代码索引                                     | LSP                                                                    | 给模型的搜索工具                                                                    |
| ----------------------------------- | ------------------------------------------------ | ---------------------------------------------------------------------- | ----------------------------------------------------------------------------------- |
| Claude Code（文档滚动，2026-10-31） | 文档未提及持久代码索引（**未见**，非“确认没有”） | 插件式：安装 code intelligence 插件并自装语言服务器后才激活 `LSP` 工具 | macOS 默认不提供 Glob／Grep 工具，经 Bash 运行内嵌 `bfs`／`ugrep` 的 `find`／`grep` |
| Codex CLI rust-v0.166.0             | 文件名树中未见代码索引相关文件（**源**，非确认） | 文件名树中未见 LSP 相关文件                                            | shell／`exec_command`；系统提示要求优先 `rg`／`rg --files`；另有模糊文件名搜索      |
| OpenCode v2.2.5                     | 未见                                             | **v2 不运行语言服务器**；v1 有                                         | `grep`、`glob`、`read`（ripgrep 实现）                                              |

### Claude Code（事实，滚动文档）

- `LSP` 工具提供：跳转定义、查找引用、位置类型信息、文件符号、工作区按名搜索、查找接口实现、调用层级；每次编辑后自动报告类型错误与警告。须安装对应语言的 code intelligence 插件才激活，插件只给配置，二进制由用户自装；云会话不启动插件语言服务器；无法启动服务器的文件上每次 LSP 调用返回错误。[cc-tools]、[cc-ci]
- TypeScript／JavaScript 插件为 `typescript-lsp`，二进制是 `typescript-language-server`，安装命令 `npm install -g typescript-language-server typescript`。语言服务器在首次编辑匹配扩展名的文件时启动；排障页列出“索引项目时内存上升”“monorepo 中 imports 误报未解析”。[cc-ci]
- `.lsp.json` 字段：`command`、`extensionToLanguage`（必填），`args`、`transport`（接受 socket 但实际都走 stdio）、`env`、`initializationOptions`、`settings`、`workspaceFolder`、`startupTimeout`、`shutdownTimeout`、`requestTimeout`（默认 60000，v2.1.288+）、`restartOnCrash`（默认 true）、`maxRestarts`、`diagnostics`（默认 true）。[cc-plugins-ref]
- 搜索工具：macOS／Linux／WSL 默认不含 Glob 与 Grep，Claude 经 Bash 用 `find`／`grep`，“在 Claude 的 shell 中这两个命令运行内嵌版 `bfs` 与 `ugrep`”；显式启用时 Grep 基于 ripgrep、遵守 `.gitignore`，Glob 默认不遵守 `.gitignore`。[cc-tools]
- 成本页称 code intelligence 插件以符号导航替代文本搜索，可减少读文件。[cc-costs]

### Codex CLI rust-v0.166.0（源）

- `codex-rs/core/src/tools/handlers/` 中无 grep／list_dir／read_file 一类专用检索处理器；模型通过 shell（`shell`／`exec_command`）检索。[codex-handlers]
- 基础提示（`codex-rs/models-manager/prompt.md`、`core/gpt_5_2_prompt.md`）：“搜索文本或文件时优先用 `rg` 或 `rg --files`……找不到 `rg` 再用替代品”。[codex-prompt]
- `codex-file-search`：用 `ignore` crate（ripgrep 同款，遵守 `.gitignore`）遍历、`nucleo-matcher` 模糊匹配文件名；app-server 协议有 `FuzzyFileSearchParams`（`query`、`roots`、`cancellationToken`）。属于给用户／客户端的文件名搜索，本次未确认是否作为模型工具暴露。[codex-filesearch]、[codex-fuzzy]
- workspace 依赖含 `tree-sitter 0.25.10`、`tree-sitter-bash`、`tree-sitter-powershell`，文件名指向 shell 命令安全分析（`shell-command/src/command_safety/powershell_tree_sitter.rs`），不是代码导航。全量 9,732 个文件名中未见 `lsp`／`language server`／代码索引相关文件。[codex-cargo]、[codex-tree]

### OpenCode（事实＋源）

- **v2：** 官方迁移文档：“V2 接受并保留 `lsp` 配置，但不运行语言服务器、不暴露 LSP 工具、不产生 LSP 诊断”，建议改用项目的 lint、typecheck 或编译命令。v2.2.5 源码只有 `ConfigLSP` 配置 schema 与 `lsp.updated` 事件，文件名树中无 LSP 客户端实现，包依赖中只有 `packages/web` 引用 `vscode-languageserver-types`。[oc-v2-migrate]、[oc-v2-src]
- **v2 工具文档：** `read`（单页 2,000 行／50 KiB）、`glob`（默认 100 条、30 秒超时）、`grep`（正则或 literal，默认 100 行匹配、30 秒超时），权限按路径或 pattern。源码 `grep.ts` 基于 `Ripgrep` 模块，结果按文件分组输出“Found N matches”。[oc-v2-tools]、[oc-v2-src]
- **v1 文档（仍在 `opencode.ai/docs/`，仓库同 tag 也保留）：** 内置 LSP 列表含 `typescript`（需项目依赖 typescript）、`deno`、`eslint`、`oxlint` 等；**LSP 默认关闭**，启用后按扩展名启动；最佳实践段指出语言服务器“可能失步、占用大量内存、随版本和项目而异、拖慢 agent 工作流”，许多项目更适合直接运行 lint／typecheck。实验性 `lsp` 工具需 `OPENCODE_EXPERIMENTAL_LSP_TOOL=true`，操作：goToDefinition、findReferences、hover、documentSymbol、workspaceSymbol、goToImplementation、prepareCallHierarchy、incomingCalls、outgoingCalls。grep／glob 内部用 ripgrep，默认遵守 `.gitignore`，可用 `.ignore` 放开。[oc-v1-lsp]、[oc-v1-tools]
- **v1.19.5 源：** TypeScript 服务器从项目目录解析 `typescript/lib/tsserver.js`，解析不到即不启动，找到后以 `typescript-language-server --stdio` 运行并传 `tsserver.path`。[oc-v1-src]
- **推论：** 按此实现，项目若只装 TS 7（无 `tsserver.js`），v1 的 TypeScript LSP 不会启动。

### Cursor（语义级参考）

- **事实（文档）：** 原“codebase indexing”文档页现跳转到 Agent Search：精确匹配用 Instant Grep，“在本机构建并查询索引，不上传文件路径或代码来构建搜索索引，也不为搜索存储代码库 embeddings”；可派生 Explore 子代理并行搜索、只回传摘要。[cursor-search]
- **事实（工程博客 2026-01-27）：** 语义搜索需先建索引，大仓库可耗时数小时，完成至少 80% 前不可用；用 Merkle 树（每文件加密哈希、目录哈希由子项组成）与服务器版本比较，只同步差异分支（5 万文件的文件名与 SHA-256 约 3.2 MB）；文件变更时按语法切块生成 embedding，embedding 按块内容缓存；新成员可凭 Merkle 树导出的 simhash 复用同团队他人索引，服务器以客户端上传的 Merkle 树作“内容证明”，过滤客户端无法证明拥有的文件结果；树中路径以“encrypted path”形式关联。[cursor-blog]
- **待核实：** 早期文档描述的“路径按 `/`、`.` 分段混淆”等细节在本次抓取的 Cursor 第一方页面中未出现；两份材料的关系（Instant Grep 本地索引与语义索引是否并存）未从文档确认。

### 对 durio 的建议（推论）

- 三个参考项目都以文本检索（ripgrep 类）为主路径，LSP 是可选增强：Claude Code 插件化且由用户装二进制，OpenCode v1 默认关闭、v2 已移除并明确建议用 typecheck 命令代替。这与决议“文本命中初版、解析级 P3、不阻塞”方向一致；durio 若做解析级，需正视参考项目指出的内存、失步、monorepo 误报问题。
- 均未见持久代码索引；durio 的持久符号／依赖索引属于自有能力，没有可直接复用的参考实现，验收标准需自定。
- Cursor 的 Merkle＋内容缓存＋证明过滤，对 P3 语义检索的“只对变更块增量重算”“外发范围”有参考价值；其团队索引复用涉及跨用户共享，不适用于 durio 本机单用户。

## 五、待核实汇总

1. tree-sitter-typescript 0.23.2 对新 TS 语法的覆盖及与核心 0.27 的实际兼容性。
2. TS 7 LSP 对 jsconfig、allowJs／checkJs、project references 编辑器选项的支持；7.1 新 API 的 references／call hierarchy 能力与稳定性；README 与博客对 watch／LSP 状态说法不一致。
3. 各解析级候选的启动、内存、查询延迟（无第一方可复现数据）。
4. Claude Code 是否有任何持久代码索引（文档未提及）；Codex `fuzzyFileSearch` 是否作为模型工具；Codex／OpenCode v2 “无 LSP、无持久索引”目前只基于文件名树，未全文检索源码。
5. OpenCode v2 之后是否恢复 LSP（Grok 提到仓库 issue 跟踪移植，未核对）。
6. Cursor 路径混淆的具体机制；Apple 当前版 FSEvents 文档。
7. `@typescript/typescript6` 的 npm 元数据（registry 请求本次 TLS 失败，仅有博客原文）。

## 来源

tree-sitter（前缀 `https://github.com/tree-sitter/tree-sitter/blob/10eb5ac119eec9cb4267a8e035066473983f5f3a/`）：

[ts-api-h]: lib/include/tree_sitter/api.h
[ts-abi]: docs/src/using-parsers/7-abi-versions.md
[ts-query-syntax]: docs/src/using-parsers/queries/1-syntax.md
[ts-adv-parsing]: docs/src/using-parsers/3-advanced-parsing.md
[ts-codenav]: docs/src/4-code-navigation.md
[ts-index]: docs/src/index.md
[ts-rust-readme]: lib/binding_rust/README.md
[ts-web-readme]: lib/binding_web/README.md
[ts-lib-cargo]: lib/Cargo.toml

语法仓库：

[ts-ts-json]: https://github.com/tree-sitter/tree-sitter-typescript/blob/f975a621f4e7f532fe322e13c4f79495e0a7b2e7/tree-sitter.json
[ts-ts-cargo]: https://github.com/tree-sitter/tree-sitter-typescript/blob/f975a621f4e7f532fe322e13c4f79495e0a7b2e7/Cargo.toml
[ts-ts-pkg]: https://github.com/tree-sitter/tree-sitter-typescript/blob/f975a621f4e7f532fe322e13c4f79495e0a7b2e7/package.json
[ts-ts-tags]: https://github.com/tree-sitter/tree-sitter-typescript/blob/f975a621f4e7f532fe322e13c4f79495e0a7b2e7/queries/tags.scm
[ts-js-cargo]: https://github.com/tree-sitter/tree-sitter-javascript/blob/44c892e0be055ac465d5eeddae6d3e194424e7de/Cargo.toml
[ts-js-tags]: https://github.com/tree-sitter/tree-sitter-javascript/blob/44c892e0be055ac465d5eeddae6d3e194424e7de/queries/tags.scm

TypeScript：

[npm-meta]: https://registry.npmjs.org/typescript （另 `web-tree-sitter`、`tree-sitter`、`tree-sitter-typescript`、`tree-sitter-javascript`、`typescript-language-server`、`@parcel/watcher`、`@typescript/native-preview`；crates.io `tree-sitter`、`tree-sitter-javascript`、`notify`、`notify-debouncer-full`；均抓取 2026-10-31）
[ts7-blog]: https://devblogs.microsoft.com/typescript/announcing-typescript-7-0/
[tsgo-readme]: https://github.com/microsoft/typescript-go/blob/2bd066d87f5bafd315be9f40889d0a60b9e58e0b/README.md
[tsgo-changes]: https://github.com/microsoft/typescript-go/blob/2bd066d87f5bafd315be9f40889d0a60b9e58e0b/CHANGES.md
[tsgo-main]: https://github.com/microsoft/typescript-go/blob/2bd066d87f5bafd315be9f40889d0a60b9e58e0b/cmd/tsgo/main.go
[tsgo-lsp-go]: https://github.com/microsoft/typescript-go/blob/2bd066d87f5bafd315be9f40889d0a60b9e58e0b/cmd/tsgo/lsp.go
[tsgo-api-go]: https://github.com/microsoft/typescript-go/blob/2bd066d87f5bafd315be9f40889d0a60b9e58e0b/cmd/tsgo/api.go
[tsgo-server]: https://github.com/microsoft/typescript-go/blob/2bd066d87f5bafd315be9f40889d0a60b9e58e0b/internal/lsp/server.go
[tsgo-proto]: https://github.com/microsoft/typescript-go/blob/2bd066d87f5bafd315be9f40889d0a60b9e58e0b/internal/api/proto.go
[tsgo-fswatch]: https://github.com/microsoft/typescript-go/blob/2bd066d87f5bafd315be9f40889d0a60b9e58e0b/internal/fswatch/README.md
[ts6-types]: https://github.com/microsoft/TypeScript/blob/050880ce59e30b356b686bd3144efe24f875ebc8/src/services/types.ts
[ts6-protocol]: https://github.com/microsoft/TypeScript/blob/050880ce59e30b356b686bd3144efe24f875ebc8/src/server/protocol.ts
[ts6-preprocess]: https://github.com/microsoft/TypeScript/blob/050880ce59e30b356b686bd3144efe24f875ebc8/src/services/preProcess.ts
[ts6-modres]: https://github.com/microsoft/TypeScript/blob/050880ce59e30b356b686bd3144efe24f875ebc8/src/compiler/moduleNameResolver.ts
[ts-wiki-ls]: https://github.com/microsoft/TypeScript/wiki/Using-the-Language-Service-API （wiki commit `66ff1e4cb40a8749dfaf07d6b22dc0c0da3771dd`）
[ts-wiki-tsserver]: https://github.com/microsoft/TypeScript/wiki/Standalone-Server-(tsserver)
[ts-wiki-perf]: https://github.com/microsoft/TypeScript/wiki/Performance
[tsref-allowjs]: https://github.com/microsoft/TypeScript-Website/blob/205122bb73dcbf6f3b373de5bdb0d9fa5434d015/packages/tsconfig-reference/copy/en/options/allowJs.md
[tsref-checkjs]: https://github.com/microsoft/TypeScript-Website/blob/205122bb73dcbf6f3b373de5bdb0d9fa5434d015/packages/tsconfig-reference/copy/en/options/checkJs.md
[tsref-drpl]: https://github.com/microsoft/TypeScript-Website/blob/205122bb73dcbf6f3b373de5bdb0d9fa5434d015/packages/tsconfig-reference/copy/en/options/disableReferencedProjectLoad.md
[tsref-dss]: https://github.com/microsoft/TypeScript-Website/blob/205122bb73dcbf6f3b373de5bdb0d9fa5434d015/packages/tsconfig-reference/copy/en/options/disableSolutionSearching.md
[tsref-dsoprr]: https://github.com/microsoft/TypeScript-Website/blob/205122bb73dcbf6f3b373de5bdb0d9fa5434d015/packages/tsconfig-reference/copy/en/options/disableSourceOfProjectReferenceRedirect.md

typescript-language-server（前缀 `https://github.com/typescript-language-server/typescript-language-server/blob/7b28f104e741feba092045550738e8549e4ccb11/`）：

[tsls-readme]: README.md
[tsls-changelog]: CHANGELOG.md
[tsls-config]: docs/configuration.md

[tsls-server]: src/lsp-server.ts （及 `src/tsServer/versionProvider.ts`）

文件监听与新鲜度：

[notify-lib]: https://github.com/notify-rs/notify/blob/7f6995de25f07bf28ab513c64375d94b4ccd08a1/notify/src/lib.rs
[notify-fsevent]: https://github.com/notify-rs/notify/blob/7f6995de25f07bf28ab513c64375d94b4ccd08a1/notify/src/fsevent.rs
[notify-event]: https://github.com/notify-rs/notify/blob/7f6995de25f07bf28ab513c64375d94b4ccd08a1/notify-types/src/event.rs
[notify-debouncer]: https://github.com/notify-rs/notify/blob/7f6995de25f07bf28ab513c64375d94b4ccd08a1/notify-debouncer-full/src/lib.rs
[chokidar]: https://github.com/paulmillr/chokidar/blob/4130839be8ca2dd05692837cde3145276f58f8bf/README.md
[pwatcher]: https://github.com/parcel-bundler/watcher/blob/01c4add59ea39d45adda980bc952b524f87e2466/README.md
[apple-overview]: https://developer.apple.com/library/archive/documentation/Darwin/Conceptual/FSEvents_ProgGuide/TechnologyOverview/TechnologyOverview.html
[apple-using]: https://developer.apple.com/library/archive/documentation/Darwin/Conceptual/FSEvents_ProgGuide/UsingtheFSEventsFramework/UsingtheFSEventsFramework.html

[fsevents-h]: 本机 `/Library/Developer/CommandLineTools/SDKs/MacOSX27.2.sdk/System/Library/Frameworks/CoreServices.framework/Versions/A/Frameworks/FSEvents.framework/Versions/A/Headers/FSEvents.h`
[git-racy]: https://github.com/git/git/blob/v2.56.0/Documentation/technical/racy-git.adoc

Tauri（宿主放置背景）：

[tauri-sidecar]: https://github.com/tauri-apps/tauri-docs/blob/ec113a503f1c195e3ccfda705f3f5cfe608093bd/src/content/docs/develop/sidecar.mdx （`externalBin` 需按目标三元组命名，如 `-aarch64-apple-darwin`；Rust 侧 `app.shell().sidecar(name)` 启动）
[tauri-node]: https://github.com/tauri-apps/tauri-docs/blob/ec113a503f1c195e3ccfda705f3f5cfe608093bd/src/content/docs/learn/sidecar-nodejs.mdx （以 pkg 类工具把 Node 应用打成自包含二进制；也可内嵌 Node 运行时并以资源形式带 JS）

Claude Code（滚动文档，抓取 2026-10-31）：

[cc-tools]: https://code.claude.com/docs/en/tools-reference.md
[cc-ci]: https://code.claude.com/docs/en/plugins/code-intelligence.md
[cc-plugins-ref]: https://code.claude.com/docs/en/plugins-reference.md
[cc-costs]: https://code.claude.com/docs/en/costs.md

Codex（前缀 `https://github.com/openai/codex/blob/6ff1e1ca3b30fc8b914720681fcf5fe62e95f856/`）：

[codex-handlers]: codex-rs/core/src/tools/handlers/
[codex-prompt]: codex-rs/models-manager/prompt.md
[codex-filesearch]: codex-rs/file-search/README.md
[codex-fuzzy]: codex-rs/app-server-protocol/schema/json/FuzzyFileSearchParams.json
[codex-cargo]: codex-rs/Cargo.toml

[codex-tree]: `git ls-tree -r 6ff1e1ca3b30fc8b914720681fcf5fe62e95f856 --name-only`（9,732 个路径）

OpenCode：

[oc-v2-migrate]: https://opencode.ai/v2/docs/migrate-v1/
[oc-v2-tools]: https://opencode.ai/v2/docs/tools/

[oc-v2-src]: https://github.com/anomalyco/opencode/tree/9bbb8ce18c80f099e0e448775f59d965ead40a21 （`packages/schema/src/config/lsp.ts`、`packages/schema/src/lsp-event.ts`、`packages/core/src/tool/plugin/grep.ts`、`packages/core/src/ripgrep.ts`）
[oc-v1-lsp]: https://opencode.ai/docs/lsp/ （仓库同文：`packages/web/src/content/docs/lsp.mdx`）
[oc-v1-tools]: https://opencode.ai/docs/tools/
[oc-v1-src]: https://github.com/anomalyco/opencode/blob/810c0eba1a7348036f8bdf61e6632d0c36c6876c/packages/opencode/src/lsp/server.ts （及 `packages/opencode/src/tool/lsp.txt`）

Cursor：

[cursor-search]: https://cursor.com/docs/agent/tools/search.md
[cursor-blog]: https://cursor.com/blog/secure-codebase-indexing

复用：

- [Provider 能力研究](provider-capabilities.md)：Codex rust-v0.166.0 基线与 tag／commit 区分。
- [扩展契约参考](extensions-reference.md)：Claude Code 文档基线与报告格式。

## Context pointer

- Repository：`nineofoursyrup/durio-desktop`
- 当前位置：主工作树 `/Users/nineofour/Durio-desktop`，branch `main`，文件 `docs/research/code-intelligence-engines-reference.md`，本地 **未提交、未推送**
- 责任票：`.scratch/durio-macos-v1/issues/27-ts-js-engine-research.md`

## 本次检查记录

只读阅读与整理：blobless／稀疏克隆与页面抓取放在会话临时目录；未安装依赖到项目、未运行原型或基准、未运行任何语言服务器或监听器、未读取凭证、未提交或推送。npm registry 部分请求出现 TLS 中断（`@typescript/typescript6`、`chokidar`、crates.io `tree-sitter-typescript`），相关事实改以仓库源码或博客为据并在第五节列出。研究事实不替代产品决策或选型。
