# 60：同一任务多轮对话与上下文快照

ID: 60
Type: task
Status: ready-for-agent
State: open
Assignee: Claude Code 本地会话（2026-11-04 起由 P1 剩余票协调者派发 implementer 子 agent；分支 codex/p1-60-turn-context-snapshots，自集成分支 codex/p1-remaining 认领提交起）
Blocked by: 52, 56
Parent: 47
Stage: P1
GitHub: none
GitHub last known: not-created
Sync: pending（仅本地发布；恢复后按真实映射同步正文、父子及阻塞关系）
Updated: 2026-11-04（认领，开始实施）

父规格：[47：P1 创建并运行](47-p1-create-and-run.md)。沿用其已确认范围、领域契约、验证规则与授权边界；编号为本地编号。

**What to build:** 延续 Session／Task，加载根说明文件，向下一 Turn 添加文件或选区并保存版本与来源。

**Blocked by:** [52：文件树操作与项目搜索](52-file-tree-and-search.md)、[56：重复提交与重连不重复执行](56-durable-command-replay.md)。

## Acceptance criteria

- [ ] 用户围绕同一目标连续输入时保留 Session／Task 身份，每次输入建立独立 Turn，Run 与输入来源可追溯；不再把每次输入伪装成全新目标。
- [ ] 按已定优先级加载 Workspace 根说明文件，并为命令发现／包管理器选择读取必要项目清单；读取不执行项目脚本，说明文本不扩大权限。
- [ ] 用户把文件或选区加入下一 Turn 时保存实际内容快照、版本与来源；文件后来变化不会重写已发送上下文。
- [ ] 上下文准备服从脏缓冲门控、资源访问和必要记录规则；失败不显示已发送，附件或说明来源缺失保持明确缺口。
- [ ] 验证多 Turn 身份延续、说明优先级、附件版本冻结与重开后的来源回读；当前不启用的压缩／摘要或扩展入口保持关闭。

## Scope and verification

只做单 Workspace 任务所需的上下文，不建设会话分支、项目记忆、全局规则管理或代码索引。

验证沿用[父规格的 Testing Decisions](47-p1-create-and-run.md#testing-decisions)与[18 行验收映射](47-p1-create-and-run.md#18-行验收映射)；本票通过只证明本切片，不自动宣告整个 P1 通过。领域依据：[票 22](22-project-workbench.md)、[票 7](07-agent-gateway.md)、[票 11](11-trace-and-usage.md)。以现行决议为准，原型与旧记录不覆盖父规格的收口顺序。

## Comments

- 2026-11-03：用户确认 29 张纵向切片后，本票作为 47 的子票在本地发布；标题、范围与直接依赖沿用已确认方案。未认领、未实施、未提交、未推送或写 GitHub，父票 47 保持不变。
- 2026-11-03：票 51 交接（协调者登记）：发送前未保存门控的决定在 Run 受理前登记、不带 Run 身份，与 Turn 的绑定由本票处理。
- 2026-11-03：票 52 交接（协调者登记）：导航用 `editor.navigate(path, {line, column, version?})`；文件树选中项 `TreeState.selected`（相对路径），「添加到上下文」可放在树工具栏；编辑器选区尚未对外提供，需在 `MonacoBinding` 增加。
- 2026-11-04：前置 52、56 已关闭，认领实施；本票分支 `codex/p1-60-turn-context-snapshots`。未推送、未写 GitHub。
