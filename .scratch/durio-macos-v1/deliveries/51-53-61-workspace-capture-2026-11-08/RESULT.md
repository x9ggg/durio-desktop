# 51／53／61 首次 Workspace 基线修复

本地产品 `beab473c843141095dfd9072c707ba3d6a951ee2`，tree `8df9cd8c5d310b845fdd777d43aa31283d435315`，分支 `codex/p1-review-fix53-workspace-capture`。直接父 `266841415c058cc659a884392944feb541ff4c0b` 保留 INT 文档，产品基于已验证的 `af5b1966515abf2cf148853dc91db44514e32b63`。

普通保存、另存为与文件树操作按已登记的真实 Workspace 路径和目录身份协调。扫描申请先登记，再等此前开始的重叠磁盘操作完成。扫描由实际阻塞任务持有至读盘和版本核对结束。之后等待的用户写入可以继续，派发沿用已有目标交接。未保存编辑保持可用。扫描之后的磁盘变化沿用既有批次来源和恢复规则，外部程序与 Terminal 仍在这项协调的范围之外。

| 检查 | 结果 |
| --- | --- |
| 首份夹具记录 | Editor 缺真实磁盘冲突，未进入竞争，保留原件。[01](checks/01-red/receipt.json) |
| 业务 RED | 真实 Pi 与整批 Restore 完成，另存文件的基线与恢复后均为空。另存实际保存成功，源草稿已经清理。[02](checks/02-red/receipt.json) · [编译绑定](checks/red-02-binding.json) |
| 定向 GREEN | 同一用例 1/1，通过真实 Editor、Pi 和 Restore。嵌套 Workspace 的 B 在首基线与恢复后均为完整用户字节，A 恢复原内容。[03](checks/03-green/receipt.json) · [编译绑定](checks/green-binding.json) |
| 正常提交检查 | 协议、格式、类型和 Clippy 通过。Rust 1087 通过、26 既有 ignored；Desktop 419、Gateway 48、脚本夹具 136 通过。[实际绑定](checks/normal-hook-binding.json) |
| 同次质量 | 改动函数 CRAP 最高 9.0，Dryer 0.8 无候选。覆盖命中捕获等待既有发布，用户发布等待正在扫描的分支未命中。[CRAP](checks/quality-crapper.txt) · [Dryer](checks/quality-dryer.txt) |

隔离原生 Tauri 长 IPC 和此候选受影响复审待执行。票据保持 open。[过程和证据](LOG.md)
