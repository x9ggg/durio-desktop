# 88：Git 识别与文件树状态

ID: 88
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

**What to build:** 打开目录后，durio 识别它与 Git 的关系，并在文件树上显示每个文件的 Git 状态与当前分支。状态随文件变化自动刷新，也能手动刷新；读不出来时显示原因。

**Blocked by:** None（无前置，可立即开始）。

## Acceptance criteria

- [ ] 引入票 21 选定的 Git 读取库作为宿主读取项目仓库的唯一入口；宿主进程不调用 git 可执行文件。
- [ ] 正确识别五种情况：普通仓库、linked worktree、仓库根在所选目录之上、目录内含嵌套仓库、非 Git 目录。
- [ ] 仓库根在上级时显示「仓库根在上级：…」并提供「改为打开仓库根」，状态只含 Workspace 子路径内的条目。
- [ ] 文件树显示来自主 Repository 的状态字母 M／A／U／D／R／C 与当前分支名（游离 HEAD 时为短 SHA）；嵌套仓库打标记且其内部不显示状态；非 Git 目录标「不是 git 仓库」、无字母。
- [ ] 仓库配置了 hook、filter、fsmonitor 时，读取状态不执行其中任何程序（P2 场景 2）。
- [ ] 状态读取失败时界面显示原因，不显示上一次的状态（P2 场景 3）。
- [ ] 文件变化、仓库元数据变化与手动刷新都会触发重新读取；连续触发合并为一次，读取不阻塞界面。
- [ ] 建立真实仓库测试夹具：用系统 git 在临时目录摆出所需状态，清除继承的 Git 路由环境变量并使用独立全局配置，供后续各票复用。

## Scope and verification

只读取与呈现文件树层面的状态。三组未提交改动的面板、Diff、提交历史与任何写操作不在本票。

验证沿用[父规格的 Testing Decisions](86-p2-git-operations.md#testing-decisions)：接缝 ①（宿主模块接口）与 ③（视图函数）；场景 2、3。领域依据：[票 22](22-project-workbench.md#answer)「打开、身份与 Git 识别」「文件树」、[票 21](21-macos-deployment.md#answer)、[票 25](25-isolation-route.md#answer)「宿主 Git 再执行」。 本票通过只证明本切片，不自动宣告 P2「Git 操作面」行通过。
