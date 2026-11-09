# 76 最终候选运行日志（时间为 UTC，本地 = +8）

对象：最终 A `final-9c8d8c95/signed/a/durio.app`（CDHash `5dfe72ac…`），默认数据区 v40（只追加），Workspace `~/Durio-artifacts/2026-11-09/76-ws-final`。本轮计数：**ModelRequest 27 / Attempt 27**（第 1 轮 16/16，第 2 轮 11/11）；数据区累计 58/58（含上轮 31/31）。

| 时间 | 步骤 | 事实 | 证据 |
| --- | --- | --- | --- |
| 11:15–11:16Z | 0 收尾 | 旧 A′（pid 53974／Gateway 53998）按 ⌘Q →「确认退出并停止活动」退出；无残留进程，`exit.marker` 0 B，host.log `shutdown forced:false`，未发信号 | `shots/s0-01-quit-old-aprime.png` |
| 11:23–11:25Z | E0 | 绑定冻结（`binding/binding.md`）；样本 sha256 `6851c40e…3616`；Workspace 事先不存在、新建为空、非 Git；数据区完整副本 `76-final-data-before`（114 文件 SHA 一致）；执行前计数 Run 1／MR 31／Attempt 31 | `binding/` |
| 11:25:14Z | S1（执行侧失误） | 第一次 Finder 双击：cmux 的 `launch_app` 复用了已有标题同为「a」的 Finder 窗口（`k2ad/a`），实际启动了旧 A′（pid 84353）。发现后立即按产品流程退出（11:25:34Z），未开文件夹、未发任何模型请求；只在 host.log 追加一次 startup/shutdown | `real-run/s1-misfire-aprime.txt`、`shots/s1-00-misfire-aprime-launched.png` |
| 11:25:59–11:26:08Z | S1 | `open -R` 定位到 final `signed/a`（只有 durio.app，无 unsigned-copy），复核 CDHash `5dfe72ac…`、verify 0 后 Finder 前台双击：宿主 84950（ppid 1）、Gateway 84978。五步全 ✓（单实例、数据目录 v40 无需迁移且上次正常退出、隔离自检、Gateway 1 次协议 v11、工具链与登记一致）；无系统提示 | `shots/s1-01-finder.png`、`s1-02-launch.png`、`real-run/s1-*.txt` |
| 11:26Z | S2／K2 产品级 | 设置修订 1、opendesign-p1「可用」「启用」；**读取无钥匙串提示**（SecurityAgent 监视全程 0 命中）。条目由 A′ 创建，A 与 A′ 同 Team 4WSZ5T33CY、cdhash 不同：即重建后不重弹的产品级证据；随后 27 次真实请求也均无提示。工具链沿用上轮登记（与登记一致） | `shots/s2-01-model-service.png`、`securityagent-watch.txt` |
| 11:26:33Z | S3 | `open -a <A> 76-ws-final`（打开请求，单实例转交，未用系统面板）：「已打开并新登记」，Workspace `01a1c00f-58d2-7180-a17c-be95f6157d60`，空文件夹、非 Git；无 TCC 提示 | `shots/s3-01…02`、`real-run/s3-before.txt` |
| 11:27:16Z | S4 第 1 轮 | 前台键入样本原文 97 字符（type_text 回读 verified）后发送。Run `01a1c00f-ffc8-77ff-9190-39bc4e213da8`，中继 `127.0.0.1:60706`，凭证来源「登录钥匙串 opendesign-p1（设置修订 1）」 | `shots/s4-01-input.png`、`real-run/run1.txt` |
| 11:27–11:30Z | S4–S5 | Pi 自选 npm＋Vite＋React＋TS＋Vitest；33 个 ToolCall 全部 exit 0：写入脚手架、`npm install`、`npm test`（13 通过）、`npm audit`、升级依赖后重装、`npm run build`、编辑 tsconfig | `real-run/tool-calls-run1.txt` |
| 11:30:37Z | **首个失败** | 第 16 次 ModelRequest 收到上游 **HTTP 520**（`error code: 520`），Run failed/model「durio-relay API error (520)」。只有 1 次 Attempt：按产品设计 relay 只在连接从未建立时重试，收到 HTTP 响应不重试（`relay.rs` 模块注释）。属上游故障，非产品缺陷；保留原样 | `shots/s4-02-run-failed-520.png`、`real-run/s12-model-requests-run1.txt` |
| 11:31–11:32Z | 裁定 | SendMessage 请示；用户「允许在同一 Task 续作（推荐）」（见 B15 追记） | `binding/binding.md` |
| 11:33:14Z | S4 第 2 轮 | 同一 Task 发「继续完成上次的任务：类型检查、构建并启动开发服务器」。Run `01a1c015-72c1-7308-8f8c-b91e1019aeab`，11 次请求全部 200 | `shots/s4-03-turn2-input.png`、`real-run/run2.txt`、`s12-model-requests-run2.txt` |
| 11:33:39Z | S7／审批 | dev_server 请求「越界访问 · 入站监听 localhost:5173」；11:34:40Z 在产品内「批准」，未存为规则；127.0.0.1:5173 由 Vite 监听（node 90604） | `shots/s7-01-approval.png` |
| 11:35:08Z | S6 | Run completed。VerifyReport（计划 v2）：**有必需条件未验证，未完成**；requirement 待需求审阅／用户验收，script:test、script:build「尚未检查」：Agent 实际命令为 `cd … && npm run test 2>&1 \| tail -30; echo …`，与计划命令不一致，未记为证据。Task 结果率「无可用结果（分母 0）」 | `shots/s6-01-verifyreport.png`、`real-run/tool-calls-run2.txt` |
| 11:35Z | S7 | Run 结束后 Agent 起的 dev server 随之收束（「开发服务器已退出 · 曾在 127.0.0.1:5173 就绪」，被信号 15 终止，停止请求：Run 已结束） | `shots/s7-02-devserver-exited-with-run.png` |
| 11:36Z | S12 | 界面内打开模型调用 #11 的「已保存的请求原文与响应流」：请求为中继收到的应用协议 payload（已脱敏，model `deepseek-v4.1-flash`），响应流逐事件带时间偏移；逐次 usage、参考费用「未知」（不计 0）；Task 汇总「2 个 Run · 21 次请求 · 21 次 Attempt，1 次用量未知（服务商未返回）」（截图时第 2 轮尚在进行） | `shots/s12-01-request-raw.png`、`s12-02-response-stream.png`、`s7-01-approval.png` |
| 11:38–11:40Z | 64 步骤 2–5 | 见 `repair64/README.md` | `repair64/` |
| 11:40:49Z | S8 准备（64 步骤 6） | 终端（管道）键入 `npm run dev -- --host 127.0.0.1`、端口 5173：存储命令 hex 为原样 `--`；Vite 就绪 `127.0.0.1:5173`，无 Unused args。**dev server 为执行者经产品终端启动**（Agent 实例已随 Run 收束） | `repair64/step6-*` |
| 11:41Z | S8 | Chrome 156（claude-in-chrome），`http://127.0.0.1:5173/`（新 origin，初始「还没有待办」）：添加 buy milk／walk dog／read book → 勾选 walk dog → 删除 buy milk → 重新导航：剩 walk dog（已完成）＋read book，保留生效 | `shots/s8-01…03.jpg` |
| 11:42Z | S9 | 文件树（dist、node_modules、src…）；Monaco 打开 `src/App.tsx`（磁盘版本 ffce358e · 1.2 KB）；终端 xterm 输出、ToolCall 输出可查看 | `shots/s9-01-monaco-app-tsx.png`、`repair64/step3-pty-output.png` |
| 11:44Z | S10 | Change Batch（第 1 轮，25 项）逐文件：index.html 查看 Diff → 在 Diff 面板「接受此文件（磁盘现在的版本）」：change_acceptance 版本 sha256 `03a68cc2…` ＝ 磁盘；.gitignore「拒绝此文件（恢复）」→ 文件被删除（基线不存在），checkpoint_restore file 1/1 | `shots/s10-01-diff.png`、`s10-02-accepted-index.png`、`s10-03-reject-gitignore.png` |
| 11:45Z | S11 | 「整批拒绝（恢复）」：.gitignore 已不在（changedSince）→ 整批暂缓，逐项报告 1 冲突＋24 未动；「只恢复无冲突项」→ 24 restored、1 conflict。Workspace 只剩 dist（第 2 轮批次）与 node_modules（被排除）。VerifyReport 恢复后仍「未验证」，无旧证据继承；编辑器提示 App.tsx「已在磁盘删除」 | `shots/s11-01…03`、`real-run/s11-*.sha256`、`s11-restore-outcomes.txt` |
| 11:46–11:48Z | 64 步骤 7–8 | 见 `repair64/README.md`（另存为 `it's--a.txt`、改用的命令） | `repair64/` |
| 11:49:32Z | S13 | ⌘Q → 退出对话框列出仍在运行的终端 `npm run dev -- --host 127.0.0.1` →「确认退出并停止活动」：宿主、Gateway、Vite 全部退出，5173 释放，`exit.marker` 0 B，`shutdown forced:false`，终端资源「实例实际结局与收束结果已登记」。11:49:48Z 复核 CDHash 后 Finder 双击重开：宿主 226／Gateway 254，上次退出 clean、v40 ready、Gateway connected、隔离 passed；第 1／2 轮 Run 历史可查 | `shots/s13-01…03`、`real-run/s13-*.txt` |
| 11:50Z | S14 | 模式法：数据区、执行侧缓存（不含 npm 缓存）、Workspace（不含 node_modules）、本证据目录均 0。按值计数需用户运行 `manual/s14-value-count.sh` | `real-run/credential-leak-counts.txt` |

## 其它观察（不改结论）

- 等宽字体渲染：产品里等宽字体显示的 `a -- b` 看起来像 `a-- b`、`it's--a.txt` 像 `it'ṡ-a.txt`（输入框、xterm、ToolCall 命令都如此）；同一字符串在比例字体（退出对话框、标签、Run 卡片）中显示正常，存储字节为原样 `2D2D`。判断为字体连字／字形问题，非替换；未深究。
- 第 1 轮失败卡片之后，界面还列出上轮（76-ws，另一 Workspace）的失败 Run 卡片；未核对是否属预期的跨 Workspace 历史显示。
- localhost:5173 的旧 Chrome 标签存有上轮应用的 localStorage；S8 改用 127.0.0.1 origin 避免串扰。
