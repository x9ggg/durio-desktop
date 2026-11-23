# 103：面板与审阅区的操作结果文字不在状态变化后残留

ID: 103
Type: task
Status: ready-for-agent
State: closed
Resolution: completed（2026-11-23 用户接受）
Assignee: none
Blocked by: none
Parent: 86
Stage: P2
GitHub: none
GitHub last known: not-created
Sync: pending（2026-11-23 用户接受、本地 closed／completed 并合入 main；远端恢复并获授权后创建真实映射、同步实现／验收／关闭并回读）
Updated: 2026-11-23（用户接受，本地合入 main）

父规格：[86：P2 Git](86-p2-git-operations.md)。沿用其范围、领域契约、测试接缝与授权边界；编号为本地编号。本票是 P2 Git 原生界面验收后的跟进票，不影响 87–100 的接受与 P2「Git 操作面」行的结果。

处理顺序：第 3／9。协调者推荐的处理顺序，用户 2026-11-18 回复「9 条都开票，按你推荐排优先级」批准。编号即顺序。

**现象：** 上一次操作的结果文字会留在界面上，与当前状态不符：外部切换分支后、Git 读取失败期间，CommitBox 下仍显示上一次的「Git 操作已完成 …」；恢复结果提示（「有冲突，整批暂缓…」「已恢复全部 1 项…」）不随所选批次或新会话清除；「已填入当前会话的输入框，可编辑后发送，或清空草稿取消。」在发送后不消失。

**来源：** [P2 Git 原生验收记录](../deliveries/86-p2-git/native-20261118/README.md)的观察；证据在 `/Users/nineofour/Durio-artifacts/p2-git-86/native-20261118/`：part2（`ax/s9-03-b-dirty.tsv`）；part3a 场景 14b（`shots/14b-01-not-collected.png`）；part3b（`ax/s9-3g-run2-done.tsv`、`ax/s12-3b-batch.tsv`）。

## Acceptance criteria

- [x] Git 状态读取失败时，面板不再显示上一次面板操作的成功或失败结果。（自动化覆盖；2026-11-20 原生验收通过）
- [ ] 外部造成 HEAD 或分支变化后，上一次面板操作的结果文字不再作为当前结果显示。（部分满足：分支名变化、游离 SHA 变化、分支↔游离切换已覆盖；同一分支上的 HEAD 移动未覆盖，待用户裁定，见 Comments；2026-11-20 原生验收：分支变化通过，同分支外部提交后旧结果仍显示，与待裁定项①一致；2026-11-23 用户裁定：同分支 HEAD 移动转票 110）
- [x] 恢复结果提示只显示在它所属的批次上；切换批次或会话后不显示别的批次的结果。（自动化覆盖；2026-11-20 原生验收通过）
- [x] 「让 durio 解决」的预填提示在草稿发送或清空后消失。（自动化覆盖；2026-11-20 原生验收通过）

## Scope and verification

按 [docs/agents/testing.md](../../../docs/agents/testing.md)：行为变化先取得有效 RED，再做最小实现；复用既有用例与真实入口夹具。只改本票描述的现象，不顺手调整相邻行为。

## Comments

