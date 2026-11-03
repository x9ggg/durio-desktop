# 53：建立写入前基线与 Change Batch

ID: 53
Type: task
Status: ready-for-agent
State: open
Assignee: Claude Code 本地会话（2026-11-03 起由 P1 剩余票协调者派发 implementer 子 agent；分支 codex/p1-53-change-batch-baseline，自集成分支 codex/p1-remaining 认领提交起）
Blocked by: 48, 49
Parent: 47
Stage: P1
GitHub: none
GitHub last known: not-created
Sync: pending（仅本地发布；恢复后按真实映射同步正文、父子及阻塞关系）
Updated: 2026-11-03（认领，开始实施）

父规格：[47：P1 创建并运行](47-p1-create-and-run.md)。沿用其已确认范围、领域契约、验证规则与授权边界；编号为本地编号。

**What to build:** 捕获已有内容、串行取得写入归属；保护不完整时阻止新批次，并显示保护范围。

**Blocked by:** [48：升级数据前自动快照](48-upgrade-snapshot.md)、[49：打开目录进入工作台](49-open-workspace.md)。

## Acceptance criteria

- [ ] 在实际重叠 Workspace 取得受管写入归属，首次 Agent 写入前建立 Change Batch 与检查点；其他受管写入排队，用户已有内容属于基线。
- [ ] 文件内容与恢复所需元数据保存在受保护的核心库／Blob 依据中，项目脚本不能改写；内容与版本关联可回读，不使用影子 Git。
- [ ] 保护范围、再生物排除及不可恢复后果可见，ignore 不等于可丢弃；捕获失败、捕获中内容改变或支持限制导致基线不完整时阻止新批次。
- [ ] 恢复依据保持准确，不能用有损脱敏内容冒充原版本；不能同时满足安全与完整保护时明确失败和缺口，不继续写入。
- [ ] 验证既有内容保留、重叠写入串行、必要持久化失败及不完整基线；用户可查看批次身份、基线版本和保护状态。

## Scope and verification

交付可核验的写入前保护与占用状态；逐文件审阅／接受和恢复分别由 62、63 承接。

验证沿用[父规格的 Testing Decisions](47-p1-create-and-run.md#testing-decisions)与[18 行验收映射](47-p1-create-and-run.md#18-行验收映射)；本票通过只证明本切片，不自动宣告整个 P1 通过。领域依据：[票 9](09-file-git-recovery.md)、[票 19](19-storage.md)、[票 10](10-execution-lifecycle.md)。以现行决议为准，原型与旧记录不覆盖父规格的收口顺序。

## Comments

- 2026-11-03：用户确认 29 张纵向切片后，本票作为 47 的子票在本地发布；标题、范围与直接依赖沿用已确认方案。未认领、未实施、未提交、未推送或写 GitHub，父票 47 保持不变。
- 2026-11-03：P1 剩余票 50–76 授权下认领实施；集成分支 `codex/p1-remaining`（基线 `d8b8edea`），本票分支 `codex/p1-53-change-batch-baseline`。未推送、未写 GitHub，父票 47 不改。
