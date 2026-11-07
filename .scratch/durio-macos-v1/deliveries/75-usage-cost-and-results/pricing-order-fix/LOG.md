# #75 价格与汇率修订顺序

- 从集成提交 `1e862b6e7b34fdd31240e2196012127021284a0c`、tree `589758161289604316dca7fd142d58e83fb0ef84` 创建独立稀疏 worktree。依据为 [Q1–Q3 A](../design-question.md#用户裁定2026-11-06经协调者-hitl-转达上文原文保留)及[固定候选评审第 8 项](../../p1-coordinator/review-7dfd-20261107/standards.md)。
- 先保存 [Node RED](checks/cost-red/receipt.json)。9 项中 2 项在原选择逻辑失败。旧代码为同一毫秒先发送的 Attempt 使用 USD 0.0041 和 CNY 0.0328，也会让迁移后的修订为迁移前的 Attempt 重估。测试以固定时间和明确写入顺序构造这两个场景。
- 在 M40 追加统一价格簿修订序列。价格或汇率追加成功才提交其修订号。最终发送登记一次写入当时的修订号、时间和凭证观察版本。汇率在取得 CoreStore 锁后采时。M1–39 SQL 逐字节相同，按原分隔拼接的 SHA-256 为 `37a049417ea3d99f3ab6cae53e45acdbd0aa99fd233b244c9dcae3fdcbef4281`。
- 费用视图先检查生效时刻，再以提交顺序判断修订是否可用。首版按生效时刻补缺。旧价格的保存和发送都在锁内，同毫秒且影响选中版本时显示未知。旧汇率在锁前采时，若历史换算取决于其修订何时提交，则显示未知。升级后的发送可确认迁移前的版本早已存在。新旧记录通过宿主查询视图携带顺序，控制协议仍为 v11。
- [Node GREEN](checks/cost-green/receipt.json) 9/9，含同毫秒两个方向、首版回溯、未来生效及升级兜底。此后微调了未知费用与换算文案，最终候选以普通 hook 的结果为准。
- 新增一项真实 CoreStore 回归。经现有故障注入接缝拒绝汇率插入和发送登记，关闭并重开 SQLite 后回读修订号、历史 Attempt 和未发送事实。现有迁移测试补充对旧顺序保持为空的断言。
- 接入已验证的 #62／#74 产品 `bf9015da753424f5e53476bfb003e4c6621b5cde`。快进守卫先在纯归档分叉退出，检查共同祖先后完成普通合并。合并后的产品字节与该候选一致，#75 的 11 个待提交路径全部无冲突重放。[备份与合并回读](checks/replay-base.txt)
- [协议生成](checks/protocol-gen.stderr.txt)完成。首次 `git diff --check` 报告生成文件保留的行尾空格，原诊断保留。生成文件按 `pnpm protocol:check` 的逐字节结果核对，产品其余改动通过普通差异检查。[首次差异检查](checks/first-generated-diff-check.txt)
- [第一次普通 hook](checks/ordinary-hook.stderr.txt)停在新增测试的 `TS2532` 和 `TS2345`，随后补齐可空索引。第二次已通过协议、格式、类型、Clippy 和 Node 测试。Rust 的 #75 新回归通过，8 个既有 Gateway 用例因独立树缺少本地 `target/` 目录得到 `NotFound`。[第二次普通 hook](checks/ordinary-hook-2.stderr.txt)
- 增加本树的空夹具目录，第二和第三次使用同一暂存 tree。第三次普通 hook 通过，同时收集桌面 LLVM 和 Node V8。实际 Desktop 和 Supervisor 编译输入及链接到的平台、协议文件均已回读，覆盖从同次产物导出。[第三次普通 hook](checks/ordinary-hook-3.stderr.txt) · [实际链接绑定](checks/ordinary-hook-3-binding.json) · [窗口释放](checks/window-release.txt)
