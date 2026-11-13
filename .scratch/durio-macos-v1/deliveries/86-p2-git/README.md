# P2 Git 86 集成交付

本轮于 2026-11-14 初始化。父规格 [86](../../issues/86-p2-git-operations.md) 保持 open；87–100 全部 open，尚无产品实现或技术关闭。详细规格只维护在责任票中。

- 基线：`main` 的 `02d829fcc949dd50e8da2da94be84eb95ce50741`，创建前工作区干净。
- 集成分支：`int/p2-git-86`。
- 集成 worktree：`/Users/nineofour/Durio-desktop/.claude/worktrees/p2-git-86-integration`，merger 单写。
- 产品候选提交／tree：尚未固定；初始化提交身份由 Git 历史与交回记录确定。
- 授权与限制：[SESSION](SESSION.md)；行动及理由：[ACTIONS](ACTIONS.md)。不推送、不合 main、不运行真实模型、不读取真实凭证或默认 App 数据、不做原生验收。
- 首批 frontier：87、88、89；完成前置并经 merger 集成后才释放下游。共享主题 README／SYNC 由 merger 单写。

## 子票任务图

| 子票 | 前置 | 当前状态 | 实现提交 |
| --- | --- | --- | --- |
| [87：边界内的 Git 环境与 Agent Git 约定](../../issues/87-git-environment-and-agent-convention.md) | none | open；可派发 | 尚无 |
| [88：Git 识别与文件树状态](../../issues/88-git-identification-and-tree-status.md) | none | open；可派发 | 尚无 |
| [89：编辑器里的冲突块](../../issues/89-editor-conflict-blocks.md) | none | open；可派发 | 尚无 |
| [90：仓库未提交改动与 Diff 比较对象](../../issues/90-uncommitted-changes-and-diff-targets.md) | 88 | open；等待前置 | 尚无 |
| [91：批次与检查点记录捕获时的分支与 HEAD](../../issues/91-batch-capture-head-and-restore-precheck.md) | 88 | open；等待前置 | 尚无 |
| [92：Git 效果记在 ToolCall 上](../../issues/92-git-effects-on-tool-calls.md) | 88 | open；等待前置 | 尚无 |
| [93：面板写操作通路：初始化 Git、暂存、取消暂存、放弃更改](../../issues/93-panel-git-operations-init-and-staging.md) | 90 | open；等待前置 | 尚无 |
| [94：提交历史](../../issues/94-commit-history.md) | 90 | open；等待前置 | 尚无 |
| [95：合并冲突的检测与呈现](../../issues/95-merge-conflict-detection.md) | 90 | open；等待前置 | 尚无 |
| [96：提交](../../issues/96-commit.md) | 87, 93 | open；等待前置 | 尚无 |
| [97：分支创建与切换](../../issues/97-branch-create-and-switch.md) | 93 | open；等待前置 | 尚无 |
| [98：让 durio 解决合并冲突](../../issues/98-agent-assisted-conflict-resolution.md) | 95 | open；等待前置 | 尚无 |
| [99：标记已解决、继续与中止](../../issues/99-resolve-continue-and-abort.md) | 89, 95, 96 | open；等待前置 | 尚无 |
| [100：提交历史的 durio 标记与操作记录](../../issues/100-durio-commit-marks-and-operation-log.md) | 92, 94, 96 | open；等待前置 | 尚无 |

## 验证与待办

P2 Git 操作面的十五场景均未验证；最终报告将逐项绑定证据，当前不改写 [P2 场景及结果](../../../../docs/acceptance/stages/p2.md)。每票交付存放本目录的 `<NN>/`，保留有效 RED／GREEN、CRAP、dryer、mutator、验收与集成后检查记录。

本次仅初始化文档；产品测试、CRAP／重复度／变异、Standards／Spec 最终评审均不适用于此次文档改动，后续产品候选仍须完成。最终候选固定后执行两轴评审与共享重型锁下完整 `pnpm check`。

自主裁定：无产品裁定。磁盘清理：未执行。剩余授权边界按 SESSION 执行；未具备关票条件前所有票保持 open。

初始化文档检查：`pnpm docs:check` PASS，3 份受维护文档通过；交付归档按项目规则 excluded，详见 [结果](initial-docs-check.json)。`git diff --check` 通过。
