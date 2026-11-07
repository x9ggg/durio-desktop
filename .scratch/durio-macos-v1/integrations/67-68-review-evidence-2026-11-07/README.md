# 67／68 Verification 证据边界修复整合（2026-11-07）

[Spec 9](../../deliveries/p1-coordinator/review-7dfd-20261107/spec.md) 与 [Standards 5–7](../../deliveries/p1-coordinator/review-7dfd-20261107/standards.md) 的修复及原件已本地快进合入 `codex/p1-remaining`。[67](../../issues/67-verification-plan.md) 和 [68](../../issues/68-verification-and-bounded-repair.md) 保持 open，待受影响独立复审。

- 执行授权和证据共用同次实际工具链核对。VerifyReport 和任务结果率按当前身份重判，同路径替换、重新登记或只有路径的旧证据须重新验证。
- 用户调整与实际检查匹配保留准确命令字节。曾通过的补充结果含 skip 时，升为必需后当前条件未验证，历史结论仍可读。
- 清单和问题面板从已登记 Workspace 句柄读取，普通文件上限 50 MB，本地忽略规则上限 1 MiB。外部链接、特殊文件和不能核实的输入显示为缺口，Workspace 外的 Git 管理文件不参与忽略规则。[实现结果和操作日志](../../deliveries/67-68-review-evidence-2026-11-07/RESULT.md)

## 固定来源与操作

- 干净集成起点 `0f0e1d95cf9ebe92d4ae667ee737dc145328c02c`，tree `3d6a2ab8d06968d58e404531e2d9e258a329d50a`。来源 `f6508c1a70f96d5033809caaa3831599ea87978d`，tree `5ef1ae8d1485b8822387ff6100fee54aa8f1afbf`，第二父提交是固定集成起点。来源已经把该起点的档案合入并保留产品字节。
- 从来源建立私有 sparse 工作树 `codex/p1-merge-67-review-verification`，只物化产品、规范和必要档案。15 个产品路径进入集成树，全部 374 个非 `.scratch/` 路径的 Git blob、执行位及实体字节与实测产品 `3febaaadfcb3d71f1766295cd732d5d9be2c9945`、tree `d424d26a4c988ca6fcbcd47e21d8a9c92d0def15` 相同。
- 145 份新增原件共 1,738,296 B，逐份核对 Git blob、实体字节和 SHA-256，实体权限按来源恢复及核对（92 份 `0644`、50 份 `0600`、3 份 `0755`）。本轮只维护两票、总览、同步记录及修复索引。父规格 47、验收票 76、阶段验收文档及总览的 18 行映射逐字节核对。[候选静态核对](candidate-audit.json)

## 复用的检查与适用范围

- 原始 7 条业务 RED 和 4 项同 pin 正控保留。组合 LLVM 最终 85 项通过、0 ignored、837 filtered。独立核对 12 份回执、36 份计划／stdout／stderr，以及最终 LLVM 与 Rust 变异基线各 208 份输入。最终 LLVM 和普通 hook 各有 Desktop 与 Supervisor 的实际 `--extern` 平台库及 SHA，与 rustc 绑定和已跟踪平台源码对应。[最终回执](../../deliveries/67-68-review-evidence-2026-11-07/raw/final-coverage/receipt.json) · [LLVM 平台绑定](../../deliveries/67-68-review-evidence-2026-11-07/raw/final-platform-binding.json) · [普通 hook 平台绑定](../../deliveries/67-68-review-evidence-2026-11-07/raw/hook-platform-binding.json)
- 复用固定产品的普通 `pnpm check`，退出 0。Desktop 404、Gateway 48、脚本 130、Rust 1,033 通过／0 失败／25 ignored。历史 Node 17 项 GREEN 和 TypeScript 回执分别有 9 份输入随 51 变更，按原候选保留。最终 hook 的 404 项包含同一精确命令断言。[普通 hook 汇总](../../deliveries/67-68-review-evidence-2026-11-07/raw/product-hook-result.json) · [原始 stderr](../../deliveries/67-68-review-evidence-2026-11-07/raw/product-hook.stderr.txt)
- 组合 CRAP 按导出的 8 个产品文件核对受改运行时函数，`task_results` 9.0、`workspace_tasks` 8.011；测试源未纳入此次 LCOV。Rust dryer 在阈值 0.8 无候选。Node trim 变异在独立源上 KILLED，Rust Required skip 变异在最终组合上 KILLED；两个比较各核对实际断言与原件。两组窄变异按各自范围使用。[最终 CRAP](../../deliveries/67-68-review-evidence-2026-11-07/raw/final-crapper-rust.edn) · [变异及限制](../../deliveries/67-68-review-evidence-2026-11-07/RESULT.md)
- 保留首次 LLVM E0599、早期 GREEN 缺直接平台库绑定、普通 hook 后辅助读回错误及后续更正。旧覆盖临时对象维护的父目录 `nlink` 前值未持久化，档案中的前值是根据精确移除数推导。[实施日志](../../deliveries/67-68-review-evidence-2026-11-07/LOG.md) · [维护回读](../../deliveries/67-68-review-evidence-2026-11-07/raw/old-coverage-temp-object-release.json)

本轮新增静态核对及文档检查。私有 Node 26.13.0 和 Prettier 3.9.10 用 APFS `clonefile(2)` 物化并核对 SHA，直接执行 `apps/desktop/sidecars/node/bin/node scripts/agent-checks/documents.mjs`（格式化加 `--write`），沿用正常提交 hook。四份维护文档进入检查，整合报告和修复索引按规则排除。产品检查按固定候选复用，原生验收仍沿用各票范围。[文档检查](docs-check.json)

51／73 的 q2 原生补验仍待完成。47／76 的阶段验收与接受仍由用户决定，本次同步待办限本地记录。
