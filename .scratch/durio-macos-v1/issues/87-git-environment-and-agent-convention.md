# 87：边界内的 Git 环境与 Agent Git 约定

ID: 87
Type: task
Status: ready-for-agent
State: open
Assignee: none
Blocked by: none
Parent: 86
Stage: P2
GitHub: none
GitHub last known: not-created
Sync: pending（仅发布本地实施票；远端恢复后创建真实映射）
Updated: 2026-11-14

父规格：[86：P2 Git](86-p2-git-operations.md)。沿用其已确认范围、领域契约、测试接缝与授权边界；编号为本地编号。

**What to build:** Run 的工具调用与终端实例在执行边界内运行 git 时，使用 durio 生成的最小 Git 配置：作者身份是用户真实的姓名与邮箱，没有凭证助手，不继承用户的 hooksPath 与 fsmonitor。Run 的系统指示带上固定的 Git 约定。

**Blocked by:** None（无前置，可立即开始）。

## Acceptance criteria

- [ ] 边界内任何命令看到的全局 Git 配置都是 durio 生成的那一份，系统级配置不生效；项目自己的仓库配置仍然生效。
- [ ] 生成的配置里 `user.name`／`user.email` 与用户真实全局配置一致，`credential.helper` 为空，不含 `core.hooksPath` 与 `core.fsmonitor`，`safe.directory` 覆盖已登记目录。
- [ ] 读取用户真实全局配置不运行 git 可执行文件。
- [ ] 脚本化 Run 在边界内提交后，提交的作者是用户身份；同一 Run 里读不到用户真实主目录下的凭证与 Git 配置。
- [ ] 终端实例里运行 git 得到同样的配置。
- [ ] 假上游捕获的实际模型请求里，系统指示含约定：除非用户在本 Task 里明确要求，不提交、不切换或新建分支、不改写历史、不推送（P2 场景 15）。
- [ ] 用户真实全局配置缺少姓名或邮箱时，生成的配置如实缺少对应项，不编造身份。

## Scope and verification

只建立环境与约定；面板操作、Git 效果记录与界面不在本票。不新增审批类别，不识别 bash 中的 git 子命令。

验证沿用[父规格的 Testing Decisions](86-p2-git-operations.md#testing-decisions)：接缝 ②（Run 编排端到端夹具）与终端的既有边界测试；场景 15。领域依据：[票 25](25-isolation-route.md#answer)、[票 41](41-git-operations-surface.md#answer) Q5。 本票通过只证明本切片，不自动宣告 P2「Git 操作面」行通过。
