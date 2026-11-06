# 票 62 Sweep 补测：本地合并核对

2026-11-06。票树起点 `0a43a894be4edf75da21fdf42e015e924ad848da`，集成起点 `2f77766b76b659c6124ac7ab4b141c4e683e441c`；两树起初均干净。票 62 保持 open，票据正文不变。

在票树执行 `git merge --no-ff --no-commit codex/p1-remaining`，无冲突。正常合并提交为 `4ee7f211ebee855148cc58f3837cde3e26753ff1`；双亲与受检树核对见 [merge-result.json](merge-result.json)。双方相对共同基线 `ce9b7fcb` 分别有 143／211 条变更路径，交集为零；354 条独有路径的 Git blob 全部保留：[输入](merge-input.json)、[保留核对](data-preservation-audit.json)。没有新增迁移或协议变化。

## 合并内容与正常入口

- 票 62 的两个新回归及测试 blob `c1e81b0a9ebc45da3423c34be15184af0606dd49` 原样保留。非法接受形状经 `Fx.accept -> Review::accept`，使用真实批次、版本核对与接受行回读；Diff 边界经 `Review::diff`，基线来自真实捕获与核心库登记。[入口核对](normal-entrypoint-audit.json)。
- 集成侧带入票 53 的 `RunManager` `cfg(test)` after-read 接缝、两个写前捕获边界与测量证据，连同既有 64／55 纯合成复核归档均逐字节保留。非测试构建的捕获回调仍为空。README／SYNC／map 与集成起点一致；没有另外改动其他票。
- 票 53 的接缝没有改变 `HeldBatch` 的定义或 `Drop`；历史 tuple 字段变异仍不成立。Review／CoreStore 生产文件和锁文件与票树起点相同，[变异适用性](mutation-applicability.json)支持复用既有有效结果。

## 检查

- [联合定向](targeted/receipt.json) **7 passed／0 failed／0 ignored**，全部预期用例命中，输入前后哈希稳定。范围为两个新 Review 回归、两个票 53 写前边界、两个批次结果／审阅端到端入口，以及此前失败的 Gateway 收束目标。[计划](targeted-plan.json)、[摘要](targeted-summary.json)。
- [正常 pre-commit 原始输出](pre-commit.txt)的完整 `pnpm check` **PASS**。Desktop Rust **716 passed／0 failed／16 ignored**；平台 lib 32、监督器 native 28 通过；desktop 前端 320、Gateway 48、脚本夹具 106 通过。协议、格式、文档、类型、clippy、Node 与整个 Rust workspace 均经正常 hook 执行，七个联合目标也全部通过。
- 受检暂存树与实际合并提交树均为 `22beae8f366e4a76aec3763f0149c607781ca295`。定向与 hook 使用本票树绝对热 `CARGO_TARGET_DIR`，`CARGO_INCREMENTAL=0`、`CARGO_BUILD_JOBS=1`、显式 `RUST_TEST_THREADS=4`；检查后产品输入仍与定向回执一致。没有跳过 hook，也没有重复同输入的完整检查。
- 受维护路径 `git diff --cached --check` 通过。全路径检查 exit 2 的 57 行诊断来自带入的原始归档日志／patch 空白，原文保留；[差异检查结果](diff-check-result.json)没有把它写成全路径通过。

## 30 点与历史现场

[冻结证据核对](frozen-evidence-audit.json)逐项核对全部 30 个归属位点：**29 个有效 KILLED、1 个 INVALID、0 存活**。`review.rs` 20、`store/review.rs` 8、`store/batches.rs` 1 为有效失败；`run_manager.rs:441 self.0 -> self.1` 为 E0609／不存在 tuple 字段、零测试的 INVALID，不计杀死。

140 份最终 manifest 产物与暂停时 122 份产物的 SHA-256、大小全部匹配。两个新回归、三个历史首／中／尾样本、65／187／320 手工抽样及无效 tuple 回执重新 canonical compare，为 **8 KILLED + 1 INVALID**；只复核原始回执，没有重新执行变异。[重新比较](canonical-recompare.json)。

保留最早 Gateway 完整 hook 失败（702 passed／1 failed／16 ignored，实际 `Unconfirmed(PermissionDenied)`，期望 `AfterKill`），暂停 HEAD `0739be73`、index tree `17cef937764487c31f7bb30ddce6bb9ba290aea9`、测试 blob，以及依赖修复后 `219485b3` 正常 hook 的 714 passed／0 failed／16 ignored。原始失败、暂停材料和恢复后通过材料均未改写。新完整 hook 的 716 项包含双方各自新增的两个回归。

本票既有 crapper 的保守 Cov=0% 结果 6／2、dryer 0.8 无重复结果继续适用；测试 blob 未变，本次没有重新生成 LLVM 覆盖率或重复测量。票 53 的测量与原失败记录亦原样带入。

## 进程与范围

检查前与定向后，本树可见 PPID1 cwd／参数候选均为零。完整 hook 后观察到 PID 8380 的 `sleep 60`，cwd 为本树 `crates/platform`，启动于 hook 窗口；未确证具体 fixture 来源，未发信号。它在自然期限内退出，tee 正常 exit 0。[最终盘点](orphan-final.json)本树可见 cwd／参数候选为零；[自然退出记录](sleep-natural-exit.txt)。不可读 cwd 不作全机已消失结论，没有组信号或 KILL 清理。

本轮只新增本合并证据目录；票 62 保持 open，不作整票或 P1 接受。使用合成 Workspace／临时数据区、假上游和合成凭证；未运行原生产品或默认真实数据区、真实模型、真实 Keychain、签名或 TCC。未触碰票 72 其他工作树，未推送、未写远端、未合并主线；无虚假 Co-Authored-By。归档提交之后只将集成分支快进到票分支。
