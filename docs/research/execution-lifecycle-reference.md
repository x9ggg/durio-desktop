# 执行生命周期参考研究

观察日期：2026-10-31，Asia/Shanghai。用于 [会话、任务与终端进程的暂停、终止和崩溃恢复意味着什么？](../../.scratch/durio-macos-v1/issues/10-execution-lifecycle.md) 的 Wayfinder 讨论；这是参考研究，不是 durio 决议、实现或验收。该票尚未进入本隔离研究工作树，故使用本机明确位置。

## 适用范围与证据

- **事实**：第一方文档承诺或所列固定提交的代码行为；代码阅读不等于真实环境验证。
- **推论**：由事实得到的产品问题／边界，不替用户选择 durio 策略。
- **未知**：没有足够公开资料或实验支撑；不以“未找到”断言能力不存在。
- Claude Code 使用当日官方文档；`--resume` 自动 attach 活跃后台 session 的文档门槛为 **v2.1.285**。引擎／supervisor 内部实现闭源，本次未验证其运行效果。[C1]、[C3]
- Codex 使用当日 **CLI 与 App Server 分开的官方接口文档**；未核对特定安装二进制的实现，不能将文档能力直接记为 durio adapter 已支持。[X1]、[X2]
- OpenCode 固定 **v1.19.5 / `810c0eba1a7348036f8bdf61e6632d0c36c6876c`** 与 **V2/dev / `e8238bae9b807b72ecfc75afd3a9fe2e6b07b944`**；后者是本次源码快照，不是 v1 已发布能力。[O0]、[O1]、[O3]

