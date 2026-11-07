# 61 第一次组间暂停

`wire-output`、`wire-overlap`、`F2-choice` 的三个 baseline 均 PASS。新增四个有效 K。rm88 和 rm89 拒绝了真实 Pi 获取已持久化的读取结果。r27 误接纳了夹具经真实 socket 注入的重叠 step 1。r28 使实际门控登记引用错误的 Run 身份，触发外键失败并保留磁盘原字节。七份 receipt、实际二进制 SHA、租约、资源审计及四次精确恢复已绑定产品 `01b4ce0d593543a70d7c121e54b92dca05ebcc98` 与 receipt HEAD `03e330fe5508642eececf34a3b7c36aabe9f96d0`。[原件与源适用性索引](source-applicability-pause-1.json)

04:04:09.856643 UTC 的组间盘点读到 3,836,628,992 bytes，低于 4 GiB 开跑门槛。04:04:38.848531 UTC 释放时已恢复原 false binding，Rust 进程和共享 target 句柄均为 0，短临时目录为空。释放检查测到可用空间回升到 5,092,302,848 bytes。下一组从 `wire-nonread-edit` 开始，余四组八点等待 root 的新独占窗口和当次资源核对。[释放检查](F2-choice/release.json) · [root 原签发索引](root-issued-index.json)

盘点中共享 target 的普通文件分配共 6,092,242,944 bytes。主要为 `debug/deps` 3,030,286,336 bytes、`debug/incremental` 2,686,672,896 bytes 和 `debug/build` 350,429,184 bytes。本窗触及的 `debug/deps` 文件分配合计 266,686,464 bytes，包含当次选中二进制 73,998,336 bytes。已列出的十一份 `.rcgu.o` 合计 152,133,632 bytes，是可重新编译的链接对象，七份 receipt 的选中 executable 均指向链接后的二进制。旧 incremental 和 build 目录本窗未见修改或创建的普通文件。原件分配约 3.72 MB。当前缺少窗口前逐目录分配快照，卷上自由空间变化无法归因到共享 target 的净增长。盘点为只读。[空间盘点原件](space-inventory-after-F2.json)
