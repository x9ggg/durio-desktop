# 98：让 durio 解决合并冲突

ID: 98
Type: task
Status: ready-for-agent
State: open
Assignee: none
Blocked by: 95
Parent: 86
Stage: P2
GitHub: none
GitHub last known: not-created
Sync: pending（仅发布本地实施票；远端恢复后创建真实映射）
Updated: 2026-11-14

父规格：[86：P2 Git](86-p2-git-operations.md)。沿用其已确认范围、领域契约、测试接缝与授权边界；编号为本地编号。

**What to build:** 用户在「合并冲突」组上点「让 durio 解决」，Agent 给出一份解决方案；它以待审阅改动呈现，由用户决定接受还是拒绝。

**Blocked by:** [95](95-merge-conflict-detection.md)。

## Acceptance criteria

- [ ] 「合并冲突」组提供「让 durio 解决」入口；它在当前会话预填一条可编辑的 Turn，冲突文件清单与进行中的 Git 操作信息作为附件，发送前用户可以修改或取消。
- [ ] 假上游捕获的实际模型请求里，指示含四项约定：不暂存、不继续、不提交、不中止（P2 场景 12）。
- [ ] 随后的 Run 是普通 Run：授权、写入门控与未保存门控与其他 Run 相同。
- [ ] Agent 对工作文件的修改进入改动批次并待审阅；批次基线是带冲突标记的磁盘版本。
- [ ] 拒绝该批次后文件恢复到带冲突标记的版本（P2 场景 12）。
- [ ] Run 结束后 index 与进行中的 Git 操作状态由用户决定：durio 不自动标记已解决、不自动继续。
- [ ] 没有合并冲突时不显示该入口。

## Scope and verification

标记为已解决、继续与中止在票 99。不保证真实模型遵守约定。

验证沿用[父规格的 Testing Decisions](86-p2-git-operations.md#testing-decisions)：接缝 ②③；场景 12。领域依据：[票 41](41-git-operations-surface.md#answer) Q7。 本票通过只证明本切片，不自动宣告 P2「Git 操作面」行通过。
