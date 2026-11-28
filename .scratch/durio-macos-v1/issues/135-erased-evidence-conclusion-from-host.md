# 135：「证据已彻底清除」由宿主给出结论，界面不匹配文案

ID: 135
Type: task
Status: ready-for-agent
State: open
Assignee: none
Blocked by: none
Parent: 125
Stage: P2
GitHub: none
GitHub last known: not-created
Sync: pending（2026-11-28 本地新建；远端恢复并获授权后创建真实映射并回读）
Updated: 2026-11-28（新建）

父规格：[125：数据生命周期](125-data-lifecycle.md)。沿用其已确认范围、领域契约、测试接缝与授权边界；编号为本地编号。来源是规格 125 集成分支的代码评审（`~/Durio-artifacts/p2-125-int/review/code-review.md`，评审对象 `int/data-lifecycle-125` `1ec642532`）的 S-4。评审修复轮没有修这一条，由 GPT 6.2 Astra 代用户裁定另开本票。未批准实施。

**现象：** 界面用 `g.stale.includes('证据已彻底清除')` 匹配宿主写进记录的自由文本，来判断一条验证证据是不是被彻底清除了（`verificationView.ts`）。同一句话在宿主是常量 `ERASED_EVIDENCE`（`store/erasure.rs`），界面又写了一份。宿主改了措辞，界面的判断就悄悄失效。这违反「一个结论只有一个来源」。

## Acceptance criteria

- [ ] 「证据已彻底清除」这个结论由宿主以结构化字段给出，界面只读这个字段，不再匹配文案。
- [ ] 界面显示与现在一致；已有记录（文案已经写进库的）仍然显示正确。
- [ ] 有用例证明：宿主文案变化时，界面的结论不变。

## Scope and verification

只改这一处结论的来源。验证沿用[父规格的 Testing Decisions](125-data-lifecycle.md#testing-decisions)：接缝 ① 与 ③。

## Comments

- 2026-11-28：按 Astra 对评审修复范围的裁定新建。未认领；未推送、未写 GitHub。
