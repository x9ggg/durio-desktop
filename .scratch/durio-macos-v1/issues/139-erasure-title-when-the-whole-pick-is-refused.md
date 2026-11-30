# 139：逐选整次被拒时，彻底清除确认框的标题不写可清除的个数

ID: 139
Type: task
Status: ready-for-agent
State: closed
Resolution: completed（2026-11-30 用户接受）
Assignee: none
Blocked by: none
Parent: 125
Stage: P2
GitHub: none
GitHub last known: not-created
Sync: pending（2026-11-30 用户接受、本地 closed／completed 并快进合入 main；原生界面复核未做；远端恢复并获授权后创建真实映射并回读）
Updated: 2026-11-30（用户接受并快进合入 main）

父规格：[125：数据生命周期](125-data-lifecycle.md)；编号为本地编号。来源是[规格 125 原生验收的补做](../deliveries/125-data-lifecycle/native-20261129/README.md)里票 130 的新观察。它不违反票 130 的验收条目，按规格默认应记为现状；2026-11-29 用户在提问框中选择另开本票。只开票，未批准实施。

**现象：** 逐个选中 Run 做彻底清除时，只要其中有一个不能清除，整次就被拒。如果选中的 Run 里同时有可清除的和不可清除的，确认框的标题写「彻底清除 1 个 Run」（按可清除的个数），下面一行却写「1 个 Run 不能彻底清除：1 个有已固定的批次；本次未清理任何 Run」，确认按钮不可用。实际是整次拒绝，标题读起来像会清除 1 个。只有选中的全都不能清除时，标题才是「彻底清除 0 个 Run」。

**证据：** `~/Durio-artifacts/p2-125-int/native2/t/RESULT.md` 新观察 1，`t/ax/t3-mixed-erase.tsv`、`t/shots/t3-mixed-erase.png`。

## Acceptance criteria

- [ ] 逐选整次被拒时，确认框的标题不再让人以为会清除若干个 Run：标题与「本次未清理任何 Run」一致。
- [ ] 先核实内容清理的逐选拒绝框是否有同样的问题；有就一并改，写法保持一致。
- [ ] 按日期选时的标题与「将跳过 N 个」不变；确认按钮的可用与否、逐个原因与出路不变。

## Scope and verification

只改确认框的标题文案（`apps/desktop/src/contentCleanupView.ts`）。验证沿用[父规格的 Testing Decisions](125-data-lifecycle.md#testing-decisions)：接缝 ③。

## Comments

- 2026-11-29：用户在提问框中选择「开一张跟进票」，据此新建。未认领；未推送、未写 GitHub。
- 2026-11-30，实现并入 `int/audit-fixes-20261130`（待用户接受）：来源分支 `swarm/frontend-cleanup` 提交 `c19ee27a8`（合并 `3ddf5c682`），经独立核验 `verifier-ts` 通过（board #23）。
  - 改动：核实内容清理与彻底清除的逐选拒绝框均有同样问题，在 `apps/desktop/src/contentCleanupView.ts` 一并修正：逐选整次被拒时，彻底清除确认框标题改为「不能彻底清除所选 Run」，内容清理确认框标题改为「不能清理所选 Run 的内容」，与「本次未清理任何 Run」一致；按日期选时的标题、「将跳过 N 个」及按钮／原因／出路保持不变，已补齐单元测试。
  - 未验证项：原生界面定向复核尚未执行。
  - 状态改为「已实现，待用户接受」；未并入 `main`，未推送、未写 GitHub。
- 2026-11-30，用户接受并本地合入 `main`：用户回复「全按推荐推进」，批准接受本票并快进 `main`（`09e824e4a` → `e716914c4`，来源 `int/audit-fixes-20261130`）。本地状态置为 `closed`／`completed`；未推送、未写 GitHub。
