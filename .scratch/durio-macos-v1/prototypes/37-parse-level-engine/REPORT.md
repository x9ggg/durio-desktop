# 票 37 报告：解析级 TS／JS 引擎（TypeScript 6 LanguageService）在中型真实项目上的资源实测

2026-11-01，Asia/Shanghai。责任票：[解析级 TS／JS 引擎在中型真实项目上的资源占用能否满足质量票上限，并据此选型？](../../issues/37-parse-level-engine-resource-prototype.md)。本报告只记录实测事实、推论与未验证项；**没有准入决议**，引擎选型与「需逐项验证」条目的准入／拒绝由用户裁定。原型代码不进产品。

## 1. 问题与上限

代码智能票 17 把「已解析引用」定为唯一可称引用／调用图的证据等级，初版只对 TS／JS 提供解析级；研究票 27 确认 TS ≤6 的 LanguageService 可提供该能力而 TS 7 已移除（npm `latest` 7.0.2 无 `createLanguageService`、无 tsserver）。质量票 23 的上限（`docs/acceptance/budgets.md` 票 17 行，参考机）：

| 维度 | 上限 |
| --- | --- |
| 规模（排除规则后） | 50,000 文件、500 MB；单文件 > 1 MB 不做符号／解析级 |
| 冷构建（中型样本，后台） | 文本＋符号 ≤ 60 s；解析级 ≤ 5 分钟 |
| 构建内存峰值 | ≤ 1 GB（计入活动内存预算） |
| 索引磁盘 | ≤ 源码体积 × 2；每 Workspace ≤ 2 GB（含向量） |
| 新鲜度 | 单文件变更到索引更新 ≤ 2 s（P50）/ 5 s |

本票要回答：以 TS 6.0.3 LanguageService 为引擎，在 1k–5k 源文件的 pinned 开源 TS／React 项目上，冷建解析级索引的时长、内存峰值、单文件变更增量时延、索引磁盘占用是否落在上限内；monorepo／project references／无类型 JS 三类条目在该引擎下的行为；tree-sitter 符号级与 LanguageService 解析级的分工边界。

## 2. 方法

- **引擎**：`typescript@6.0.3`（与研究票基线同版）`ts.createLanguageService`，宿主只提供磁盘版本（`getScriptVersion`／`getScriptSnapshot` 读文件系统，不送编辑器缓冲），按样本自身 `tsconfig.json`／`jsconfig.json` 用 `parseJsonConfigFileContent` 得到根文件与选项；有 `references` 的项目递归加载被引用项目，宿主返回 `useSourceOfProjectReferenceRedirect() = true`（与 tsserver 一致，引用重定向到被引用项目的源文件而非 `.d.ts` 输出）；无任何配置时用编辑器式 inferred 选项（`allowJs`、`checkJs: false`）。
- **「解析级索引」的定义**：对每个内部源文件（样本目录内、不在 `node_modules`）走一遍 AST：每个标识符经 `checker.getSymbolAtLocation`（别名经 `getAliasedSymbol` 还原到原声明）记为 def／decl／ref／write 或 unresolved，并指向声明处 (文件, 名字偏移)；每个调用／`new` 经 `getResolvedSignature().declaration` 记为「所在函数 → 被调函数」边（隐式构造函数等无签名声明时回退到被调表达式的声明）；每条 import／export-from／`import()`／`require()` 经 `program.getResolvedModule` 记为文件级依赖边，标外部／类型导入／动态。写入 `node:sqlite` 库（files／symbols／refs／calls／imports，WAL）。声明在 `node_modules` 或 lib 的符号记为外部（「外部依赖（未索引）」），不展开。
- **测量**：`run.mjs` 以子进程运行引擎（`--max-old-space-size=8192 --expose-gc`），每 250 ms 用 `ps -o rss=` 采样 RSS；引擎在每个阶段结束与每个项目结束时强制 GC 后记录 `heapUsed`／`external`／RSS；结束时记 `resourceUsage().maxRSS`。另做「堆上限 1024 MB／2048 MB 能否跑完」的门控实验（V8 在 8 GB 上限下懒于回收，RSS 峰值不等于必需内存）。
- **增量**：冷构建后在同一进程对 6 个文件（被最多文件 import 的 3 个＋随机 3 个）各做 4 种编辑（内容不变只改版本、追加文件内局部语句、追加导出函数、把首个导出重命名），每次测：程序更新（`ls.getProgram()`）、重抽取该文件、重抽取所有直接依赖它的文件；随后还原。「单文件变更到索引更新」以「程序更新＋重抽取该文件」为下限、「＋重抽取直接依赖者」为上限报告。
- **按需查询**：对引用最多的 8 个导出符号在热引擎上跑 `findReferences`／`prepareCallHierarchy`＋`provideCallHierarchyIncomingCalls`，与索引里的引用计数对照；再新建一个 LanguageService 测「无索引、首次查询」的冷延迟与内存增量。
- **符号级对照**：`web-tree-sitter@0.27.1`＋`tree-sitter-typescript@0.23.2`（ABI 14，TS／TSX 两个 wasm）＋`tree-sitter-javascript@0.25.0`（ABI 15）逐文件解析，用自写 query 数定义与 import／export／`import()`／`require`，统计含 `ERROR`／`MISSING` 的文件数与耗时内存。
- **约束**：参考机（MacBookPro18,1、Apple M1 Pro、32 GB、macOS 27.2 26B123、Node v26.8.2）；不调用模型；样本依赖只用 `npm install／npm ci --ignore-scripts` 安装（不执行生命周期脚本）；原型测试 `node --test lib/`（mini／refs／js 三个合成夹具的行为测试）全部通过。

