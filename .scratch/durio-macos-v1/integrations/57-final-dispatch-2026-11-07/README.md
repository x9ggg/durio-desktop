# 57／61 最终 ToolCall 对象修复整合（2026-11-07）

[Spec 第 2 项](../../deliveries/p1-coordinator/review-7dfd-20261107/spec.md)的修复已本地整合至 `codex/p1-remaining`。[57](../../issues/57-scoped-approvals.md)和 [61](../../issues/61-pi-coding-tools.md)保持 open，等待受影响独立复审。

Shell、Pi 文件工具和开发服务 Start 在最终派发锁内先判断生命周期，再核对 Workspace 登记根、工具链和命令声明或继承的临时批准对象。核对通过后记录交出并同步入队。文件写入沿用 M38 首次基线和交出记录事务。旧对象失效时 ToolCall 不交出。[产品交付与证据](../../deliveries/57-61-review-dispatch-2026-11-07/RESULT.md)

## 固定来源与整合记录

- INT 起点 `65a8695ff854559cb1f188447155b7e128b483cb`，tree `f4641b03dfd7ef66e27769e1c26ee103d6a8e6b9`。来源 `codex/p1-review-fix57-dispatch` 固定在 `f42b7d49e8c12f09e5a6d5131a4144999649dc24`，tree `c91daec0f491f5bef34a5ba290508012397911bf`。产品 `b4b4dd72e96585226a651cce7d100f60bd083baf`，tree `d7b4d8988c1901a2063451051510247181f0dda1`，直接基于该 INT 起点。两树起始干净。
- 在独立 sparse 树 `codex/p1-merge57-final-dispatch` 从来源固定点核对 375 个非 `.scratch/` 路径的 Git blob、执行位和实体字节，确认六个产品路径变化。124 份来源交付逐项核对 Git blob、执行位和原件 SHA-256。整合提交只追加记录、更新总览／SYNC／修复索引及两张票的本地状态说明，再以 `--ff-only` 推进 INT。[候选核对](candidate-audit.json)
- 用 APFS clonefile 私有克隆项目锁定的 Node v26.13.0 和 Prettier 3.9.10（57 份文件），核对字节后以仓库入口检查四份受维护文档。整合提交走普通 pre-commit，产品来源保留原普通完整 hook。来源树保留。

## 复用证据及范围

- RED 绑定实际执行 pin `63573bb5cdbe75a13a2dc8fc537e2150d62fb75a`。该 pin 的产品字节与 INT 起点相同。五项真实 Pi／Seatbelt 业务 RED 均出现替换对象的副作用并实际退出 0，Cargo 退出 101。原回执 209 份稳定输入，产品部分仅三处测试路径不同，协调者的首次审计已随来源归档。[RED 回执](../../deliveries/57-61-review-dispatch-2026-11-07/raw/red/receipt.json) · [首次审计](../../deliveries/57-61-review-dispatch-2026-11-07/raw/root-red-audit.json)
- GREEN 的 22 项通过，210 份稳定输入中 207 份与完整 hook 的产品输入一致。实际桌面测试二进制使用 57 的源码与 51 编译的等价平台库，实际监督器使用 51 编译记录；核对八个源码、四份清单／锁和实际构建记录、链接库摘要。首轮绑定脚本拒绝跨树来源的原错误已保留。[GREEN 回执](../../deliveries/57-61-review-dispatch-2026-11-07/raw/green/receipt.json) · [实际链接](../../deliveries/57-61-review-dispatch-2026-11-07/raw/green-cross-tree-platform-binding.json) · [等价依据](../../deliveries/57-61-review-dispatch-2026-11-07/raw/green-platform-equivalence.json)
- 核对六份回执及其 18 份计划／stdout／stderr。四个定向变异均 KILLED，首个空间守卫拒绝单列。实施者用同一 GREEN 桌面二进制导出 LLVM，17 个改动函数的 CRAP 最高 9.0，dryer 在 0.8 未发现重复。普通完整 hook `pnpm check` 通过，Rust 1048 通过、0 失败、25 ignored，Desktop／Gateway／脚本分别 405／48／131。该 hook 的实际桌面和监督器均链接来源树编译的平台库。[源实施日志](../../deliveries/57-61-review-dispatch-2026-11-07/LOG.md) · [普通 hook](../../deliveries/57-61-review-dispatch-2026-11-07/raw/product-hook-result.json)

本次新增验证为静态核对和文档检查。复用的运行证据来自合成数据、真实本地 Pi 和 Seatbelt，覆盖宿主交出时的对象复核。51／63 最终编辑交接及新组合候选仍需各自验证，原路径型权限与外部 hardlink 边界沿用已定范围。GUI／Tier A 和真实 Provider、Keychain、签名、TCC 均未执行。
