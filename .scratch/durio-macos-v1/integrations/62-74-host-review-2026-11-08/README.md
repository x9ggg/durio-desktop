# 62 审阅对象身份与 74 Host／资源整合（2026-11-08）

62 的批次卡片和 Inline Diff 将展示时的对象身份与版本带入接受请求。对象被替换后，旧视图的请求过时，已接受的版本历史继续可查。74 增加五步 Host 启动、74-A 首次握手、原实例接收并聚焦、诊断导出和入口资源校验。未取得数据区独占权时，专用窗口可将当次故障元数据导出到数据区之外。两票保持 open，待受影响独立复审及最终原生核验。[票 62](../../issues/62-version-bound-review.md) · [票 74](../../issues/74-tier-a-development-build.md)

## 固定来源和合并

- INT `codex/p1-remaining` 基点 `99d1d019b80220082fb72d0f4679a815a44300f3`，tree `49aec2c1bcbddecb3ce2700cb512b5fdda25ce74`。共同基点 `63cd55a56b321e2e5edddf9be60939647f5d225a` 已包含 66 的 Keep 批准修复，INT 侧增量为七个文档路径。
- 来源 `codex/p1-74-host-and-assets` 的干净 tip `a5d7f50140ca8e3f2d965418d255b1bf69f3d601`，tree `d9c0a4a80a060d584106b40117f6f90d601796a1`。直接父提交为组合产品 `bf9015da753424f5e53476bfb003e4c6621b5cde`，tree `67d838e0b56917f764339135063a3bfb4d529a30`。62 产品 `c627f2c1296c06964cd9ec4415cc3ed97a3e1531` 与来源档案 `b8daa5b6be752d69243540d2c70863502b0858ce` 均在其祖先中。
- 从该来源建立独立稀疏工作树，无冲突合入 INT，暂存区相对最终组合产品的全部非 `.scratch/` 路径字节和 Git 文件模式一致，包含自共同基点变化的 37 个产品路径。62 的 91 个及 74 的 425 个变更档案路径沿用来源 tree，其中 77 个 74 路径属于无锁诊断后续。普通合并提交执行 docs-only hook，再以 `--ff-only` 推进 INT。仅借用 INT 的固定 Node v26.13.0 和 Prettier 3.9.10 运行文档门槛，保留源检查与实际产物绑定。

## 复用的检查

| 产品 | 来源验证 |
| --- | --- |
| 74 初版 `6196eec0` | 资源 3 项业务 RED、Host 6 项业务 RED，修复后通过。普通产品 hook 为 Rust 1064 通过、26 ignored，Desktop／Gateway／脚本 416／48／135 通过。[初版交付](../../deliveries/74-tier-a-development-build/host-and-assets-20261107/RESULT.md) |
| 62 `c627f2c1` | 5 项 canonical 宿主 RED、8 项宿主 GREEN、10 项界面 GREEN、2 项窄变体 KILLED。普通产品 hook 为 Rust 1069 通过、26 ignored，Desktop／Gateway／脚本 416／48／135 通过。[对象身份交付](../../deliveries/62-version-bound-review/review-object-identity-20261108/RESULT.md) |
| 74 无锁诊断 `e900ec29` 与最终组合 `bf9015da` | 5 项定向 GREEN，两轮普通产品 hook 通过。最终 Rust 1072 通过、26 ignored，Desktop／Gateway／脚本 416／48／135 通过。实际 Desktop 测试二进制、链接平台库和监督器按来源绑定，两种实际产物均核对旧 q1 标记缺失。[组合交付](../../deliveries/74-tier-a-development-build/host-and-assets-20261107/blocked-startup-20261108/RESULT.md) · [最终 hook 绑定](../../deliveries/74-tier-a-development-build/host-and-assets-20261107/blocked-startup-20261108/normal-hook-2/binding.json) |

原始失败随来源保留。62 首次构建生成 schema 触发 `SOURCE_CHANGED`，收窄为真实源码后取得五项 canonical RED，首轮 hook 还保留旧 TS 夹具的 `TS2741`。74 初次编译 `E0308`、首轮 Clippy 与后续的静态准备失败各自留档。66 首轮既有作业测试失败的调用点和根因待定，同产物单例及第二轮普通 hook 另有通过记录。[62 原件](../../deliveries/62-version-bound-review/review-object-identity-20261108/RESULT.md) · [74 初版原件](../../deliveries/74-tier-a-development-build/host-and-assets-20261107/RESULT.md) · [66 整合记录](../66-current-keep-approval-2026-11-08/README.md)

## 质量和剩余核验

最终普通产品 hook 仅对 Desktop 测试二进制加 LLVM 插桩。读取日志、导出文件、生成头部和核对目标路径的 Rust 函数按 Unit LCOV 的实测 CRAP 小于 10。Tauri 的 `setup` 和 `setup_window` 各为 CC 6、Unit 行覆盖 0%、CRAP 42，`claim_instance` 与 `export_diagnostics` 分别为 20 和 30。Dryer 在该轮四个 Rust 文件中仅报告既有命令 `toolchain_status` 与 `model_settings` 的重复。等待最终隔离壳同一次原生运行采集 Tauri 覆盖并映射产品行。[Unit 覆盖明细](../../deliveries/74-tier-a-development-build/host-and-assets-20261107/blocked-startup-20261108/coverage/crap.edn) · [Dryer 原件](../../deliveries/74-tier-a-development-build/host-and-assets-20261107/blocked-startup-20261108/coverage/dry.edn)

本次整合只做 Git 身份、原件和文档检查。75 已组合该产品，正准备最终普通产品 hook。原生准备当前为独立脚本。最终隔离壳的 NoCredentials 预检应绑定实际候选，仅核验 51／63 长 IPC、74 正常启动／二次聚焦／导出及无锁失败诊断／导出，同次取得 LLVM 数据。稳定签名重建、真实 Keychain／TCC 待具体候选和当次授权。76 保持 open，按既有 18 行推进。[当前接续](../../deliveries/p1-coordinator/CURRENT.md) · [候选构建条件](../../deliveries/74-tier-a-development-build/host-and-assets-20261107/APP-BUNDLE.md)
