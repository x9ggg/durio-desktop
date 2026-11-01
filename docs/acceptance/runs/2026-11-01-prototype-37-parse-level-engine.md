# 原型实测记录：解析级 TS／JS 引擎资源（票 37）——非验收运行

> 2026-11-01：Codebase Intelligence 模块随后整体移出初版（票 02 范围修订、票 38）。本记录保留为历史实测资料，不作为任何阶段的验收依据。

**性质**：原型票 [解析级 TS／JS 引擎在中型真实项目上的资源占用能否满足质量票上限，并据此选型？](../../../.scratch/durio-macos-v1/issues/37-parse-level-engine-resource-prototype.md#answer) 的原型实测，参考机、开发环境、每种配置 1–3 次运行，不是阶段验收运行，不构成任何阶段清单的通过证据；只作 2026-11-01 预算修订（`budgets.md` 修订记录）与中型样本候选登记的依据。原型代码不进产品。

| 项 | 值 |
| --- | --- |
| 被测对象 | 原型 `.scratch/durio-macos-v1/prototypes/37-parse-level-engine/`（`typescript@6.0.3` `createLanguageService`；`web-tree-sitter@0.27.1`＋`tree-sitter-typescript@0.23.2`／`tree-sitter-javascript@0.25.0`） |
| 机器与系统 | MacBookPro18,1（Apple M1 Pro，32 GB）、macOS 27.2（26B123）、Node v26.8.2、npm 11.19.1；直接运行，非 Tauri 随包 Node |
| 日期与执行者 | 2026-11-01，Asia/Shanghai；本地会话（nineofour） |
| 样本 | ant-design @ `0d9dc4690e4ace97d9402fca684d40eb98357e68`（主样本，`npm install --ignore-scripts`）；documenso @ `503cd1aa1c7507ef8cadf476a7998bec7673f6d2`（`npm ci --ignore-scripts`）；ToolJet `frontend/` @ `6bfec3f1fa4d68d583a2ed75f96e796fd6ebbbb5`（`npm install --ignore-scripts --legacy-peer-deps`）；tldraw @ `9e700c63f66c040f172dbd7fef936a888ac4b8cc`（**未装第三方依赖**，只链接 workspace 包） |
| 证据 | 原型目录 `REPORT.md`、`LOG.md`、`experiments/runs/<run-id>/{result.json,events.jsonl,index.sqlite}`；`/usr/bin/time -l` 输出在 `experiments/runs/tsc6-ant-design/`、`tsgo7-ant-design/` |

## 预算实测值（票 17 维度）

| 指标 | 修订前上限 | 修订后上限 | ant-design | 其他样本 | 结果 |
| --- | --- | --- | --- | --- | --- |
| 解析级冷构建（中型样本） | ≤ 5 分钟 | 不变 | 16.0 s（`ant-design-c17623`）、16.0 s（`…heap2048-c8a290`）、17.2 s（`ant-design-final-0b3bf5`） | documenso 51–55 s（16 项目）、tldraw 62–63 s（53 项目，无依赖）、ToolJet jsconfig 28 s | 在内 |
| 符号级冷构建 | ≤ 60 s | 不变 | tree-sitter 1.6–1.7 s、峰值 RSS 172 MB（`ts-ant-design-33f285`） | — | 在内 |
| 构建内存峰值 | ≤ 1 GB | 解析级进程 ≤ 2.5 GB RSS（堆 2 GB）；符号级 ≤ 512 MB | GC 后 heap 970 MB（Program）→ 1,748 MB（抽取后）；堆上限 1,024／1,280／1,536 MB OOM，2,048 MB 通过（RSS 2.17 GB） | ToolJet jsconfig heap 1,597 MB（1 GB OOM、2 GB 通过）；documenso 最大项目 heap 1,698 MB（2 GB OOM）；tldraw 无依赖 497 MB | 修订前超出；修订后 ant-design／ToolJet 在内，documenso 超出（2 GB 堆上限 OOM，须逐项目释放后复测或按最大单项目另议） |
| 索引磁盘 | ≤ 源码 × 2、≤ 2 GB | 口径：源码＝纳入索引的全部文件字节数 | 28.6 MB（已索引 TS／JS 源码 7.5 MB 的 3.8×；仓库检出 77 MB 的 0.37×） | ToolJet 45 MB、documenso 33 MB、tldraw 59 MB | 修订后口径在内 |
| 单文件变更到索引更新 | ≤ 2 s / 5 s | 定义为被改文件自身重抽取 | 文件级 P50 0.2 s、最差 0.6 s（6 文件 × 4 种编辑）；同步连带直接依赖者 P50 3.0 s、最差 6.0 s | 未测 | 修订后定义在内 |

## 其他事实

- 引用质量（ant-design）：351,901 个标识符 1.12% 未解析；58,611 处调用 99.6% 解析；12,078 条 import 中 62 条为环境模块、4 条未解析；索引计数与 `findReferences` 一致。
- 参照：`tsc --noEmit`（TS 6.0.3）22.4 s、maxRSS 3.79 GB；TS 7.0.2 原生 `tsc --noEmit` 8.8 s、maxRSS 5.06 GB。
- 降级无效：`types: []` 无变化；hash 4 分片 heap 1.2–1.9 GB、31 s；按目录分片 RSS 1.63 GB、165 s；按需查询（新建引擎首查）3.0 s、RSS +927 MB。
- 未验证：tldraw 有依赖的内存、TS 7 LSP／API 常驻内存、压力样本与 > 1 MB 文件、FSEvents 到版本 bump 链路、SMB 卷。
