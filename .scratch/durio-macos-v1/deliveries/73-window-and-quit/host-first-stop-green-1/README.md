# 首次停止与取消交错的最小候选

169 份实际输入逐字节保存在 `source/`；binding SHA `b8ea713b8462dc2da2dc3bcfde270da1655da9c7c3a1cbd98de90484d33e0a76`。相对有效 first-stop RED 只改 Host / Lifecycle / Terminals 三个功能源，测试源码未改。尚未 GREEN/Cargo/full/native。

- `Lifecycle.begin_stop_with` 在同一个 Mutex 内关闭受理、推进 epoch，再执行捕获与同步停止受理；普通 `begin_stop` 仍通过同一实现返回原阶段快照。
- Host 在这个临界区内从真实全 Workspace 终端清单捕获旧实例，按具体 ID 受理停止。随后才进入异步 continuation/test seam，之后只读取当前 view；cancel 已赢时不扫描新活动，也不回写旧 Stopping。
- `Terminals.request_quit_stop` 复用已有 `stop_live`，原因明确为“用户确认退出，请求停止实例”；先真实登记停止，再发监督器停止消息。Hub / Gateway 不关闭，失败按真实 Result 返回，不冒充成功。

当前只完成这个取消交错用例需要的同步停止受理；未取消时的 Ready/到期 Pending、Run/Job 等完整 stop-owned、结果汇总、final/cancel 两序和其余记录 Join 继续下一切片。不能从该单项外推完整退出。

原始 RED 是 `checks/first-stop-direct-red-1`：首 artifact list 已完成后空间低于新编译余量，root 批准运行 original target 中 SHA `fbfa8fe7…` 的实际 test binary。使用正常 `supervisor_program`，没有 helper override / 外层 Cargo；归档副本不执行，避免 current_exe 导致错误 target 推导。自然101，正常有限收束与控制面断言均先通过，两个旧对象 stop_requested_at=None 才失败。direct plan / worker binding / 完整源 / 原始 stdout/stderr 保留。

`plans/first-stop-green.json` 按正常 Cargo exact FQN，入口与 direct RED 有意不同，不能声称 same-command；首次 artifact list 用于绑定新候选。另跑原 review/cancel 单项直接对照（复用既有 list 资格），不机械重跑旧12PASS。当前 Rust 窗口属于57正常hook，本候选保持冻结，等待交接。
