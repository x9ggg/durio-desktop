# 138：有 100 万条已结束的 Run 时能正常退出

ID: 138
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
Sync: pending（2026-11-30 用户接受、本地 closed／completed 并快进合入 main；da-E 百万 Run 原生退出复验待按需补做；远端恢复并获授权后创建真实映射并回读）
Updated: 2026-11-30（用户接受并快进合入 main）

父规格：[125：数据生命周期](125-data-lifecycle.md)；编号为本地编号。来源是[规格 125 原生验收](../deliveries/125-data-lifecycle/native-20261129/README.md)第 1 部分的新观察。相关：[票 73：窗口与退出](73-window-and-quit.md)。「退出时仍读全部 Run」此前由 GPT 6.2 Astra 代用户裁定记为现状，当时没有实测；有了实测后改判，另开本票。未批准实施。

**现象：** 在 100 万条 Run 的库上，⌘Q 与菜单里的退出都等不到结束。一次等了 3 分钟仍在读，主线程空闲，界面不退出；验收里四个实例都是用 SIGTERM 结束的。采样指向 `host::quit::work_targets` 逐个调用 `CoreStore::run_detail`，退出时把全部 Run 的详情读了一遍。这些 Run 都已结束。

**证据：** `~/Durio-artifacts/p2-125-int/native/e/RESULT.md` 新观察 2，`e/run2/sample-after-quit.txt`。观测到的是「3 分钟内没有退出」，不能据此说永远退不出。

## Acceptance criteria

- [ ] 在 100 万条已结束 Run 的库上，经 ⌘Q 或菜单退出能正常完成；记下观测到的耗时与观测时限。
- [ ] 退出时仍然准确处理实际还在活动或尚未了结的资源（进行中的 Run、未结束的命令、开发服务器、后台作业），票 73 已有的退出行为不变。
- [ ] 退出时不再逐个读出全部 Run 的详情；有自动用例证明退出要处理的对象只取决于活动或未了结的那部分。

## Scope and verification

只改退出时找出待处理对象的方式。先核实 `work_targets` 为什么需要每个 Run 的详情，哪些是退出真正要用的。验证沿用[父规格的 Testing Decisions](125-data-lifecycle.md#testing-decisions)：接缝 ①；耗时靠 da-E 夹具（`/Users/nineofour/Durio-artifacts/p2-114-int/native-a/tools/bigstore.py`）原生复验，不在自动测试里计时。

## Comments

- 2026-11-29：按 Astra 对规格 125 原生验收观察的裁定新建。未认领；未推送、未写 GitHub。
- 2026-11-30，实现并入 `int/audit-fixes-20261130`（待用户接受）：来源分支 `swarm/p2-followups` 提交 `4c7aa119b`（合并 `3bedece9b`），经独立核验 `verifier-rust` 通过（board #35）。
  - 改动：`host/quit.rs` 的 `work_targets` 改用定向 SQL 查询 `CoreStore::quit_work_runs`（`store/runs.rs`），仅读取未结束 Run、存在未了结工具调用／后台作业／开发服务器或存在在途／未落库 `Attempt` 的 Run，不再扫描已结束 Run 或逐条调用 `run_detail`；`CoreStore::runs` 改为 `#[cfg(test)]`。完整保留票 73 退出语义并新增自动回归测试。
  - 未验证项：da-E 100 万条已结束 Run 夹具上的原生 ⌘Q／菜单退出计时复验尚未运行，若用户要求需另跑原生复验。
  - 状态改为「已实现，待用户接受」；未并入 `main`，未推送、未写 GitHub。
- 2026-11-30，用户接受并本地合入 `main`：用户回复「全按推荐推进」，批准接受本票并快进 `main`（`09e824e4a` → `e716914c4`，来源 `int/audit-fixes-20261130`）。本地状态置为 `closed`／`completed`；未推送、未写 GitHub。
