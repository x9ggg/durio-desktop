# 50：打开、编辑并保存文件

ID: 50
Type: task
Status: ready-for-agent
State: open
Assignee: Claude Code 本地会话（2026-11-03 起由 P1 剩余票协调者派发 implementer 子 agent；分支 codex/p1-50-edit-and-save，自集成分支 codex/p1-remaining 认领提交起）
Blocked by: 49
Parent: 47
Stage: P1
GitHub: none
GitHub last known: not-created
Sync: pending（仅本地发布；恢复后按真实映射同步正文、父子及阻塞关系）
Updated: 2026-11-03（认领，开始实施）

父规格：[47：P1 创建并运行](47-p1-create-and-run.md)。沿用其已确认范围、领域契约、验证规则与授权边界；编号为本地编号。

**What to build:** 接通 Monaco、标签页、文件类型和版本核对，保存失败不丢缓冲。

**Blocked by:** [49：打开目录进入工作台](49-open-workspace.md)。

## Acceptance criteria

- [ ] 从当前 Workspace 打开支持的文本文件，Monaco 显示真实内容、文件类型与标签状态；修改缓冲后明确显示未保存，保存成功后显示对应磁盘版本。
- [ ] 保存前核对当前目标与所依据的文件版本，版本不符或写入失败时保留缓冲并给出可操作的错误，不把失败当成已保存。
- [ ] 二进制、不支持编码／大小及外部或禁区文件按既定工作台规则显示可读、只读或拒绝状态，不静默破坏原内容。
- [ ] 编辑器本地诊断标明来源，与后续验证命令的问题结果分开；基本键盘／焦点行为符合既定交互，不引入 LSP 或专业 IDE 功能。
- [ ] 通过宿主文件入口与编辑器行为验证正常保存、版本冲突、权限失败和不支持文件；真实 WebView 中确认 Monaco 可编辑。

## Scope and verification

本票完成单文件打开到保存的可用路径；外部监听、缓冲冲突处置与异常恢复由 51 补齐。

验证沿用[父规格的 Testing Decisions](47-p1-create-and-run.md#testing-decisions)与[18 行验收映射](47-p1-create-and-run.md#18-行验收映射)；本票通过只证明本切片，不自动宣告整个 P1 通过。领域依据：[票 22](22-project-workbench.md)、[票 9](09-file-git-recovery.md)。以现行决议为准，原型与旧记录不覆盖父规格的收口顺序。

## Comments

- 2026-11-03：用户确认 29 张纵向切片后，本票作为 47 的子票在本地发布；标题、范围与直接依赖沿用已确认方案。未认领、未实施、未提交、未推送或写 GitHub，父票 47 保持不变。
- 2026-11-03：P1 剩余票 50–76 授权下认领实施；集成分支 `codex/p1-remaining`（基线 `d8b8edea`），本票分支 `codex/p1-50-edit-and-save`。未推送、未写 GitHub，父票 47 不改。
