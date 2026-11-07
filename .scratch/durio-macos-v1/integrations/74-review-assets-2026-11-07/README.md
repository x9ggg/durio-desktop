# 74 Tier A 资源评审修复整合（2026-11-07）

[Standards 9–10](../../deliveries/p1-coordinator/review-7dfd-20261107/standards.md) 的资源清单与临时写入修复已本地整合，待受影响复审。校验要求固定布局的必需资源，Gateway staging 在复制前核对清单内实际存在的 ESM 入口与 Pi 原生模块。NOTICE 与 provenance 从独有临时目录通过 rename 发布，失败清理保留首个错误。[独立交付](../../deliveries/74-tier-a-development-build/review-fix-assets-20261107/RESULT.md)

## 来源与原件

- 集成分支 `codex/p1-remaining` 从 `a4784e9e66010d5f67acf2ae49d66a06f3faa7d4`（tree `adc2fc7087ec17ff67a4df2155257ad67f5a891f`）以 `git merge --ff-only --no-stat` 快进到来源 `fe807a395901c44abf5b24fb1e3ae25c4b49eef1`（tree `7f114138427427ed7eb0b23d6cfaed6004ed9734`）。来源合并 `187ac553395950237ae6e39f192b5f05d1abd6b4` 保留产品与原集成提交两条父边。来源和快进后的集成工作树均干净。[快进原始输出](fast-forward.stdout.txt) · [快进后回读](fast-forward-audit.json)
- 235 个路径中 230 增、5 改，合计 1,048,383 字节。其中 226 份 raw 原件、4 份交付说明／驱动、票 74 和 4 份 Tier A TypeScript 文件。逐项对照 Git tree、两个索引、来源与集成实体 SHA-256 及权限。索引原有 235 个 `100644` 保留；118 个来源实体为 `0600`、117 个为 `0644`，按来源权限物化。[逐路径与原始证据核对](evidence-audit.json)
- 实际受测产品提交为 `16a6f9f7b8960ff6e5da0f59852d4c9b1e3bde90`，tree `23d7ba8ef4fb7ff1ebd14cf6a7d043340bafeab4`。从产品到快进后集成树，全部 365 项非档案 tree entry 的 mode 与对象相同。来源工作树的私有运行时和变异 worker 保留原处。

## 检查与适用范围

- 复核了 25 份收据及其 75 份计划／stdout／stderr 原始哈希。资源清单 3 个 RED 经实际校验与 staging 入口触发，含自述空清单、候选删入口并同步删条目、Gateway 输入缺入口。运行时 2 个 RED 读取了相邻合成文件被改写的 NOTICE 或 provenance 字节。各目标的实际 TAP 错误与收据一致。两个 RED 分别绑定旧 staging 或旧 runtime 产品及新增测试；阶段 GREEN 的 11 项属于早期 staging 实现。最终 GREEN 的 24 项（含这五项）及类型检查的 42／109 份输入与产品逐字一致。Gateway 正控使用真实 bundle，前端和监督器使用夹具。[原始资源 RED](../../deliveries/74-tier-a-development-build/review-fix-assets-20261107/raw/stage-red/stdout.txt) · [原始安装 RED](../../deliveries/74-tier-a-development-build/review-fix-assets-20261107/raw/runtime-red/stdout.txt) · [最终 GREEN](../../deliveries/74-tier-a-development-build/review-fix-assets-20261107/raw/resources-green/receipt.json)
- Crapper 精确最高 5.0729（显示 5.1），Dryer 在实施范围及 0.8 阈值下为零。按保存的单点源码、基线和变异输入、同名测试错误字段回读 18 份比较，14 个自动点和 2 个旧路径手工回退有效 K；首次手工两条在预热阶段失败，保留 INVALID。结果适用于本轮测量范围。[质量与变异原件](../../deliveries/74-tier-a-development-build/review-fix-assets-20261107/RESULT.md)
- 复用已实际通过的普通产品提交 `pnpm check`。暂存 tree、两份 patch、16 个 Tier A 索引项、4 个提交文件 SHA-256、固定 Node 和锁文件与原件相符。从原始日志回读 Desktop 402、Gateway 48、脚本夹具 130 项通过，Rust 982 passed／25 ignored，各套件零失败。20 个实际 Rust 测试二进制路径与归档的二进制及 dep-info SHA-256 对应，首次预检退出及后验绑定补正原样保留。本轮使用归档校验，未访问共享 target 的活动产物，也未重跑已适用的检查。[普通产品提交原始输出](../../deliveries/74-tier-a-development-build/review-fix-assets-20261107/raw/normal-hook-2/stderr.txt) · [绑定](../../deliveries/74-tier-a-development-build/review-fix-assets-20261107/raw/normal-hook-2/binding.json)

集成的维护文档由[普通文档 hook 原始回执](docs-hook/result.json)固定。[票 74](../../issues/74-tier-a-development-build.md)保持 open，[73](../../issues/73-window-and-quit.md)仍处于重开。Host 五步启动、74-A 首启握手预算、单实例聚焦、诊断、实际 Tier A 候选和稳定签名重建后的 Keychain／TCC 验收待完成。47 与 76 的接受仍由用户决定。
