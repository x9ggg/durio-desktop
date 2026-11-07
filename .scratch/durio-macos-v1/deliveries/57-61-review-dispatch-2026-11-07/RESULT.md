# 57／61 最终 ToolCall 派发对象核对

产品提交 `b4b4dd72e96585226a651cce7d100f60bd083baf`，tree `d7b4d8988c1901a2063451051510247181f0dda1`，分支 `codex/p1-review-fix57-dispatch`。基于最新纯档案 INT `65a8695ff854559cb1f188447155b7e128b483cb`；RED、GREEN 和变异固定于非档案产品字节相同的 INT `63573bb5cdbe75a13a2dc8fc537e2150d62fb75a`。

回应独立 Spec 2。实际 shell、Pi 文件工具和开发服务 Start 在同一最终派发锁内先核对生命周期，再核对这次授权所用的登记 Workspace 根、工具链对象与依据、声明及实际带入的临时批准对象。对象改变时返回 ToolCall 未执行；继承临时批准的命令即使没重新声明资源也要核对。已登记路径的 Workspace 权限规则、CLT 和系统例外沿用路径语义。

核对成功后才记录交出并同步入队。常规 shell 的交出意图从锁外移入这段；文件写入仍走原 M38 首次基线／交出记录事务。最终核对的拒绝不会执行事务，既有脏缓冲复查、用户 Save 后基线归属、暂停／停止／撤销优先级和 Verification 同次实际工具链证据保留。开发服务在该锁内同步登记并 Spawn，控制动作不改。

| 验证 | 结果 |
| --- | --- |
| [真实 RED](raw/red/receipt.json) · [协调者回读](raw/root-red-audit.json) | 5 项按业务副作用失败：直接临时批准、继承临时批准、文件写入、同名 Workspace 根、同路径 Node 换对象后有效重登记，均实际执行并退出 0。 |
| [实际 GREEN](raw/green/receipt.json) · [平台与监督器绑定](raw/green-cross-tree-platform-binding.json) | 22 项通过，含原对象的阳性对照、真实开发服务 Start、停止／撤销／暂停、shell 记录失败、文件 COMMIT 失败、不误封存及 Verification。平台库和监督器来自 51 相同编译输入的实际 [跨树绑定](raw/green-platform-equivalence.json)，未因路径差异重复实测。 |
| [质量](raw/crapper-covered.edn) · [dryer](raw/dryer.txt) | 17 个改动函数的实测 CRAP 最高 9.0；0.8 无重复候选。静态 mutator 扫描三个语法位点，未声称所有自动位点均已测。 |
| [最终核对](raw/mutant-final-guard-compare.json)、[继承对象](raw/mutant-inherited-object-compare.json)、[工具链比较](raw/mutant-toolchain-comparison-compare.json)、[shell 交出记录](raw/mutant-shell-handoff-record-compare.json) | 4 个独立行为变异 KILLED，逐次原字节恢复。首个 [空间守卫拒绝](raw/mutant-final-guard-space-refusal.runner.stderr.txt) 未启动 Cargo，不计变异结果。 |
| [普通产品提交 hook](raw/product-hook-result.json) · [实际平台绑定](raw/hook-platform-binding.json) | `pnpm check` 通过：桌面 405、Gateway 48、脚本 131；Rust 1048 通过、0 失败、25 既有 ignored。实际 desktop／Supervisor 都链接本树编译的正确平台库。 |

本轮证据来自隔离临时数据、真实本地 Pi 与 Seatbelt、合成模型与工具链；没有运行 GUI／Tier A、真实 Provider、真实 Keychain、签名或 TCC。这里证明宿主交出时的重验，保留既有路径型 Seatbelt 与外部 hardlink 边界，不证明进程启动后的 inode 固定，也不替代 51／63 的编辑器瞬时探测修复。57／61 仍 open，待 fresh merger 合入及受影响独立复审。未推送、合主线或写 GitHub。

[操作日志](LOG.md) · [首次 WIP 接续](RESUME.md)
