# 72：历史结果不能解除未决 writer 的审阅门禁

接续 `5ef5c92b9802b97982c8fe62f16dc4f696ced638`，只修改本票树；保留原 98 行 Review 回归的原始 diff、同名行为与 `final-merge-20261106-1` 全部证据。本票保持 open，解除入口 A/B 仍待用户裁定，73 前置不解除；未写集成树、README、SYNC 或其他票，未推送、未合主线。

## 修改与共享边界

- `review::batch_changes` 在结果存在后，复用 `CoreStore::batch_has_unsettled_writers` 核对当前持久 writer 事实。未决时返回 None；批次与历史 result 元数据仍保留，展示为空、Diff 不可用、文件与整批接受拒绝 NotSettled。
- `Restore::selected` 对共享读取的 None 返回 NotSettled，避免把历史 result 的存在当成可恢复断言。保持已有 ToolCall Pending→StopPending、实际 Run／Job 写锁→WriterActive 的拒绝优先级，未触碰停止／恢复时间边界。此交叉变化须由票 63 后续 merger 保留核对。
- 生产改动仅上述 2 个函数；没有新增 SQL、迁移或协议。`store.rs`、`store/recovery.rs`、Gateway 与协议源逐字节不变，75=v33／72=v34 保留原文原位。

## RED → GREEN 与检查

- 原首 RED `final-merge-20261106-1/prior-result-review-red` 保留；本轮 `prior-result-red` 独立真实复现同一失败。重开后 Job 为 Exited+Pending、实际写锁仍保持，但 Review 显示 1 文件、接受成功并新增 1 条接受记录。共享 guard 后 `prior-result-green` PASS。
- `restore-prepare-red` 是另一首轮有效 TEST_FAILED：无内存 lease 的真实 Restore::restore 因持久 Pending+历史结果在 selected.expect panic。安全返回后 `restore-prepare-green` PASS；拒绝不写盘、不生成恢复记录。
- `prior-contracts-green` 5 PASS：三类 Exited ToolCall／Run 终端／Job+Pending+历史 result，覆盖真实 Host、实际写锁、展示／Diff、文件与整批接受拒绝、原 Restore 拒绝原因和零副作用。空组正例只用自有 `/usr/bin/true` 正常退出并 wait，Host 核实收束后，三类 writer 均可正常展示、接受与恢复，历史结果的身份和捕获时间不变。该正例为实现后边界检查，不冒充首 RED。
- `contracts-coverage` 58 PASS／3 个既有 helper ignored，覆盖 Review、Restore、store／Host 恢复和正常 Pi 工具批次入口。当前 LLVM 报告在 `coverage-lcov.info`；改动函数 CRAP：batch_changes 6.0（100%）、selected 5.0（95%）；dryer 0.8 无重复。
- mutator 对新增 guard／let-else 自动扫描 0 个可变异点。独立常规文件副本中，移除读取 guard、取反 guard、还原 Restore panic 三个定向点均经同参数、同范围、先行通过基线与同目标失败诊断比较为 KILLED。恢复副本后 5 PASS；无超时、强停或信号，产品文件 hash 不变。见 `manual-summary.json`、`compare-*.json`。
- 正常提交 hook 完整 `pnpm check` **PASS**，产品提交 `593148ee4e3ad4715edf36e6ed3f459da1c35937`（父 `5ef5c92b`）。desktop Rust 752 PASS／18 ignored，其余 workspace 零失败，协议、格式、文档、类型与 Clippy 通过。`pre-commit-1.txt` 保存完整原始输出，`hook-result.json` 核对提交树等于检查前暂存树、产品源码 hash 一致、无虚假 coauthor；真实 Keychain 用例保持 ignored。

## 保留与限制

`preservation-and-scope.json` 核对接手前 633 份本票交付文件逐字节不变，含全部历史事故、首次失败、无效变异与本次最终整合首 RED。原生默认区事故影响仍未知，本轮没有读取、写入、枚举、修复或启动 GUI；没有真实模型／凭证、Keychain、签名、TCC 或远端操作。全部新数据库、Workspace 与执行缓存为独立 tempfile；合成终态不被描述成实际运行该合成命令的证据。

`orphan-audit-before-hook.json` 与 `orphan-audit-after-hook.json` 按 PPID=1 与完整本票路径筛选，匹配均为空；没有额外清理信号。确认不再使用后，仅删除本轮自建的可再生常规文件变异副本与临时指标根，原始 diff、回执、LCOV 和 edn 均已归档。动作记录见本目录 `LOG.md`。由新的独立 merger 最终核对并 FF，本轮不自行整合；票 63 合并时须保留上文 `Restore::selected` 的安全拒绝。