## 3. 样本冻结

| 样本 | 用途 | 仓库 @ commit | 源文件 | 配置布局 | 依赖安装 |
| --- | --- | --- | --- | --- | --- |
| ant-design | 主样本（中型、单项目、React） | `ant-design/ant-design` @ `0d9dc4690e4a`（2026-11-01T09:34:54+08:00） | 3,098（ts 1,064／tsx 2,018／js 15） | 根 `tsconfig.json`：`include ["**/*"]`、`paths`、`moduleResolution: Bundler`、`jsx: react`；项目自用 `typescript ^6.0.3` | 仓库不提交锁文件：`npm install --ignore-scripts`（解析时间约 50 分钟，见 §7） |
| tldraw | monorepo＋project references | `tldraw/tldraw` @ `9e700c63f66c`（2026-10-30） | 2,925 | 无根 tsconfig；55 个 `tsconfig.json`（packages／apps／templates／internal），包级 `composite`＋`references`，包 `main: ./src/index.ts`、`types: ./.tsbuild/index.d.ts`；项目自用 `typescript ^7.0.2` | **未安装第三方依赖**（pnpm 12 安装被本会话的 auto mode 分类器拒绝）；只手工把 40 个 workspace 包符号链接进 `node_modules/`，跨包解析可测、第三方类型缺失 |
| documenso | npm workspaces monorepo（无 references） | `documenso/documenso` @ `503cd1aa1c75`（2026-10-29） | 2,252 | 17 个 `tsconfig.json`，应用以 `paths` 把 `@documenso/*` 指到 `../../packages/*` 源码，包 `main/types: ./index.ts`；`packageManager npm@11.19.1` | `npm ci --ignore-scripts`（2,050 包） |
| ToolJet `frontend/` | 无类型 JS | `ToolJet/ToolJet` @ `6bfec3f1fa4d`（2026-10-30），稀疏检出 `frontend/` | `src/` 下 js 793／jsx 1,786／ts 71／tsx 29 | `jsconfig.json`（`baseUrl src`、`paths @/*`，默认 `allowJs`）与 `tsconfig.json`（`include src/**/*.ts(x)`、`allowJs: true`、`checkJs: false`） | `npm install --ignore-scripts --legacy-peer-deps`（`npm ci` 因锁文件缺可选平台包失败） |

候选普查（24 个仓库，GitHub API 限流后改为 blobless 克隆统计）只在会话临时目录，不入仓库。样本克隆与 node_modules 在实验结束后按用户指示删除（2026-11-01），`experiments/runs/` 证据保留，重建命令见 README。质量票对中型样本的要求是「npm 或 pnpm ≤11」：ant-design 用 npm（无锁文件）、documenso 用 npm 11，均可作 P2 验收的冻结样本候选；tldraw 为 pnpm 12。

## 4. 主样本 ant-design：四项数值（运行 `ant-design-c17623`、`ant-design-heap1024-121ecf`、`ant-design-heap2048-c8a290`）

Program 共 6,544 文件：内部 2,880（ts 985、tsx 1,889、d.ts 4、json 2，合计 7.5 MB），外部 3,664 个 `node_modules` 内 `.d.ts`／`.js`（React、@types、dayjs、rc-* 等）。

| 维度 | 上限 | 实测 | 判定（事实层面） |
| --- | --- | --- | --- |
| 冷构建解析级 | ≤ 5 分钟（后台） | **16.0 s**（Program 创建 3.3 s＋逐文件抽取 11.9 s）；含 SQLite 写入 | 上限内，余量约 19× |
| 构建内存峰值 | ≤ 1 GB | GC 后 heap：Program 创建后 **970 MB**，抽取完成后 **1,748 MB**；RSS 峰值 2.3 GB（8 GB 堆上限）；**堆上限 1,024 MB 时在 Program 创建阶段 OOM 崩溃**（`FATAL ERROR: JavaScript heap out of memory`）；堆上限 2,048 MB 可跑完，RSS 峰值 2.14 GB、耗时 16.0 s 不变 | **超出**，约 1.7–2.1× |
| 索引磁盘 | ≤ 源码 × 2、每 Workspace ≤ 2 GB | 全量 refs 库 **28.6 MB＝已索引 TS／JS 源码（7.5 MB）× 3.8**；只保留定义＋跨文件引用的变体 22.7 MB（× 3.0）；相对整个仓库检出（77 MB）为 0.37× | 按「已索引源码体积」超出；按仓库体积与 2 GB 绝对上限均在内（口径待裁定） |
| 单文件变更到索引更新 | ≤ 2 s（P50）/ 5 s | 只重做「程序更新＋重抽取该文件」：四种编辑 **P50 0.2 s、最差 0.6 s**；若同步重抽取全部直接依赖者：P50 3.0 s、最差 6.0 s（`components/index.ts` 有 1,202 个直接依赖文件，约 4.5 ms／文件） | 文件级在上限内；「连带重抽取依赖者」在枢纽文件上超出 5 s |

