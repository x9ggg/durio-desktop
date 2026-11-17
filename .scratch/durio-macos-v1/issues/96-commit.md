# 96：提交

ID: 96
Type: task
Status: ready-for-agent
State: open
Assignee: none
Blocked by: 87, 93
Parent: 86
Stage: P2
GitHub: none
GitHub last known: not-created
Sync: pending（仅发布本地实施票；远端恢复后创建真实映射）
Updated: 2026-11-14

父规格：[86：P2 Git](86-p2-git-operations.md)。沿用其已确认范围、领域契约、测试接缝与授权边界；编号为本地编号。

**What to build:** 用户在 CommitBox 里写提交信息并提交已暂存的内容。提交用用户自己的身份，仓库的 hook 照常运行；失败时看到原始输出。

**Blocked by:** [87](87-git-environment-and-agent-convention.md)、[93](93-panel-git-operations-init-and-staging.md)。

## Acceptance criteria

- [ ] 提交内容恰好是 index：外部做的部分暂存只提交已暂存的部分，工作区余下的修改仍在（P2 场景 4）。
- [ ] 提交前列出将提交的文件；index 为空时不能提交；提交信息必填并原样成为提交信息（含多行、引号与非 ASCII 字符）。
- [ ] 含待审阅改动的文件可以提交，CommitBox 提示数量；提交后这些文件的审阅状态不变（P2 场景 5）。
- [ ] 有未保存缓冲时列出清单；提交内容是磁盘版本，不含缓冲（P2 场景 5）。
- [ ] 缺少作者姓名或邮箱时在派发前拒绝并给出指引，仓库不发生变化。
- [ ] hook 失败、仓库强制签名时提交失败：界面显示 git 的原始输出，index 不变，结果记录为失败（P2 场景 6）。
- [ ] 成功的提交在两段式记录的结果里带提交 SHA；状态与提交历史随即刷新。
- [ ] 不提供 `--no-verify`、amend 与「生成提交信息」。

## Scope and verification

合并进行中的预填合并信息在票 99。

验证沿用[父规格的 Testing Decisions](86-p2-git-operations.md#testing-decisions)：接缝 ①③；场景 4、5、6。领域依据：[票 41](41-git-operations-surface.md#answer) Q3。 本票通过只证明本切片，不自动宣告 P2「Git 操作面」行通过。

## Comments

- 2026-11-14 自主裁定（A1）：票 41 Answer Q3 要求原样提交整个 index，票 22 Answer「打开、身份与 Git 识别」及「多 Workspace 下的 Git 界面与两种审阅范围」（行 100／165）要求操作当前选定 Workspace、提供「改为打开仓库根」。二者交界采用派发前核对整个 Repository：若 index 含 Workspace 范围外的已暂存内容或未解决冲突，拒绝并指引打开仓库根；不静默部分提交。真实拒绝与根目录继续证据在本票交付中登记。本条不改父规格或已决 Answer。
- 2026-11-18 自主裁定（A2）：宿主在派发前也拒绝空 index 与空白提交信息（边界校验，与 CommitBox 一致）。理由：提交使用 `--cleanup=verbatim` 原样保留信息，此模式下 git 不会拒绝空或纯空白信息；只靠界面会留下宿主入口的缺口。
- 2026-11-18 自主裁定（A3）：身份预检读取本次授权生成、边界内 git 实际使用的账户配置（`GIT_CONFIG_GLOBAL`，只含账户的 user.name／user.email）与仓库共享配置 `commondir/config`；空白值视为缺失（git 本身拒绝空身份）。不评估 `includeIf` 条件与 `config.worktree`：只会在这些少见配置下多拒绝，不会让 git 以自动推断的身份提交。依据：真实 RED 证明缺 user.name 时边界内 git 会用推断身份 exit 0 提交。
- 2026-11-18 自主裁定（A4）：沿用 A1，Workspace 内的未解决冲突同样在派发前拒绝，指引先标记已解决；范围外冲突或已暂存内容（含从范围外重命名进来的旧路径）指引打开仓库根。
- 2026-11-18 自主裁定（A5）：hook 失败、强制签名失败、提交后审阅状态不变、未保存缓冲不入提交，均由 git 与既有两段式记录原生满足，本票未改产品代码，因此只有通过的行为测试、没有 RED；变异中相关语义点仍需被这些测试杀死。`--no-verify`／amend／生成提交信息不提供：协议 `GitPanelAction::Commit` 只携带 `message`，参数固定。
