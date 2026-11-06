# 72 重复重启契约修复

身份：Codex fresh implementer；本票唯一写入树 `/Users/nineofour/.codex/worktrees/durio-p1-t72/Durio-desktop`，分支 `codex/p1-72-crash-reconciliation`。接续 `084229309cff95746755e0ede323e79fe64674ef` 与 `8810cc9bb2a304d3d4acfd815a26a357221e28e9` 的既有合并，不重置、丢弃或伪造 coauthor。本文件的提交前检查已经完成；正常提交 hook 的结果另归档。

## 改动

- `store/recovery.rs` 每次返回所有持久 Pending 进程。结束事实转换仍只改 running／unended 行，真实 exit、output、实例结局及 ended_at 不被重写；Run／Background Job 的来源 Run／用户终端保持原拥有者。
- 批次恢复与结果入口共用未收束写入者事实。终态 Run、终态 ToolCall、实例 ended_at、既有批次快照均不能替代进程收束。已有结果的旧库路径也重建实际写锁。
- `review::record_result` 在捕获前核对写入者，防止正常退出时恢复租约析构提前生成最终结果。已核对为空的组照常记下 Collected、捕获结果并释放写锁。
- 不重放、不自动启动服务、不误杀身份不明或复用 PID。没有实现手动解除或按时间释放；A/B 仍待用户，票保持 open。

## 三种事实与证据

| 情况 | 实际结论 | 证据 |
| --- | --- | --- |
| 正常受管运行 | 既有结果审阅与捕获回归 16/16 PASS；真实 Pi 工具循环还由正常提交 hook 核对 | `coverage-review-green-3/`；hook 原始输出 |
| 崩溃及重启 | 原有效 RED 保留；真实监督器正常边界执行 exit 5，代理只扣 Started/注入 Pending，不改原始 exit/output；宿主子进程 SIGKILL 后同区连续三次重开，实际写锁保持 | `../merge-20261106-1/real-exit-pending-red/`；`recovery-green-4/` 中 `a_recorded_real_exit_with_pending_collection_still_holds_writes_after_restart` |
| 正常 Host::shutdown 后重开 | 整个运行时退出后再启动，合成 Run 实例／Job 的 Lost 与已退出状态分别连续三次保持 Pending 和实际写锁，不新造结果；用户终端不取得 Agent 写锁 | `instances-red/`；`recovery-green-4/` 中四条 across_restarts 用例；不替代票 73 协调退出验收 |
| 确认可以释放 | 已正常退出且 wait 的独立组，经真实产品核对 Collected；批次有结果、写锁释放，连续三次重开保持可写 | `a_gone_job_group_releases_its_batch_and_stays_released_across_restarts`；原有实际孤儿与 PID 复用正反例 |

最终恢复范围 `recovery-green-4` 与插桩后的 `coverage-recovery-green-2` 均为 **20 PASS / 2 ignored**。ignored 是父用例以子进程显式运行的助手，不作为单独通过数。每次实际执行 `writes.acquire`，界面文字仅为另一个观察值。

## 迁移、指标与变异

- 续修新增迁移 **0**、协议变化 **0**。75 原文保留 v33，72 原 SQL 整体为 v34，整合源前 33 条逐字节不变：`migration-prefix-audit.json`。不读取、枚举或修复真实默认库。
- CoreStore::open 的合成 72/v33 fork 首测 PASS：重复 process_started 触发 MigrationFailed，原 schema／版本／哨兵与迁移前快照保留：`migration-entry/`。外部 SQL 的完整数据回滚补证继续见 `../merge-20261106-1/synthetic-migrations-2/`。
- 当前源码 llvm-cov：review 16/16、recovery 20/20 PASS。CRAP 改动函数全 <10：record_result 6、batch_has_unsettled_writers 1、unsettled_batches 7、end_calls 4、end_instances 2。dryer 0.8 无重复：`crapper.txt`／`dryer.txt`、edn、`coverage-lcov.info`。
- 自动 mutator：恢复实现 6/6 KILLED，单 worker、timeout-factor 60、共享 `target/mutator-target` 热缓存，全部自然结束，无超时／强停：`mutator.txt`。
- 独立常规文件源码副本内的手工变异 **10 份有有效 KILLED 比较**：调用选择／拥有者、实例选择／拥有者、旧结果、结果 guard、已收束排除、自动结果列抽样、两种 exit 覆盖；SQL 点并非自动工具发现。`manual-final-summary.json`、`compare-*.json`、原始 plan/receipt/stdout/stderr/diff。两次恢复副本 GREEN、产品源 hash 未变；没有把工具标签或超时本身当成杀死。

