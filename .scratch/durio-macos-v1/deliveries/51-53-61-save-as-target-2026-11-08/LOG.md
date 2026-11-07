# 51／53／61 另存为目标与首次写前基线

- 从 `dc1c5ec721864aa20ad4f5ea53d4cb59f3a1ede9`、tree `9bd62ac8aca8a1e3ac86e168d51d5a9ac2853973` 建独立稀疏工作树，产品字节对应复审候选 `1baa4951d3635974d9b87b359541f97ab0001755`。使用锁定 Node 26.13.0、离线锁定依赖、独立临时 Workspace 和应用数据区、实际本地 Pi 与执行监督器、假上游和合成凭证。只读原集成工作树。
- 在原产品上经实际 Node 编辑器控制器、Monaco Binding 和宿主入口记录两项业务 RED。第一项在真实 Pi 的最终 clean 交接后、排入监督器前触发另存为。第二项在实际监督器启动时保存，并从真实首批次基线回读字节。保存 [输入差异](checks/red-test-only.patch)、[原始结果](checks/01-red/receipt.json)和[实际编译绑定](checks/red-binding.json)。
- 将首次采集放到有效授权、最终编辑器交接之后。普通保存若已受理，现有编辑器探针会等其完成。宿主在解析实际另存目标后，以同一交接状态预留该路径，持有至实际保存与结果记录结束。冲突返回可重试的 `Busy`，源草稿和缓冲保留。
- 首轮[普通提交检查](checks/ordinary-hook.stderr.txt)通过协议、格式、类型、Clippy、Desktop 和 Gateway，在 Tier A 脚本缺锁定 Codex 资产时失败，未执行全量 Rust。13 项失败为资产缺失与后续断言级联。保留外层 zsh 的只读变量诊断；hook 自身输出 `exitCode:1`。从已验证副本补齐资产，用产品 `verifyRuntimes` 读回 [runtime-lock](checks/runtime-lock-readback.txt)。
- 当前卷的大小写别名会绕开缺失目标的字符串键。[同一实际入口的扩展 RED](checks/03-alias-red/receipt.json)在已有真实路径保护的中间版本记录，两个大小写名称仍写到同一物理文件并丢失源草稿。用独占创建得到的对象身份检查实际别名，核对已重叠的同父目录探针。先发布占位事实，再验证并清理本次仍未写入的空文件，随后明确拒绝另存。
- [占位对照](checks/04-placeholder-control/receipt.json)只关闭封存前对该事实的消费。实际首次捕获读到空占位，测试在捕获结束、封存之前清理该文件，随后 ToolCall 越过应拒的边界。恢复标记核对后，观察到占位的写入不得封存该基线。读取当前路径状态在前，读取清理前发布的事实在后。
- 最终仍缺失的 Pi 目标使用宿主现有 Bash 的 `noclobber`。本机[轻量探针](checks/bash-noclobber-facts.txt)验证新建、已有普通文件、大小写别名、符号链接及 FIFO 行为。只依此保护可能并发出现的普通另存占位。既有目标写入沿用原规则。
- 快进到当时集成 `c84e0ce326f749872b528e1970989f1f6ed6c617`。中间仅增加 5 个 `.scratch` 档案路径。组合后的 [定向 GREEN](checks/05-final-green/receipt.json) 4 项通过，输入前后稳定。[集成回读](checks/int-readback.txt)。
- 最终[正常提交检查](checks/final-hook-binding.json)以暂存树 `5f332a8875662ae9294a0d9636c80212d2b2d279` 完整通过。保留实际编译输入、运行二进制和 Platform／Protocol 链接绑定。Rust 和 TypeScript 覆盖从同一次正常检查导出，未为度量重跑用例。
- 档案差异检查报告原始日志和补丁自带的空白，保存原件和[诊断](checks/archived-raw-whitespace-diagnostics.txt)。文字结果单独通过差异检查。
