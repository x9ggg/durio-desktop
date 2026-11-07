# 51／73：评审 Spec 6 修复

宿主实际覆盖文件前核对当前 Monaco 的脏状态，即使新编辑尚未落为草稿也会执行既定门控。Quit Review 的“不保存”只记录本轮选择；可以取消或仍为 Pending 时保留已持久草稿，只有 Host 最终提交才按已选修订删除。

- **覆盖写入：**真实 Pi file-write 和 Restore 共用门控，核对请求身份、Workspace owner 与真实目标。核对使用当前已同步更新的模型状态，合并持久恢复材料；重叠 Workspace 的不同 owner 不会被当作“无脏缓冲”，也不授予跨 owner 保存或丢弃。文件写入在真实写入归属、基线捕获和监督器授权准备之后再核对准确模型修订；新增脏编辑进入既定门控，实际保存之后重捕未封存的首次基线。已有批次不重捕。停止、暂停和记录失败均在实际交出前核对，迟到回复不会复活请求。用户三项选择仍无自动超时，落盘与决定分别记录。
- **取消、强退与最终提交：**退出按钮先等已排队的草稿操作；Host 最终命令绑定所选模型的 owner、真实目标与持久修订。SQLite 核对任何条目过时或失败就不删整批。M38 把正常退出证明与删除放在同一事务：准备标记先持久化，只有重开时证明与 token 完全相同才认作干净退出。普通失败仍可取消；显式“仍然退出”沿用 73-A，确实结束，但保留未成功丢弃的草稿并记录错误。

四项 [Rust RED](checks/rust-red-1/receipt.json) 来自原产品 `60db17958cb9b65e3e9a4490fd3212e85e35c84e`：真实 Pi 已在途后命中覆盖边界，真实同 owner／重叠 Workspace Restore，以及已持久草稿在已核隔离子进程强退后丢失。两项 [Node RED](checks/quit-node-red-1/receipt.json) 冻结时间，通过产品 MonacoBinding／Editor／QuitController 验证旧草稿被提前删除；外部 Monaco 模型和持久端为替身。后续 [迟发 RED](checks/rust-late-commit-red-1/receipt.json) 确实在 SQLite COMMIT 报错、且标记临时路径不可写时复现了错误的 Clean 重开。

[M38 二十项定向](checks/rust-m38-green-1/receipt.json)、[64 合流六项正控](checks/rust-int64-controls-2/receipt.json) 与 [107 项 LLVM 运行](checks/rust-coverage-final/receipt.json) 通过。真实 Store／Host 回归覆盖取消先提交、最终提交先取得所有权、晚到 COMMIT 与强退、标记压缩失败但 proof 可核对、无法核实的重开及新修订不被误删。前端定向 149 项通过，补测绑定参数时重跑了相应精确对照。变更函数最高 CRAP Rust 9.0、前端 9.797；所选 2 个 Node 与 1 个 Rust 变异确实被捕获，详见[质量范围](QUALITY.md)。

首产品提交 `12face33b36b69d2ce7449d6bd435d62522ba4f2`，tree `f40187bab432d21eafbdf667744499b831947dc2`；在 q1 壳构建前的普通 [提交 hook](checks/normal-hook-2/binding.json) 完整通过：桌面 404、Gateway 48、工具夹具 130、Rust 1020 passed／0 failed／25 ignored。首轮因未物化的锁定 Codex sidecar 失败；物化后使用原暂存树通过，保留[首轮原件](checks/normal-hook-1/)。

最终产品 `51298c75e1afb4eb438a7e4a5754d8d4554f68b9`／tree `2c09455553cb1815cc11898178d300034728fb77` 补齐[最后交出窗口](late-write-boundary-1/README.md)。从第一次干净回复开始扣住真实基线，尚未落库的新编辑使旧产品实际覆盖；后续覆盖真实用户保存后的基线内容、晚暂停继续、晚停止、实际 SQLite COMMIT 错误和保留已有批次结果。最终普通 [hook-3](late-write-boundary-1/normal-hook-3/binding.json) 完整通过：桌面 404、Gateway 48、工具夹具 130、Rust 1026 passed／0 failed／25 ignored。实际 20 个测试目标及监督器均核对不含 q1 合成账户路径；先前串用 q1 平台产物的运行留作历史，并由正确绑定的运行补证。

旧 [q1 隔离原生候选](native/built-binding.json) 保持冻结且未启动。最终 q2 在同一 guard 4/4、launcher 3/3 的绑定下完成独立打包，普通产品监督器与实际 hook-3 工件字节一致。真实 Tauri／Monaco 操作确认 Review 仍可取消时原草稿仍在、取消后强退能从同库恢复，最终退出才清除草稿并留下 SQLite proof，随后真实重开报告正常退出。取消到强退约 32 秒，400 ms 窗口由自动回归补足。合成 HTTPS 与真实 Pi 的原生 file-write 在目标草稿落库前触发门控，最终选择后真正落盘并保留用户缓冲。见[原生观测与范围](native-q2/OBSERVED.md)。

本交付只修评审 Spec 6。51／73 继续 open，待合流及受影响复审；未宣告父票或 P1 验收。原有原生观察、失败原件、历史归档和边界仍保留。见[过程日志](LOG.md)和[隔离原生方案](NATIVE-PLAN.md)。
