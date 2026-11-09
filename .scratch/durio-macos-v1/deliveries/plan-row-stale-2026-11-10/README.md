# 计划行与完成判断同源（原生 60014fae 观察 1，2026-11-10）

分支 `codex/p1-fix-plan-row-stale`，基于 INT `codex/p1-remaining` `2475e11d`。

## 缺陷

原生复核 60014fae（`deliveries/native-60014fae-2026-11-10/README.md`「异常与观察」1，`mono/m5-plan-row-adjusted.png`、`mono/m5-verifyreport-v3-stale.png`、`mono/m5-plan-v3.txt`）：把测试命令改为 `npm test -- --run "a b"` 得到计划 v3 后，VerifyReport 判 test「未验证 · 证据已失效：检查方法已变」，同页计划 v3 的「测试」行仍是绿色「通过 · 通过：vitest 报告 通过 16／失败 0／跳过 0（共 16）」与「计划 v2」。

## 根因

`verificationView.ts` 的 `itemRows` 对命令条目调用 `evidenceCell(view.latest…)`，结论与色调直接取 `CheckEvidence.result.conclusion`，没有经过宿主按当前计划重算的 `ItemJudgment`（`verification::judge::report`）。需求条目早已改为跟随判断（68 第 108 行），命令条目没有。

## 规格

- 68 第 45 行：「完成判断（VerifyReport）：每次读取 Verification 时按当前计划的必需条目逐项重算，不沿用旧的整体结论。命令条目只看最近一份证据，并按当前对象核对它是否仍适用：……计划命令（归一空白比较）……仍适用时复用并写明依据；不适用时历史保留、当前为未验证并列出原因。」
- 68 第 108 行：「计划条目现在按同一宿主当前报告的需求判断显示结论、确认依据与失效理由，复用 `judgmentRow`，不新增判断规则。」

## 修复

结论只在宿主 `judge::report` 做出一次；前端计划行与 VerifyReport 都经 `judgmentRow` 显示同一份 `ItemJudgment`。`checkCell` 不再读取证据自身的结论，因此「当前判断为失效，行上却显示通过」无法表示。最近的证据只作为灰色事实行列出：被判断采用时写「采用的证据：…」，否则写「历史证据（不计入当前结论）：…」。当前判断不含的条目（排除项）显示「未判断」。未改 schema、协议与 Rust。

## 证据

- RED：`.scratch/checks/plan-row-stale-red`（TEST_FAILED，`expected: '未验证'`、`actual: '通过'`）
- GREEN：`.scratch/checks/plan-row-stale-green`（PASS）
- 质量：`.scratch/checks/plan-row-stale-quality`（crapper、dryer、mutator 原始输出与 LCOV）
- 完整 hook：产品提交 `ac74f18f` 的 pre-commit 在全局重型锁下运行 `pnpm check`，exit 0（Rust 1128／0 失败／26 ignored，desktop 426，gateway 48，scripts 142）；本树 `./target`，`CARGO_INCREMENTAL=0`、`CARGO_BUILD_JOBS=4`。原始输出 `.scratch/checks/plan-row-stale-hook/pre-commit.log`。
- crapper（Node 内置覆盖 LCOV）：`itemRows` 7.0、`checkCell` 5.0、`requirementCell` 3.0、`judgedCell` 1.0，均 <10。dryer：无重复候选。mutator（第 92–185 行，`--no-coverage --mutate-all`）：11 KILLED／0 SURVIVED。

## 原生复核步骤（重建签名 A 后）

1. 在已有计划 v2 且 test、build 已有「通过」证据的 Task 上，把测试条目的「改用的命令」改为 `npm test -- --run "a b"`，理由任意，点「调整」，得到计划 v3。
2. VerifyReport：测试行「未验证 · 最近的证据（ToolCall …）已不适用于当前对象，需要重新检查」，并有「证据已失效：检查方法已变：…」。
3. 计划 v3 的「测试」行：结论为橙色「未验证」，正文与 VerifyReport 相同，失效原因同样列出；灰色事实行以「历史证据（不计入当前结论）：通过：vitest 报告 …」开头并写「计划 v2」；不得出现绿色「通过」。
4. 「构建」行仍为绿色「通过」，事实行以「采用的证据：」开头。