引用质量：351,901 个标识符中 1.12% 无法解析到声明（.ts 0.61%、.tsx 1.25%），主要是映射类型成员（testing-library `fireEvent.click` 等 1,098 处）、`process.env.NODE_ENV` 这类索引签名访问、`as const` 的 `const` 关键字等；调用 58,611 处 99.6% 解析到被调函数；import 12,078 条：62 条 `node:*` 落在环境模块声明上（`declare module "node:fs"`，记外部，最终运行 `ant-design-final-0b3bf5`），真正未解析只有 4 条（`node-notifier`、`jquery`、未生成的 `./version` 等）。解析失败文件 0。

按需查询（热引擎）：引用最多的 8 个导出符号 `findReferences` 61–806 ms（CSSProperties 962 处引用／329 文件 300 ms；含 `<anonymous>` 属性 806 ms），`prepareCallHierarchy`＋incoming calls 43–52 ms；索引计数与 LanguageService 计数一致，差异只来自 LanguageService 会把外部 `.d.ts` 里的引用也算进去（CSSProperties 962 vs 861）。冷引擎（新建 LanguageService、无索引）首次 `findReferences` 3.0 s（含 Program 创建），RSS +927 MB；第二次 11 ms。

tree-sitter 符号级对照（`ts-ant-design-*`）：3,102 文件 1.7 s，峰值 RSS 172 MB，定义 19,729、import 13,149，4 个 TSX 文件含 `ERROR`／`MISSING`（LanguageService 对同一批文件报 0 个语法错误文件，说明是语法包 0.23.2 不认识的新语法而非真错误，待逐个核对）。

## 5. 参照：完整类型检查的内存（同一 ant-design 检出，`/usr/bin/time -l`）

| 命令 | 耗时 | maximum resident set size | 说明 |
| --- | --- | --- | --- |
| `node typescript@6.0.3/bin/tsc -p tsconfig.json --noEmit`（原型目录内固定版本） | 22.4 s（user 31.9 s） | **3.79 GB**（peak footprint 3.98 GB） | 0 个错误；单线程；Node 默认堆上限下 V8 不主动收缩，数值含懒回收 |
| `typescript@7.0.2`（Go 原生 `tsc`，`vendor/ts7/`） | 8.8 s（user 23.7 s，多线程） | **5.06 GB** | 0 个错误；TS 7 更快，但本例内存更高；其 LSP／API 服务的常驻内存未测 |

推论：解析级索引的抽取（GC 后 1.75 GB）比完整 `tsc` 检查（3.8 GB RSS）轻，因为只按标识符取 symbol、按调用取签名，不检查每个表达式的可赋值性；但 Program 本身（6,544 个文件的 AST＋绑定，其中 3,664 个外部 `.d.ts`）就要约 0.97 GB，是 1 GB 预算的硬底。TS 7 在本例不是省内存的出路。

## 6. tree-sitter 符号级与 LanguageService 解析级的分工边界（实测事实）

| 维度 | tree-sitter（web-tree-sitter 0.27.1＋TS 0.23.2／JS 0.25.0 wasm） | TypeScript 6 LanguageService |
| --- | --- | --- |
| ant-design 3,102 文件 | 解析 1.6–1.7 s，峰值 RSS 172 MB，无需 node_modules | Program 3.3 s＋抽取 11.9 s，GC 后 heap 1.75 GB，需要 node_modules 内的声明文件才能把 React／第三方类型解析出来 |
| 产出 | 定义 19,729、import／export／`import()`／`require` 13,149（自写 query；官方 tags.scm 无 import 捕获） | 定义 126,340（含属性、参数、局部变量等所有声明）、已解析引用 351,901、调用边 58,611、文件级依赖边 12,078（含 `paths`、project references 重定向、环境模块） |
| 「解析失败」语义 | 4 个 TSX 文件含 `ERROR` 节点，全部是 JSX 文本里的裸 `&`（`& mobile.`、`&auto=format` 等）；TypeScript 对同批文件报 0 个语法错误，说明是 0.23.2 语法对 JSX 实体的限制，不是真错误 | `getSyntacticDiagnostics` 为 0 的文件才是「无语法错误」；`ERROR` 节点只能作「部分解析」标记 |
| 能做什么 | 文件大纲、定义位置、import 语句（P2 的「语法符号」与文件级依赖图的语句来源） | 跨文件引用、同名符号区分、调用图、受影响传播、`paths`／references／`allowJs` 下的真实解析（P3 的「已解析引用」） |
| 做不到什么 | 不知道 `foo` 指向哪个文件的哪个 `foo`、不会解析 `paths` 与 package exports、不区分类型导入的目标 | 没有 node_modules 时第三方符号与 React 类型缺失（tldraw 无依赖实验未解析率 10%）；JS 无类型对象的成员访问 7–13% 无 symbol |

推论：两者不是替代关系。符号级 pass 便宜两个数量级（1.7 s／172 MB 对 16 s／1.75 GB），适合 P2 的「打开 Workspace 即后台构建」；解析级的成本几乎全在 TypeScript Program 本身，与是否持久化索引无关（冷引擎单次 `findReferences` 也要 3.0 s／+927 MB）。文件级依赖图若由 tree-sitter 的 import 语句＋自写路径规则生成，`paths`、`exports` 映射、project references 重定向、环境模块都要自己实现，而 LanguageService 的 `getResolvedModule`＋`program.getSourceFile` 直接给出（本原型就是这样做的，并修正了重定向与 workspace 符号链接两处坑）。

