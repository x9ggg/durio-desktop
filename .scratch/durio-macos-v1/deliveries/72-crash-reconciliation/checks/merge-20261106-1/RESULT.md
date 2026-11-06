# 票 72 合并中止与修复交接（2026-11-06）

发现确定性产品缺陷后按 merger 简报停在票树，不提交、不 FF、不关闭 72、不启动 73。集成 worktree 写入权已交回协调者，本 merger 没有修改集成树；后续不得把本目录视为已整合通过。

## Git 与未完成合并

- 票树：`/Users/nineofour/.codex/worktrees/durio-p1-t72/Durio-desktop`，分支 `codex/p1-72-crash-reconciliation`。
- HEAD 仍为 `084229309cff95746755e0ede323e79fe64674ef`；MERGE_HEAD 为 `8810cc9bb2a304d3d4acfd815a26a357221e28e9`；合并仍在进行，没有新提交。
- 已解决并暂存 5 处冲突：`store.rs`，以及 `store/{batches,pauses,turns,verification}/tests.rs`。索引无 unmerged 项；四处旧库夹具同时移除价格表与恢复列，不丢双方升级准备。
- 迁移最终顺序为 75=v33、72=v34。`migration-audit.py` 核对整合源全部前 33 条迁移原文原位不变，72 原 SQL 整体追加为第 34 条。
- 未暂存产品路径只有 `apps/desktop/src-tauri/src/run_manager/tests/recovery.rs`：新增两条回归、一个 ignored 子进程助手；既有 `reopen` 测试 helper 改用已构建的 `supervisor_program()`。未修改恢复产品实现。
- 新证据目录未跟踪。不要执行 merge abort、stash、reset 或覆盖其他人的树；修复者应接续本票树当前索引和工作区。
- README／SYNC 的合并内容逐字节等于 MERGE_HEAD；72 票据仍逐字节等于票树 HEAD，State=open。没有添加虚假 Co-Authored-By。

## 阻塞与 RED

1. `continuous-restart-red-3` 为有效真实 RED：独立临时应用数据区、执行区、Workspace，连续两个独立运行时调用 Host::start；两次隔离自检均 Passed。第一次身份不明 ToolCall 的写入归属保持，第二次仍读到 Unknown/Pending，真实界面 `node_run_row` 仍显示「停止未决…Workspace 写入占用保持」，但实际 `writes.acquire` 立即成功。该用例准确失败在第 2 次占用断言。
2. `real-exit-pending-red` 为另一有效真实 RED：真实 Gateway／Pi／假上游／执行监督器在正常边界内运行 gated bash，命令确实以 exit 5 输出 SYNTHETIC_EXITED。控制通道代理只扣留 Started 身份并把 Finished.collection 改为 Pending，原始 exit/output 不改；子进程先核实真实帧和宿主记录，确认正常宿主仍占用写入，再关闭自身 Gateway/监督器并 SIGKILL 自身。父进程重开同一临时数据区，隔离自检 Passed；真实 exit/output、Pending 和界面占用提示保留，实际写入归属已放开。Pending 属监督器边界故障注入，不声称真实 OS 权限故障。
3. `continuous-restart-red` 与 `-2` 的首次失败原文保留。第一份沿用既有 development 路径而找不到监督器；第二份改用 built supervisor 但执行区放在 AppDataArea 内，被禁区正确拦截。二者也命中目标失败，但以 `-3` 的正常自检为主要证据，不能声称 `-2` 没有降级。

源码原因：`store/recovery.rs` 的 `end_calls` 只返回 state=running 的 ToolCall，`end_instances` 只返回 ended_at IS NULL 的实例；`unsettled_batches` 只选未结束 Run 或未结束实例。59 已结束但 collection=Pending 的命令从第一次重开就被遗漏，72 首次核对后变成 Unknown/Lost 的未决项在第二次重开被遗漏。宿主因没有 Leftovers 不再重建写入占用，界面查询仍计 Pending，造成说明与事实分裂。该缺陷与身份不明解除入口 A/B 裁定独立，修复不需要替用户作新选择。

继续条件：修复者应让全部持久未决项（包含已结束 ToolCall、已记 Lost 的终端／作业实例）每次重开都进入核对与必要写入占用；保留既有 exit/output，不能把 Pending 改写为已收束。补终端／Background Job 的连续重开覆盖，再将本轮 RED 变为 GREEN。终端重复重开目前是同源查询风险，尚未由本轮新增回归单独证明。

## 已通过与迁移证据

- `upgrade-fixtures`：19/19 PASS，包含所有现有 upgrading 名称夹具、核心库迁移失败整体回滚、P0 快照和本票旧执行中 ToolCall 回填。
- `shared-typecheck`：`pnpm -r typecheck` PASS。`shared-view-tests`：Gateway、恢复、usage、价格与费用视图 25/25 PASS。
- `pnpm protocol:gen` 与 `pnpm protocol:check` 通过；`PROTOCOL_VERSION` 仍为 11。自动合并保留 Gateway Restarting/RestartsExhausted、RunSummary.reconciledAt，以及价格／用量协议；Run 面板保留价格计算、结果展示与恢复说明。
- `cargo fmt --all` 后产品差异检查通过。产品恢复实现仍逐字节等于票树来源，详见 `source-and-handoff-audit.json`。
- `migration-audit.py` 使用合并后的实际 SQL，在 `synthetic-migrations-2/` 新建并保留 3 条合成历史及其迁移前快照：32→34、规范 75/v33→34 均通过，哨兵数据与价格原文保留、quick_check=ok。先走 72 分支 v33 的合成库按原样规范升级因 duplicate column name: process_started 失败，事务回滚后 schema、全部表数据与 user_version 原样保留，两条迁移前后哨兵都在，快照哈希不变。此脚本使用 SQLite 执行精确 SQL，不是该特定 fork 上的 CoreStore::open 入口验收；通用产品入口回滚／快照由现有 Rust 用例覆盖，特定 fork 的产品入口仍可在修复后补测。
- 合成脚本第一次因 Python ast.literal_eval 不接受 Rust 多行字符串而失败，尚未建库；原空目录保留，说明在 migration-audit-first-failure.md。修正版改用 JSON 字符串解析并写新目录，没有覆盖原数据或任何真实数据。

## 未运行与边界

按确定产品缺陷停止，没有运行提交 hook／完整 pnpm check、没有 merge/evidence commit 或 FF。这不是完整合并通过结果；修复后还需正常 hook 和最新整合分支重核。62 发现的 Gateway terminate EPERM 由协调者另派修复，不在本轮修改。

本轮不访问、读取或枚举真实默认应用数据区，不启动 GUI，不处理真实恢复；没有真实凭证／模型、签名、TCC、远端或主线操作。孤儿审计只查询 PPID=1 且命令包含本票完整 worktree 路径的进程，结果为空；没有发额外清理信号，未触碰 durio-probe.sh。所有手工故障、数据库、快照和命令只属于本轮受控夹具。
