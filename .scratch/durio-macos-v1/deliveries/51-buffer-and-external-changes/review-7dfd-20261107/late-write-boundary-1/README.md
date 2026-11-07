# 51 后续：不要让早到的干净答复放行后来的脏编辑

第二个真实交错在首产品 `12face33b36b69d2ce7449d6bd435d62522ba4f2`（档案 HEAD `a6ade961e1d3cef0eaae6804ae6efd0e25c5750b`）上复现。真实 Pi ToolCall 的首次实时答复是干净；待真实首次基线读到目标后扣住读线程，再由产品 MonacoBinding 输入未落库的新编辑。释放后原产品收到真实工具结果、磁盘已变成 `WRITTEN_BY_DURIO`，没有问用户。[首 RED](red-1/receipt.json)、[仅测试补丁与源身份](source-vs-pin.json)、[实际执行文件和原件](red-1.binary.json)。

保留早期门控；重新核对放在真实写入归属、基线捕获、监督器握手和授权准备之后。已允许“让 durio 先写”的选择只覆盖同 owner、同真实目标、同一模型实例与修订（或同一持久草稿修订）；新脏版本需再选择。新选择后重新捕获尚未封存的首次基线、重验授权。真实保存成为这次基线，不当作 Agent 效果。已有批次不重捕。派发点复查暂停／停止；首次基线封存和交出意图在同一 SQLite 事务提交，只有 COMMIT 成功才把动作排入监督器。停止或失败释放未封存的本次准备，不伪造基线、交出或结果。COMMIT 后、实际排入前的进程丢失仍按既有保守未决处理。

首次 [GREEN-1](green-1/receipt.json) 未编译成功，读到共享目标里其他工作树的协议产物。仅更新自己三份协议源 mtime，SHA 字节完全一致；此外，实际从 `files.rs` 移除了已不用的 `failed` 导入，整个源并非相同。[GREEN-2](green-2/receipt.json) 实际 11 项全部通过，覆盖首次与晚到新脏、实际保存后基线内容、暂停继续、停止、实际 COMMIT 拒绝及既有批次保留已完成的效果；含 Restore 现有保护与早边界。受测 Host／Gateway／Pi／Supervisor／CoreStore 都实际运行；浏览器模型、Tauri 传输仍用接缝替身。

前端 [149 项](node-green-1/receipt.json) 通过；[最终类型检查](typecheck-3/)通过，保留 [Save 夹具首次类型错误](typecheck-2/)。前端变更函数最高 CRAP 6.0；[Dryer 0.8](quality-static-2/dryer.txt)无候选。初次 Rust [57 项 LLVM](coverage-run-1/receipt.json)通过、1 个既有 ignored。原普通派发包装 CC 10 超界，等价化简暂停分支，另有[窄覆盖四项](coverage-narrow-1/receipt.json)；二者后续被列为历史链接环境。协议生成器使用[自己的实际进程](protocol-coverage-1/receipt.json)检查已生成 TS，未沿用桌面二进制中未运行的生成函数；此独立进程测得 3.0。

普通 [hook-1](normal-hook-1/) 在测试断言的多余 clone 上被 Clippy 拒绝，只改为单项借用。其后 [hook-2](normal-hook-2/) 的 desktop 894 项通过，但平台实测子进程返回历史 q1 壳的账户路径；desktop 和窄 LLVM 已绑实际执行文件也检出相同字串。保留所有结果，并将旧 11 项、旧覆盖和旧变异按不能排除的链接差异限定为历史；不能用输入源码哈希代替链接产物。仅在本工作树触发原平台源／相应测试同字节重编；[同一 workspace 测试目标正控](rebind-platform/positive-workspace-1/receipt.json)通过。[最终普通 hook-3](normal-hook-3/binding.json)绑定产品 `51298c75…`，Rust 1026／0／25，实际 20 个测试目标和普通产品监督器不含 q1 字串。[链接核对](rebind-platform/actual-binaries.json)保留正反对照。

[重新绑定的受影响 LLVM](rebound/coverage-run-1/receipt.json) 59 passed、1 个既有 ignored，确切 [桌面测试产物](rebound/coverage-artifact.json)无 q1 字串；41 个运行时变更函数最高 CRAP 8.011，协议生成器 3.0。按实际 Mutator AST 反转准确模型修订比较，重新绑定的[精确变异对照](rebound/mutation-result.json) KILLED；通过／变异实际执行文件均核对平台字串，源码字节恢复。其余历史质量结果和首失败不覆盖、不重标。

旧 q1 整套 App、worker、guard 测试执行文件、源和已绑定资源保持未启动。为当前构建回收的只有它两个已成功链接产物对应的 32 个本任务专属、无外部硬链接的 `.rcgu.o`，前后 19,156 项范围外元数据和 435 项保护 SHA 一致，实际 [before／after](reclaim-q1/) 保留。

按授权另回收本轮普通 hook-3 已链接且无外部硬链接的 16 个本任务 `.rcgu.o`，保护实际测试／worker 和 q1 产物 SHA。首次[后置断言](reclaim-hook-3.stderr.txt)漏掉 APFS 父目录 nlink 随普通文件个数减少；以原始摘要、恰少的 16 个路径和只读[复核](reclaim-hook-3/after-recheck.json)确认，唯一相差字段是 `debug/deps` 的 nlink 4425→4409，其余 19,173 项摘要在只补回该字段后完全相同。保留首失败，不再执行删除。
