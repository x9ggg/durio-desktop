# 终端生命周期修复（票 64；关联 59／65／66）

产品候选 `aca3edff6cea09cf51a3705742b3c4535b68e74f`，tree `287fe3de43273b665f5a538f34a049965dc86668`，分支 `codex/p1-review-fix64`。从 `9be731f64c6a071ef3530f75191894a29190d11c` 完成 RED、GREEN 和变异，产品提交前快进到含 63／74 修复的 `5d049b58bb227e990ed011771d55d10cba99efa2`。覆盖 Spec 3–5、Standards 3，待独立 merger 和协调复审，票据仍 open。

| 行为 | 实际入口证据 |
| --- | --- |
| 删除规则与终端派发有确定顺序；撤销成功后不再传新输入 | 同一真实删规则入口。先删除时，终端在原 Workspace 启动，原规则未进入实例且不能写外部合成目录。先派发时，同一个已授权实例实际写出就绪文件，随后被收束；正常记录及停止写入失败两种情况下，新 stdin 均被拒绝。 |
| 启动和重启绑定原 Workspace；同一旧实例最多接受一次替换 | 两个真实 Workspace、真实执行监督器握手与相对路径写入。切换 Workspace 后，新建与重启仍只写原根。两个重启均到达各自握手，最后只有 seq 2 的新实例实际执行；旧实例拒绝输入。 |
| Agent Stop 和用户 Keep 互斥 | 真正的服务 ToolCall 和用户 Keep。Keep 先提交时旧 Stop 被拒且同一 Job 仍应答；Stop 先登记时 Keep 因实际停止请求被拒，停止结果确认后服务不再应答。 |
| 不能用已交出 Stop 或退出中的状态冒充已停止 | 真实控制 Lost、真实监督器退出在宿主记账前被扣留，以及有限协议夹具报告退出而自有组仍 Pending，均为 exit 2；解除扣留后仍保存真实结果。确认实际退出且收束才为 exit 0。 |

修复前 [RED 回执](raw/red/receipt.json) 有 10 项业务断言失败、Stop 先登记的 1 项正控通过；[确切修复前夹具补丁](raw/red-harness.patch)、[RED 二进制](raw/red-binary-sha256.txt) 可复核。修复后 [GREEN 回执](raw/green/receipt.json) 11／0／0，覆盖同一组；[GREEN 二进制](raw/green-binary-sha256.txt) 与 200 项输入哈希可核对。顺序由实际入队前后事件、两个独立握手及可观察写入／服务事实固定；限时只用于测试退出或验证产品对未回结果的等待边界。

原基点 6 个[语义变异](raw/mutations-summary.txt)均为 canonical KILLED，另有 4 个自动位点出现预期业务失败。自动归属位点的[首轮夹具失败](raw/mutator-auto-runs/run.iT8imR/outputs.txt)保留为 INVALID；[单点复跑](raw/mutator-owner-runs/run.DfZrpF/outputs.txt)实际观察到本 Run Stop 被错误拒绝。未把工具缓存计为新执行。变异涉及的三份产品源码在组合候选保持逐字节一致，证据限于所选位点。

组合候选的[插桩邻接回归](raw/coverage/receipt.json) 82／0／0；42 个触及函数的[实测 CRAP](raw/crapper-changed.txt)低于 10，最高 8.1；[dryer](raw/dryer-final-0.8.txt)没有本轮新增的 ≥0.8 重复。正常产品提交的[完整 hook](raw/full-hook.txt) PASS：前端 402、Gateway 48、脚本夹具 130、Rust 1008／0／25 ignored（desktop Rust 876／0／21）。[产品身份回读](raw/product-binding.json)绑定检查前暂存树、覆盖输入、提交及实际二进制。ignored 不计通过。

本次无迁移和 IPC/Gateway wire 变化，未处理另外分配的 Spec 2。仅本机受控 Seatbelt、合成 Workspace、固定 Node/Pi、假上游与有限进程组；未验证原生 GUI/Tier A、真实 Provider/Keychain、签名或默认开发数据。未推送、未合主线、未写 GitHub。详见 [LOG](LOG.md)。
