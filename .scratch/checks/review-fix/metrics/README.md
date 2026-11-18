# review-fix 变更函数度量（2026-11-19，impl/review-fix）

## CRAP（全部 < 10）

| 函数 | 文件 | CC | 覆盖 | CRAP |
| --- | --- | --- | --- | --- |
| dispatch（原 19） | git_panel.rs | 9 | 100% | 9.0 |
| perform | git_panel.rs | 8 | 100% | 8.0 |
| Environment::hand_over | git_panel.rs | 5 | 100% | 5.0 |
| GitPanel::environment | git_panel.rs | 4 | 95.5% | 4.0 |
| Environment::root／grant／access | git_panel.rs | 3 | 100% | 3.0 |
| GitPanel::begin | git_panel.rs | 3 | 100% | 3.0 |
| identity_refusal | git_panel.rs | 2 | 100% | 2.0 |
| index_error | git_read.rs | 4 | 100% | 4.0 |
| publishRecord | gitPanelView.ts | 9 | 100% | 9.0 |
| publishPanel（原 11.1） | gitPanelView.ts | 3 | 100% | 3.0 |
| finishedText | gitPanelView.ts | 5 | 100% | 5.0 |
| gitPanelSucceeded | gitPanelView.ts | 5 | 100% | 5.0 |
| refusedWithoutToolchain | gitPanelView.ts | 3 | 100% | 3.0 |
| messageAfterCommit | gitCommitView.ts | 4 | 100% | 4.0 |
| afterCommit | gitCommitView.ts | 1 | 100% | 1.0 |
| noticeAfterDraftChange | reviewView.ts | 4 | 100% | 4.0 |
| restoreNotice | restoreView.ts | 6 | 90% | 6.0 |
| useGitPanel／GitCommitBox／useFileEvents（无测试覆盖） | *.tsx | 1 | 0% | 2.0 |

原始输出：`crapper-ts.txt`、`crapper-tsx.txt`、`crapper-rs.txt`。

## 变异（变更行）

- mutator（`--lines`，`--timeout-factor 3`）：gitPanelView.ts 21／21 KILLED；gitCommitView.ts 2／2；reviewView.ts 首轮 5／6（`&&`→`||` 存活，补「只清空文字或只移除附件仍保留提示」两条断言后 6／6，`mutator-reviewView-2.txt`）；restoreView.ts 变更行无变异点；git_read.rs:184 3／3（`==`、`&&`、`<`→`<=`）；git_panel.rs:90 1／1。
- 手工变异（mutator 找不到箭头函数／结构性分支），经 `check:evidence compare`：
  - afterCommit 按此刻输入改为传 undefined：KILLED（`m-aftercommit-report.json`）。
  - hand_over 不再核对作者身份：KILLED（`m-env-identity-report.json`，两条缺作者身份用例失败）。
  - environment 跳过工具链核对：KILLED（`m-env-toolchain-report.json`）；`m-env-toolchain-mutant-1-INVALID-compile-error` 是写错变异体的编译失败，不作结论。
