# 票 48 review-3：独立 Standards 复审

结论：未发现本轮新增的可证实现缺陷或文档标准硬违例；无需要提出的可选 smell。059becf6 为已披露的相邻显示修正，单独说明范围，不把技术通过视为用户接受扩围。

## 固定身份与边界

- 基线 b277a814ada68a4d2e5febeb3f44b8165c5bb223；HEAD 176c206eaa069c4693a8cfa834433c14e400efad；代码 5824968c5779a53f463d4c25239fa986547067fc。
- 分支 codex/p1-48-upgrade-snapshot；评审开始与结束工作区均干净。提供的 source.diff 与固定范围六个源码文件的 Git diff 字节一致，SHA-256 为 0a22ec3a6cf8748d6d215c9e71f618c0aa59eec7ed486d0f74b233682078c9cd。
- 本次只读源码、责任票及归档，仅在本独有 /tmp 目录保存报告和审计。未修改工作区、票据、Git 索引、提交或外部系统；未访问真实应用数据、凭证、Keychain、模型或 TCC。
- 未查看另一位本轮 reviewer 的结论；旧 review-2 汇总用于确认已知问题与修复边界。

## 标准来源

AGENTS.md、docs/agents/{issue-tracker,domain,research,testing}.md、GLOSSARY.md、docs/adr/0001-single-core-store-and-blob-store.md，以及 /Users/nineofour/.codex/skills/ub-mode/SKILL.md。本次使用 /Users/nineofour/.agents/skills/code-review/SKILL.md 的 Standards 轴与完整 smell baseline。相关行为契约为票 48、本轮授权，以及票 19 Q11-Q13、票 21 启动步骤 ②。无需新的产品研究或外部文档。

## 逐文件核对

| 文件/行 | 标准与实际判断 |
| --- | --- |
| apps/desktop/src-tauri/src/store/startup.rs:18-31,104-137 | ub-mode Fix Root Causes / Get the data shape right：完整性核对与有无待保护旧数据分离；空库不再通过 None 丢 Passed。读取版本与对象计数失败走携带 integrity 的 VersionUnreadable。先 quick_check 后版本，u32 转换失败即返回，未强转、截断或默认非法版本为 0。无可证违例。 |
| crates/protocol/src/app.rs:125-134；packages/protocol/src/index.ts:155 | 协议区分未打开与已打开后版本读取失败，并保留实际核对状态；符合宿主事实来源与单一 Rust 协议生成。最终 pnpm check 的 protocol:check 成功。无可证违例。 |
| apps/desktop/src/startupView.ts:73-163 | 纯视图保留 Passed，版本失败后快照/迁移/执行未进行；knownVersion 的复用及 default 表达当前后继步骤未达，不改变当前各可达状态。没有须以 Repeated Switches 或 Middle Man 为由重构的本轮实质问题。 |
| apps/desktop/src-tauri/src/store/startup/tests.rs:151-214,737-1000 | 新用例经 CoreStore::open/Host::start 验证真实来源，涵盖空库/无文件与正常/异常组合、只读空库、负版本 P0 字段、不可打开、正常退出非数据库、版本 0 有对象。报告与 host.log 同值、文件哈希、P0 内容及执行侧未启动断言保护独立失效方式，未用测试数量替代行为。 |
| apps/desktop/src/startupView.test.ts:135-182 | 对真实协议形状断言逐步状态、具体负版本诊断及不误称正常退出；现有回归继续覆盖较新拒绝、升级/无需升级、只读旧库快照。 |
| .scratch/durio-macos-v1/issues/48-upgrade-snapshot.md:104-106,125-164；主题 README/SYNC、交付 README | 原第 104 行判断保留并明确勘误；新候选、范围外显示修正、正常退出非数据库分类变化和未验证项已披露；本地待验收与未关闭状态一致。父票 47 和 review-1 目录与基线完全相同。 |

## 059becf6 范围观察（不列为代码缺陷）

触发：无 core.db + PreviousExit::Abnormal。Rust 原本正确给 NotRun；旧 UI 误说“上次正常退出”。startupView.ts:85-89 只改该组合的说明为“新数据区，还没有可核对的核心库，未执行”。它超出点名的 A/B 两条分支，但与同一诊断真实性契约直接相邻；对现行 Rust 可达状态，这个解释成立，不改变原库、迁移、快照或启动门控。技术上建议保留，交付时应继续明确其单独范围，不能用 Standards 结论代替用户接受扩围。

## 检查证据适用性

- 最终 pnpm-check-5824968c：76 个输入均与当前文件 SHA-256 相同，inputs == inputsAfter，plan/stdout/stderr 哈希一致；PASS、exit 0、无信号、未超时。原始输出为 Rust 170 + 前端 37 + Gateway 24 + 脚本 36 = 267 通过；Rust 3 个 ignored 为已有子进程入口，不计入通过总数。
- 5824968c 到 HEAD 仅新增/更新文档与归档。没有实现、依赖声明或配置变化；本机平台为 macOS 27.2 arm64。按 docs/agents/testing.md 与用户要求复用，不重跑全套。
- review-2/checks 共 13 份 receipt 的原始产物哈希均吻合。Rust 4 个与 TS 2 个手工变异 compare 均保留 KILLED 及各自失败用例，不把历史无效 crapper 运行当有效结果。
- closure-probe/run2 的 5 个产品输入哈希与 HEAD 一致；startup/tests.rs 唯一差异为 5824968c 新增版本 0 单对象保护测试，不改变闭合探针所摘出的 P0_ROWS。run2 真实报告保留空库 Passed、负版本 Passed/NotRun、无文件 NotRun；阻止场景核心库前后哈希一致。它是实现者归档证据，本次未宣称新独立运行。
- startup.rs:136 的存活变异已由新增测试和手工 KILLED 闭合；:223 的 from+1 变异为此前未改逻辑，保留已披露限制，不列成本轮新缺陷。

## 限制与未运行

未重跑原生桌面、全量测试或新产品探针。没有新的具体不确定性需要注入瞬时 I/O 或 sqlite_schema 故障，缺少单独用例本身不构成发现。既有 OS 崩溃、断电、改名/目录同步单点注入、恢复入口与保留清理等限制保持原结论，不重审整票。

Standards：硬违例 0，可证缺陷 0，可选 smell 0；无最高严重度。范围观察 1（已披露相邻 UI 修正，不作为实现阻塞）。
