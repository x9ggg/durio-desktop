# 97：分支创建与切换

ID: 97
Type: task
Status: ready-for-agent
State: open
Assignee: none
Blocked by: 93
Parent: 86
Stage: P2
GitHub: none
GitHub last known: not-created
Sync: pending（仅发布本地实施票；远端恢复后创建真实映射）
Updated: 2026-11-14

父规格：[86：P2 Git](86-p2-git-operations.md)。沿用其已确认范围、领域契约、测试接缝与授权边界；编号为本地编号。

**What to build:** 用户在 BranchPicker 里从当前位置创建并切换到新分支，或切换到已有分支。未提交的内容不会被静默清理；Agent 还在写入时不能切换。

**Blocked by:** [93](93-panel-git-operations-init-and-staging.md)。

## Acceptance criteria

- [ ] BranchPicker 列出本地分支与远端跟踪分支，标出当前分支；被其他 worktree 占用的分支带标签且不可切换。
- [ ] 「创建分支」从当前 HEAD 创建并切换，工作区与 index 原样（P2 场景 7）；名称不合法或已存在时拒绝并说明。
- [ ] 选择远端跟踪分支时创建同名本地分支并跟踪它，不联网。
- [ ] 切换会覆盖未提交内容时被拒：界面列出阻塞文件，只提供「取消」与「先去提交」，工作区与 index 不变（P2 场景 7）。
- [ ] 该 Workspace 有未收束的写入 Run 时切换不可用并说明原因；切换执行期间持有写入归属，与 Agent 写入、恢复串行（P2 场景 8 的切换部分）。
- [ ] 有未保存缓冲时先走既有的未保存门控。
- [ ] 切换后：干净缓冲按磁盘新内容重载，脏缓冲进入冲突状态，版本变化的待审阅文件刷新审阅（P2 场景 9 的重载部分）；批次与检查点不被删除或改写。
- [ ] 游离 HEAD 时可以提交，并提供「从这里创建分支」。

## Scope and verification

不提供强制切换、自动 stash、丢弃后切换、检出任意提交、分支删除与重命名。切换前不自动建检查点。

验证沿用[父规格的 Testing Decisions](86-p2-git-operations.md#testing-decisions)：接缝 ①②③；场景 7、8、9。领域依据：[票 41](41-git-operations-surface.md#answer) Q4、[票 09](09-file-git-recovery.md#answer)。 本票通过只证明本切片，不自动宣告 P2「Git 操作面」行通过。

## Comments

- 2026-11-18 自主裁定（实现者 A2）：
  - 名称不合法／已存在、目标分支不存在／是当前分支／被其他 worktree 占用、远端跟踪分支的同名本地分支已存在，均在派发前由读取模块判定并拒绝（返回说明，不登记面板操作记录）；依据 86「创建分支：只从当前 HEAD」与 93 既有「派发前拒绝」做法，避免解析 git 文案。
  - 切换被拒的阻塞文件：Git 以非零退出拒绝后，由读取模块计算「HEAD 与目标提交之间不同、且在 index／工作区／未跟踪中有未提交内容」的文件，随结果记为 `switchBlockers`；不解析 stderr、不重试、不追加强制参数。原始输出仍完整保留。
  - 写入归属：切换与跟踪在派发时以 `now_or_never` 取得该 Workspace 的写入归属（与 Restore 同一协调者、同一判定），并随独立的结果收束任务持有到结果记下；调用方取消不提前释放。有停止未决（`unsettled_run`）或归属被占用时拒绝，BranchPicker 读取时显示同一原因（一处判定）。创建分支不移动文件，不取归属（86：面板操作除切换与中止外不取归属）。
  - 未保存门控：沿用发送任务的门控（同一记录决定的宿主入口），以 `purpose: 'switch'` 改写说明与按钮；「保留未保存修改并切换」不给标签打「任务只用了磁盘版本」。切换结束后编辑器按磁盘核对全部打开标签（干净重载、脏缓冲进入冲突），审阅沿用文件监听刷新。
- 2026-11-18 自主裁定（协调者裁定，merger 执行）：只集成，不技术关闭。来源 `ticket/97-branch-create-and-switch`／`00fd256b59bd27c8ddf5c5d1ae156a3b6f7e8163`（产品 `d39a7302f`，已合入 INT `6961343`）正常快进进入 `int/p2-git-86`，tree `a0f637825540aa485d6badcb904d6cd46e45c81a` 与合并提交正常完整 hook（`pnpm check` exit 0）验证的 stagedTree 相同。前七条验收已有保存的自动证据；第八条中「从这里创建分支」已有证据，但「游离 HEAD 时可以提交」的提交动作属票 96，96 尚未并入，没有证据。关票条件要求逐条有证据，所以本票保持 open。集成不阻塞其他条目，也最容易撤回。待 96 并入后，补一条「游离 HEAD 下面板提交成功」的自动用例（经 heavy.sh 保存 RED／GREEN），再审计关票。依据：ORIGINAL-REQUEST「关票条件与票据更新」；[merger 记录](../deliveries/86-p2-git/97/MERGER.md)。
- 2026-11-18 自主裁定（接续实现者 A3）：游离 HEAD 下面板提交由 git 与 96 的提交动作原生满足，本票未改产品代码，因此只有通过的行为测试、没有 RED。新增宿主用例 `committing_on_a_detached_head_stays_detached_at_the_new_commit`（合入 INT `0c3accb68` 后，经 heavy.sh 首跑即 PASS：`~/Durio-artifacts/p2-git-86/97/green-detached-commit-first-run/`；格式化后按提交字节重跑 `green-detached-commit/` PASS），断言产生以原 HEAD 为父的新提交、HEAD 仍游离并指向它、分支引用不动、BranchPicker 读到该 SHA；视图 `green-detached-view` 证明显示短 SHA 与「从这里创建分支」。无变更函数，CRAP／变异不适用。State 不改，关票审计留给协调者。
