---
status: superseded
date: 2026-11-01
---

# 解析级代码智能采用 TypeScript 6 LanguageService 独占引擎进程，并把解析级构建内存预算定为 2.5 GB RSS

> **2026-11-01 superseded（无后继 ADR）**：用户裁定 Codebase Intelligence 模块整体移出 macOS 初版（[票 02 范围修订](../../.scratch/durio-macos-v1/issues/02-scope-and-stages.md#answer)、[票 38](../../.scratch/durio-macos-v1/issues/38-embedding-service-selection.md#answer)）。本 ADR 的实测事实与权衡保留，决策不再生效；重新引入解析级代码智能时另立 ADR。

代码库智能的「已解析引用」等级（引用、调用图、受影响）必须由语言自身工具链按项目配置解析。我们决定初版 TS／JS 解析级引擎为 TypeScript 6（`typescript@6.0.3` 或等价的 `@typescript/typescript6`）的 `createLanguageService`，由 durio 的 Node sidecar 独占一个引擎进程（V8 堆上限 2 GB），宿主只提供磁盘版本与内容哈希，不送编辑器缓冲；Workspace 内每个 `tsconfig.json`／`jsconfig.json` 是一个解析级项目，按项目串行建 Program、文件去重、逐项目释放，project references 递归加载并重定向到源文件，内外部按真实路径判定；symbol 以稳定键（文件＋限定名）标识，被改文件只重抽取自身，直接依赖者的跨文件引用标「过期」后由后台去抖重抽取。这样做是因为原型票 37 在 ant-design（3,098 源文件＋依赖）上实测：冷构建 16 s、文件级增量 0.2 s、1.12% 标识符未解析，但 Program 本身≈1 GB 堆、抽取后 1.75 GB，1／1.25／1.5 GB 堆上限均 OOM，`types: []`、分片、按需查询都压不到 1 GB 以下，而 TS 7 没有 LanguageService 且其原生 `tsc` 在同一样本上内存更高（5.1 GB）。代价是解析级构建进程常驻 2–2.5 GB RSS（只在空闲且内存充足时启动，可暂停、可按 Workspace 禁用）、引擎版本可能与项目自带 TS（如 7.x）不一致需在索引状态标注、monorepo 下 Program 重复构建使时间增至 2–3 倍、无类型 JS 的成员访问 7–13% 记「未知」。详细契约见决策票 [解析级 TS／JS 引擎在中型真实项目上的资源占用能否满足质量票上限，并据此选型？](../../.scratch/durio-macos-v1/issues/37-parse-level-engine-resource-prototype.md#answer)（GitHub 待创建）与 [代码库智能的语言覆盖、索引一致性与检索质量如何验收？](../../.scratch/durio-macos-v1/issues/17-codebase-intelligence.md#answer)（GitHub：nineofoursyrup/durio-desktop#17）。

## Considered Options

- **维持 1 GB 预算、把解析级整体推迟并另研引擎（TS 7.1 API、Rust 侧自实现绑定）**：P3 的已解析引用没有替代来源，推迟即失去调用图与影响分析。未采用。
- **tsserver／typescript-language-server 包装层**：多一层进程与协议，默认把日志写进 Workspace，且本票全部数值来自直接 API。未采用。
- **TypeScript 7 原生编译器**：7.0 无 LanguageService 与 tsserver、API 不稳定；`tsgo --noEmit` 在同一样本上 5.06 GB RSS，不是省内存的出路。未采用，7.1 API 稳定后可重评。
- **不加载第三方声明以压内存**：tldraw 无依赖实验 heap 0.5 GB，但第三方符号与 React 类型全部变成未知，违反「外部依赖（未索引）」仍可识别的要求。未采用。
- **按包／目录分片逐片释放**：每片闭包仍含 React／rc-* 声明，内存 1.2–1.9 GB、时间 2–10 倍。未采用为内存手段，保留为 monorepo 下的项目串行策略。

## Consequences

- `docs/acceptance/budgets.md` 票 17 行修订：解析级构建进程 ≤ 2.5 GB RSS、符号级 ≤ 512 MB；索引磁盘的「源码体积」＝纳入索引的全部文件字节数；新鲜度指标＝被改文件自身重抽取。
- 支持矩阵 ⑥ 语言：monorepo、project references、无类型 JS 改为准入（附条件与降级说明）；project references＋第三方依赖的内存、TS 7 LSP 内存、压力样本列为待验证。
- 部署票的进程树内存口径纳入引擎进程；随包 Node 以 `--max-old-space-size=2048` 启动引擎。
- 原型 `prototypes/37-parse-level-engine/` 不进产品；其 symbol 键（文件＋偏移）与「重抽取依赖者」只是测量手段。
