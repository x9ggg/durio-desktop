# 49：打开目录进入工作台

ID: 49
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

**What to build:** 选择有效项目目录，呈现 Workspace；明确拒绝禁区并处理目录不可用、TCC 拒绝。

**Blocked by:** None（无前置；具备后续认领条件，本次不启动实施）。

## Acceptance criteria

- [ ] 用户经系统目录选择流程打开非 Git 空目录或普通项目目录，规范化后登记并选中正确 Workspace，工作台清楚展示当前根目录与空／非空状态。
- [ ] 取消选择不创建虚假 Workspace；重复打开同一已登记目录复用既有身份，失败不切换到错误目录或保留误导性的成功状态。
- [ ] 主目录、系统禁区、无访问权限、目录消失或不可用按既定规则拒绝／提示；TCC 拒绝保留可诊断状态，不借其他路径绕过。
- [ ] 打开流程贯穿原生选择、宿主登记与窗口状态，必要记录失败不呈现已受理；基础历史登记仍能查询。
- [ ] 自动验证接受／拒绝／取消及目录变化，系统面板和 TCC 以实际 macOS 桌面行为确认。

## Scope and verification

交付单 Workspace 的进入路径；多项目／多 Workspace 管理仍属 P2。

验证沿用[父规格的 Testing Decisions](47-p1-create-and-run.md#testing-decisions)与[18 行验收映射](47-p1-create-and-run.md#18-行验收映射)；本票通过只证明本切片，不自动宣告整个 P1 通过。领域依据：[票 22](22-project-workbench.md)、[票 21](21-macos-deployment.md)、[票 8](08-security-boundaries.md)。以现行决议为准，原型与旧记录不覆盖父规格的收口顺序。

## Comments

- 2026-11-03：用户确认 29 张纵向切片后，本票作为 47 的子票在本地发布；标题、范围与直接依赖沿用已确认方案。未认领、未实施、未提交、未推送或写 GitHub，父票 47 保持不变。
