# 87：边界内的 Git 环境与 Agent Git 约定

ID: 87
Type: task
Status: ready-for-agent
State: closed
Resolution: completed（2026-11-18 用户接受）
Assignee: none
Blocked by: none
Parent: 86
Stage: P2
GitHub: none
GitHub last known: not-created
Sync: pending（2026-11-18 用户接受、本地 closed／completed 并合入 main；远端恢复并获授权后创建真实映射、同步实现／验收／关闭并回读）
Updated: 2026-11-18（用户接受，本地合入 main）

父规格：[86：P2 Git](86-p2-git-operations.md)。沿用其已确认范围、领域契约、测试接缝与授权边界；编号为本地编号。

**What to build:** Run 的工具调用与终端实例在执行边界内运行 git 时，使用 durio 生成的最小 Git 配置：作者身份是用户真实的姓名与邮箱，没有凭证助手，不继承用户的 hooksPath 与 fsmonitor。Run 的系统指示带上固定的 Git 约定。

**Blocked by:** None（无前置，可立即开始）。

## Acceptance criteria

- [x] 边界内任何命令看到的全局 Git 配置都是 durio 生成的那一份，系统级配置不生效；项目自己的仓库配置仍然生效。
- [x] 生成的配置里 `user.name`／`user.email` 与用户真实全局配置一致，`credential.helper` 为空，不含 `core.hooksPath` 与 `core.fsmonitor`，`safe.directory` 覆盖已登记目录。
- [x] 读取用户真实全局配置不运行 git 可执行文件。
- [x] 脚本化 Run 在边界内提交后，提交的作者是用户身份；同一 Run 里读不到用户真实主目录下的凭证与 Git 配置。
- [x] 终端实例里运行 git 得到同样的配置。
- [x] 假上游捕获的实际模型请求里，系统指示含约定：除非用户在本 Task 里明确要求，不提交、不切换或新建分支、不改写历史、不推送（P2 场景 15）。
- [x] 用户真实全局配置缺少姓名或邮箱时，生成的配置如实缺少对应项，不编造身份。

## Scope and verification

只建立环境与约定；面板操作、Git 效果记录与界面不在本票。不新增审批类别，不识别 bash 中的 git 子命令。