沿用[统一 Gateway 决议](../../.scratch/durio-macos-v1/issues/07-agent-gateway.md#answer)、[权限与安全决议](../../.scratch/durio-macos-v1/issues/08-security-boundaries.md#answer)及[文件改动与恢复决议](../../.scratch/durio-macos-v1/issues/09-file-git-recovery.md#answer)：Accepted 不等于控制已生效；旧 Run 临时授权不跨 Run／Provider 切换；未知副作用不盲目重发；后台 writer 未停止不释放 Workspace 写入归属；文件检查点不是运行 checkpoint；Task／Run／Turn 不做 1:1 映射。

## 对比矩阵

| 接入／模式                           | 中断与停止                                                                 | 继续与恢复的对象                                                                  | 进程与后台工作的边界                                                                                      |
| ------------------------------------ | -------------------------------------------------------------------------- | --------------------------------------------------------------------------------- | --------------------------------------------------------------------------------------------------------- |
| Claude Code 普通交互 CLI             | `Esc`／`Ctrl+C` 中断当前工作；`Ctrl+Z` 是 Unix 进程挂起；`Ctrl+B` 是后台化 | transcript resume 加载历史；在旧进程结束时未完成的工具不自动重跑                  | 普通交互文档规定退出清理后台任务；不能用这条覆盖下列 supervisor 模式。[C1]、[C2]                          |
| Claude Code agent-view／后台 session | stop session、detach、停止后台工具是不同操作                               | 活跃 session 可 attach；进程退出后可从保存对话重启                                | 关闭终端不停止受 supervisor 管理的 session；部分后台工作可跨 session 进程 handoff，范围见结论 3。[C3]     |
| Codex CLI                            | `/ps` 查看后台终端，`/stop` 清理它们                                       | `codex resume` 延续已存 chat；`fork` 创建新 chat                                  | 当前 CLI 也有后台 server／remote 模式，不能仅凭 CLI 窗口退出推定 server 或工具终止。[X2]                  |
| Codex App Server                     | `turn/interrupt` 请求取消；终结由 `turn/completed` 状态表达                | `thread/resume` 重新打开同一 thread，之后 `turn/start` 追加；不是“重放原工具”接口 | background terminals、`command/exec` 与实验性 `process/*` 分别控制；`process/*` 在 Codex sandbox 外。[X1] |
| OpenCode v1.19.5                     | session abort 进入取消 runner／相关后台 job 的路径                         | session 历史、fork、异步 prompt 各有接口                                          | legacy PTY 的 socket detach 只移除订阅；service teardown 会清理其运行 PTY。[O1]、[O2]、[O8]               |
| OpenCode V2/dev 快照                 | `interrupt` 返回中断已受理；`awaitIdle` 才等待本进程执行收束               | durable execution claim 可触发重启后继续；后台 shell 的恢复是结果通知             | execution recovery、后台 shell 与 persistent PTY handoff 是三条不同机制。[O3]、[O4]、[O5]                 |

## 八个对决策有用的结论

### 1. “暂停”不能由一个跨 Provider 的同名动作定义

**事实：** Claude 的进程挂起、后台化和中断有不同操作；OpenCode V2 明写 `interrupt` 完成时 cleanup 仍可在进行，需组合 `awaitIdle`。[C2]、[O3]

**推论：** 决策需要分别回答：暂停是否阻止后续模型／工具调度、是否中断当前模型流、如何处理正在写文件的命令、是否保留开发服务器。界面上的一个“暂停”按钮可以组合这些动作，但必须说明停到哪一层；不能把挂起父进程解释成所有后代已经停止。

### 2. Resume、reconnect、retry、restart 的身份不能互换

**事实：** Claude transcript resume 不自动重跑旧在途工具，而恢复仍运行的后台 session 会 attach；Codex resume 保持 thread，fork 改建 chat。它们各自的 session／turn 名字不直接对应 durio Session／Run／Turn。[C1]、[X1]、[X2]

**推论：** 至少要区分“连接仍存在的执行”“加载历史后继续目标”“重新发起一次操作”“重新建立执行进程”。这些动作是否复用 durio Run，需要本票裁定；Provider 本地 ID 可以保留但不能单独证明旧执行仍然存在。模型请求的实际重发按 ModelRequest／Attempt 规则记录；工具重试和执行重建按 ToolCall／Run 的独立身份处理，不能仅靠按钮文字推断，也不能把 Attempt 泛化为所有执行重试。

### 3. 关闭窗口与执行者退出是不同故障边界

**事实：** Claude 后台 session 各有进程，终端关闭后仍可工作。supervisor 模式下，主 session 启动的 background shell／subagent 可 handoff 到下一进程；monitor 与 subagent 启动的 shell 不属于同一保证。macOS／Linux supervisor 消失后，若约一分钟内无人接管，workers 会停止。文档另说明系统休眠后恢复原存活进程并重连。[C3]

**事实：** Codex App Server 的 `thread/unsubscribe` 解除当前连接订阅；最后一个订阅者离开后，要连续无订阅且无 thread 活动 30 分钟才 unload。这不等于执行 `turn/interrupt`，也不能据此推断所有 transport 断线／server crash 的处理。[X1]

**推论：** durio 必须明确窗口、UI 进程、宿主、Provider、工具 supervisor、机器各自退出的后果。上述 handoff 不证明机器重启可复活原进程，也不证明全部进程树存续。普通 CLI 的退出清理与后台模式的 handoff 不是可通用套用的同一承诺。[C2]、[C3]

### 4. 持久化执行恢复仍可能重复外部效果

**事实：** OpenCode V2 的恢复器明确采用 **at-least-once**；本地协调防止并发 drain，不保证 crash 后外部效果不重复。它恢复未释放的 execution claim，默认每 turn 最多自动恢复十次；先前仍 running 的 background shell 被记为 cancelled，通知不自行唤醒 idle owner。[O4]

**推论：** “保存了会话／claim”“重启后模型能继续”和“安全重试副作用”是不同保证。对 durio 已定的未知副作用先核对规则，不能直接搬用参考项目的自动继续默认值；发送成功、结果未记录、付款／发布／写入已发生等情况需要独立证据。

### 5. 终端可重连与原命令可恢复必须分别举证

**事实：** OpenCode v1 legacy PTY 连接结束仅 detach；V2 persistent PTY 另有 detached daemon 与带 instance ID、ticket、expiry 的 handoff，失败时丢弃旧 handoff、重新开始，源码明确是 best-effort。[O2]、[O5]

**事实：** Codex 将带 stdout／stderr 结果的 `command/exec` 与 PTY 选项、stdin 控制区分；`process/exited` 提供退出事件，后台终端另有查询／终止入口。[X1]

**推论：** 返回一个 tool result、PTY socket 关闭或 kill 请求成功，都不能独立证明全部后代已停止。后续验收需绑定执行者／进程身份，核对退出与已知后代、后台 writer 的实际归属；证明不足时只能保留停止未决。PTY 字节流也不能默认等同有独立 stdout／stderr 的非交互命令结果。

### 6. 待审批是一项活操作，恢复历史不能恢复批准

**事实：** Codex 审批携带 thread／turn／item 关联，`serverRequest/resolved` 表示待请求已答复或被清理；它不是工具成功事件。OpenCode V2 将待审批放在内存 Deferred 集合，中断等待时删除，teardown 拒绝剩余项；未知 request ID 的迟到答复返回 NotFound。[X1]、[O6]

**推论：** 可参考“请求身份、生命周期与结果分开”的方式；不能据 Provider 曾采用某 permission mode，就复用 durio 已失效的临时授权。是否继续等待旧请求，应由操作是否仍存在、绑定是否一致、授权是否有效决定。Claude 各种 resume 入口的 permission-mode 恢复本身就有差异，不是统一授权迁移保证。[C1]

### 7. 迟到结果要防止改写新执行，同时保留已发生效果

**事实：** OpenCode V2 job settlement 核对 scope 代际与 running 状态；cancel 先改变状态，旧 scope 的完成不会覆盖新 job。[O7]

**推论：** generation／操作 ID 核对能防旧结果把新执行标成成功，但不能撤销已发送请求、文件写入或远端效果。durio 的事件去重、取消终态、资源收束与副作用核对需要各自记录；“一律丢弃取消后的消息”会隐藏真实结果，“所有迟到结果都更新当前 Run”则会污染新状态。

### 8. 产品完成与可恢复性都需要额外验收依据

**未知：** 本次没有证明三者在磁盘满、日志落盘失败、强杀后脱离的孙进程、审批与取消竞争、机器重启或远端副作用未知时都有完整恢复保证。Claude 闭源调度细节未知；Codex 所列接口未在指定二进制上实测；OpenCode 源码路径尚未做 macOS 故障注入。

**推论：** Provider 的 completed、shell exit 0、最后一条回复只能作为对应层事实。Task 是否完成、Workspace 是否可交接、文件恢复后可否继续原 Run，应分别依据 durio 已定契约和本票后续选择；参考研究不能替代 Verification。

## 最关键的失败场景与待决取舍

下表是研究时的讨论／后续验收输入，**没有在本次执行**；“已定约束”来自既有决议。后续用户已确认的选择以主工作树责任票为准，本报告不维护当前票的进度。

| 场景                                         | 已定约束／需要观察的事实                             | 本票仍需裁定                                   |
| -------------------------------------------- | ---------------------------------------------------- | ---------------------------------------------- |
| 暂停时 shell 正写文件，模型流也在返回        | 分别记录控制受理、模型中断、写入者收束；未停止不交接 | 暂停默认等待安全边界还是主动中断；超时如何升级 |
| 取消后收到旧工具成功／旧批准                 | 保留原操作来源；旧批准不得授权新动作                 | 取消终态、停止未决、效果已发生如何同时展示     |
| 关闭窗口、退出 App、宿主崩溃、系统休眠       | UI 消失不等于执行者退出；识别实际存活的 owner／工具  | 哪些动作允许后台继续、何时需要用户确认恢复     |
| 外部操作已生效，但结果写盘前 crash           | 副作用未知不得盲目重发；恢复记录不等于恢复执行       | 核对入口、人工接管和重新执行的身份与确认方式   |
| Provider 崩溃但 dev server／后台 writer 存活 | 仍有写入者则不能释放 Workspace；旧授权不自动跨 Run   | 停止、接管、保留服务的所有权与授权重验方式     |
| 审批等待中重启，恢复出旧 prompt              | 待审不能自动变批准；核对操作是否仍存在               | 有效请求继续等待还是失效重提，以及超时策略     |
| 文件回退、队列待执行、磁盘满同时出现         | 阻止无可靠审计／恢复依据的新动作，重验磁盘与上下文   | Run 继续／新建、队列冻结范围及恢复优先级       |

## Grok 调研记录与验证边界

- 已使用 `grok 1.0.70 (f50904eaee6c)` 发出唯一一次研究调用；指定 `--model grok-4.7 --reasoning-effort xhigh --permission-mode plan --max-turns 8 --no-subagents --tools web_search,web_fetch --output-format json`，240 秒上限。
- 独立空目录，只传公开研究问题与抽象生命周期边界；没有要求读凭证、仓库代码或用户目录，没有运行 Claude／Codex／OpenCode 的真实任务。
- 调用于 2026-10-31 13:16:30–13:20:30（Asia/Shanghai）运行，达到 240 秒上限后被终止：`timed_out: true`、`exit_code: null`（无正常退出码），stdout 为空。日志中的 `model_id="grok-4.7"` 可核对实际模型标记；**`xhigh` 只有请求参数，没有独立运行回执，不能宣称已验证生效**。
- 本地清理证据：`subprocess.run(timeout=240)` 的 POSIX 超时路径对本次 CLI 子进程执行 `kill()` 后 `wait()`；外层调用包装器已返回退出码 `0`，补查本次完整 argv 无存活匹配。未保存 CLI PID／子进程返回码，未执行或宣称整个进程组清理；未操作共享 leader／其他会话。**本地 CLI 结束不证明远端模型已停止，远端请求状态未知**；详见 `grok-local-cleanup-evidence.json`。
- Grok 的 `web_fetch` 因官方站点解析到 `198.18.*` 被自身 SSRF 防护阻断；没有绕过防护、改用其他模型／强度或重试调用。未取得完整 Grok 研究答案；正文事实由本次独立核查的第一方文档／源码支持。
- prompt、argv、stdout、stderr、退出记录及下载的公开来源位于本机 evidence 目录 `/Users/nineofour/.codex/task-evidence/durio-desktop-lifecycle-20261031/`。Grok 输出不作为独立事实来源。
- 已做：官方页面核对、固定源码阅读、不同接入与版本交叉检查。未做：产品实现、模型质量／真实任务验收、进程强杀／休眠／重启实验、磁盘满注入、隔离验证、提交／推送／GitHub 写入。

## 第一方来源

[C1]: https://code.claude.com/docs/en/sessions#what-a-resumed-session-restores
[C2]: https://code.claude.com/docs/en/interactive-mode
[C3]: https://code.claude.com/docs/en/agent-view#the-supervisor-process
[X1]: https://learn.chatgpt.com/docs/app-server
[X2]: https://learn.chatgpt.com/docs/developer-commands?surface=cli
[O0]: https://github.com/anomalyco/opencode/releases/tag/v1.19.5
[O1]: https://github.com/anomalyco/opencode/blob/810c0eba1a7348036f8bdf61e6632d0c36c6876c/packages/opencode/src/session/run-state.ts#L77-L145
[O2]: https://github.com/anomalyco/opencode/blob/810c0eba1a7348036f8bdf61e6632d0c36c6876c/packages/core/src/pty.ts#L116-L133
[O3]: https://github.com/anomalyco/opencode/blob/e8238bae9b807b72ecfc75afd3a9fe2e6b07b944/packages/core/src/session/execution.ts#L26-L39
[O4]: https://github.com/anomalyco/opencode/blob/e8238bae9b807b72ecfc75afd3a9fe2e6b07b944/packages/core/src/session/execution/restart.ts#L24-L165
[O5]: https://github.com/anomalyco/opencode/blob/e8238bae9b807b72ecfc75afd3a9fe2e6b07b944/packages/core/src/persistent-pty/daemon.ts#L367-L438
[O6]: https://github.com/anomalyco/opencode/blob/e8238bae9b807b72ecfc75afd3a9fe2e6b07b944/packages/core/src/permission.ts#L133-L149
[O7]: https://github.com/anomalyco/opencode/blob/e8238bae9b807b72ecfc75afd3a9fe2e6b07b944/packages/core/src/job.ts#L258-L284
[O8]: https://opencode.ai/docs/server#sessions

源码定位补充：[v1 legacy PTY 的实际 HTTP／WebSocket 调用入口](https://github.com/anomalyco/opencode/blob/810c0eba1a7348036f8bdf61e6632d0c36c6876c/packages/opencode/src/server/routes/instance/httpapi/handlers/pty.ts#L225-L265)；[PTY detach](https://github.com/anomalyco/opencode/blob/810c0eba1a7348036f8bdf61e6632d0c36c6876c/packages/core/src/pty.ts#L303-L308)；[V2 审批等待清理与迟到答复](https://github.com/anomalyco/opencode/blob/e8238bae9b807b72ecfc75afd3a9fe2e6b07b944/packages/core/src/permission.ts#L263-L307)；[V2 取消 job](https://github.com/anomalyco/opencode/blob/e8238bae9b807b72ecfc75afd3a9fe2e6b07b944/packages/core/src/job.ts#L459-L485)。