## 7. 增量更新的成本结构（ant-design，21 次编辑的逐次数据在 `ant-design-c17623/events.jsonl`）

| 环节 | 实测 | 说明 |
| --- | --- | --- |
| 程序更新 `ls.getProgram()` | 198–475 ms，典型 200 ms | 6,544 文件的结构复用；与编辑类型无关 |
| 重抽取被改文件 | 8–267 ms | 与文件大小成正比（`config-provider/index.tsx` 最大） |
| 重抽取直接依赖者 | 1 个依赖者 0.25 s；74 个 2.7–2.8 s；253 个 5.0–5.4 s；1,202 个 4.7–5.1 s | **与依赖者数量不成正比**：编辑后 checker 被整体重建，前几百个文件的重抽取要重新惰性绑定 React／antd 的公共类型，等于再付一次约 40% 的冷抽取成本（11.9 s）；之后边际成本约 4 ms／文件 |
| 内容不变只改版本 | 与真实编辑同价 | LanguageService 按版本号判断，宿主须先比内容哈希再决定是否 bump |

推论：「单文件变更到索引更新 ≤ 2 s／5 s」只有在定义为「重抽取被改文件」时成立（0.2 s／0.6 s）。跨文件后果不能靠同步重抽取依赖者兑现（枢纽文件 5–6 s，且任何编辑都触发约 3–5 s 的 checker 重热）；可行做法是（a）symbol 以稳定键（文件＋限定名）而非字节偏移标识，被改文件的声明位移不使他人的引用失效；（b）依赖者的跨文件引用标「过期」，由后台去抖批量重抽取，查询结果按票 17 带新鲜度返回。长驻引擎在 21 次编辑后 GC 后 heap 约 1.5–1.7 GB、未见持续增长，但 V8 不主动归还：RSS 一度 4.1 GB，产品需显式 `--max-old-space-size` 并在空闲时触发 GC 或重建引擎。

## 8. 「需逐项验证」条目在该引擎下的行为

### 8.1 无类型 JS（ToolJet `frontend/`，运行 `tooljet-jsconfig-0d82b8`、`tooljet-tsconfig-ae6220`）

| 项目入口 | Program | 冷构建 | GC 后 heap | 未解析标识符 | 未解析调用 |
| --- | --- | --- | --- | --- | --- |
| `jsconfig.json`（TypeScript 对 jsconfig 默认 `allowJs`、`maxNodeModuleJsDepth: 2`、`skipLibCheck`、`noEmit`；默认 include 为整个目录） | 根文件 2,803，内部 2,811（js 816／jsx 1,881／ts 69／tsx 30）＋外部 501；连 `eslint-rules/*.cjs`、`__mocks__`、`config/` 都进了项目 | 28.3 s（Program 4.1 s＋抽取 23.3 s） | Program 1,099 MB → 抽取后 **1,597 MB**（RSS 2.1 GB） | .js **12.8%**、.jsx **7.2%**、.ts 5.3%、.tsx 2.1% | .js 29%（9,538／32,467）、.jsx 6.6% |
| `tsconfig.json`（`include src/**/*.ts(x)`，`allowJs: true, checkJs: false`） | 根文件 100，经 import 拉入内部 1,482 文件 | 8.0 s | 656 MB | .js 12.8%、.jsx 6.2% | .js 18%、.jsx 11% |

- 未解析的几乎都是无类型对象的成员访问：`apply`×3,611、`value`、`id`、`name`、`length`、`getState`、`map`……（对象类型推不出来时成员没有 symbol）；按票 17 规则记为「未知」，不是「无引用」。CommonJS `require`／`module.exports`、相对与 `@/*` 路径导入正常解析（夹具测试与 ToolJet 实测均如此）。
- 未解析 import：`.scss`／`.svg` 等非代码资源（无声明）、`@white-label/*`（无对应 paths）、Node 内置模块；这些与 JS 无关，TS 项目同样会出现。
- 内存与 TS 项目同量级甚至更高：JS 文件即使 `checkJs: false` 也要做类型推断才能给出 symbol，jsconfig 的「全目录即项目」又把测试、mock、配置都纳入 Program。
- 两个入口同时存在时（ToolJet 就是）tsserver 会分别建两个项目；durio 必须决定按哪个入口建索引（或都建、文件去重）。

### 8.2 monorepo（npm workspaces，无 project references）：documenso（运行 `documenso-bd6099`，逐项目 dispose）

