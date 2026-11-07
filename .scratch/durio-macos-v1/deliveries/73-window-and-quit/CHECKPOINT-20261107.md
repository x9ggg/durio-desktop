# 73 当前进展（2026-11-07）

73 产品的窗口、缓冲与 73-A 退出实现已完成，代码提交 `28ef9f08f80ad2ad3bbdf7125cf1ffc779639841` 的普通钩子已通过。验收映射、实际结果和适用边界见 [交付](RESULT.md)，交 root 独立评审与整合。票 73 仍 open，未改父票 47/76 或 18 行验收定义。

- 当前工作树是 /Users/nineofour/.codex/worktrees/durio-p1-73-window-quit/Durio-desktop，分支 codex/p1-73-window-quit。原生与最终 Host 前一产品基点 36ea3c89541c29478e8c5d9e31406d8fb9ab0daf，后续集成档案不改产品，最终分支包含 f7f7e4b47ab02a9586ac233d63ca255dc315b0e5。合流 51、55、57、61 的原始日志、受影响控制及 WIP 身份均保留。
- 最终 Host 入口 192 输入的行为 9/9，真实捕获失败先自然 RED 再修；同一锁裁定 cancel/commit，两序及 caller 消失后自主发布通过。已持有真实模型响应的强退、晚写标记失败的二次选择、日志与未知模型持久记录都有自然可核对事实。后二次 force 读 prior 的产品路径只可能在 prior 完成实际工作、发布 Pending 后进入；首次确认即发现 held Attempt 的 force 不读未完成普通收束。
- q2 实际无签名原生 App 的三轮记录见 [原生证据](native-green-2/README.md)。各轮受管 PID 自然退出，空环境入口拒绝。活资源关窗与历史态重开各自归原轮；未冒称 Dock 点击。
- 最终回调拆分后 q3 实际 File 菜单关窗、Finder 确切包重开同 App/Gateway 和原 Monaco 值、Cmd-Q 取消、App 菜单确认保存退出；原始 CUA 摘录和真实每 PID LLVM profile 在 metrics-native-1/observed-1/。q3 未配置模型。
- 后端插桩实际 143 用例通过；最终 quality-3 合并真实 q3、Host 与 gen-ts 计数。221 个新增／改动 Rust 函数均 <10，另有 24 个基线同字节函数保持原高值。DRYER 仅两个旧薄包装；两组实际 CLI 单点变异均有真实业务失败，基线和恢复 PASS。首 Rust 捕获比较 INVALID 原件保留。
- [普通钩子](checks/normal-hook-2/commit.result.json)完成 402 Desktop／48 Gateway／125 夹具／982 Rust 测试，Rust 25 ignored、0 failed。已完成本票所有原生运行，无须启动新 Cargo 或 App；后续仅独立评审和普通整合。

上一阶段原件：[先前 checkpoint](checkpoints/checkpoint-20261107-before-native-and-quality.md)；[实施日志](LOG.md)。
