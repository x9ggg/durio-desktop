# 62／74 重命名审阅和 Tier A 后续修复整合

日期为 2026-11-08。两票保持 open，等待受影响的独立 Spec／Standards 复审和最终原生核验。

## 产品行为

- 62 的批次卡片、整批接受和 Inline Diff 使用重命名源和目标的当前观察。宿主从登记的 Workspace 根核对两侧对象身份和版本，任一侧变化都会使旧决定过时。接受记录的版本 JSON 增加可选的源观察，旧目标单侧决定仍可读作历史，当前接受状态需要两侧匹配。[62 交付](../../deliveries/62-version-bound-review/rename-pair-20261108/RESULT.md)
- 74 在监督器控制 socket 建立失败时继续注册工作台和诊断。已有 Run 可查，用户文件可保存，隔离门控拒绝新 Run 和 Terminal。Stage 校验核对生成配置的真实 bundle source 映射。Host 就绪后每小时清理 mtime 超过七天的诊断日志。[74 交付](../../deliveries/74-tier-a-development-build/final-repairs-20261108/RESULT.md)

## 固定候选

| 角色 | Commit | Tree |
| --- | --- | --- |
| 整合分支起点 | `4a30d04e2e104bdbe27a0af0da2494f61032230a` | `bce3164eaeb07be12f447dd2f8a4bc7ff18584f0` |
| 62 来源档案 | `c78fe0e1c618c552ae8027d3aa70bb34d1bcbd8b` | `7947ca3aba1f0148a13666790ed36782cc66f7b3` |
| 62 产品，含 74 修复 | `af5b1966515abf2cf148853dc91db44514e32b63` | `a9113f75fa89fb39f5607a33fedceaee92b2c3e8` |
| 74 产品 | `4b4e0db9665178d3529c825ed0016d114ee3eaf7` | `6f9b29e03fb71a47050c2b2044a29c676a4bbbb9` |

共同父 `c1d5e72dc4866004564d4f6d440acc72ffa1acfd` 已包含 51 与 70 的产品修复。独立稀疏工作树从 62 来源无冲突合入整合分支，增补记录前的 tree 为 `8de36f433185761aa62d1e19d9e6a507a2c17564`。与通过普通产品 hook 的 `af5b1966` 相比，整合差异仅在 `.scratch/`。74 的八个文件在两次产品提交的 SHA-256 一致。本组无 SQL 或迁移变更，兼容 DTO 与接受记录的可选字段沿用 `PROTOCOL_VERSION = 11`。[静态审计](static-audit.json)

## 复用的验证

| 产品 | 回归 | 普通产品 hook | 变更函数质量 |
| --- | --- | --- | --- |
| 74 | Stage 1 RED → 1 GREEN。Host 2 RED → 3 GREEN，含实际 Supervisor 自检正控。 | Rust 1083 通过／26 ignored，Desktop、Gateway、脚本分别 418／48／136 通过。 | 同次 hook 中 `Host::start_in_account` CC 8、覆盖 97.7%、CRAP 8.0，`fail_run_startup` CRAP 2.0，日志、Stage 与 Supervisor 变更函数均低于 10。Dryer 0.8 无候选。 |
| 62 | 宿主 3 RED、前端 1 RED，最终宿主 3 GREEN、前端 11 GREEN。 | Rust 1086 通过／26 ignored，Desktop、Gateway、脚本分别 419／48／136 通过。日志同时命中 74 的 Stage 与三项 Host 用例。 | 定向覆盖中变更函数最高 Rust CRAP 9.0、TypeScript 6.1。Dryer 0.8 命中既有的两个不同枚举文案 switch。 |

74 的首轮普通 hook 触发 Clippy `cloned_ref_to_slice_refs`。早期 Stage 的协议 TypeScript 输入随 51 变化，最终普通 hook 重新执行同一 Stage 用例。Host 保留用例的 RED 有开发 helper 缺失诊断，宿主已就绪且 Gateway 已连接，业务断言仍见三类旧归档未清。整合回读核对了这些原件、成功 hook、覆盖绑定及归档内容。[74 行动原件](../../deliveries/74-tier-a-development-build/final-repairs-20261108/ACTIONS.md) · [文本归档](../../deliveries/74-tier-a-development-build/final-repairs-20261108/checks.tar.gz) · [归档 SHA-256](../../deliveries/74-tier-a-development-build/final-repairs-20261108/checks.sha256)

62 普通 hook 原始 JSON 为 PASS、`exitCode: 0`，提交树与暂存树一致。外层 zsh 的 `read-only variable: status` 发生在产品提交完成后的状态采集。整合按原压缩包 SHA-256 回读回执、hook、编译绑定及定向覆盖清单。压缩包原件保留。[62 行动记录](../../deliveries/62-version-bound-review/rename-pair-20261108/LOG.md) · [原始压缩包](../../deliveries/62-version-bound-review/rename-pair-20261108/checks.tar.gz)

74 归档包含 80 份文本成员，逐份读回匹配原始字节。三个冻结二进制、合并 profdata、LLVM 和 V8 原件共 157 份，留在 `/private/tmp/durio-p1-repair74-20261108-iSYfiS`，按绝对路径记录 SHA-256。早期 Host RED 的实际编译来源与当时二进制身份保留在原绑定记录中。[私有原件清单](../../deliveries/74-tier-a-development-build/final-repairs-20261108/private-assets.sha256)

整合使用普通文档 hook，复用上述产品检查。53 独占共享验证窗口期间，本次整合的检查限 Git 差异、原件回读和文档。原生壳仍在构建前准备，四个 Tauri 回调 `setup`、`setup_window`、`claim_instance`、`export_diagnostics` 的 unit 覆盖缺口等待同一次最终原生 LLVM 采集。稳定签名、真实 Keychain／TCC、真实 Provider 和默认数据区的边界以具体候选及当次授权为准。[既有 unit 覆盖](../62-74-host-review-2026-11-08/README.md#质量和剩余核验) · [当前接续](../../deliveries/p1-coordinator/CURRENT.md)
