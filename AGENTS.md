## Agent skills

### Issue tracker

任务与规格暂用 `.scratch/` 下的本地 Markdown 跟踪，保留 GitHub 映射供恢复后同步。操作前读取 `docs/agents/issue-tracker.md`。

### Triage labels

分诊使用五个标准标签。设置标签前读取 `docs/agents/triage-labels.md`。

### Domain docs

采用 single-context 布局。探索代码和领域设计前读取 `docs/agents/domain.md`。

### Research and reference projects

全项目需要参考实现或调研产品行为、架构及技术方案时，读取 `docs/agents/research.md`；适用于规划、开发、调试、评审和验收。

### Checks and lifecycle regressions

运行检查、保存 RED／变异证据或评审生命周期并发变更前，读取 `docs/agents/testing.md`，复用检查入口与真实入口夹具。

### Orchestrating subagents

派发实现者、原生验收执行者或 merger 前，读取 `docs/agents/orchestration.md`：角色划分、交回标准、重型命令锁、界面快照参数与 worktree 位置。

### Local environment

在本机构建、运行度量工具、驱动界面、处理 TCC 或做隔离实验前，读取 `docs/agents/environment.md`。