| project | root files | program files (internal/external) | program s | extract s | unresolved imports | errors | heap after GC MB | RSS after MB |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| apps/docs/tsconfig.json | 23 | 1383 (23/1360) | 1.0 | 0.3 | 1 | 0 | 329 | 528 |
| apps/openpage-api/tsconfig.json | 26 | 916 (45/871) | 0.5 | 0.5 | 1 | 0 | 227 | 772 |
| apps/remix/tsconfig.json | 576 | 6315 (1925/4390, 19 dup) | 3.3 | 15.4 | 225 | 0 | 1698 | 3130 |
| packages/api/tsconfig.json | 16 | 4846 (1157/3689, 1147 dup) | 2.0 | 0.9 | 0 | 0 | 754 | 2608 |
| packages/app-tests/tsconfig.json | 172 | 5025 (1329/3696, 1150 dup) | 2.2 | 3.1 | 3 | 0 | 875 | 2619 |
| packages/auth/tsconfig.json | 39 | 3234 (407/2827, 406 dup) | 1.4 | 0.0 | 0 | 0 | 522 | 2605 |
| packages/ee/tsconfig.json | 60 | 3069 (395/2674, 391 dup) | 1.4 | 0.0 | 0 | 0 | 513 | 1307 |
| packages/email/preview/tsconfig.json | 13 | 707 (107/600, 92 dup) | 0.5 | 0.2 | 3 | 0 | 268 | 1302 |
| packages/email/tsconfig.json | 67 | 671 (106/565, 103 dup) | 0.4 | 0.0 | 0 | 0 | 209 | 1298 |
| packages/lib/tsconfig.json | 624 | 5195 (1285/3910, 1243 dup) | 2.2 | 0.6 | 0 | 0 | 821 | 1315 |
| packages/prisma/tsconfig.json | 25 | 4853 (1164/3689, 1159 dup) | 1.9 | 0.1 | 0 | 0 | 693 | 1770 |
| packages/signing/tsconfig.json | 6 | 779 (11/768, 9 dup) | 0.5 | 0.0 | 0 | 0 | 244 | 1759 |
| packages/tailwind-config/tsconfig.json | 1 | 66 (1/65) | 0.1 | 0.0 | 0 | 0 | 107 | 1753 |
| packages/trpc/tsconfig.json | 464 | 4890 (1154/3736, 1151 dup) | 1.9 | 0.0 | 0 | 0 | 690 | 1769 |
| packages/tsconfig/tsconfig.json | 7 | 43 (7/36, 1 dup) | 0.1 | 0.0 | 0 | 0 | 101 | 1070 |
| packages/ui/tsconfig.json | 135 | 5475 (1305/4170, 1294 dup) | 2.2 | 0.2 | 0 | 0 | 790 | 1191 |


- **发现**：16 个 `tsconfig.json`，没有 solution 文件；应用用 `paths` 把 `@documenso/*` 映射到 `../../packages/*`，包之间则经 `node_modules/@documenso/*` workspace 符号链接（`main/types: ./index.ts`）互相引用。两种路径都解析到源码：6,702 条 `@documenso/*` import 全部落到样本内的 `.ts/.tsx`（其中 6,285 条经符号链接，TypeScript 的 `isExternalLibraryImport` 对它们返回 true，durio 必须按真实路径判内外，原型已修正），0 条落到 `dist/`。
- **成本结构**：每个应用级项目的 Program 几乎是整个仓库（`apps/remix` 1,925 内部＋4,390 外部文件），16 个项目各自重建 Program（Program 合计 21.6 s，抽取只在首次见到文件时做，合计 21.4 s）；最大单项目 GC 后 heap 1,698 MB，2 GB 堆上限下 OOM。逐项目 dispose 后 heap 回落（例如 `email/preview` 阶段 329 MB），峰值由最大项目决定。
- **未解析**：标识符 7.77%（.ts 10.1%、.tsx 4.1%），主要是 prisma 生成代码缺失（`@documenso/prisma/generated/*` 145 条 import 未解析，`findFirst`／`create`／`id`／`email` 等成员无 symbol）与 `./+types/*`（react-router 生成类型）——即「项目未构建」状态下解析级能力的真实上限；import 未解析 233 条（环境模块修正后），调用 92.2% 解析。
- **对 durio 的含义**：无 references 的 monorepo 下「一个 Workspace 一份索引」仍成立，但索引单位应是「tsconfig 项目」的集合：按项目顺序建 Program、文件去重、逐项目释放；多个项目包含同一文件时按首个项目的解析结果入库（本原型做法），差异（不同 `paths`／`jsx` 选项）未展开。

### 8.3 monorepo＋project references：tldraw（运行 `tldraw-nodeps-d7844f`，逐项目 dispose，**无第三方依赖**）

| project | root files | program files (internal/external) | program s | extract s | unresolved imports | errors | heap after GC MB | RSS after MB |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| packages/tldraw/tsconfig.json | 582 | 1004 (915/89, 666 dup) | 0.7 | 4.1 | 159 | 0 | 414 | 710 |
| packages/editor/tsconfig.json | 249 | 484 (395/89, 331 dup) | 0.4 | 1.0 | 39 | 0 | 225 | 718 |
| apps/docs/tsconfig.json | 114 | 243 (154/89, 40 dup) | 0.2 | 0.7 | 168 | 0 | 136 | 711 |
| apps/dotcom/client/tsconfig.json | 291 | 1193 (1104/89, 700 dup) | 0.8 | 3.3 | 453 | 0 | 383 | 650 |
| apps/dotcom/sync-worker/tsconfig.json | 160 | 957 (868/89, 706 dup) | 0.7 | 2.0 | 151 | 0 | 337 | 752 |
| apps/examples/tsconfig.json | 420 | 1303 (1214/89, 795 dup) | 0.8 | 5.7 | 536 | 0 | 445 | 801 |
| templates/agent/tsconfig.json | 152 | 908 (819/89, 666 dup) | 0.6 | 1.3 | 41 | 0 | 284 | 809 |

