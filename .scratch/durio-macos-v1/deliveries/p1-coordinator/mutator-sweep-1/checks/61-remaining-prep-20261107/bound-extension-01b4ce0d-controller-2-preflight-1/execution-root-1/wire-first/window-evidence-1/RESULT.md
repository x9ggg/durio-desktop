# 61 wire-first 测量结果

产品为 `01b4ce0d593543a70d7c121e54b92dca05ebcc98`，receipt HEAD 为 `03e330fe5508642eececf34a3b7c36aabe9f96d0`。同一精确 FQN 的 baseline 为 PASS。rm52、rm54 各自得到有效 KILLED，均有实际二进制 SHA 和正常资源审计。root 独立回读三个运行和两份比较，接受这两个原位点的 K。61 的十九个待测位点还余十七个。[源适用性与原件 SHA 索引](source-applicability.json)

- Baseline 接纳真实 Pi 的 step 0 读取请求，记录 ToolCall，并向模型返回文件 marker。[原始 receipt](../baseline-1/receipt.json) · [业务、资源和产物审计](../baseline.audit.json)
- rm52 将 step 0 当作后续步骤，查不到已有 ToolCall，观察到 `accepted: None`。业务断言期望 `Some(true)` 并失败。[原始 receipt](../rm52-1/receipt.json) · [审计](../rm52.audit.json) · [比较](../rm52.comparison.json)
- rm54 在新生命周期分支返回拒绝，观察到 `accepted: Some(false)`，实际 ToolCall 未登记。同一业务断言失败。[原始 receipt](../rm54-1/receipt.json) · [审计](../rm54.audit.json) · [比较](../rm54.comparison.json)

两个单点的业务快照都在正常 stop 和资源收束之前冻结。三次 wrapper 正常完成均记录 0 个干预信号。

两次单点执行后均恢复 `run_manager.rs` 的原字节及 mode 0644，并核验全部 339 个 baseline 源文件的 SHA、大小和 mode。两个恢复记录均引用本组适用的已验证 PASS。[rm52 恢复](rm52.restore.json) · [rm54 恢复](rm54.restore.json)

三个运行都保存实际租约原字节，SHA-256 为 `dbea97e829625a46d829fe73ce64ccac8e4ea9f1953b0b59c4b17c334fe2d421`。固定 scope SHA 为 `21f649f33b1e5ecae86e3dc62ff544daaad566e95e5fae19d4bf98dbb3f77f30`，三个审计均回读相同的 semantic SHA 和正常完成事件。协调阶段首写入遇到预留的 false 文件后在写入前退出，原 false 文件与实际租约均保留。[实际租约](root-authorization.raw.json) · [激活 binding](activated-binding.json) · [恢复 false gate 与协调记录](deactivated.json)

2026-11-07 02:52:10.899004 UTC 已交回窗口。fresh 检查记录 0 个 Rust 构建进程、0 个共享 target 句柄、短临时目录为空、可用空间 6,047,277,056 bytes，实际执行 gate 为 false。[释放检查](release.json)
