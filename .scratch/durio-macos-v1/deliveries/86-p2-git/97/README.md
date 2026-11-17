# 97 分支创建与切换：实现者交付

分支 `ticket/97-branch-create-and-switch`，起点 `12b200af3d0583c8f5f76491650fb92766ca4c88`。原始证据在 `~/Durio-artifacts/p2-git-86/97/`（下称 `EVIDENCE/`），行动日志见同目录 [ACTIONS.md](ACTIONS.md)；自主裁定记在[票 97 Comments](../../../issues/97-branch-create-and-switch.md#comments)。

## 验收条目与证据

| 验收条目 | 接缝 | 证据 |
| --- | --- | --- |
| BranchPicker 列出本地与远端跟踪分支，标当前分支；其他 worktree 占用的分支带标签且不可切换 | ①③ | `red-branches`→`green-branches`；`red-branch-view`→`green-branch-view`；派发前拒绝占用分支：`green-branch-panel` |
| 「创建分支」从当前 HEAD 创建并切换，工作区与 index 原样；名称不合法或已存在时拒绝并说明（场景 7） | ①③ | `red-create`→`green-create`；`green-branch-panel`；`red-branch-actions`→`green-branch-actions` |
| 选远端跟踪分支时创建同名本地分支并跟踪它，不联网 | ①③ | `red-blockers-track-ownership`→`green-branch-panel`（远端 URL 不可达，上游配置可回读）；行动作 `green-branch-actions` |
| 切换会覆盖未提交内容时被拒：列出阻塞文件，只给「取消」「先去提交」，工作区与 index 不变（场景 7） | ①③ | `red-blockers-track-ownership`→`green-branch-panel`；`green-branch-actions`；`red-panel-switch-flow`→`green-panel-switch-flow` |
| 有未收束的写入 Run 时切换不可用并说明；切换期间持有写入归属，与 Agent 写入、恢复串行（场景 8 切换部分） | ① | `red-blockers-track-ownership`→`green-branch-panel`（Agent 持有归属、停止未决两种原因；真实 post-checkout 闸门期间他人取不到归属，结束后释放） |
| 有未保存缓冲时先走既有的未保存门控 | ③ | `red-switch-buffers`→`green-switch-buffers`；`green-panel-switch-flow`（门控先于执行，取消不执行） |
| 切换后干净缓冲重载、脏缓冲进入冲突、版本变化的待审阅文件刷新；批次与检查点不删除、不改写，切换前不建检查点（场景 9 重载部分） | ①③ | `red-switch`→`green-switch`／`green-branch-panel`（真实 Agent 批次前后一致、检查点行数不变、审阅读到新磁盘版本）；`green-switch-buffers`（`recheck`） |
| 游离 HEAD 时可以提交，并提供「从这里创建分支」 | ①③ | 「从这里创建分支」：`green-create`（游离 HEAD 用例）、`green-branch-view`。游离 HEAD 下面板提交（合入 INT `0c3accb68` 后，96 的提交能力）：宿主 `committing_on_a_detached_head_stays_detached_at_the_new_commit`（`green-detached-commit-first-run`：首跑即 PASS，无 RED；`cargo fmt` 后按提交字节重跑 `green-detached-commit` PASS；行为已由 96 满足，见票 97 Comments 裁定 A3）断言新提交以原 HEAD 为父、HEAD 仍游离、分支引用不动、记录与 BranchPicker／状态读取都指向新提交；视图 `green-detached-view` 证明游离 HEAD 显示 8 位短 SHA 与「从这里创建分支」 |

回归：`affected-1`（git_、restore::、host::、write_lease 共 178 passed）；前端全部 node 测试；`cargo clippy --workspace --all-targets -D warnings`、`tsc`。

## 度量

- CRAP：`EVIDENCE/crapper-final.txt`（`coverage-rust`＋`coverage-ts` 的实测 LCOV：`rust.lcov`、`ts.lcov`）。变更函数全部 <10，最高 9.0（`GitPanel::dispatch`）；未测试的 React 组件按拆分保持 CC≤2（CRAP≤6）。
- dryer：`EVIDENCE/dryer-full.txt`，阈值 0.8 全扫描 67 个既有候选，零个涉及本票变更函数。
- 变异：`tool-batch-*.json` 汇总每个候选的 receipt 与 compare。现行站点 Rust 11 K；TS 29 K（含 1 个 INVALID 以预期用例诊断重新比较为 KILLED）；3 个等价存活（`?? ''`／`?? []`／`?? 'task'` 改为 `||`，取值域内结果相同）。第一轮 TS 的 4 个存活已补测试或修代码后第二轮 KILLED，原始存活记录保留。

## 限制

- 「游离 HEAD 时可以提交」的提交动作由票 96 实现；本票补的用例只有首跑 GREEN，没有 RED（无产品改动，不适用 CRAP／变异）。
- 读取阻塞文件失败时 `switchBlockers` 为空，Git 原始输出仍完整保留在结果中。
- 收束未确认（ProcessCollection pending）的切换结果仍在结果记下后释放写入归属；停止未决的 Run 由 `unsettled_run` 拦截，面板自身的未确认收束未单独保留归属。
