# 75 价格与汇率修订顺序整合（2026-11-08）

同一毫秒发生价格或汇率修订时，Attempt 按最终发送登记时已提交且生效的版本计价。首版按生效时刻允许补缺；旧记录缺乏足够的提交顺序时，界面标明价格或换算依据未知。75 保持 open，待受影响独立复审。[责任票](../../issues/75-usage-cost-and-results.md) · [来源结果](../../deliveries/75-usage-cost-and-results/pricing-order-fix/RESULT.md)

## 固定来源和整合

- INT `codex/p1-remaining` 基点 `70eec08b06740e35439b608e6b8c1e0fa6d22a6c`，tree `301bc87ca309f9e17f7dc731bd83707eab8bebb7`。来源 `codex/p1-review-fix75-pricing-order` 干净 tip `ede720a1dd7018bdd2fda7341778980f6d398600`，tree `70bf91e2ad8ecb6547f70e110732eadc16c5f51b`。其直接父提交是固定产品 `1baa4951d3635974d9b87b359541f97ab0001755`，tree `5ec283fefa06242c1d7239a53e52bf5bf5e23cd4`。
- 独立稀疏树从来源无冲突合入 INT。相对 INT 的 12 个产品改动路径以及其余产品路径，与固定产品的 Git blob 和文件模式一致。57 份新增档案的原字节和 Git 文件模式沿用来源，整合前 INT 的其他归档一并保留。合并以暂存文档为输入运行普通 docs-only hook，INT 以 `--ff-only` 推进。
- M1–39 按原分隔拼接的 SHA-256 为 `37a049417ea3d99f3ab6cae53e45acdbd0aa99fd233b244c9dcae3fdcbef4281`，与整合前字节一致。M40 单独追加价格簿时钟和三处可空修订号，既有记录保留未知顺序。控制协议为 v11。[来源日志](../../deliveries/75-usage-cost-and-results/pricing-order-fix/LOG.md)

## 验证及适用范围

- 定向 Node 在原逻辑命中同毫秒重估和迁移前 Attempt 被迁移后修订重估两项业务 RED，早期 GREEN 9/9。最终组合含真实 SQLite 追加、发送登记、事务失败及重开回读回归。[RED](../../deliveries/75-usage-cost-and-results/pricing-order-fix/checks/cost-red/receipt.json) · [GREEN](../../deliveries/75-usage-cost-and-results/pricing-order-fix/checks/cost-green/receipt.json)
- 原普通产品 hook 第三轮通过协议、格式、类型、Clippy 及测试，Rust 1073／0／26 ignored，Desktop／Gateway／脚本 Node 418／48／135 通过。执行时 HEAD 为产品直接父提交 `fbfb6019621d9b4f2c013c56e8c6aeaaaa1df8f1`，暂存 tree 与固定产品一致。核对原始输出与编译记录的 SHA-256、Desktop 测试二进制和 Supervisor 实际别名、各自链接的 Platform／Protocol 库及实际编译输入。整合复用该产品结果，本地合并 hook 仅覆盖文档。[产品 hook 与绑定](../../deliveries/75-usage-cost-and-results/pricing-order-fix/checks/ordinary-hook-3-binding.json)
- 首轮普通 hook 的 `TS2532`／`TS2345` 来自新增测试索引形状，修复后次轮在 8 个 Gateway 用例得到 `NotFound`，缺少该 checkout 的 `target/` 夹具目录。补齐空目录后，第三轮沿用第二轮暂存 tree。生成协议行尾空格的原始差异诊断按归档保存，生成文件由原 hook 的逐字节协议检查验证。[首轮](../../deliveries/75-usage-cost-and-results/pricing-order-fix/checks/ordinary-hook.stderr.txt) · [次轮](../../deliveries/75-usage-cost-and-results/pricing-order-fix/checks/ordinary-hook-2.stderr.txt) · [生成差异诊断](../../deliveries/75-usage-cost-and-results/pricing-order-fix/checks/first-generated-diff-check.txt)
- 同次通过的普通 hook 采集 LLVM／V8 覆盖，16 个新增或修改的产品函数实测 CRAP 1–9，Dryer 阈值 0.8 无重复候选。本轮没有新变异套件。[CRAP](../../deliveries/75-usage-cost-and-results/pricing-order-fix/checks/quality-crapper.txt) · [Dryer](../../deliveries/75-usage-cost-and-results/pricing-order-fix/checks/quality-duplicates.txt)

最终候选待受影响 Standards／Spec 复审。51／63 长 IPC、74 启动、聚焦、诊断导出及 Tauri 回调覆盖和 CRAP 待隔离原生核验。签名、真实 Keychain／TCC 和 76 模型执行等待具体候选及当次授权。[当前接续](../../deliveries/p1-coordinator/CURRENT.md)
