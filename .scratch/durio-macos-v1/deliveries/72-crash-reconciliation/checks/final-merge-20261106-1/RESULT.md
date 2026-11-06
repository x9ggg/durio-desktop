# 72 最终独立整合：新 Review 阻塞，未快进

本轮独占票树与集成写入权，接续票树 `6b0ec7712a8b25a6be1c13922ddf74edecad7dd0`，按 `--no-ff --no-commit` 合入集成 `81d567df9ff66d88989f32e5e519c63c28eb76df`。自动合并无冲突；没有丢弃双方修改或添加虚假 coauthor。发现新的确定性行为缺陷后停止，集成树未写、未 FF，72 仍 open，73 的前置未解除，A/B 没有新决议或实现。

## 新阻塞与首轮有效 RED

`prior-result-review-red/` 是首轮实际运行的有效 RED：完整目标 `run_manager::tests::recovery::a_prior_result_cannot_be_accepted_while_its_recovered_writer_is_pending`，`TEST_FAILED`，Rust exit 101，无编译失败、超时、信号或源码变化。

夹具复用本票 `left_instance` 与既有旧结果恢复方式，在彼此分离的 tempfile AppDataArea、Workspace、execution cache 构造已退出但 collection=Pending 的 Background Job，并通过 `CoreStore::record_batch_result` 模拟旧实现遗留的历史结果。它不伪造进程已收束，不运行该合成作业。随后通过真实 `Host::start` 重开，隔离自检为 Passed，持久实例仍 Pending，`writes.acquire` 的实际 Workspace 写锁被阻挡。

在上述同一宿主内，真实 `Review::batches` 仍列出 1 个可审阅文件，真实 `Review::accept` 返回 `Accepted`，回读 `change_acceptance` 为 1。预期为 `Refused(NotSettled)`、0 条接受记录、0 个可审阅文件。测试在正常 `host.shutdown` 和退出 runtime 后，对同一事实元组失败，原始诊断为：

```text
left: (Accepted { accepted_at: 1793931878632 }, 1, 1)
right: (Refused { reason: NotSettled }, 0, 0)
```

源码原因：`review::record_result` 已核对 `batch_has_unsettled_writers`，但读／接受入口的 `review::batch_changes` 只凭 `row.result` 存在就返回已收束改动；它没有应用同一持久 Pending 事实。`Review::settled`、`Review::checked` 继承此推断。72 的“历史结果不等于已收束”已约束实际写锁，尚未完整约束展示和接受。该判断独立于身份不明解除入口 A/B，不应等待 A/B 才修复。

新增回归保留在票树 `run_manager/tests/recovery.rs`，未暂存；补丁 `prior-result-review-regression.diff` 与 `handoff-state.json` 保留。没有修改产品实现；不自行修复本票确定缺陷。修复者应同时核对展示、接受、恢复与共享改动读取路径；旧历史结果必须保留，不能清 Pending、伪造收束或放开真实写锁。

## 已通过的检查及适用限制

- `contracts-green/`：87 PASS，4 ignored；Gateway 两个退出调用点、真实 exit 7／有限后代、最后帧／写失败余帧、SIGKILL 重启、新实例、退避表／上限／退避中退出；真实 exit 5 + Pending、连续三次重开、Run／Background Job／用户终端、确认空组释放、已有结果仍保持实际写锁；62 全部 Review 边界与 53 的精确 50 MB、ctime-only 变更、正常捕获／写锁交接。ignored 为既有子进程 helper，不计通过。
- `views-green/`：25 PASS，覆盖 Gateway／恢复说明及价格、费用、用量视图。
- 正常提交 hook 完整 `pnpm check` PASS，形成票树本地 merge `5ef5c92b9802b97982c8fe62f16dc4f696ced638`，两父为 `6b0ec771`、`81d567df`。desktop Rust 747 PASS／18 ignored，其余 workspace 检查零失败；协议、格式、受维护文档、类型与 Clippy 通过。`pre-commit-1.txt` 与 `hook-result.json` 保存原始输出、暂存树一致性和源码 hash。
- 上述 hook 在新增 Review 回归之前完成；它未覆盖新风险，不能把成功提交或原检查通过当作当前候选可整合的证明。当前新增用例为有效失败，未运行第二次完整 hook、未补失败树提交、未 FF。

## 迁移、复用与保留

迁移原文原位为 **75=v33，72=v34**，新增迁移 **0**。前 33 条与本轮集成源逐字节一致，`store.rs` 逐字节等于票树来源；协议与 Gateway／恢复产品源码未改变。最新集成只新增 `review/tests.rs`、RunManager 的 `cfg(test)` 捕获接缝及相关 53 用例，自动合并保留 `manager.recover`、占用状态、`open_batch` 生产路径与测试字段初始化。

据此复用 `restart-fix-20261106-1/migration-entry` 的合成 72/v33 fork `CoreStore::open` 拒绝／快照回滚证据，以及 `merge-20261106-1/synthetic-migrations-2` 的规范 32→34、75/v33→34 和分叉完整 SQL 回滚证据；没有为重取同一证据打开任何真实库。正常 hook 同时覆盖当前升级用例。`merge-audit.json` 核对必要源码、既有 receipt 产物 hash 与迁移顺序；没有追认历史无效变异、强停或首次失败为通过。

`prior-records-preservation.json` 核对本票原 606 份交付文件原字节保留，包括所有原生事故、首次失败与 RED；没有篡改历史结果。README、SYNC 与其他票据逐字节等于本轮集成源，本票正文仍等于票树来源。本轮没有修改任何票据状态或总览。

## 两树及边界

- 集成树 `/Users/nineofour/.codex/worktrees/durio-p1-remaining/Durio-desktop`：干净，HEAD 仍为 `81d567df9ff66d88989f32e5e519c63c28eb76df`，未快进。
- 票树 `/Users/nineofour/.codex/worktrees/durio-p1-t72/Durio-desktop`：HEAD `5ef5c92b9802b97982c8fe62f16dc4f696ced638`，合并已完成；暂存区空，仅 `run_manager/tests/recovery.rs` 新增 98 行回归未提交，本目录证据未跟踪。无 evidence commit，不回退成功 merge 或丢弃失败测试。
- 全程无 GUI、实际默认应用数据、真实模型／凭证、Keychain、签名、TCC、远端或主线操作；所有新建数据库均在独立 tempfile。历史真实默认区事故影响仍未知，本轮没有读取、枚举或修复它。
- 首末仅按 PPID=1 且命令包含本票完整路径审计，匹配均空，未发送额外清理信号，未碰其他工作树或 `durio-probe.sh`。没有组 KILL／probe 清理。

本轮停止在明确产品阻塞，交回集成树写入权；后续先修复新 RED，再按真实受影响范围检查和正常 hook 重核，不关闭 72、不启动受阻 73。
