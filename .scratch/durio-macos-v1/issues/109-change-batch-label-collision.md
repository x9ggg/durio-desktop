# 109：同一会话里不同 Run 的批次标题可区分

ID: 109
Type: task
Status: ready-for-agent
State: open
Assignee: none
Blocked by: none
Parent: 86
Stage: P2
GitHub: none
GitHub last known: not-created
Sync: pending（2026-11-18 本地新建；远端恢复并获授权后创建真实映射）
Updated: 2026-11-23

父规格：[86：P2 Git](86-p2-git-operations.md)。沿用其范围、领域契约、测试接缝与授权边界；编号为本地编号。本票是 P2 Git 原生界面验收后的跟进票，不影响 87–100 的接受与 P2「Git 操作面」行的结果。

处理顺序：第 9／9。协调者推荐的处理顺序，用户 2026-11-18 回复「9 条都开票，按你推荐排优先级」批准。编号即顺序。

**现象：** 同一会话里两个不同 Run 产生的批次都显示为「Change Batch #1」（`reviewView.ts` 的标题取 `batch.seq`）。两者并列或先后出现时，单看标题分不出是哪一个。

**来源：** [P2 Git 原生验收记录](../deliveries/86-p2-git/native-20261118/README.md)的观察；证据在 `/Users/nineofour/Durio-artifacts/p2-git-86/native-20261118/`：part3b（`ax/s12-3b-batch.tsv`）。

## Acceptance criteria

- [ ] 同一视图里出现来自不同 Run 的批次时，每个批次的标题或紧邻的说明标出它所属的 Run，两个批次不再只显示相同的「Change Batch #1」。
- [ ] `seq` 的含义与存储不变；同一 Run 内多个批次的序号显示不变。

## 裁定（2026-11-18）

用户 2026-11-18 回复「待裁定的都按你推荐，不开始实施」，按协调者建议裁定：已确认 `seq` 是 Run 内序号（`store/batches.rs` 按 `run_id` 取 `max(seq)+1`），数据不改。呈现上给批次标题补上所属 Run 的标识，使同一视图里来自不同 Run 的批次可以区分。

裁定前的问题与选项：`seq` 若本来就是 Run 内序号，这是呈现问题而不是数据问题；也可能是既有设计。先确认 `seq` 的含义再决定改标题还是补 Run 标识。

## Scope and verification

按 [docs/agents/testing.md](../../../docs/agents/testing.md)：行为变化先取得有效 RED，再做最小实现；复用既有用例与真实入口夹具。只改本票描述的现象，不顺手调整相邻行为。

## Comments

- 2026-11-18：按用户「9 条都开票」新建。未认领、未实施；未推送、未写 GitHub。
- 2026-11-18：用户裁定待裁定项按协调者建议。Status 改为 `ready-for-agent`；按用户指示不开始实施。
- 2026-11-23：用户回复「都按推荐」，批准开始实施本票；2026-11-18「不开始实施」的指示就本票解除。
- 2026-11-23：实现分支 `impl/109`，起点 `9605d411d`，产品提交 `3a1f0e294`。审阅面板「本会话批次改动」的批次标题改为 `Change Batch #<seq> · 第 N 轮`，N 是所属 Run 的 `turnSeq`，即 Run 列表每行已显示的「第 N 轮」；两处共用 `runView.ts` 的 `turnText`。`selectedReviewSession` 把本会话 Run 的 `turnSeq` 一并带上，`sessionBatches` 给本会话的批次附上所属 Run 的 `turnSeq`（`SessionBatch`）。`seq`、协议与存储都没有改。例：同一会话两个 Run 的首个批次分别显示 `Change Batch #1 · 第 1 轮` 和 `Change Batch #1 · 第 2 轮`；第 2 轮 Run 的第二个批次显示 `Change Batch #2 · 第 2 轮`。证据 `.scratch/checks/109/`：RED `red/`（新用例 TEST_FAILED，实际标题都是不带轮次的 `Change Batch #1`／`#2`）、GREEN `green/`；手工变异 `mutants/m1`–`m6` 共 6 个，全部 KILLED（各有 `*-report.json`）；mutator 对改动行 `gitChangesView.ts:51` 跑出 1／1 KILLED（`mutator.txt`）。CRAP（`crapper.txt`）：改动函数最高 4.0（`selectedReviewSession`、`sessionBatches`）。实现者 `pnpm check` exit 0（Rust 1269 通过／0 失败／26 ignored，Node 556＋48＋145 通过／0 失败），日志 `pnpm-check.log`。
- 2026-11-23：实现者备注。①「Change Batch」其它出现处：`runView.ts` 的 `describeChangeBatch`（Run 详情里 `RunsPanel.tsx` 的 `ChangeBatchCard`）只列出所选那一个 Run 的批次，不会把不同 Run 的批次并列，因此没有改；`gitChangesView.ts`、`reviewView.ts` 的空列表文字、`ReviewPanel.tsx`／`RunsPanel.tsx` 的注释和测试文字里没有批次标题。②为配合验收改了两条既有断言：`reviewView.test.ts` 里的标题从 `Change Batch #2` 改为 `Change Batch #2 · 第 3 轮`（fixture 增加 `turnSeq: 3`）；`gitChangesView.test.ts` 里 `selectedReviewSession` 的期望值从 `runIds` 改为 `runs`（带上 `turnSeq`）。③「第 N 轮」按 Task 计数。现在每个 Session 只有一个 Task（`new_chain`），所以 N 在会话内唯一；以后如果一个 Session 里有多个 Task，不同 Task 的 Run 可能显示同一个轮次。④只有自动化覆盖，原生界面没有验证。
