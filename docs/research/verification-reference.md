# 项目 Verification：参考产品的证据与完成边界

观察日期：**2026-10-31（Asia/Shanghai）**。范围仅限 Claude Code、Codex、OpenCode 的第一方公开文档；均为当日滚动文档，除下文注明的版本门槛外，未绑定本机二进制。本报告为 [Verification 决策票](/Users/nineofour/Durio-desktop/.scratch/durio-macos-v1/issues/12-verification.md) 提供讨论输入，不是 durio 产品决议或验收。

**OpenCode 世代限制：** 本报告引用的 `/docs/rules/` 与 `/docs/plugins/` 属于 **V1 文档树**；官方 [V2 插件页面](https://opencode.ai/v2/docs/plugins/) 的 `V1` 导航指向 [`/docs`](https://opencode.ai/docs)，后者明确区分 OpenCode 1 与 OpenCode 2，并另链 V2 文档。这里核对的是 2026-10-31 的 V1 滚动页面，**未固定具体 V1 发布版本，也未核实这些规则／事件 API 在 V2 的对应行为**；不能与其他报告的 `/v2/docs/` 结论合并为同一能力保证。

**事实**表示文档明确说明；**推论**表示由事实导出的设计边界；**未建立**表示本次来源不能支持该保证，不代表产品没有相关功能。

已读取主树 AGENTS.md、领域／研究约定、GLOSSARY.md 与分期、文件恢复、执行生命周期和 Trace 的相关决议；复用[生命周期参考报告](/Users/nineofour/.codex/worktrees/durio-wayfinder-lifecycle-reference/Durio-desktop/docs/research/execution-lifecycle-reference.md) 的来源线索，并重新打开本次引用的官方页面。沿用既有边界：测试针对实际磁盘内容；改动接受、Git Commit、Run 结束与 Verification 分开；旧版本结果保留历史含义；离线、真实 Provider 与 macOS 人工验收分层。

## 八个关键事实与限制

### 1. Claude Code 将“提供检查”和“对照需求审阅”作为不同工作

**事实：** 官方建议把已有测试／构建／lint 的运行命令写入 `CLAUDE.md`，提供能判断 pass/fail 的检查；另建议对照明确规格审阅实现及边界用例。文档也说明提示、`CLAUDE.md` 和技能由模型解释，不保证每次遵从。**推论：** 找到命令只是验证计划的输入；命令通过是否覆盖原始目标，仍需建立需求与检查的关联。[Claude 最佳实践](https://code.claude.com/docs/en/best-practices#give-claude-a-check-to-run)、[规格审阅](https://code.claude.com/docs/en/best-practices#review-against-your-spec)、[指引遵从限制](https://code.claude.com/docs/en/memory#claude-isnt-following-my-claudemd)（2026-10-31）。

### 2. Claude 的 TaskCompleted／Stop 能阻止正常结束，但并非完整验收凭证

**事实：** `TaskCompleted` 在 `TaskUpdate` 标完成或队友结束且有进行中任务时触发，`exit 2` 可阻止任务标完成；`Stop` 在主 Agent 正常结束回复时触发，不覆盖用户中断，API 错误走 `StopFailure`。Stop 还有连续续行保护。hook 失败通常不阻断；`onFailure: "block"` 要求 v2.1.295+，且不作用于 `Stop`／`TaskCompleted`。**推论：** “结束没有被拦住”不能单独证明检查执行且通过；必须记录 hook 是否运行、检查结果及失效原因。[TaskCompleted](https://code.claude.com/docs/en/hooks#taskcompleted)、[Stop](https://code.claude.com/docs/en/hooks#stop)、[hook 失败规则](https://code.claude.com/docs/en/hooks#block-the-action-when-a-hook-fails)（2026-10-31）。

### 3. Codex 的 AGENTS.md 有明确发现范围，不能假定项目所有指引都已载入

**事实：** 官方文档说明每个 run 建立指引链：全局指引，加项目根到 cwd 路径上的指引；每目录优先 `AGENTS.override.md`，其次 `AGENTS.md`，再 fallback 名称。较深目录的指引覆盖较早指引，并受总字节上限约束。例子通过这些文件声明测试与 lint 命令。**推论：** 选验证命令应保留实际来源与适用目录；README、配置脚本与指引冲突不能靠“Agent 理应看过”消除。[Codex AGENTS.md](https://learn.chatgpt.com/docs/agent-configuration/agents-md#how-codex-discovers-guidance)（2026-10-31）。

### 4. Codex 现有 Stop hook；信任状态与继续执行语义都需要单独处理

**事实：** 当前官方文档已有 lifecycle hooks。非托管 hook 默认需审阅并信任具体定义的 hash，新增／变化时跳过直至信任；项目 hook 还依赖项目配置层受信任。`Stop` 返回 `decision: "block"` 或 `exit 2` 会要求继续；block 创建作为新用户提示处理的 continuation prompt，不是拒绝该 turn；其他匹配 hook 的 `continue: false` 优先。**推论：** hook 配置存在与有效执行不同；续行仍是工作流动作，不能代替独立验证结论。[Codex hooks 信任](https://learn.chatgpt.com/docs/hooks#review-and-trust-hooks)、[Stop](https://learn.chatgpt.com/docs/hooks#stop)（2026-10-31；非托管信任存在官方显式 bypass 入口，本次未使用）。

### 5. Codex App Server 明确区分命令结果与 turn 生命周期

**事实：** `commandExecution` item 记录 command、cwd、status，以及可选 aggregatedOutput、exitCode、durationMs；`command/exec` 返回 exitCode、stdout、stderr。`turn/completed` 则携带 completed／interrupted／failed 状态，模型结束或取消均可发出该事件。**推论：** 这些是构建验证记录的接缝，但 turn 的 completed 与某条命令的 exit 0 各有自己的证明范围，不能互换为 Task 验收通过。可选字段缺失也不宜补造。[App Server 命令执行](https://learn.chatgpt.com/docs/app-server#command-execution)、[事件](https://learn.chatgpt.com/docs/app-server#events)（2026-10-31）。

### 6. OpenCode V1 文档的初始化可提取项目命令，规则仍是模型上下文

**事实：** `/init` 扫描重要文件，生成／更新 `AGENTS.md`，重点包括 build、lint、test 命令及顺序和必要的聚焦检查。规则文档明确这些内容加入 LLM context；同类别首个规则文件生效，`AGENTS.md` 优先于兼容的 `CLAUDE.md`，配置还可指定其他 instructions 文件。**推论：** 可以借鉴“发现候选命令并保留来源”，但自动生成指引本身不是命令正确性或需求覆盖证明。[OpenCode 初始化](https://opencode.ai/docs/rules/#initialize)、[规则优先级](https://opencode.ai/docs/rules/#precedence)（2026-10-31）。

### 7. OpenCode V1 文档的事件可以接检查；session.idle 的示例只足以说明通知时点

**事实：** 插件文档列出 `tool.execute.before`／`after`、`session.idle`／`status` 等接缝，通知示例在 `session.idle` 时发送完成提示。**未建立：** 该页面没有为此事件提供“全部项目测试通过”或“原始需求已满足”的保证，也没有在本次资料范围建立与 Claude TaskCompleted 相同的验收门槛。**推论：** idle 可以触发后续核查；是否允许标完成应有本项目定义和证据。[OpenCode 插件事件与示例](https://opencode.ai/docs/plugins/#events)（2026-10-31）。

### 8. 版本有效性必须另建，不能由完成事件或成功退出倒推

**未建立：** 上述三个产品的公开页面没有在本次范围建立统一保证：一个通过结果自动绑定完整代码／依赖／配置／环境，并在后续编辑、恢复或整合后仍被正确判定有效。这里不据此断言产品不存在相关能力。**推论：** durio 如需“当前交付对象已通过”，需自行定义被测对象与结果适用性；至少不能把旧工作树的通过、Agent 最终回复或生命周期终态当作当前整合版本的通过。依据是前述来源各自描述的检查、命令记录和事件边界：[Claude 检查](https://code.claude.com/docs/en/best-practices#give-claude-a-check-to-run)、[Codex App Server](https://learn.chatgpt.com/docs/app-server)、[OpenCode 插件](https://opencode.ai/docs/plugins/)（2026-10-31）；版本失效原则本身已由 durio 的文件恢复与执行生命周期决议确定。

## 交给本票裁定的范围

以下仅是讨论清单，未替用户选择：验证计划如何处理指引冲突、缺测试和不可信命令；结果绑定待接受改动、Workspace、Agent Worktree 或整合版本的哪一层；需求符合度与人工验收如何加入完成条件；跳过／超时／基础设施错误如何保留未验证；自动修复何时受授权、预算和无进展条件约束。

本次仅做文档核查与本文件的内容／链接／空白检查，未运行产品、hook、测试套件、模型调用或故障实验，未读取凭证；未提交、推送或修改主树。上述事实需在后续选定 Provider Binding 上确认，研究不计为项目 Verification 通过证据。
