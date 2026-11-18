# 91：批次与检查点记录捕获时的分支与 HEAD

ID: 91
Type: task
Status: ready-for-agent
State: closed
Resolution: completed（2026-11-18 用户接受）
Assignee: none
Blocked by: 88
Parent: 86
Stage: P2
GitHub: none
GitHub last known: not-created
Sync: pending（2026-11-18 用户接受、本地 closed／completed 并合入 main；远端恢复并获授权后创建真实映射、同步实现／验收／关闭并回读）
Updated: 2026-11-18（用户接受，本地合入 main）

父规格：[86：P2 Git](86-p2-git-operations.md)。沿用其已确认范围、领域契约、测试接缝与授权边界；编号为本地编号。

**What to build:** 改动批次与代码检查点记下捕获时所在的分支与 HEAD。用户在另一个分支或提交上恢复旧批次时，预检明确告知这一差异。

**Blocked by:** [88](88-git-identification-and-tree-status.md)。

## Acceptance criteria

- [x] Git Workspace 中新建的批次与检查点带有捕获时的分支与 HEAD；非 Git 目录为空。
- [x] 核心库以前向迁移增加该信息；既有记录保持为空且可正常读取与恢复。
- [x] 恢复预检在当前 HEAD 与捕获时不同时明示差异，并显示两边的分支或短 SHA。
- [x] 文件版本与批次结果版本不符时仍按既有规则作冲突处理，默认整批暂缓；HEAD 不同本身不构成拒绝理由（P2 场景 9 的恢复部分）。
- [x] 仓库在批次存续期间切换分支（由夹具以系统 git 完成）后，批次与检查点仍然存在且内容未变。
- [x] 捕获时读取 HEAD 失败不阻止批次建立，记录为空。

## Scope and verification

不实现分支切换界面；不改变既有恢复规则与非 Git 行为。

验证沿用[父规格的 Testing Decisions](86-p2-git-operations.md#testing-decisions)：接缝 ①，沿用恢复与基线的既有测试，并包含「从旧版本升级后数据仍在」的迁移测试；场景 9 的恢复部分。领域依据：[票 41](41-git-operations-surface.md#answer) Q4、[票 09](09-file-git-recovery.md#answer)。 本票通过只证明本切片，不自动宣告 P2「Git 操作面」行通过。

## Comments

- 2026-11-14（自主裁定）：捕获位置只存在代码检查点上，批次沿唯一 `baseline_id` 关联，不重复存两份分支／HEAD；结果检查点独立保留其实际捕获位置。读取失败与旧记录为空，不从当前仓库回填。实现与原始证据见[交付记录](../deliveries/86-p2-git/91/README.md)，本票保持 open，技术关闭交 merger。
- 2026-11-14（自主裁定／来源核对）：按票 41 Answer Q4「恢复时当前 HEAD 不同则在预检中明示；文件版本不符按票 09 冲突处理」，保留文件版本决定恢复的规则。票 86 用户故事 41 与本票 What to build 另要求「另一个分支或提交」可见，因此不同分支指向同一提交时也提示两边分支，但明确「HEAD 相同」。这是对分支差异的如实呈现，不把同一提交冒称 HEAD 改变，也不增加任何宿主恢复拒绝条件；HEAD 改变时仍按原决议提示。原始 RED／GREEN 和度量适用性记录在交付目录。
- 2026-11-14（自主裁定）：仓库被移除时展示捕获位置与「不是 Git 仓库」；当前读取失败时说明原因，允许继续走原有文件版本预检。短 SHA 沿既有文件树使用 8 位，协议与核心库保存完整值。捕获位置描述扫描开始时读到的事实，不声称外部并发写入下存在文件／Git 元数据的原子快照。

- 2026-11-14（fresh merger）：已先同步当前 INT（无新增差异），再正常快进集成 `9c1e579425a9176e0fe990fb399b4d6e0686c335`。六项自动验收、有效 RED／GREEN、度量与变异均成立，两侧稳定 HEAD 下宿主各 125 passed／1 原有 ignored、前端各 7 passed；完整 hook 适用性已核对，技术关闭（待用户接受）。场景 9 只通过恢复切片，缓冲／审阅刷新仍等待 97；[集成核验与回收记录](../deliveries/86-p2-git/91/MERGER.md)。

- 2026-11-18 自主裁定（第二轮评审修复 F2，依据：本票 Comments「短 SHA 沿既有文件树使用 8 位」、票 41 Q2「游离 HEAD @短 SHA」→ CODING_STANDARDS「一个决定只放一处」→ 最小可逆）：捕获位置只在 `gitTreeView.ts` 的 `gitCaptureText` 写一次，恢复预检与「操作记录」共用；短 SHA 长度只在 `shortSha` 定义（8 位）。规格没有规定分支位置的写法，选与状态头同格式的「分支 @短 SHA」，尚无提交写「分支（尚无提交）」。可见变化：恢复预检的「new 尚无提交」改为「new（尚无提交）」；`capture.head ?? ''` 兜底随之去掉。证据：`/Users/nineofour/Durio-artifacts/p2-git-86/review-fixes-2/` `red-f2` → `green-f2`。本条只追加 Comments，不改 State。

## Delivery record

- 实现分支：`ticket/91-batch-capture-head-and-restore-precheck`；产品提交：`932d5ff5b1be2d97990bf59ae9b25be612334aa4`。
- 六项自动验收与 P2 场景 9 恢复切片见[交付记录](../deliveries/86-p2-git/91/README.md)。有效 RED、124 项宿主回归、7 项前端行为、22 个变更函数 CRAP <10、17 个当前有效 K 均已保留原件；正常提交 hook 完整 `pnpm check` 通过。
- 原始根目录：`/Users/nineofour/Durio-artifacts/p2-git-86/91/`。第一轮无效变异、旧源码测量及一次明确归因后修复的旧夹具失败均保留，不冒充当前通过证据。
- 已并入 `int/p2-git-86`，完整来源 HEAD `9c1e579425a9176e0fe990fb399b4d6e0686c335`，整合 tree `d962607b2bc36ac7163108b55c9bbb12cd4d3bfc`；State closed／completed（技术关闭，待用户接受）。17 份 ignored 原件与覆盖二进制保全后正常删除干净且无占用的来源 worktree，分支保留；详情及最终受影响检查见 [merger 记录](../deliveries/86-p2-git/91/MERGER.md)。未做原生 UI、真实模型、真实 Provider 或远端操作，父票 86 只追加 Comments，P2 场景／结果未改。

## Acceptance and main integration record（2026-11-18）

用户于 2026-11-18 回复「接受，合并」：接受本票，并授权本地合入 `main`。`main` 从 `02d829fcc949dd50e8da2da94be84eb95ce50741` 以 `git merge --ff-only` 快进到 `int/p2-git-86` 的 `7a33cf31902999efe886b536f2fcd917f7b57117`，无冲突。产品树与通过完整 `pnpm check` 的候选 `b20e2293b` 相同，复用该次检查，[合入回读](../deliveries/86-p2-git/main-merge.json)。证据全部是自动证据，没有原生界面验收。未推送、未写 GitHub。
