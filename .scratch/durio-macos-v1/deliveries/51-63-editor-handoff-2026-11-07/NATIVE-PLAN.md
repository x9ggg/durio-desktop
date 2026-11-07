# 最小原生复核方案

在最终 74 组合候选上完成一次真实 Restore。先记录候选 commit／tree、实际 App／宿主／监督器二进制 SHA、前端资源清单、平台、bundle ID 及专用应用数据区。使用已获准的本机候选构建方式，隔离 HOME、data、cache 与凭证后端，确认无配置模型且不接触默认 App 数据。等待共享窗口和候选的实际启动条件齐备再执行。

1. 用票 50 的 Workspace 种子和现有 ignored 夹具 `restore::tests::seed_a_settled_batch_for_a_desktop_check`，只对独立临时数据区设 `DURIO_SEED_DATA` 和 `DURIO_SEED_WORKSPACE`。得到含 `edit.txt` 的已收束 Change Batch。保留 seed 日志、批次 ID 及编辑前磁盘哈希。合成批次用于准备，Restore 走实际应用入口。
2. 在真实 Tauri WebView 打开 `edit.txt`，输入唯一的未保存标记。从批次审阅发起逐文件拒绝／恢复。记录实际门控列出该目标与待选期间的磁盘哈希。看到门控即可证明本次宿主收到了真实 WebView 的 Probe 答复，直接调用夹具答复不计。
3. 选择「让 durio 先写，我的缓冲保留待合并」。记录门控关闭、Restore 成功与磁盘 SHA 回到基线。同一 Monaco 缓冲应仍有唯一标记。再键入第二个唯一标记，核对编辑成功，以证明实际宿主写入完成后长 IPC 回执释放了界面。
4. 正常关闭专用实例并回读临时库中的 `buffer_decision`、`checkpoint_restore`、`restore_item` 与实际磁盘。证据包含 UI／AX 时间序列、实际对象、批次与结果 ID、前后哈希及收束记录。若真实写入窗口很短，按观察记录，不把未捕获的短时只读当成已观察。

此方案聚焦本轮新增的真实 Tauri/WebView 异步 IPC。组合宿主测试已用 `dispatch_checked` 与 `before_write` 钉住精确竞态，Chromium 已验证实际 Monaco 重命名的整组延后；两者分别保留。旧 q2 原生证据只适用于 `51298c75` 的旧交接，本方案不重复旧退出矩阵。

本轮只准备方案。执行、候选选择与原生验收由协调者负责。
