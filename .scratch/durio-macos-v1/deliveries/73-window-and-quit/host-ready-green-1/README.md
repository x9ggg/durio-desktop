# Ready：真实结果之前保持等待

来源为 `host-ready-red-1` 的169实际WIP输入，非HEAD树。`checks/ready-red-1/behavior-1` 自然101、单项业务失败：Host.confirm_quit 返回 Stopping 时该真实实例仍为 Running，只有 stop_requested_at，ended_at/collection为空。有限 go、实际 collection、Host.shutdown 与捕获身份结束、非expiry检查都先通过。首失败与worker原件保留。

最小候选只改 Host / Lifecycle，测试不变。确认在同一锁内捕获旧实例ID并同步停止后，读取这些确切实例的真实结束与收束记录；已结束且 Collected，或实际 StartFailed，才视为该实例完成。有界等待到期或读取失败保留 Pending/具体对象与原因。complete_stop 只可更新仍属同一id的 Stopping；cancel 已赢时只返回当前状态，不回写旧状态、不扫新对象。Gateway/Hub与marker保持到最终提交。

当前仅完成终端 Ready 的这一行为接缝；完整 Run/ToolCall/Job/Model Attempt/恢复未决投影、所有写入与后台Join的结束、最终commit/cancel互斥和native仍待后续切片。这里的 Ready 候选不能当作整票退出验收。新的到期/读取失败路径尚无专门行为结论。

`binding.json` 保存169输入的逐文件字节/模式/SHA与原始RED指针；两个RED→GREEN diff保留。GREEN使用正常Cargo exact，first-stop/cancel对照复用同FQN既有list资格；没有重跑旧12PASS、full或native。
