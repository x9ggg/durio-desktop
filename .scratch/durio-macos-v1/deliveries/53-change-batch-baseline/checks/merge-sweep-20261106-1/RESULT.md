# 票 53 Sweep 补测：本地合并核对

2026-11-06。票树起点 `2cd6b804ac0e5952f20c2bbf5f0c417e934c0f3e`；集成起点 `ce9b7fcb4c67d29f9a2abe9935ef225fd44b1710`；两树起初均干净。票 53 保持 open。

在票树执行 `git merge --no-ff --no-commit codex/p1-remaining`，无冲突，正常合并提交为 `a4fd975e1f166245455a6f92a804861f8b02dcc7`。双方相对共同基线有 103／447 条变更路径、交集为零，550 条独有路径逐字节保留：[merge-input.json](merge-input.json)、[data-preservation-audit.json](data-preservation-audit.json)。票 53 等于票树起点，总览／SYNC／map／其他票等于集成起点。本轮没有增加迁移或改变协议。

## 验证

- [联合定向](targeted/receipt.json) PASS：51 passed、0 failed、3 ignored；覆盖两个新写前边界、Gateway、监督器及服务撤销。测试通过最新 Gateway／监督器收束修复，输入前后哈希稳定。计划和范围见 [targeted-plan.json](targeted-plan.json)。
- [正常 pre-commit 原始输出](pre-commit.txt)：完整 `pnpm check` PASS，Desktop 714 passed／0 failed／16 ignored；平台 lib 32 passed、监督器 native 28 passed，其余 workspace 零失败。协议、格式、文档、类型、clippy、Node 与 Rust 测试均经正常 hook 执行。[merge-result.json](merge-result.json) 证明合并双亲正确，实际提交树等于受检暂存树 `8801ef742f25cd7e7b6a48f81d921ca7b1fe019c`；[hook-summary.json](hook-summary.json) 保留结果和原始输出 SHA。
- 定向与正常 hook 都显式使用 `RUST_TEST_THREADS=4`、`CARGO_INCREMENTAL=0`、`CARGO_BUILD_JOBS=1`，`CARGO_TARGET_DIR` 为本票树绝对 `target` 路径，沿用票 53 最终受检环境。两个新边界与原 `prices` 用例本次均通过。该结果不追认默认全并发首轮已经通过。
- 产品与维护路径的 `git diff --cached --check` PASS；全路径检查指出原始归档日志／patch 的既有空白，诊断保存于 [diff-check-all.txt](diff-check-all.txt)，归档原文不修改。见 [diff-check-result.json](diff-check-result.json)。

## 两个写前边界及冻结证据

新用例和测试接缝与票树起点逐字节一致。50,000,000 字节用例从 `RunManager.start_run` 走真实 Gateway／Pi SDK 及假上游，完整回读记录基线、命令确实写入、批次 Released；ctime 用例先证明同对象、等长、mtime 已恢复且 ctime 改变，再证明 ChangedDuringCapture、无该文件基线版本、ToolCall NotStarted、没有监督器或命令写入。默认等待仍为 600×25 ms；仅大文件用例使用 3,600 次轮询，约 90 秒。

重新 compare 原最终证据，两个坏操作符分别由自己的批次状态断言杀死：[179 >→>=](exact-limit-ge-recompare.json)、[293 &&→||](ctime-or-recompare.json) 都为 KILLED。本轮复核原回执和原始产物，不重新执行变异、不制造新的 RED。[evidence-audit.json](evidence-audit.json) 核对原证据 SHA；[frozen-source-audit.json](frozen-source-audit.json) 核对 baseline／write_lease／blob_store／store/batches 与冻结产品候选的源码相同。

[46 点矩阵](frozen-matrix-audit.json) 字节与两边起点一致：30 点有冻结可归属失败（含 write_lease:104 的独立 4 测 scope），12 点只保留旧工具 K 标签，2 点原存活由本票的新 canonical K 补证，1 点错误列号诊断元数据等价，1 点编译无效。104 原 57 测 scope 仍为 INVALID_TIMEOUT，不把独立队列单测追认为原 restore 消费者已经结束，不重跑原 900 秒挂起。

首次误用 `--lib` 的 COMPILE_ERROR、两次覆盖率命令选择错误、默认全并发首 hook 的 703 passed／2 failed／16 ignored 均保留：[original-failures-audit.json](original-failures-audit.json)。原 50 MB 失败是普通夹具等待耗尽；另一失败是合成临时数据区锁占用，具体持锁者未确定。原修复只延长大文件用例预算，`prices` 未改，原失败没有清洗。

## 进程与范围

基线前、定向后本票树的 PPID1 cwd／参数候选均为零。完整 hook 后观察到 PID 9957 的短时 `sleep 60`，cwd 在本票树 `crates/platform`，启动时间处于 hook 窗口；没有确证具体 fixture 来源，未发信号。它自然退出后 tee 正常结束，最终 [orphan-final.json](orphan-final.json) 的本票树候选为零；不可读 cwd 不推断归属。本轮没有组清理或 KILL。

证据提交只新增本目录记录；票据和双方原始交付均保留。票 62 未提交测试、票 72 待整合工作没有借用或改动。检查使用临时数据区／Workspace／执行侧目录、合成凭证和假上游；没有原生产品、默认数据区、真实模型／凭证、真实 Keychain、签名或 TCC 操作。无虚假 Co-Authored-By；未推送、未合主线、未写远端或删除工作树。源码检查通过后，仅将集成分支快进到票分支的证据提交，不作整票或 P1 接受。
