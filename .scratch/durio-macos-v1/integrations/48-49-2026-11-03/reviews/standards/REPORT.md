# 48／49 整合独立 Standards 评审

结论：**PASS；文档硬违规 0，确定行为缺陷 0，可选 smell 0。** 仅评组合、冲突解决及新夹具适配；不重开两票已复审取舍，不表示票 49 整票验收。

- worktree：`/Users/nineofour/.codex/worktrees/durio-p1-48-49-integration/Durio-desktop`
- 候选：`495c27f0c1381e58febd4f5a1426d4178891d503`
- 双亲：`1450807e15a7456135d067c8da3950bfccb99e9a`／`6b505dc56f1689fc3a6f9d318eda68c649bc262a`
- merge-base：`4baa82412797321b0add237dc810fd04f10f364b`

逐文件核对：

| 文件／范围 | 结论与依据 |
| --- | --- |
| `apps/desktop/src-tauri/src/store/startup/tests.rs:50–63` | 无发现。第 6 版后的迁移在单事务执行，与 `startup.rs:212–229` 的生产边界及 `store.rs` 迁移 9 的延迟外键吻合；P0 初始数据保持原样。符合 ADR 0001 的核心库事务责任。 |
| 同文件 `:901–937` | 无发现。固定损坏版本 `-2147483641` 消除 CURRENT 漂移；原先的异常退出、完整性通过、版本拒绝、无写入和历史事实断言未放宽。无需为测试输入再抽象领域类型。 |
| `Cargo.lock`、`apps/desktop/src-tauri/Cargo.toml`、`host.rs`、`crates/protocol/src/app.rs`、`packages/protocol/src/index.ts` | 无发现。五个共同修改文件与独立三方合并逐字节一致。宿主保留先检查 Core Store、失败阻止依赖启动的顺序；新增 Workbench 仍经共享核心库访问；两票协议变体并存。其余 21 个产品／测试文件直接继承来源版本，逐项见审计。 |
| `.scratch/durio-macos-v1/README.md`、`SYNC.md:483–487` | 无发现。保留 48 closed/completed、49 open 与 AC2 兼容接受的区别，未冒充远端同步或整票验收；符合 `docs/agents/issue-tracker.md:12–15`。两票归档 477／633 文件及父票 47 原字节保持。 |
| 整合目录的计划、RED／GREEN 与补充审计 | 无发现。遵循 `docs/agents/testing.md:7,16,55–58` 的输入适用性及原始证据保留要求；首失败、6 项稳定 RED、中间 19／1、最终 20／0 均原样可核对。 |

检查复用成立：独立重算 98 个输入的 before／after／最终提交／当前文件 SHA-256 全一致，五次原始产物哈希全匹配。第二次 hook 原文记录 `pnpm check` exit 0；原始输出统计 Rust 218＋Node 113＝331 passed，Rust 6 ignored 单列、不计通过。**receipt 仍是 `SOURCE_CHANGED`**：`evidence.mjs:236` 同时比较 Git 身份，而被包裹的 `git commit` 正常改变 HEAD。这是原始检查结果的适用性审计，不把 command parser 当测试计数器，不重写 runner verdict。

本轮只做静态评审与哈希审计，未修改源仓、提交、重跑全量／镜像／桌面或启动 50。镜像与桌面验收准备由协调者单独验证；旧风险及已接受例外保留。

审计附件：[identity-audit.json](identity-audit.json)、[checks-audit.json](checks-audit.json)。评审末尾候选 HEAD 与产品输入再次核对无漂移；新增未跟踪文件仅属协调者整合证据。

Standards 合计：硬违规 0；确定缺陷 0；可选 smell 0；无最高严重项。Spec 由独立评审负责。