验证沿用[父规格的 Testing Decisions](86-p2-git-operations.md#testing-decisions)：接缝 ②（Run 编排端到端夹具）与终端的既有边界测试；场景 15。领域依据：[票 25](25-isolation-route.md#answer)、[票 41](41-git-operations-surface.md#answer) Q5。 本票通过只证明本切片，不自动宣告 P2「Git 操作面」行通过。

## Comments

- 2026-11-14 自主裁定：沿既有 SupervisorHub 的账户目录来源解析标准 `.config/git/config` 与 `.gitconfig`，保留 XDG→Global 优先级；不把宿主进程的任意 Git 环境变量作为账户目录配置。每次授权生成独立快照，`safe.directory` 仅列该命令已登记的 Workspace 根，避免并发 Workspace 共享可变配置。读取失败拒绝派发，缺少身份项仍如实缺少。
- 2026-11-14 实施指针：[交付记录](../deliveries/86-p2-git/87/README.md)；包含下游共享授权入口 `Result<Authorized, String>` 的处理要求。本票保持 open；实现者交回后待 merger 集成验证与技术关闭。
- 2026-11-14 第二次尝试：原完整集成检查的缺输出失败仍未定因；诊断增强后完整宿主和有界 25 轮 services／jobs 并发组均未复现，仅提交不放宽断言的 ToolCall 状态诊断。最新提交 hook 完整 `pnpm check` PASS，原始失败保留；[本轮证据、工具限制与记录器分类说明](../deliveries/86-p2-git/87/ATTEMPT-2.md)。不声称根因已修复，State 保持 open，交 merger／最终评审核对。

- 2026-11-18 自主裁定（第二轮评审修复 F6，依据：本票验收「生成的配置如实缺少对应项，不编造身份」、票 41「缺失时拒绝并给指引」、规格 86 US27 → 最小可逆）：实测（RED `red-f6`）账户配置缺姓名或邮箱时，脚本化 Run 的 bash 在边界内 `git commit` 成功、作者由 git 按用户名与主机名推断。生成配置一律写 `user.useConfigOnly = true`（有身份时也写，提交行为不变，只多一行配置），git 改为报「identity unknown」并拒绝提交；按 git 语义仓库自身配置里的身份仍可用，与面板身份预检读取的两层一致（这一点未单独测试）。`assert_visible` 的期望清单因此加入 `user.useconfigonly=true`（规格驱动）。面板缺身份在派发前拒绝并留「未启动」记录的行为（96 A3、P-4）不变。证据：`/Users/nineofour/Durio-artifacts/p2-git-86/review-fixes-2/` `red-f6` → `green-f6`。本条只追加 Comments，不改 State。

## Delivery record

- 2026-11-14 第二次集成：来源完整 HEAD `7e022bd321f8e954dfc07f979693bd3e0281378f` 已正常快进至 `int/p2-git-86`，tree `88c891803b986e967e935a350147b7e2a0689137`。来源已经含最新 INT；复用其输入一致的完整 hook，并入后稳定 GREEN **36/36**，211 项输入前后相同。按本轮明确关票条件设置技术关闭，待用户接受；[merger 记录与原件](../deliveries/86-p2-git/87/MERGER.md)。
- 场景 15 自动通过；场景 6 只具备生成身份／缺项如实保留的环境前提，面板提交失败／输出／index／操作记录仍由 96 验证。父票 86 保持 open，未改 41 或 P2 场景及结果。
- **历史完整检查的单次缺输出失败仍未定因，不声称已修复。** 第二次诊断不放宽断言，最新完整 hook 与本轮受影响检查通过；最终 Standards／Spec 评审仍须回看此限制。原失败、无效 RED、SOURCE_CHANGED 及 mutator 跳过测试路径的原始记录全部保留。

以下为实现者两次交回时的记录；其中等待 merger 的状态已由上述第二次集成记录更新。

- 第二次诊断提交：`a1f22f1856626d5c86436396ede982218e5c4ffe`；完整检查 Rust 1137/0/26、desktop 442、gateway 48、fixtures 145；[第二次尝试与未定因限制](../deliveries/86-p2-git/87/ATTEMPT-2.md)。本轮没有产品行为变化，原 RED／Git GREEN／产品度量按说明复用。
- 分支：`ticket/87-git-environment-and-agent-convention`；产品提交：`33a327e0c7e81867dbb5650167547dafcec47546`。
- [完整交付记录、逐项验收及下游接口](../deliveries/86-p2-git/87/README.md)；[逐函数 CRAP](../deliveries/86-p2-git/87/METRICS.md)；[行动日志](../deliveries/86-p2-git/87/ACTIONS.md)。
- 三组有效 RED；最终 Git 切片 GREEN 8/8；23 个计入的变更函数 CRAP <10（最大 9.19）；dryer 无 ≥0.8 候选；mutator 1 K／2 已证明等价，11 个公开接缝行为回放全部有效 K。
- 产品提交钩子完整 `pnpm check` PASS：Rust 1137/0/26，desktop 431，gateway 48，fixtures 145。P2 场景 15 的自动切片通过，不代表完整 Git 操作面通过。
- 限制与自主裁定见 Comments／交付记录；只用合成账户、假上游与临时数据区，未运行真实 Provider／原生 UI／真实 Keychain。State 仍 open，等 merger 完成集成与受影响检查后技术关闭；未推送、未合 main、未写 GitHub。

## Acceptance and main integration record（2026-11-18）

用户于 2026-11-18 回复「接受，合并」：接受本票，并授权本地合入 `main`。`main` 从 `02d829fcc949dd50e8da2da94be84eb95ce50741` 以 `git merge --ff-only` 快进到 `int/p2-git-86` 的 `7a33cf31902999efe886b536f2fcd917f7b57117`，无冲突。产品树与通过完整 `pnpm check` 的候选 `b20e2293b` 相同，复用该次检查，[合入回读](../deliveries/86-p2-git/main-merge.json)。证据全部是自动证据，没有原生界面验收。未推送、未写 GitHub。
