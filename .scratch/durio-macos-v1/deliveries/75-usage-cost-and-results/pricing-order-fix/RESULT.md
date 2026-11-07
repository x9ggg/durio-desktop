# #75 修复结果

产品提交 `1baa4951d3635974d9b87b359541f97ab0001755`，tree `5ec283fefa06242c1d7239a53e52bf5bf5e23cd4`。分支 `codex/p1-review-fix75-pricing-order`。已验证的 #62／#74 产品基线 `bf9015da753424f5e53476bfb003e4c6621b5cde` 与集成提交 `70eec08b06740e35439b608e6b8c1e0fa6d22a6c` 的非归档文件逐字节相同。

同一毫秒里，Attempt 采用最终发送登记时已提交且生效的价格和汇率修订。M40 保留旧数据的未知顺序，首版按生效时刻允许补缺。历史依据无法确认时，界面标明价格或汇率版本未知。服务作用范围、来源和版本仍可追溯。

- Node RED 复现同毫秒重估和升级后修订误用于旧发送，两项按预期失败。早期 GREEN 为 9/9。最终普通 hook 全通过，Rust 1,073 通过、26 ignored，Desktop Node 418、Gateway Node 48、脚本夹具 135 通过。[检查过程](LOG.md) · [最终回读](checks/ordinary-hook-3-binding.json)
- 同一次 hook 导出的 LLVM／V8 覆盖用于测量 16 个新增或修改的产品函数，实测 CRAP 1–9。Dryer 在 0.8 阈值没有重复候选。验证包含合成数据、本机测试和真实 SQLite 保存、最终发送登记与重开回读。[CRAP](checks/quality-crapper.txt) · [Dryer](checks/quality-duplicates.txt)
- #75 保持 open，等待受影响独立复审。首轮类型失败、第二轮空目录缺失和原始生成差异均保留在检查归档。
