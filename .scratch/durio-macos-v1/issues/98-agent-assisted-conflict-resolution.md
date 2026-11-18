# 98：让 durio 解决合并冲突

ID: 98
Type: task
Status: ready-for-agent
State: closed
Resolution: completed（2026-11-18 用户接受）
Assignee: none
Blocked by: 95
Parent: 86
Stage: P2
GitHub: none
GitHub last known: not-created
Sync: pending（2026-11-18 用户接受、本地 closed／completed 并合入 main；远端恢复并获授权后创建真实映射、同步实现／验收／关闭并回读）
Updated: 2026-11-18（用户接受，本地合入 main）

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

## Delivery record

- 实现分支：`ticket/98-agent-assisted-conflict-resolution`；产品提交 `ed1084fac30e50268ac98e79f2534e262f4ba6a0`；正式交回 `15cefb658cb7f37eac3df79b25f55d7a3f481d66`；起点 `f3e68cd4`。
- 同步当前 INT 的合并提交 `2fe439f6aca2fcfcd65a078f7a6283f93a971855`（tree `f280f47dd247c7f95bbfe33a6b417a663219a8ba`），`int/p2-git-86` 正常快进到该提交。
- 证据：[实现交付](../deliveries/86-p2-git/98/README.md)（七条验收逐项绑定、5 份有效 RED、GREEN、18 函数 CRAP 最高 6、30 项当前唯一变异全部 KILLED）；[merger 记录](../deliveries/86-p2-git/98/MERGER.md)；原件根 `/Users/nineofour/Durio-artifacts/p2-git-86/98/`。
- 覆盖 P2 场景 12（辅助解决产出待审阅、拒绝恢复标记、实际请求含四项约定），自动通过；不宣告 P2「Git 操作面」整行通过。
- 限制：不验证真实模型遵守约定；未运行原生 UI、真实 Provider、真实凭证／Keychain／TCC；未推送、未合 main、未写 GitHub。自主裁定见下方 Comments（专用 `AttachmentRequest::GitConflicts` 附件、四项约定只进带附件 Turn 的系统指示、单附件上限与秘密编码前后核对）。

## Comments

- 2026-11-14（A1 实施，自主裁定）：冲突清单与进行中操作采用一种可移除的专用附件请求 `AttachmentRequest::GitConflicts`，在发送时由宿主重新读取并冻结，复用既有附件上限、幂等受理与 Blob／核心库记录；不新增执行模式、授权类型或 Git 写操作。清单范围沿用 95 的当前 Workspace 展示范围，操作类型属于整个 Repository，不推断范围外冲突已解决。
- 2026-11-14（A1 实施，自主裁定）：四项约定只加入带该附件的 Turn 的系统指示，`InstructionText` 来源标识为宿主固定的 `durio:git-conflict-resolution`，不虚构 Workspace 文件；后续普通 Turn 不继承。生成附件与文件附件共用单项读取上限，超限整次拒绝而不截断清单；已知秘密值同时按编码前原值与编码后附件核对。
- 2026-11-18（实现者交回）：产品提交 `ed1084fac30e50268ac98e79f2534e262f4ba6a0` 已过正常完整 hook；七条验收逐项绑定、有效 RED／GREEN、18 函数 CRAP 最高 6、30 项当前唯一变异全部 KILLED，详见[交付记录](../deliveries/86-p2-git/98/README.md)。来源基线 `f3e68cd4` 早于 93／94，合并时须保留双方面板接线并由 Rust 源重新生成协议 TS。集成与技术关闭待 merger，State 保持 open。
- 2026-11-18（fresh merger）：INT `12b200af3` 合入票分支，`GitChangesPanel.tsx`／`ReviewPanel.tsx` 冲突按双方保留解决（93 暂存／放弃控件与 98 预填回调同时传递），协议 TS 由 Rust 源重新生成且与自动合并逐字相同。合并提交正常完整 hook 首次因 `crates/platform` 的 `dscl` 读取账户返回 eDSInvalidReference 失败（与本票无关，单独重跑通过），原样重试 PASS；INT 快进后经 heavy.sh 完整 `pnpm check` PASS（Rust 1225／0／26 既有 ignored，Node 505＋48＋145）。按关票条件技术关闭，待用户接受。

## Acceptance and main integration record（2026-11-18）

用户于 2026-11-18 回复「接受，合并」：接受本票，并授权本地合入 `main`。`main` 从 `02d829fcc949dd50e8da2da94be84eb95ce50741` 以 `git merge --ff-only` 快进到 `int/p2-git-86` 的 `7a33cf31902999efe886b536f2fcd917f7b57117`，无冲突。产品树与通过完整 `pnpm check` 的候选 `b20e2293b` 相同，复用该次检查，[合入回读](../deliveries/86-p2-git/main-merge.json)。证据全部是自动证据，没有原生界面验收。未推送、未写 GitHub。
