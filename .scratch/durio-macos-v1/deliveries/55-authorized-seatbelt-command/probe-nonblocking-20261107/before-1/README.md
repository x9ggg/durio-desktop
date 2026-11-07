# 55 probe BEFORE：两项真实基线通过

状态：`BEFORE_BOTH_PASS`。本窗口只构建、绑定和执行两项 BEFORE；生产 listener 仍是原 `std::net::TcpListener::bind`／`set_nonblocking(true)`／立即 accept，没有应用 Tokio 构造补丁，没有 RED／K 或 retired 结论。

- 工作树／HEAD：`codex/p1-55-probe-nonblocking`，`50ce3a7a82bf9bc20ee78633ac4b47346abaf9c8`。
- 实际来源：[source-frozen.json](source-frozen.json)、[cargo-config.json](cargo-config.json)、[toolchain.json](toolchain.json)。163 项冻结输入未变；构建另生成 4 份 Tauri schema，项目证据入口实际核对 167 项且前后相同。
- 构建：真实 Supervisor `cargo build --offline --locked -p durio-supervisor --bin durio-supervisor --message-format=json`、desktop `cargo test --offline --locked -p durio-desktop --bin durio-desktop --no-run --message-format=json`。两者 exit 0、signal null、extra signals 0，实际 compiler-artifact 都是 fresh=false 并指向本工作树源码；原始输出与 process.json 留在本目录。
- 产物：[binary-binding.json](binary-binding.json)。普通 desktop unit 为 `259892bbead69c5d`，自有副本 SHA-256 `7439c633bcfc2adaee69d0024fb548303e86e0d7a71d6c97cdcf6ef2053c8362`；Supervisor 自有副本 SHA-256 `808319956a1efc15d7f803c1b99bd8ec6562810d9b45223c90e6566209f2c55b`。两者为不同 inode 的真实 regular APFS 副本，并保留实际 compiler-artifact 和包含本工作树路径的 dep-info。
- 固定 Node 仅私有复制 `bin/node`／`LICENSE`，来源与项目锁相符；Node SHA `533bd644c5ae0e0ea3a80e433aad16b817447ccba1e1eea701875eac80cb75d4`，实际 receipt 报告 v26.13.0。没有 node_modules、Gateway 或 Pi 运行／复制；PNPM verify deps 始终 error，没有运行 pnpm。继承的 DURIO_TEST_SUPERVISOR 为空，仅由来源守卫将其设为上述实际已构建绑定的自有 Supervisor。

| 用例 | 实际结果与范围 | 原始证据 |
| --- | --- | --- |
| `supervisor::tests::probe::a_queued_loopback_connection_fails_the_real_isolation_self_check` | 1 passed／0 failed／0 ignored，0.45s；该 listener 的真实已握手连接在同 fd 上队列可读，connector joined；真实自检返回原“边界内的命令连上了 loopback”诊断。已登记 Supervisor PID 6467／start 1794015819848708 在业务断言前 not live，tmp empty | [receipt](receipts/queued-positive/receipt.json)、[stdout](receipts/queued-positive/stdout.txt)、[精确计划](plans/queued-positive.json) |
| `supervisor::tests::the_self_check_passes_through_the_real_boundary_and_leaves_nothing_behind` | 1 passed／0 failed／0 ignored，0.12s；真实 Supervisor／Seatbelt 自检 Passed，保留通过后拉起 Run 的检查；只用合成 app-data／account-home（含 Library/Keychains／ProtectedDirs）。PID 40859／start 1794015852202172、40933／start 1794015852271309 在业务断言前均 not live，tmp empty | [receipt](receipts/seatbelt-negative/receipt.json)、[stdout](receipts/seatbelt-negative/stdout.txt)、[精确计划](plans/seatbelt-negative.json) |

两个项目 receipt 的测试进程均 exit 0、signal null、timedOut false、error null；资源 marker 均为 `extra_pid_cleanup=false`。第一次编译、夹具、运行均未出现 INVALID。没有单独 std／Tokio 库测试替代产品检查，没有用 deadline 唤醒制造失败。本次不外推完整通道／日志 Join，仍由 73 负责。

原普通 `3dc79e5bfb07947a` binary／.d／4 个 fingerprint 先保存原字节与 mode。正常 Cargo 为本树生成另一个 unit 后，仅把事先失效的旧 3dc marker 恢复；原六文件全部与快照相同，普通 binary 仍为 root pin `fea091d040910e22154dcbee9c2e912ff8c05a4054b8c5920f92c5eae686df60`。COV `5cfeeb9c232f68c8` binary（SHA `2f9f2e9187bccd770896580d125805b4c9fcc909167d8fd9ef21b8c6604df8e2`）及其 17 个配套文件 SHA 均未变，没有清库／对象／其他 target。

完成核对见 [BEFORE-RESULT.json](BEFORE-RESULT.json)：剩余 7.19 GiB、Rust 进程 0、target handles 0。已向 root 交回窗口，等待下一个产品补丁／AFTER 窗口；没有运行 AFTER、质量工具、全量检查、原生应用或提交。二进制及 target 快照先按本机 regular file 保存供核查，不应全量 `git add` 本目录。
