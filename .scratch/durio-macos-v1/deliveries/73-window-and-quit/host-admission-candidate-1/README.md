# 受理与握手候选：12 个定向 GREEN

本候选基于已接受的两项新业务 RED，以及先前六项 RED / 两项直接对照 / 两项 Terminal RED→GREEN。169 份当前输入原字节在 `source/`，`binding.json` SHA 为 `4d517d06523eee56032267bb38659714102f32fca4e9647fd755eb5fd9c4daf9`。`plans/` 共 12 个 exact GREEN 和各自 exact list；首 list 带实际 Cargo artifacts JSON。此候选尚未编译或执行测试。

功能修复只涉及三个文件：

- `relay.rs` 在读取正文的第一次 await 前取得 Admission；首次发送和同一逻辑调用的全部 retry 保留这个 ticket。cancel 只允许新请求，旧等待调用不能读当前 accepting 重新入场。已经决定发出的 Attempt 继续如实记录。
- `lifecycle.rs` 把 Admission 的同锁 epoch 校验集中到 `decide`，现有 String-result `commit` 只展开它，不改变 Terminal / Run 原 ticket 的语义和锁序。
- `host.rs` 用同一 CoreStore 锁读取全部已登记 Workspace，再读取各 Workspace 真实终端记录；只把当前未结束实例投影到 quit review，附真实 Workspace 根、实例 ID、命令和停止请求状态，不切换 Workspace 或停止资源。这是两 Workspace 终端 RED 的最小修复；Run / ToolCall / Job、已结束但 Pending 且未解除的对象、Model Attempt 等完整投影仍待下一行为切片，不能称完整退出实现。

随后只对本票 27 个 Rust 源文件做 `rustfmt --edition 2024 --config skip_children=true`，19 个输入字节有变化；未运行 Cargo/rustc/test 或访问 target。格式化前后 SHA 在 `checks/static-rust-format-1`，旧 RED 原字节未改。当前 tracked diff 与未跟踪 source 一起保存，不能声称与 HEAD 树相同。

root 当前协调门槛为有限批次逐 build 复核 >=4GiB（替代先前 5GiB 门槛），执行前核对无 Rust 和 target handles / 169 源与实际运行依赖 / 无环境或 helper 注入。固定 Node 直连 evidence，`PNPM_CONFIG_VERIFY_DEPS_BEFORE_RUN=error`、jobs2 / incremental0 / threads1。原 source/worker 和所有首失败保留；编译、资源或超时错误不当业务结果。本 12 个 FQN 的既有 exact list 资格可复用，只在首 list 记录当前候选实际 Cargo artifacts / worker；不为同一冻结 worker 重复另外 11 次 list。读取每项实际 stdout/stderr；完成即交回窗口，不自动 full/native。

上一窗口结果索引在 `checks/admission-next-two-red-results.json`：两项自然101的业务失败、两个 exact list PASS，12 份 raw SHA 与169输入前后稳定。release-5 的无 Rust/target handles 与当前 source 尚未修时的核对另存。normal platform 源没有功能修改；合成 home/Keychains 与已批准内存 localhost TLS 边界沿用。
