# 51／53／61 另存为目标与首次写前基线整合（2026-11-08）

另存为和原位重建与受管写入按实际目标仲裁。冲突时返回 `Busy`，保留源标签和草稿。首次 Pi 写前采集进入最终目标交接，收录监督器握手期间已落盘的正常保存，并拒绝封存观察到随后被清理的临时空占位。三票保持 open。[来源结果与范围](../../deliveries/51-53-61-save-as-target-2026-11-08/RESULT.md)

## 固定来源与整合

- INT 基点为 `codex/p1-remaining` 的 `c84e0ce326f749872b528e1970989f1f6ed6c617`，tree `8330c02fae97758d2fa049d0699832b9c4361fe8`。来源 `codex/p1-review-fix51-save-as-target` 的干净 tip 为 `639afe5b07e31dddffb5687cd3f69973a3952ee6`，tree `6b10678dd59304e8cb2d9656e42e24d7f277ca82`。其直接父提交 `453b7826271bbdd2a3210067ffb587c0bc2ee907`，tree `5f332a8875662ae9294a0d9636c80212d2b2d279`，为普通产品 hook 的暂存树，直接基于 INT。
- 从来源建立独立稀疏整合树，核对 14 个产品改动路径及 66 份新增档案。沿用来源提交保留 Git blob、文件模式和档案原始空白。整合提交只维护 Markdown，经普通 docs-only hook，再由 INT 执行 `--ff-only`。[原始空白诊断](../../deliveries/51-53-61-save-as-target-2026-11-08/checks/archived-raw-whitespace-diagnostics.txt)

## 复用的检查与证据

- 最早两项业务 RED 分别读回真实 Pi 覆盖后源草稿丢失，以及正常保存已落盘时封存的首次基线仍过时。大小写别名在中间版触发同一物理目标覆盖。空占位对照只停用封存前对占位事实的消费，实际首次采集越过应拒边界。最终 4 项定向 GREEN。五份收据的测试状态、退出码、输入前后快照与原件哈希均相符。最终 GREEN 的 280 个文件输入与来源产品一致。[RED](../../deliveries/51-53-61-save-as-target-2026-11-08/checks/01-red/receipt.json) · [别名 RED](../../deliveries/51-53-61-save-as-target-2026-11-08/checks/03-alias-red/receipt.json) · [空占位对照](../../deliveries/51-53-61-save-as-target-2026-11-08/checks/04-placeholder-control/receipt.json) · [最终 GREEN](../../deliveries/51-53-61-save-as-target-2026-11-08/checks/05-final-green/receipt.json)
- 第一轮普通 hook 缺少锁定 Codex 夹具资产，Tier A 脚本共 13 项失败，未到全量 Rust。hook 原始输出保留 `exitCode:1`，外层另有 zsh `read-only variable: status`。补齐资产并通过 runtime lock 核验后，第二轮普通 hook 通过协议、格式、类型、Clippy 及测试。Rust 1077 通过、0 失败、26 ignored。Desktop／Gateway／脚本 Node 418／48／135 通过。核对最终 hook 输入及输出哈希、实际 Desktop 测试二进制、监督器别名、各自链接的 Platform／Protocol 与编译源码哈希。[首轮输出](../../deliveries/51-53-61-save-as-target-2026-11-08/checks/ordinary-hook.stderr.txt) · [zsh 原件](../../deliveries/51-53-61-save-as-target-2026-11-08/checks/ordinary-hook-shell-capture.txt) · [最终 hook 绑定](../../deliveries/51-53-61-save-as-target-2026-11-08/checks/final-hook-binding.json)
- 同次检查采集的私有 LLVM／V8 原件按清单校验。变动函数 CRAP 最大 9.0，Dryer 在 0.8 无候选。Tauri `save_file_as` 回调和反向竞争中已打开异名分支未被覆盖命中。[CRAP](../../deliveries/51-53-61-save-as-target-2026-11-08/checks/quality-crapper.txt) · [Dryer](../../deliveries/51-53-61-save-as-target-2026-11-08/checks/quality-duplicates.txt)
- Bash `noclobber` 实测拒绝已有普通文件、大小写别名、符号链接及悬空链接，新文件可创建，FIFO 仍可写。这里只依它保护普通另存占位。[Bash 探针](../../deliveries/51-53-61-save-as-target-2026-11-08/checks/bash-noclobber-facts.txt)

整合的首轮文档 hook 报告 README 表格格式，随后用仓库文档入口格式化该文件。首轮原始输出保留在 `/private/tmp/durio-p1-merge-51-save-as-baseline-20261108-PCIOjW/docs-hook.stderr.txt`。整合未另占共享 Rust 检查窗口。受影响独立复审和 51／63 最终隔离 Tauri／WebView 长 IPC 核验待最终组合。[责任票 51](../../issues/51-buffer-and-external-changes.md) · [53](../../issues/53-change-batch-baseline.md) · [61](../../issues/61-pi-coding-tools.md) · [当前接续](../../deliveries/p1-coordinator/CURRENT.md)
