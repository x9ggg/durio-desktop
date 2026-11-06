# F2 唯一 Rust 窗口：首失败与释放

结论：**INVALID_BEFORE_CARGO**，没有编译、测试、有效 RED、PASS、K 或 S。最小产品 pin `7511556b`／receipt HEAD `229a5300` 不变；唯一目标为独立 `an_unrecordable_real_pi_buffer_gate_finishes_its_undispatched_tool_call`，业务 NotStarted 断言未改。

第一次按原参数运行保存为 [baseline-1](../bound-7511556b-1/execution-root-1/F2-record-failure-terminal/baseline-1/receipt.json)，`phase: red`，实际 verdict `INCOMPLETE`／exit125／tests `{}`。wrapper 在启动 Cargo 前以 `less than 4 GiB free before build` 拒绝；[原计划 audit](../bound-7511556b-1/execution-root-1/F2-record-failure-terminal/baseline.audit.json) 已保存 `INVALID`。这不是 Running 业务 RED，也不是编译失败，不能触发产品修复或进入变异。没有重试。

fresh preflight 记录没有 Rust 进程／该 target handle，可用空间 5,344,477,184 bytes；334 源、21,999 runtime 文件和597链接全匹配。真实 Cargo／rustc 路径、版本和可执行 SHA 在 toolchain-identity.json。原 false binding／seal／rootauth／环境、激活 binding／rootauth／环境分别保留；activated binding 和实际非秘密环境 hash 已与原 receipt inputs 精确核对，见 outcome.json。没有环境注入或实际证书／信任修改。

共享 target 唯一 Desktop test hash 为 `3dc79e5bfb07947a`，原二进制／`.d`／4份普通 fingerprint 原件以私有 APFS clone 保留并逐 SHA 匹配；仅临时移除该测试 fingerprint hash 以要求普通 Cargo 从当前 worker 编译。因为 Cargo 从未启动，释放时已按原字节恢复这一 hash，6份原缓存 SHA 全部匹配。原始大文件留在本地 ignored desktop-cache-before，未加入 Git；manifest 保留完整绝对路径、原件身份与 SHA。protocol／supervisor 只核对 `017b` 到 `7511` 源字节无差异，没有独立重建或使用它们的运行结论。

[release.json](release.json)：UTC 2026-11-06 22:14:32，fresh Rust进程0／target handle0，lsof exit0，独占0700短根identity不变且为空。没有 Cargo test/build子进程、fixture、Gateway、Supervisor、FakeUpstream 或合成业务数据被创建，没有清理信号。binding 及 rootauth 已撤销当前窗口，runtime_authorized=false。release时空间4,324,102,144 bytes；实际拒绝时的精确bytes没有记录，保留wrapper原始事实。Rust窗口已明确交回root，优先73。

`cargo_started=false` 指被测Cargo test/build子进程未启动；此前已授权的 `cargo --version`／`rustc -vV` 身份查询实际执行并保存，不能表述为从未启动任何Rust工具程序。
