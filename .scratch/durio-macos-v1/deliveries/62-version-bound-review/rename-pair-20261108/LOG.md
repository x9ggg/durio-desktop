# #62 重命名审阅修复记录

- 以 `c84e0ce326f749872b528e1970989f1f6ed6c617`（tree `8330c02fae97758d2fa049d0699832b9c4361fe8`）建立独立 sparse 工作树。复核最终 Spec 第 3 项、票 09／62、既有对象身份与 Restore 交接。按锁文件核对依赖来源，克隆并通过 Node／Codex 运行时校验。
- Node 复现卡片逐文件、整批、Inline Diff 都漏传源路径。先保留 [RED](node-red/receipt.json)，添加投影后取得[初步 GREEN](node-green/receipt.json)。此后调整源路径换行与版本展示，最终投影留待协议生成后的受影响检查。
- 宿主实现前仅增加三项 Review 入口回归。共享 Rust 窗口实跑 0 通过、3 业务断言失败。目标不变时，旧视图仍接受已重建源，变过的源仍继承已接受，旧目标单侧记录仍显示已接受。[RED](host-red/receipt.json) [实际二进制和平台绑定](host-red-binding.json)
- Rust 窗口于 20:05:19Z 交回。静态补齐源路径的当前观察、请求和版本 JSON；宿主以批次记录的原路径取观察，接受和持久读回复用匹配规则。旧缺源记录继续可读，只有双侧匹配的决定适用。检查点版本与恢复入口仍复用原有数据形状。
- `git diff --check` 与单文件 rustfmt 核对。dryer 0.8 仅发现既有不同枚举的文案 switch。首 checkpoint 的附加 Codex 哈希使用了错误的 `bin/codex` 路径，命令返回 `No such file or directory`，保留 [部分回执](CHECKPOINT.txt)。从现有 vendor 布局重取 [完整 checkpoint](CHECKPOINT-final.txt)。

- 下一轮以已验证的 `4b4e0db9665178d3529c825ed0016d114ee3eaf7`（tree `6f9b29e03fb71a47050c2b2044a29c676a4bbbb9`）快进。重放前后补丁留档。两边唯一共同修改的 Rust 协议文件分别涉及 Save As 与 Review，补丁无冲突。执行 `pnpm protocol:gen`，生成的协议通过差异核对。
- 最终组合上同次取得 Node 11 项和宿主 3 项 GREEN 及覆盖。实际宿主程序及其平台 extern 都匹配编译记录。将插桩二进制、profile 和覆盖导出冻结到本树，报告仅评估本次改动函数。
- 通过正常 pre-commit 跑完 `pnpm check`，产品 `af5b1966515abf2cf148853dc91db44514e32b63` 的 tree 与暂存 tree 一致。提交已完成后，外层 zsh 写状态文件时遇到只读变量 `status`。保留该诊断，使用原始 hook PASS、Git 提交及编译产物日志读回。Rust 窗口于 20:49:25Z 交回。
