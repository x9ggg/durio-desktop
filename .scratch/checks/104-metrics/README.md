# 104 变更函数度量（2026-11-19，impl/104）

crapper（`gitPanelView.test.ts` 的 Node 覆盖）：

| 函数 | 文件 | CC | 覆盖 | CRAP |
| --- | --- | --- | --- | --- |
| publishPanel | gitPanelView.ts | 11 | 92.3% | 11.1 |
| gitPanelNotice | gitPanelView.ts | 9 | 100% | 9.0 |
| submitPanel | gitPanelView.ts | 8 | 100% | 8.0 |
| refusedWithoutToolchain | gitPanelView.ts | 3 | 100% | 3.0 |
| toolchainPanel | gitPanelView.ts | 3 | 100% | 3.0 |

mutator（`--lines` 逐行，`--timeout-factor 3`，`--test-command` 为 gitPanelView.test.ts）：toolchainPanel 1/1、refusedWithoutToolchain 4/4、publishPanel 的 untilToolchain 行 2/2 KILLED。mutator 在 `submitPanel` 的落点三元式、`gitPanelNotice` 的位置判定和 `PLACE` 对象字面量上找不到变异点，以下手工变异（每次还原后核对源码一致）：

| 变异 | 结果 |
| --- | --- |
| gitPanelNotice `noticeFor !== place` → `===` ／ 删除该判定 | KILLED（3／1 个用例失败） |
| submitPanel `work.kind === 'execute'` → `!==` ／ 回落 `'changes'` → `'panel'` | KILLED（3／1） |
| PLACE 中 11 个动作各改到别处 | 全部 KILLED；首轮 discard、init、continue、abort 存活，补充断言（确认后的放弃、init／continue／abort 留在 CommitBox 下）后 KILLED |
| catch 中删除 untilToolchain ／ publishPanel 中删除 noticeFor | KILLED（1／2） |

补充断言后的 GREEN：`.scratch/checks/104-place-green-2`。
