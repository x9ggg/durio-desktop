# 45：Pi 执行宿主命令并根据结果继续回复

ID: 45
Type: task
Status: ready-for-agent
Assignee: none
Blocked by: 44
Parent: 42
Stage: P0
GitHub: none
GitHub last known: not-created
Sync: pending（票 44 已本地关闭，前置已满足；保留依赖边，未认领、未实施）
Updated: 2026-11-02（票 44 收尾，前置已满足；未开始实现）

父规格：[42：P0 骨架](42-p0-skeleton.md)。本票沿用其技术栈、领域术语、ADR 与 P0 范围；编号为本地编号。

**What to build:** 用户发出执行命令的输入后，Pi 发起 shell ToolCall，由宿主执行链在指定 Workspace 中执行；用户看到真实命令输出，Pi 收到工具结果后继续回复，工具前后的每次模型请求都能在同一 Run 下追溯。

**Blocked by:** [44：发送一句话，收到 Pi 回复并查看 Trace](44-pi-reply-and-trace.md)。票 44 于 2026-11-02 在最终独立复审通过后按用户收尾指示本地关闭，**前置已满足，本票可开始**；保留依赖边用于追溯。本票仍未认领、未实施。依赖真实 Pi SDK 运行、中继、来源记录和持久 Trace 查询；不另加对其传递前置票 43 的重复阻塞边。

## Acceptance criteria

- [ ] 扩展已使用的假上游，使首个响应提出 shell 工具调用，并核对后续请求携带正确关联的工具结果后再给出最终回复；通过真实 Pi SDK Agent Loop 跑通这条链，不直接向 UI 注入最终事件。
- [ ] Pi 通过 BashOperations 将请求交给宿主，再交给每 Run 的执行监督器，在指定 Workspace 执行无破坏性的测试命令。宿主执行链是唯一执行者，Gateway 不自行运行命令；原生观察或结果事件不会再次派发同一操作。记录 ToolCall 的实际执行者、参数、状态、输出和退出结果。
- [ ] 复用原型确认的 sessionManager 上下文和 `exposeSessionEnvironment: false` 接线。执行环境由宿主执行链构造，Pi 传入的 Gateway 环境不能覆盖它；以合成凭证验证工具进程不继承上游凭证、中继 token 或控制 token。只暴露此 shell 工具，不顺带启用默认文件工具与扩展。
- [ ] 命令输出和退出结果返回 Pi 并显示在窗口；非零退出保留实际结果，不当成命令成功。完整工具结果按既定存储契约保存，实际交给模型的工具结果视图与 ToolCall 可对应，不能以 SDK 截断后的文本冒充完整工具输出。
- [ ] 工具结果引起的新模型调用建立独立 ModelRequest，实际发送对应 Attempt；均关联同一 Run 与来源 ToolCall，用户能逐次打开脱敏请求、响应和 usage。一次 Run 不合并成一条请求，工具输出与模型回复不混淆，Run 结束不宣称 Task Verification 已通过。
- [ ] 在包含工具的链上验证记录失败会阻止新的依赖动作：不能在必要记录失败后继续派发工具或发送后续模型请求；保留已知状态和缺口，不自动重执行未知副作用。
- [ ] 自动行为检查贯通 UI 所用宿主入口、真实 Gateway／Pi、中继、假上游与执行监督器，验证一次命令执行、工具结果关联、非零退出、环境无秘密和持久 Trace；手动演示“输入→命令输出→Pi 继续回复→逐次请求详情”。完成适用的格式、类型、编译和行为检查，代码遵守 `ub-mode`。

## Scope and handoff

本票使用假上游，不发送真实模型请求。监督器只落实 P0 shell 往返与普通资源收束，不引入 Seatbelt、签名、权限审批、PTY 终端、后台作业、暂停／恢复、进程树崩溃恢复或预算。完成后由票 46 用实际 OpenDesign 服务确认同一条闭环。

## Comments

- 2026-11-01：用户确认四票拆分后通过 `to-tickets` 发布。规格就绪，须先完成票 44；未认领、未实施，GitHub 待同步。
- 2026-11-02：票 44 已完成最终独立复审并按用户指示本地收尾关闭，前置已满足；本票保持 `ready-for-agent`、`Assignee: none`，未实施，`Blocked by: 44` 依赖边保留。
