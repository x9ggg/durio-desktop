# 52：文件树操作与项目搜索

ID: 52
Type: task
Status: ready-for-agent
State: open
Assignee: Claude Code 本地会话（2026-11-03 起由 P1 剩余票协调者派发 implementer 子 agent；分支 codex/p1-52-file-tree-and-search，自集成分支 codex/p1-remaining 认领提交起）
Blocked by: 51
Parent: 47
Stage: P1
GitHub: none
GitHub last known: not-created
Sync: pending（仅本地发布；恢复后按真实映射同步正文、父子及阻塞关系）
Updated: 2026-11-03（认领，开始实施）

父规格：[47：P1 创建并运行](47-p1-create-and-run.md)。沿用其已确认范围、领域契约、验证规则与授权边界；编号为本地编号。

**What to build:** 支持基础文件操作、快速打开和全局搜索；路径及覆盖操作遵守同一保护规则。

**Blocked by:** [51：保护脏缓冲与外部修改](51-buffer-and-external-changes.md)。

## Acceptance criteria

- [ ] 在当前 Workspace 的文件树创建、重命名和删除文件／目录，结果与真实磁盘及打开标签同步；失败保留实际结果，不误报整批成功。
- [ ] 目标变化、同名冲突、脏缓冲及越界路径遵守已定门控；不静默覆盖用户内容，操作不能绕过 Workspace 的访问规则。
- [ ] 快速打开以目录遍历发现文件，全局搜索显示文件位置与匹配上下文；忽略规则、不可读项目和结果失效可解释，不依赖代码索引。
- [ ] 从文件树、快速打开或搜索结果导航到同一真实文件及位置，外部变化后重新核对；问题面板保留编辑器诊断与验证命令的来源差别。
- [ ] 验证文件操作的成功／冲突／失败及搜索导航，保留用户缓冲和后续外部变动；全局替换、LSP、别名扫描不在本票。

## Scope and verification

基础文件操作和导航贯通现有工作台；不增加代码索引、全局替换或 P2 管理面。

验证沿用[父规格的 Testing Decisions](47-p1-create-and-run.md#testing-decisions)与[18 行验收映射](47-p1-create-and-run.md#18-行验收映射)；本票通过只证明本切片，不自动宣告整个 P1 通过。领域依据：[票 22](22-project-workbench.md)、[票 9](09-file-git-recovery.md)。以现行决议为准，原型与旧记录不覆盖父规格的收口顺序。

## Comments

- 2026-11-03：用户确认 29 张纵向切片后，本票作为 47 的子票在本地发布；标题、范围与直接依赖沿用已确认方案。未认领、未实施、未提交、未推送或写 GitHub，父票 47 保持不变。
- 2026-11-03：票 50 交接（协调者登记）：当前打开入口只有路径输入框，文件树与快速打开由本票接入；标签不跨项目切换或重启保存。
- 2026-11-03：前置 51 已关闭，认领实施；本票分支 `codex/p1-52-file-tree-and-search`。未推送、未写 GitHub。