（上表只列根文件 ≥ 100 的项目；53 个项目完整表见运行目录。）

- **发现**：没有根 tsconfig；53 个 `tsconfig.json`（packages／apps／templates／internal）都继承 `internal/config/tsconfig.base.json`（`composite`、`emitDeclarationOnly`、`moduleResolution: bundler`），包级 `references` 指向依赖的包；包的 `package.json` 写 `main: ./src/index.ts`、`types: ./.tsbuild/index.d.ts`（未构建时不存在）。引擎递归加载被引用项目并开启 source-of-project-reference 重定向后，2,134 条 `@tldraw/*`／`tldraw` import 全部解析到 `packages/*/src/index.ts`，**0 条落到 `.tsbuild/`**；标识符引用同样指向源文件声明。但 `program.getResolvedModule` 报的是 `.tsbuild/index.d.ts`，依赖图必须用 `program.getSourceFile()` 重定向后的文件名（原型已修正；修正前 1,323 条边指向不存在的文件）。
- **成本结构**：每个 app／template 都把 `tldraw` 包闭包（约 666 文件）拉进自己的 Program，53 个项目逐个重建共 20.9 s（无依赖时每个 0.1–0.8 s）；抽取 30.9 s 只做首次见到的文件；GC 后 heap 峰值 497 MB（最大项目 `apps/examples` 445 MB）。有第三方依赖时每个 Program 会再加上 React／vitest／node 声明，按 ant-design 的比例估计峰值会到 1.5–2 GB，**未实测**。
- **未解析**：标识符 10.2%，几乎全是 vitest（`expect`、`toBe`、`it`）、React（`div`、`span`）、node 等缺失声明；import 未解析 2,520 条全为第三方包。与 references 机制无关。
- **对 durio 的含义**：project references 不需要先 `tsc --build`；但「一个 tsconfig＝一个项目」在这类仓库里意味着 50 多个 Program 和大量重复解析，索引应按项目串行、共享 DocumentRegistry（本原型 dispose 后不共享，故每次重解析）并在状态里展示项目数；`disableReferencedProjectLoad`／`disableSolutionSearching` 这类缩小范围的开关若采用，结果须标明范围。

## 9. 降级手段实测（ant-design，均为冷构建）

| 手段 | 运行 | 结果 | 结论 |
| --- | --- | --- | --- |
| 基线（整项目一个 Program） | `ant-design-final-0b3bf5` | 17.2 s；heap 970 → 1,748 MB；RSS 2.28 GB | — |
| 堆上限 1,024／1,280／1,536 MB | `…heap1024…`、`…heap1280…`、`…heap1536…` | 三者都 `JavaScript heap out of memory`：1,024 与 1,280 在 Program 创建阶段崩溃，1,536 在抽取阶段崩溃 | 该样本的解析级构建需要 **> 1.5 GB、≤ 2 GB** 的 V8 堆；2,048 MB 可跑完（RSS 2.17 GB、耗时不变） |
| `types: []`（不自动包含 `@types/*`） | `ant-design-types-empty-22c039` | Program 仍 6,544 文件、heap 970／1,748 MB，完全相同 | 无效：外部 `.d.ts` 全部经 import 链进入，不是 `@types` 自动包含带来的 |
| hash 4 分片、逐片 dispose | `ant-design-shards4-bc4303` | 每片 Program 4,337–4,848 文件（闭包≈全量 70%），抽取后 heap 1.17–1.28 GB，Program 阶段读数最高 1.9 GB；总耗时 31.4 s | 内存几乎不降，时间翻倍 |
| 按目录二级分片（`components/<name>` 等约百片）、逐片 dispose | `ant-design-sharddir2-328640` | RSS 峰值 1.63 GB；总耗时 **165 s** | 内存仍超 1 GB，时间增至 10 倍（每片都重建含 React／rc-* 声明的 Program） |
| 不建索引、按需查询 | `ant-design-c17623` 的 fresh 引擎 | 新建 LanguageService 后首次 `findReferences` 3.0 s、RSS +927 MB | Program 本身就≈ 1 GB，按需也躲不开 |
| 只存定义＋跨文件引用（磁盘） | 同基线 | 28.6 MB → 22.7 MB（3.8× → 3.0× 已索引源码） | 磁盘绝对量很小（相对 2 GB 上限 1.4%），口径问题大于数量问题 |

其他样本的堆上限门控：ToolJet jsconfig（2,811 文件）1,024 MB OOM、2,048 MB 通过（RSS 2.05 GB）；documenso（16 项目逐项目 dispose）2,048 MB **OOM**（最大单项目 `apps/remix`：1,925 内部＋4,390 外部文件，GC 后 heap 1.7 GB，2 GB 上限下 GC 抖动失败）。

结论（事实层面）：对装了依赖的中型 React／TS 项目，TypeScript 6 LanguageService 的 Program 本身占 1 GB 左右的堆，解析级抽取总需 1.5–2 GB 堆、RSS 2–2.3 GB；现有的分片／减 `@types`／按需查询都不能把它压到 1 GB 以下，只有「不加载第三方声明」（tldraw 无依赖实验 heap 0.5 GB）能做到，但那会让第三方符号与 React 类型全部变成未知，不符合票 17「外部依赖（未索引）」仍可识别的要求。

## 10. 对照质量票上限的门控汇总

