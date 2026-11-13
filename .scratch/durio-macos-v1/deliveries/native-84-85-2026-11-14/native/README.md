# 84／85 集中原生复核（2026-11-14）

结论：本轮计划中的原生界面复核全部通过。执行对象是新签名 A，CDHash `5dc67827fde5759064901d19ce05a4d10840542a`，Identifier `app.durio.desktop.dev`，Team `4WSZ5T33CY`。启动前重新执行 `codesign --verify --deep --strict`，exit 0，详见 [签名回读](signature-precheck.json)。未修改产品、提交或关闭票据。

本轮界面操作使用 `cua_repl` 原生 API。Workspace 的 `open -a` 命令经 CUA 操作 cmux 专用终端输入；结束时已关闭该终端。下表时间均为 UTC，对应北京时间 2026-11-14 03:40–03:42。

## 候选、尺寸与前置

- bundle：`/Users/nineofour/Durio-artifacts/2026-11-14/native-84-85/signed/a/durio.app`；候选、源码、签名哈希由 [READY](../signing/READY.json) 及上层构建证据绑定。
- 原生主窗口实测 **1100 × 760**：协调者在 19:41:41Z 使用只读 CoreGraphics 窗口查询记录，owner `durio`、pid `57510`、窗口 `4501`，详见 [window-bounds.json](../window-bounds.json)。CUA 原始截图是 **2200 × 1520** JPEG；本结论不只依赖默认配置或 Retina 倍率推断。
- 数据区沿用 `~/Library/Application Support/app.durio.desktop.dev`，没有归档、迁移或手改数据库。使用已有 `ws-60014fae`、`ws-card` 两个 Workspace 与历史任务。
- 通过 [hold_lock.py](hold_lock.py) 经 `scripts/agent-checks/heavy.sh` 持有同一把重型锁；[取得锁](lock-acquired.json) 与 [释放锁](lock-released.json) 记录覆盖完整原生操作。
- [before.json](before.json)：无 durio 进程；Run 5、ModelRequest 23、Attempt 25。

## 逐步结果

| 步骤              | 操作与观察                                                                                                                                                                                                   | 结果与证据                                                                                                                                                 |
| ----------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------ | ---------------------------------------------------------------------------------------------------------------------------------------------------------- |
| 新 A 启动         | 19:40:04Z 启动，核心库 v40 无需迁移；单实例、隔离自检、Gateway 连接均正常；Gateway 1 次启动，协议 v11，Node v26.13.0。未见权限、钥匙串或信任提示。                                                           | **通过**：[AX](s0-launch.ax.txt)、[截图](shots/s0-launch.jpg)                                                                                              |
| 85：长续作说明    | 选中 `ws-60014fae` 的第 3 轮 Run，续作目标显示原 Task 的第 4 轮。说明自行排成 3 行，「新任务」「加入编辑器选区」各为 1 行，均完整位于发送区内。                                                              | **通过**：[AX](s1-continuing.ax.txt)、[原图](shots/s1-continuing.jpg)、[发送区裁剪](shots/s1-continuing-composer.png)                                      |
| 85：横向滚动观察  | 对原生滚动区向右滚动 1 页。前后 AX 文本逐字相同，截图中发送区与按钮没有横向位移。此项是原生 UI 观察；精确 `scrollWidth`／`clientWidth` 计量由已有 WebKit 证据承担。                                          | **通过**：[探测记录](horizontal-probe.json)、[探测后 AX](s1b-horizontal-probe.ax.txt)、[探测后原图](shots/s1b-horizontal-probe.jpg)                        |
| 85：新任务        | 点击「新任务」，显示「新任务：发送后开始新的 Session／Task」，该按钮变为不可用；两个按钮仍各自单行、无挤压。                                                                                                 | **通过**：[AX](s2-new-task.ax.txt)、[原图](shots/s2-new-task.jpg)、[发送区裁剪](shots/s2-new-task-composer.png)                                            |
| 85：重新选择      | 再次点击原第 3 轮 Run，恢复相同长说明、原 Task 第 4 轮与可用的「新任务」按钮。                                                                                                                               | **通过**：[AX](s3-reselected.ax.txt)、[原图](shots/s3-reselected.jpg)                                                                                      |
| 77 轻量回归：切走 | `open -a <新 A> <ws-card>` 后，工作目录与列表均属于 ws-card；只显示其 1 张 Run 卡，发送区为新任务状态，「新任务」按钮不可用。                                                                                | **通过**：[AX](s4-ws-card.ax.txt)、[原图](shots/s4-ws-card.jpg)、[命令回读](terminal-commands.ax.txt)                                                      |
| 77 轻量回归：切回 | `open -a <新 A> <ws-60014fae>` 后恢复原 Task 第 4 轮与 4 张 Run 卡；长说明换行、两个按钮单行。                                                                                                               | **通过**：[AX](s5-workspace-returned.ax.txt)、[原图](shots/s5-workspace-returned.jpg)、[发送区裁剪](shots/s5-workspace-returned-composer.png)              |
| 正常退出          | 19:42:18Z 通过 ⌘Q →「确认退出并停止活动」。CUA 回读 `App quit`，应用清单不再运行。host 日志 `forced:false`、`problems:[]`；Gateway `57545` 与 supervisor `57534` 均 `OnTerminate`。无残留进程，`run/` 为空。 | **通过**：[退出 AX](s6-quit-confirmation.ax.txt)、[确认截图](shots/s6-quit-confirmation.jpg)、[UI 退出回读](s7-quit-ui.json)、[宿主与进程回读](after.json) |

## 证据边界

- **没有点击发送或发起真实模型请求**。[after.json](after.json) 的 Run 5、ModelRequest 23、Attempt 25 与启动前完全一致。本轮没有编辑 Workspace 文件、修改模型设置、Keychain、TCC 或信任设置。
- #84 的「受理后、Run 列表刷新前」短窗口及再次发送身份，沿用 [集中验收包](../../84-85-acceptance-2026-11-14/README.md) 的确定性 WebKit 7/7 证据；没有声称原生本轮捕获了此窗口。#84 的 Model／Adapter 原因选择、环境地址拒绝和注释保留仍由相应自动化／源码证据承担。
- 460／400 的可选原生观察未重复执行，沿用已绑定候选的 WebKit 测量和布局回归。此次原生主窗口为 1100 × 760。
- 「未见提示」是执行时 UI 观察与启动／退出进程快照，不宣称做过持续 SecurityAgent 监视。
- 原始截图保留 JPEG 字节，裁剪 PNG 仅用于展示。[crops.json](crops.json) 记录源图哈希、裁剪矩形和输出哈希；[capture-notes.txt](capture-notes.txt) 记录截图格式识别及首次裁剪工具缺失，不把工具失败算作产品失败。

原生执行者交回时两票保持 open。随后用户于 2026-11-14 明确接受集中验收结果，授权关闭两票并本地提交实现与证据、暂不推送；协调者已将两票设为本地 `closed／completed`，详见 [上层报告](../README.md) 与逐票 Closeout record。上述原始观察与证据边界保持不变。
