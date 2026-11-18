# 103 变更函数度量（2026-11-19，impl/103，提交 publishPanel 重构后）

crapper（随测试覆盖）：

| 函数 | 文件 | CC | 覆盖 | CRAP |
| --- | --- | --- | --- | --- |
| publishPanel | gitPanelView.ts | 10 | 100% | 10.0（与改动前相同） |
| gitPanelNotice | gitPanelView.ts | 8 | 100% | 8.0 |
| sameHead | gitPanelView.ts | 4 | 80% | 4.1 |
| restoreNotice | restoreView.ts | 7 | 90.9% | 7.0 |
| restoreNoticeOn | restoreView.ts | 2 | 100% | 2.0 |
| afterDraft | gitChangesView.ts | 4 | 100% | 4.0 |

mutator（`--lines` 限定在变更行，`--timeout-factor 3`）：

- gitPanelView.ts：gitPanelNotice 9/9、sameHead 7/7、publishPanel 1/1 KILLED。
- restoreView.ts：restoreNoticeOn 1/1、restoreNotice 1/1 KILLED。
- gitChangesView.ts：afterDraft 6/6 KILLED。

## 补修：被拒恢复的批次不在列表里时回落到顶部（协调者裁定 ③）

- RED：`.scratch/checks/103-unplaced-red`（初版用例）与 `103-unplaced-red-2`（加入「别的批次的结果不显示在顶部」断言后的终版用例），均 TEST_FAILED；GREEN：`103-unplaced-green`。
- mutator（`--lines 153,166,185`）：restoreNoticeUnplaced 3/3、restoreNotice 2/2 KILLED。
