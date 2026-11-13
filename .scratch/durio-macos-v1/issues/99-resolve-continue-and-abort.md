# 99：标记已解决、继续与中止

ID: 99
Type: task
Status: ready-for-agent
State: open
Assignee: none
Blocked by: 89, 95, 96
Parent: 86
Stage: P2
GitHub: none
GitHub last known: not-created
Sync: pending（仅发布本地实施票；远端恢复后创建真实映射）
Updated: 2026-11-14

父规格：[86：P2 Git](86-p2-git-operations.md)。沿用其已确认范围、领域契约、测试接缝与授权边界；编号为本地编号。

**What to build:** 合并冲突处理完后，用户在 durio 内把文件标记为已解决并继续完成这次操作；也可以中止，回到操作开始前。

**Blocked by:** [89](89-editor-conflict-blocks.md)、[95](95-merge-conflict-detection.md)、[96](96-commit.md)。

## Acceptance criteria

- [ ] 「标记为已解决」暂存该文件，对被删除的文件同样适用；文件仍含冲突标记时先警告，由用户确认后才执行（P2 场景 11）。
- [ ] 文件仍待审阅时可以标记，只提示不阻塞。
- [ ] merge 进行中且冲突已全部解决时，CommitBox 预填 git 准备好的合并信息，提交即完成合并。
- [ ] rebase、cherry-pick、revert 提供「继续」：以非交互方式执行并接受 git 准备好的信息；继续后出现新的合并冲突时如实回到冲突呈现。
- [ ] 仍有未解决的合并冲突时「继续」不可用并说明原因。
- [ ] 「中止」需确认，确认框写明工作区与 index 将回到操作开始前、期间的解决结果会丢失；确认后仓库回到开始前的状态（P2 场景 11）。
- [ ] 该 Workspace 有未收束的写入 Run 时「中止」不可用并说明原因；执行期间持有写入归属（P2 场景 8 的中止部分）。中止前不自动建检查点。
- [ ] 继续与中止都留下两段式记录；造成的文件变化按既有的外部修改规则进入编辑器与审阅。

## Scope and verification

不从面板发起 merge、rebase、cherry-pick、revert。

验证沿用[父规格的 Testing Decisions](86-p2-git-operations.md#testing-decisions)：接缝 ①③；场景 8、11。领域依据：[票 41](41-git-operations-surface.md#answer) Q6。 本票通过只证明本切片，不自动宣告 P2「Git 操作面」行通过。