- 2026-11-18：按用户「9 条都开票」新建。未认领、未实施；未推送、未写 GitHub。
- 2026-11-18：实现分支 `impl/103`，HEAD `2dacb5406`（已含集成分支 `edae87600`）。修复提交：`9e3e5e73f`（Git 读取失败或 HEAD 变化后不再显示面板结果）、`cd3e622dd`（恢复结果只显示在所属批次上）、`e6038a356`（草稿发送或清空后去掉「已填入当前会话的输入框」提示）、`3b7abbfb4`（面板结果保留宿主报告的 HEAD 位置，重构）、`e827333a0`（被拒恢复所属批次不在列表时仍可见）。改动在 `gitPanelView.ts`、`restoreView.ts`、`gitChangesView.ts` 及 `ReviewPanel.tsx`／`GitPanelControls.tsx`／`App.tsx`。证据 `.scratch/checks/103-*`，汇总 `.scratch/checks/103-metrics/README.md`：panel／restore／prefill／unplaced 各有 RED（TEST_FAILED）与 GREEN（PASS）；`103-restore-red-invalid-name` 为用例名写错的 INCOMPLETE 运行，以 `103-restore-red` 为准；变更行变异全部 KILLED。
- 2026-11-18：验收条目 2 只算部分满足：分支名变化、游离 SHA 变化、分支↔游离切换会隐藏旧结果（覆盖原生观察「外部切换分支后」）。待用户裁定：①同一分支上的 HEAD 移动（外部提交／reset）看不出来，因为 `GitHead` 在分支上不带 SHA；补上需改协议与 Rust 侧约 17 处构造点，未做。②调用本身抛错的提示、宿主报告「HEAD 未采集」的结果只在读取失败时隐藏，HEAD 变化时不隐藏（无可比位置）。③被拒恢复所属批次不在列表时回落到顶部显示（协调者要求修的回退，已修，`e827333a0`）。④原生界面未验。
- 2026-11-18：merger 以 `--no-ff` 并入 `int/p2-followups-101-107`（合并 `1385a925f`，无冲突，合并树与 `2dacb5406` 只差 106 的票据提交）。经 `scripts/agent-checks/heavy.sh pnpm check` 运行合入检查，exit 0：Rust 1264 通过／0 失败／26 ignored，Node 741 通过／0 失败（desktop 548、gateway 48、fixtures 145）；日志 `.scratch/checks/103/merge/pnpm-check.log`。State 记为已实现，待用户接受；未推送、未写 GitHub。
- 2026-11-19：评审修复并入 `int/p2-followups-101-107`（合并 `b46761e13`，`impl/review-fix` HEAD `ea46d284d`，评审清单 `.scratch/checks/review-fix/review-findings.md`，证据与度量 `.scratch/checks/review-fix/`（汇总 `metrics/README.md`）；合入 `pnpm check` exit 0（Rust 1269／0 失败／26 ignored，Node 748））。T4 `151239a70`：`publishPanel` 拆出 `publishRecord`，CRAP 11.1 → 3，无行为变化。T5 `3d42ea4a7`、`c2e2474da`：`PREFILLED` 与 `afterDraft` 移到 `reviewView.ts` 并改名 `noticeAfterDraftChange`，补「只清空文字或只移除附件仍保留提示」两条断言（变异 6／6 KILLED）。T6 `73baf34ec`：`restoreNotice` 的 `requested` 改为必填。T1 `2764a6eb2` 共用成功判定，见票 107。State 不变；未推送、未写 GitHub。
- 2026-11-20：在集成分支 `38e9bc2b8` 的开发构建上做了原生界面验收（`durio-desktop` sha256 `18e02790…da03b`，证据 `/Users/nineofour/Durio-artifacts/p2-followups-101-107/native-20261120/`，清单 `evidence-sha256.txt` 的 sha256 为 `a3f6abe7…f492df84e`），记录见[原生验收记录](../deliveries/p2-followups-101-107/native-20261120/README.md)。A 段结果：条目 1、3、4 通过；条目 2 分支变化时通过，同分支外部提交后「Git 操作已完成」仍显示，与待裁定项①一致。新观察（与待裁定项①同类）：读取恢复且 HEAD 不变时旧结果重新出现；B 段另见外部删掉 `index.lock` 后改动列表仍显示旧失败、开始合并后 CommitBox 仍显示旧成功。State 不变；未推送、未写 GitHub。
- 2026-11-23 用户裁定（用户回复「都按推荐」；以下是协调者的推荐，经此批准）：待裁定项①不在本票内做，转 [票 110](110-panel-result-outlives-its-repository-state.md)，与 2026-11-20 原生验收的两条同类观察（读取恢复后旧结果重新出现；外部状态变化后 CommitBox 与改动列表残留旧结果）合并处理。待裁定项②随票 110 一并考虑。本票按现有覆盖范围接受。

## Acceptance and main integration record（2026-11-23）

用户于 2026-11-23 回复「都按推荐」，批准协调者的推荐：接受本票，并授权本地合入 `main`。`main` 从 `78b5fb917e3a69853e0510477376ecf65f39498b` 以 `git merge --ff-only` 快进到 `int/p2-followups-101-107` 的 `462964546a96ad9e5ecc8af605b93d373b07d375`，无冲突。产品树与通过完整 `pnpm check` 的合并 `b46761e13` 相同，复用该次检查，[合入回读](../deliveries/p2-followups-101-107/main-merge.json)。原生界面验收见 [native-20261120](../deliveries/p2-followups-101-107/native-20261120/README.md)，其中未验证的条目与限制照原样保留。未推送、未写 GitHub。
