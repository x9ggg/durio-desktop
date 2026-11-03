# 54：登记项目工具链

ID: 54
Type: task
Status: ready-for-agent
State: open
Assignee: Claude Code 本地会话（2026-11-03 起由 P1 剩余票协调者派发 implementer 子 agent；分支 codex/p1-54-register-toolchain，自集成分支 codex/p1-remaining 认领提交起）
Blocked by: 48, 49
Parent: 47
Stage: P1
GitHub: none
GitHub last known: not-created
Sync: pending（仅本地发布；恢复后按真实映射同步正文、父子及阻塞关系）
Updated: 2026-11-03（认领，开始实施）

父规格：[47：P1 创建并运行](47-p1-create-and-run.md)。沿用其已确认范围、领域契约、验证规则与授权边界；编号为本地编号。

**What to build:** 发现、确认、保存并核对 Node／包管理器；缺失时给出明确诊断，不自动代装。

**Blocked by:** [48：升级数据前自动快照](48-upgrade-snapshot.md)、[49：打开目录进入工作台](49-open-workspace.md)。

## Acceptance criteria

- [ ] 用户可查看一次性发现的项目工具链候选，明确确认后登记 Node／包管理器及所需资源；选择持久化，并显示其用途、身份和核对状态。
- [ ] 启动或使用前核对所选路径与资源身份，缺失、变化或不可用明确提示；旧可用状态不掩盖当前工具缺失。
- [ ] 随包 Gateway Node 与项目工具链分开，不自动将随包运行时当作用户项目 Node；缺工具提供安装指引，durio 不代装。
- [ ] 为后续受限执行提供明确的只读执行资源与环境依据，沿用已定 CLT、包管理器锁目录及平台服务例外，不扩大到整个 HOME 或临时目录。
- [ ] 验证发现、确认、重开后读取、路径变化和缺工具诊断；尚未执行的功能核对不显示成已成功运行。

## Scope and verification

先交付工具链登记与诊断；真正项目命令的环境构造和 Seatbelt 执行由 55 接入。

验证沿用[父规格的 Testing Decisions](47-p1-create-and-run.md#testing-decisions)与[18 行验收映射](47-p1-create-and-run.md#18-行验收映射)；本票通过只证明本切片，不自动宣告整个 P1 通过。领域依据：[票 21](21-macos-deployment.md)、[票 25](25-isolation-route.md)、[票 8](08-security-boundaries.md)。以现行决议为准，原型与旧记录不覆盖父规格的收口顺序。

## Comments

- 2026-11-03：用户确认 29 张纵向切片后，本票作为 47 的子票在本地发布；标题、范围与直接依赖沿用已确认方案。未认领、未实施、未提交、未推送或写 GitHub，父票 47 保持不变。
- 2026-11-03：P1 剩余票 50–76 授权下认领实施；集成分支 `codex/p1-remaining`（基线 `d8b8edea`），本票分支 `codex/p1-54-register-toolchain`。未推送、未写 GitHub，父票 47 不改。