## 保留的失败与边界

- 原 merge 两个有效 RED 与前两次无效／降级先行记录不改写。本轮 `store-red`、`instances-red`、`premature-result-red`、`existing-result-red` 均在预期行为断言真实失败。
- 首次查询修正后 `instances-green` 仍失败，揭示 HeldBatch 析构提前记结果；`recovery-green` 旧结果路径仍失败，促成首次未结束实例也参与归属；`recovery-green-3` 夹具命中并行 fork 短持有 flock，复用已有 reacquire 仍须实际取得独占锁后通过。均保留，不当产品通过。
- LLVM 入口初次把过滤词放错位置；第二次复用到非插桩热二进制，只证明测试通过。清本树 workspace 可再生产物、确认 profile 符号后才取当前指标，记录见 `LOG.md`。
- 首个 exit 覆盖比较 INVALID：既有 CHECK 阻止覆盖，恢复事务失败，先被实际写锁断言检测；`-2` 绑定同目标实际诊断 KILLED。额外清配对 exit 列的变异由真实 exit 5 状态断言直接检测；原 INVALID 保留。
- Gateway 并行修复不在本轮写入范围。62 曾见 `(OnTerminate, Unconfirmed(PermissionDenied))`，旧断言期待 `AfterKill`；以本树正常 hook 实测为准，命中时保留并报告，不反复试到偶然通过。后续 merger 应吸收已验证观察入口并保留 72 帧排空／退避。
- `orphan-audit.json`：本票 cwd／命令路径无 PPID=1 遗留；变异失败具体组长 92091 已不存在。未发清理信号，未动 durio-probe.sh。
- 仅临时测试区、合成凭证与假上游；无 GUI、默认应用数据、真实模型／凭证、Keychain、签名、TCC、远端、推送或主线操作。历史原生事故及未知影响保持原记录。

正常提交 hook 首次在新增空组测试的 `await_holding_lock` lint 停止，尚未到 Rust 行为测试；已把显式 drop 改为词法块释放，不改变产品实现或断言。`pre-commit-1.txt` 原样保留。

## 正常提交与最终状态

产品合并提交 `b6386e56f03243a4c5382fe4c3a5fb1e450ef8c8`，两父保持 `084229309cff95746755e0ede323e79fe64674ef` 与 `8810cc9bb2a304d3d4acfd815a26a357221e28e9`，原合并已完成。正常 hook 的完整 `pnpm check` **PASS**；桌面 Rust 733 PASS／18 ignored，workspace 其余套件通过，真实登录钥匙串测试仍 ignored。真实 Pi 正常工具循环、本轮所有恢复正反例与合成迁移 fork 入口均在完整检查中通过。原始输出 `pre-commit-2.txt`，输出／源码 hash 与摘要 `hook-result.json`。

本次未命中 Gateway EPERM 差异，不追认为修复了它。提交后同范围孤儿审计仍为空，未发清理信号：`orphan-audit-after-hook.json`。此后仅补证据与票据记录，产品源码不变；正常文档提交日志保留在本树 `target/restart-fix-final-record-commit.txt`。不推送、不操作集成分支或主线；A/B 与票 72 的 open 状态保持。
