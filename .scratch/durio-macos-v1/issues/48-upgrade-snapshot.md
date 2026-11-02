# 48：升级数据前自动快照

ID: 48
Type: task
Status: ready-for-agent
State: open
Assignee: none
Blocked by: none
Parent: 47
Stage: P1
GitHub: none
GitHub last known: not-created
Sync: pending（仅本地发布；恢复后按真实映射同步正文、父子及阻塞关系）
Updated: 2026-11-03

父规格：[47：P1 创建并运行](47-p1-create-and-run.md)。沿用其已确认范围、领域契约、验证规则与授权边界；编号为本地编号。

**What to build:** 启动时保护旧数据库、保留 P0 历史；迁移失败或 schema 过新时显示可诊断状态。

**Blocked by:** None（无前置；具备后续认领条件，本次不启动实施）。

## Acceptance criteria

- [ ] 打开既有 P0 数据区时，在首次前向迁移前生成可核对的自动快照；新建数据区与已有数据区走各自正确路径，用户能看到升级结果和快照依据。
- [ ] 迁移后原有 Project、Workspace、Session、Run、工具和 Trace 的身份、关联与已知事实保持；旧记录没有的新字段保留缺失，不补造授权、审批或验证结论。
- [ ] 快照失败、数据库损坏或迁移中断时不带着不确定的新状态继续启动执行；可见诊断说明实际完成到哪一步，保留原库和失败材料。
- [ ] 旧构建遇到较新 schema 明确拒绝写入；异常退出标记与完整性核对可回读，恢复流程不得复活已经失效的权限事实。
- [ ] 用 P0 数据夹具验证成功升级、必要写入失败、强杀后重新打开及较新 schema 拒绝；仅证明进程崩溃边界，不宣称断电不丢。

## Scope and verification

围绕一次可观察的启动升级路径完成存储、宿主结果和界面诊断；不建设完整备份／导出产品。

验证沿用[父规格的 Testing Decisions](47-p1-create-and-run.md#testing-decisions)与[18 行验收映射](47-p1-create-and-run.md#18-行验收映射)；本票通过只证明本切片，不自动宣告整个 P1 通过。领域依据：[票 19](19-storage.md)、[票 21](21-macos-deployment.md)。以现行决议为准，原型与旧记录不覆盖父规格的收口顺序。

## Comments

- 2026-11-03：用户确认 29 张纵向切片后，本票作为 47 的子票在本地发布；标题、范围与直接依赖沿用已确认方案。未认领、未实施、未提交、未推送或写 GitHub，父票 47 保持不变。
