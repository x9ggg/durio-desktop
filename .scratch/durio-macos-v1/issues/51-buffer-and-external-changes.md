# 51：保护脏缓冲与外部修改

ID: 51
Type: task
Status: ready-for-agent
State: open
Assignee: Claude Code 本地会话（2026-11-03 起由 P1 剩余票协调者派发 implementer 子 agent；分支 codex/p1-51-buffer-and-external-changes，自集成分支 codex/p1-remaining 认领提交起）
Blocked by: 48, 50
Parent: 47
Stage: P1
GitHub: none
GitHub last known: not-created
Sync: pending（仅本地发布；恢复后按真实映射同步正文、父子及阻塞关系）
Updated: 2026-11-03（认领，开始实施）

父规格：[47：P1 创建并运行](47-p1-create-and-run.md)。沿用其已确认范围、领域契约、验证规则与授权边界；编号为本地编号。

**What to build:** 处理外部修改／删除、监听失步、未保存门控及异常退出后的缓冲恢复。

**Blocked by:** [48：升级数据前自动快照](48-upgrade-snapshot.md)、[50：打开、编辑并保存文件](50-edit-and-save.md)。

## Acceptance criteria

- [ ] 文件外部变化时重新核对版本：干净缓冲可重载，脏缓冲保留两边内容并提供比较、替换或另存，外部删除后仍保留未保存标签内容。
- [ ] 监听事件丢失、合并或重新连接触发重扫与重新同步提示；不以未收到事件证明磁盘没有变化，也不据事件猜测写入归属。
- [ ] 发送任务与可协调的宿主覆盖写入分别执行已定未保存门控；用户未选择时不自动保存、丢弃或超时替其选择。
- [ ] 强制退出后可恢复当期要求的未保存缓冲及其磁盘版本依据；恢复内容不自动覆盖新磁盘内容，材料损坏或缺失明确显示。
- [ ] 自动覆盖外部修改／删除、脏缓冲门控和事件缺口，并验证异常退出后的恢复与冲突；保存决定和实际落盘结果分别记录。

## Scope and verification

只补 P1 的缓冲保护与恢复场景，不扩成完整草稿管理或跨项目恢复界面。

验证沿用[父规格的 Testing Decisions](47-p1-create-and-run.md#testing-decisions)与[18 行验收映射](47-p1-create-and-run.md#18-行验收映射)；本票通过只证明本切片，不自动宣告整个 P1 通过。领域依据：[票 22](22-project-workbench.md)、[票 9](09-file-git-recovery.md)、[票 19](19-storage.md)。以现行决议为准，原型与旧记录不覆盖父规格的收口顺序。

## Comments

- 2026-11-03：用户确认 29 张纵向切片后，本票作为 47 的子票在本地发布；标题、范围与直接依赖沿用已确认方案。未认领、未实施、未提交、未推送或写 GitHub，父票 47 保持不变。
- 2026-11-03：票 50 交接（协调者登记）：⌘Q／关窗不检查未保存缓冲、无缓冲草稿与重启恢复；外部修改监听、脏缓冲三选、另存为、外部删除后的重建；核对与写入间无 OS 文件锁，此间外部写入须由本票监听发现。
- 2026-11-03：前置 48、50 均已关闭，认领实施；本票分支 `codex/p1-51-buffer-and-external-changes`。未推送、未写 GitHub。
