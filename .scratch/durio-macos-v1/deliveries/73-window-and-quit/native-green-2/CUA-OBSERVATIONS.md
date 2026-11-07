# q2 实际 CUA 观察索引

来源为本轮实时 macOS cua_repl 操作与 AX 返回摘录；并非控制器 label 自行证明 GUI。三轮不同 App PID，按下面分开。时间是 CUA 执行动作时的 epoch ms（有记录处）；非截屏的文字只作原始可见内容摘录。日志、同 PID 和 SQLite/HTTP 原件在相邻 checks 目录。

- **clean-1，App 59386**：第一次 Cmd-Q 后，AX “3 container 退出 durio”“7 container /private/tmp/d73q2/workspace/exit-first.txt 有未保存的修改”“10 button 保存”“11 button 不保存”“12 button 取消”。点击取消后的同一编辑器 “Value: NATIVE73-CANCEL-keeps-real-Monaco”。两脏文件后一轮最新值：输入返回 1794030628089，Cmd-Q 返回 1794030628109，输入动作总历时 245ms。实际逐项保存 first，第二项呈现“已选择不保存当前内容”。实际打开 macOS App 菜单，AX “16 Quit Durio73Green, ID: terminate:”。点击该项后仍见“退出 durio”、该脏文件、不保存、取消及“确认退出并停止活动”。明确确认后只做控制器与磁盘回读。
- **active-1，App 83790**：真实 Run AX “运行中 第 1 轮 durio-fake:kept-dev-server durio-port=45473”。实际 Job “组长 22400”、PTY “组长 43217”与原 Monaco “NATIVE73-SAME-MONACO-after-Dock”。实际 Cmd-W 后另有“406 close button”的 CUA 点击（1794030883646）；随后读到同 Monaco 与原三类资源，控制器同一身份、HTTP 200、无停止字段。这里没有实测 Dock 重开。真实退出面板列出 Run、“模型请求 2，第 1 次尝试”、Job、Terminal。Cancel 后仍是相同活动。首次确认 1794031017448，后见“退出仍有未决对象”、Job/Terminal “实例实际结局与收束结果已登记”、“30 button 返回应用”、“31 button 仍然退出”；明确点后者 1794031037499，无退出后 CUA 查询。
- **reopen-1，App 23395**：实际启动“上次未正常退出（退出标记 83790）”“完整性核对 quick_check 通过”，旧 Job/PTY 的真实退出码 8/7 和已收束，点击原 Run 显示“未记录：宿主退出时仍在进行，结束事实、响应与 usage 均未知”。Finder 对确切受控 q2 bundle Open（1794031177369）是该历史态 App 的原生动作，不能拼接成 active-1 的 Dock 结果。实际历史未决再确认后显式退出。

Dock bundle ID 与路径均 timeoutReached；已运行 Finder 的自建临时 q2 标签 Control-F3 后只返回 Finder 窗口，未观察到 Dock 选择。未归档无关的既有 Finder 状态。