| 上限（`budgets.md` 票 17 行） | ant-design（主样本） | ToolJet jsconfig | documenso | tldraw（无依赖） | 事实判定 |
| --- | --- | --- | --- | --- | --- |
| 解析级冷构建 ≤ 5 分钟 | 16–17 s | 28 s | 51–55 s（16 项目） | 63 s（53 项目） | 全部在内，余量 5–19× |
| 构建内存峰值 ≤ 1 GB | heap 1.75 GB，1.5 GB 堆上限 OOM，2 GB 通过（RSS 2.17 GB） | heap 1.6 GB，1 GB OOM、2 GB 通过 | 最大项目 heap 1.7 GB，2 GB OOM | heap 0.5 GB（无第三方声明） | **有依赖的样本全部超出，约 1.7–2.3×**；无可行降级（§9） |
| 索引磁盘 ≤ 源码 × 2、≤ 2 GB | 28.6 MB＝3.8× 已索引源码（0.37× 仓库检出） | 45 MB＝3.4× | 33 MB＝2.8× | 59 MB＝3.4× | 绝对量 ≤ 60 MB；按「已索引 TS／JS 源码」口径超出，按仓库体积口径在内；只存跨文件引用降到 2.1–3.0× |
| 单文件变更 ≤ 2 s／5 s | 文件级 P50 0.2 s／最差 0.6 s；连带依赖者 3.0 s／6.0 s | 未测 | 未测 | 未测 | 文件级在内；同步重抽取依赖者在枢纽文件超出 |
| 符号级冷构建 ≤ 60 s | tree-sitter 1.7 s／172 MB | — | — | — | 在内，余量 35× |

票 37 的门控是「任一上限超出且无可行降级即回代码智能票重议解析级分期；上限内则给出选型建议」。事实是：时间全部在内；内存超出且本票试过的降级都无效；磁盘与新鲜度是口径问题。因此没有「自动」结论，需要用户在 §12 裁定预算口径与路线。

## 11. 证据边界与未验证项

- **只在参考机、开发环境下成立**：Node v26.8.2 直接运行，不是 Tauri 随包 Node／sidecar；数值未经验收记录流程（5 次取样取最差），每种配置只跑了 1–3 次（ant-design 基线三次 16.0／16.0／17.2 s、heap 读数完全一致）。
- **RSS 与 heap 的关系**：报告以 GC 后 `heapUsed` 为「必需内存」、以堆上限门控为硬判据；质量票的内存口径是进程树 `footprint`，产品里的引擎进程 RSS ≈ heap＋0.4–0.5 GB（Node 运行时、TypeScript 自身代码、外部缓冲）。
- **tldraw 没有第三方依赖**：pnpm 安装被本会话工具权限拒绝，只手工链接了 workspace 包；它的内存（0.5 GB）与未解析率（10%）不代表有依赖时的水平，project references 的结构性结论（重定向到源文件、每个 app／template 重复拉入 `tldraw` 包闭包、53 个项目）与依赖无关。需要完整数据时按 README 的命令重新克隆 tldraw @ `9e700c63f66c`、运行 `pnpm install --ignore-scripts` 后重跑 `node run.mjs --label tldraw -- --sample samples/tldraw --mode cold --dispose`。
- **documenso 的生成文件缺失**：禁用脚本导致 `prisma generate` 未跑，`@documenso/prisma/generated/*` 未解析、`findFirst`／`create` 等 prisma 成员无 symbol，是未解析率 7.8% 的主要来源之一；这同时是真实场景（用户尚未构建的项目）。
- **未测**：TS 7 的 LSP／`tsc --api` 常驻内存与查询延迟（只测了 `tsgo --noEmit` 5.06 GB）；typescript-language-server 包装 tsserver 的内存；大样本（50,000 文件、500 MB 压力样本）；SMB／网络卷；单文件 > 1 MB 的处理；FSEvents 到「版本 bump」的链路（本原型由脚本直接 bump）；索引库的并发读写与崩溃一致性（票 19 范围）。
- **原型简化**：symbol 以 (文件, 名字偏移) 为键，被改文件内的位移会让他人的旧引用指向错位置，本原型靠重抽取依赖者兜底并因此测出 §7 的成本，产品须改稳定键；索引库未实现删除文件、重命名、部分索引优先级；抽取只认第一条声明为规范声明（函数重载、接口合并按首条）。
- **tree-sitter 语法包版本**：0.23.2（2024-11）对 JSX 文本裸 `&` 报 ERROR；对 TS 5.x／6.x 新语法（`satisfies`、`using`、`accessor`、`import defer`）的覆盖未逐条核对，本样本未出现其他 ERROR。

## 12. 待用户裁定（编号，每项附推荐）

① **引擎选型**：推荐以 **TypeScript 6（`typescript@6.0.3`，或等价的 `@typescript/typescript6`）的 `createLanguageService` 作为初版解析级引擎**，由 durio 的 Node sidecar 独占一个引擎进程、宿主只送磁盘版本；项目自带 TS 为 7（tldraw 已是）或无 TS 时用内置 6.0.x，并按研究票建议在索引状态里记录「实际引擎版本≠项目版本」。依据：§4 时间与引用质量（1.12% 未解析、99.6% 调用解析、索引与 `findReferences` 计数一致）；TS 7 无 LanguageService 且 `tsgo --noEmit` 内存更高（§5）；tsserver／typescript-language-server 会增加一层进程与默认写入 Workspace 的日志，且本票所有数值都来自直接 API。

