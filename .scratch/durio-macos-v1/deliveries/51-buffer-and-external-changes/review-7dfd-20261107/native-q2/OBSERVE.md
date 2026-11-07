# Q2 原生操作记录入口

候选只在该轮的 bundle、源、Node/Pi、guard 和受控运行窗口均核对后，由 `python3 -B controller.py run ROUND` 启动。保持 marker 默认 disabled；控制器为且只为它创建的 App 启用，退出后关闭。操作 UI 前确认控制器 `ready.json` 的实际 image 和启动身份及 Host 的实际 data/cache/account 守卫。只操作 `/private/tmp/d51q2/Durio51ReviewQ2.app`，App id `app.durio.t51q2`；不在退出后查询会重开 App 的界面入口。预定先跑无模型的退出场景。

1. `cancel-crash`：实际打开 `/private/tmp/d51q2/workspace`，在 Monaco 打开 `draft.txt`，改成独特内容。使用 `controller.py state cancel-crash durable` 回读同一 core.db 的草稿内容和持久修订。真正 Cmd-Q 后点“不保存”，`state ... review-discard` 核对同一行还在、磁盘仍原样，再点“取消”，`state ... after-cancel`。不输入新内容，`controller.py request-kill cancel-crash` 让原控制器复验唯一自有 PID／启动时刻／image 后强退和 wait。保留取消后到实际 signal 的时间；大于或等于 400ms 时不宣称命中最后 400ms，首次选择后草稿立即还在仍可独立证明。
2. `recover-finish`：同一路径重开，保存实际启动诊断的异常退出内容以及恢复的 Monaco 文本、编辑器目标和磁盘对照。再走 Cmd-Q、“不保存”、确认，等待自然 exit 0，核对只删除明确选择的原草稿，磁盘内容不改，SQLite 有同次最终提交证明。若标记非空，只接受完全匹配同次 id 的 `prepared-quit`；无法核实时不宣称 Clean。
3. `clean-reopen`：回读实际启动诊断所示的“正常退出”，然后正常退出，检查没有新增草稿、结束状态真实。若只完成前两轮，结果如实限定到自然退出与数据库 proof，真实重开由自动层补充。

节点间测试之外，若协调者给合成模型原生窗口，在同一固定候选通过实际工作台发送 held write。Model fake 仅回环 HTTPS，不继承模型或凭证环境，私有证书由壳识别。只有观测到实际门控出现时还没有该目标草稿才算原生 pre-debounce 命中；否则保留普通原生门控观察，自动层仍是精确相位证据。

实际四轮已收束，核对 [原生结果和证据入口](OBSERVED.md)。此文前三步是运行前计划，取消后的同内容新修订和实际约 32 秒强退间隔以结果页为准。合成轮的首严格 TLS 失败、第二轮可核实的门控前草稿为空以及后段独立读回均已保留。