② **内存预算修订**：推荐把票 17 的「构建内存峰值 ≤ 1 GB」改为 **「解析级构建进程 ≤ 2.5 GB RSS（V8 堆上限 2 GB），符号级（文本＋tree-sitter）构建 ≤ 512 MB，两者都计入活动内存预算；解析级构建只在空闲且可用内存充足时启动，可暂停、可按 Workspace 禁用」**，经 `budgets.md` 修订记录生效（现在仍在验收运行开始前，允许修订）。依据：§4／§9——有依赖的三个样本都需要 1.5–2 GB 堆，分片／减 `@types`／按需查询都无效，1 GB 只能靠放弃第三方声明达到。备选：维持 1 GB 并把解析级整体推迟到 P3 之后另开引擎研究（TS 7.1 API、Rust 侧自实现绑定），本票不推荐，因为 P3 的「已解析引用」没有替代来源。

③ **磁盘口径**：推荐把「索引磁盘 ≤ 源码体积 × 2」的「源码体积」明确为 **Workspace 检出中被纳入索引的全部文件的字节数（含非代码文件）**，并保留「每 Workspace ≤ 2 GB」；解析级索引存全量引用（定义、跨文件与文件内引用、调用、import），不做只存跨文件引用的裁剪。依据：§4 绝对量 28.6 MB，相对已索引 TS／JS 源码 3.8× 但相对检出 0.37×；文件内引用是「同名符号候选」与重命名／影响分析的输入，裁剪只省 20%。

④ **新鲜度口径与跨文件后果**：推荐「单文件变更到索引更新 ≤ 2 s／5 s」定义为 **被改文件自身的重抽取完成**（实测 0.2 s／0.6 s），跨文件后果按票 17 的新鲜度机制处理：symbol 用稳定键（文件＋限定名）标识，直接依赖者的跨文件引用在变更后标「过期」，由后台去抖批量重抽取（实测每次编辑约 3–5 s 的 checker 重热，不计入新鲜度指标）；内容哈希相同只改 mtime 不触发重建。依据：§7。

⑤ **monorepo**：推荐矩阵条目改为 **准入**，规则：Workspace 内每个 `tsconfig.json`／`jsconfig.json`（排除规则外）是一个解析级项目，按项目顺序建 Program、文件去重、逐项目释放，内外部按真实路径判定（经 node_modules 符号链接到 Workspace 内的仍是内部），索引状态显示项目数与各项目文件数；内存峰值按最大单项目计。依据：§8.2 documenso 16 项目全部正确解析、6,702 条跨包 import 落到源码；成本是 Program 重复构建（时间 ×2–3）。

⑥ **project references**：推荐矩阵条目改为 **准入（附条件）**：加载被引用项目并启用 source-of-project-reference 重定向，依赖图取 Program 重定向后的源文件；条件是构建产物（`.tsbuild/`、`dist/`）不存在时也能解析（实测如此）。依据：§8.3 tldraw 2,134 条跨包 import 全部落到 `packages/*/src`，0 条落到 `.tsbuild`。附带事实：每个 app／template 都重复拉入 `tldraw` 包闭包（约 666 文件），53 个项目逐个重建 Program 共 22 s，是时间而非内存问题。

⑦ **无类型 JS**：推荐矩阵条目改为 **准入（带降级说明）**：jsconfig／`allowJs` 项目正常建解析级索引，但 .js／.jsx 文件 7–13% 的标识符与 .js 文件约 30% 的调用因无类型对象而「未知」，结果按票 17 记未知、不记无引用；索引状态按文件类型显示未解析比例；内存与 TS 项目同量级（§8.1）。两个入口并存（jsconfig＋tsconfig）时都建项目、文件去重。

⑧ **中型样本冻结**：推荐把 **ant-design @ `0d9dc4690e4a`**（npm、单项目、React）登记为质量票「中＝指定真实项目」的候选之一，并以 **documenso @ `503cd1aa1c75`**（npm 11 workspaces monorepo）作第二候选，供 P2 验收准备时最终冻结；本票数值写入验收记录目录作「原型实测，非验收运行」。

⑨ **tree-sitter 符号级**：推荐 P2 符号级用 **tree-sitter（wasm 或 Rust crate，版本固定 TS 0.23.2／JS 0.25.0）**，并把「解析失败」定义为「未产出树」，`ERROR`／`MISSING` 只标「部分解析」（JSX 裸 `&` 即为误报，§6）；import／export 语句用自写 query；文件级依赖图的路径解析（`paths`、`exports`、references 重定向、环境模块）在 P2 由 LanguageService 的模块解析提供而不自写（它比解析级抽取便宜得多：Program 创建 3.3 s，但内存同样≈1 GB——若 P2 不能承担该内存，则 P2 的依赖图退回「相对路径＋`paths` 自写规则」并标明覆盖）。

⑩ **本票未做之事保留为待验证**：tldraw 有依赖的完整数据（需在 `samples/tldraw` 运行 `pnpm install --ignore-scripts`）、TS 7 LSP／API 的常驻内存、压力样本与 > 1 MB 文件、FSEvents 到版本 bump 的链路，记入票 17 的支持矩阵「待验证」与质量票验收清单，不阻塞本票关闭。
