# 票 62：修正口径续跑与覆盖修复（2026-11-06）

责任分支 `codex/p1-fix-62-sweep`；起点与当前 HEAD `0739be73e6ad2529ddca60a852e1d3b84aa316ff`。代码提交尚未产生，新增测试仍暂存；按协调者要求等待票 59 的 Gateway 交叉回归修复后唤回续做。State 保持 open，交协调者整合核对。只修改 `review/tests.rs` 新增正常宿主入口回归；没有生产逻辑、协议、迁移或共享接口变更。

## 两个原存活

- `review.rs:184 || → &&`：经 `Review::accept` 覆盖空 Batch、空 File 与 File 范围多文件请求，必须返回 `InvalidRequest`，不落接受记录，文件保持待审阅。
- `review.rs:613 > → >=`：经 `Review::diff` 建立真实批次基线与结果，5 MiB ASCII 基线、5 MiB 多字节 UTF-8 磁盘内容均保留完整文本；再增加一个字节后只保留版本、显示 `TooLarge`。
- [boundary-manual](checks/boundary-manual/) 中同参数通过基线在先，两个真实坏操作符逐一施加后的首次断言失败以 `phase: red` 原样保留，两个 compare 都为 **KILLED**。源码逐次按原字节恢复并 touch。产品原逻辑正确；这些是测试覆盖修复，不把变异 RED 追认为历史实现的 TDD。
- 首次 [boundary-baseline](checks/boundary-baseline/) 因误加该包不存在的 `--lib` 为 COMPILE_ERROR；没有测试运行，不算 RED；修正后 [boundary-baseline-2](checks/boundary-baseline-2/) 两测试 PASS。

## 历史复用边界

[reuse-audit.json](checks/reuse-audit.json) 记录当前源码/锁文件对 `1d17fb81` 的哈希、依赖漂移及适用性判断。[review-reused-results.json](checks/review-reused-results.json) 核对冻结的本票 20 位点原始输出：18 个实际测试失败、2 个存活由本次新 compare 补齐；没有重跑已有效完成的 18 点。

三个历史首/中/尾手工样本（85、440、620）保留原证据，在 [reused-samples](checks/reused-samples/) 用原始回执与诊断重新 compare，均 KILLED；这不是又跑一次测试。所有复用的历史失败均含未变的 review/restore 合成入口断言，不依赖本次票 59 修复的进程组路径。历史 34/34 与旧 cap/cap2 工具标签不覆盖本报告的有效性分类。

## 剩余 Rust 位点续跑

[final-site-results.json](checks/final-site-results.json) 汇总本票全部 **30 位点 = 29 个有效 KILLED + 1 个 INVALID + 0 存活**。29 个有效结果中，18 个复用冻结的实际测试失败，11 个本次取得；不把编译失败计入有效杀死。

| 文件 | 本票位点 | 有效 KILLED | INVALID |
| --- | --- | --- | --- |
| `review.rs` | 20 | 20 | 0 |
| `store/review.rs` | 8 | 8 | 0 |
| `store/batches.rs` | 1 | 1 | 0 |
| `run_manager.rs` | 1 | 0 | 1 |


- [mutator-store-review](checks/mutator-store-review.txt)：8 个归属位点，8 个实际测试失败；[remaining-actual-results.json](checks/remaining-actual-results.json) 逐个绑定原始输出哈希、diff、失败用例与结束状态。没有超时/编译失败，标签全部是真杀死。
- [mutator-run-manager](checks/mutator-run-manager.txt)：工具把 `run_manager.rs:441 self.0 → self.1` 标为 KILLED，但原始输出为 **E0609 / no field `1` on type `&mut HeldBatch`**、零测试。正确分类是 **INVALID（不成立的 Rust tuple 字段）**，不计杀死、不改生产类型去迎合无效变异。
- `store/batches.rs:320` 的历史工具 K 没有逐次成因，因此本次另做手工 compare；`store/review.rs` 首尾 65/187 抽样手工施加，`run_manager.rs:441` 同时保留 canonical INVALID 复核。[remaining-manual](checks/remaining-manual/) 中同参数 39 用例基线 PASS；65、187、320 均 canonical KILLED；441 canonical INVALID（COMPILE_ERROR），没有零命中或等待超时。

## 质量口径

- Rust 变异采用 mutator 原算法，`--timeout-factor 60 --max-workers 1`；`CARGO_TARGET_DIR` 为本责任树绝对 `/target`（prep-worktree 的 APFS 克隆热 `target/debug`），`CARGO_INCREMENTAL=0`。没有第二份冷 target；手工 compare 同样复用它。
- `scripts/mutator-safe.py` 只对捕获到身份的本次后代逐 PID TERM；不调用旧 cap/cap2，不发组信号/KILL。变异测试范围仅 review/restore/store::batches 合成夹具；不纳入 fork 风暴测试、原生宿主或默认数据区。
- [crapper-tests.txt](checks/crapper-tests.txt)：本次新增函数保守 Cov=0% 时 CRAP 为 6 和 2，均 <10；没有借此声称新 Rust LLVM 覆盖率。生产函数没有改动，本次无需第二份 LLVM 冷构建。
- [dryer-tests.txt](checks/dryer-tests.txt)：阈值 0.8，无重复候选。

## 恢复与进程盘点

[restored-product-sha256.json](checks/restored-product-sha256.json) 核对四个生产路径与本票 HEAD 原字节一致。恢复后代码提交 hook 已实际验证：新增两项 Review 回归均 PASS，但完整门槛因 Gateway 交叉回归 FAIL，不能声称 pnpm check 通过。盘点 [owned-processes-before-hook.json](checks/owned-processes-before-hook.json)：965 个可见 PPID 1 记录、646 个可读 cwd 中无本责任树记录，PS 可执行路径匹配也为零；未发信号。不可读 cwd 不作全机进程已消失的结论。

## 最终 hook 首失败与暂停点

- [code-hook-attempt1.txt](checks/code-hook-attempt1.txt) 原样保留。协议、格式、TypeScript、clippy、前端与脚本夹具通过；desktop Rust **702 passed / 1 failed / 16 ignored**。唯一失败为 `gateway::tests::terminate_kills_only_a_group_that_ignores_terminate`：实际 `(OnTerminate, Unconfirmed(PermissionDenied))`，期望 `(OnTerminate, AfterKill)`；新增两项 Review 回归均通过。
- [gateway-hook-failure.json](checks/gateway-hook-failure.json) 记录事实与源码关联：票 59 加严 `running_members` 的空枚举/EPERM 语义，并为 `supervisor::collect` 添加独立退出等待和 `confirm_owned_group`；`gateway::terminate` 尚未应用对应只读确认。**尚未安全复现，不归为偶发。** 现有失败夹具无限忽略 TERM，不满足允许的 TERM-only 清理条件，因此不再启动该夹具或重复 hook。
- [owned-processes-after-hook-fail.json](checks/owned-processes-after-hook-fail.json)：967 个 PPID 1 记录、648 个可见 cwd 中无本树记录，PS 可执行路径匹配也为零，未发清理信号。
- 协调者明确接管，由独立票 59 修复者在真正 Gateway shutdown 边界用有自然期限且到期不冒充成功的夹具/合成观测处理；本票不修改 Gateway。依赖修复入集成后唤回，再跑正常 hook 和本地提交。没有跳过 hook 或伪造通过。
- [paused-state.json](checks/paused-state.json)：index tree `17cef937764487c31f7bb30ddce6bb9ba290aea9`；staged test blob `c1e81b0a9ebc45da3423c34be15184af0606dd49`；暂存区/工作区测试 SHA-256 相同。只暂存 `review/tests.rs`；交付目录未跟踪。原始证据、热 target 和原文件全部保留；不提交、不清理工作树。

## 授权与限制

未运行原生产品或访问真实默认数据区；没有真实模型/Keychain/凭证、签名或 TCC 操作，没有远端操作、主线合并或假 coauthor；没有修改 `durio-probe.sh`。历史原生验收仅按当时限定范围保留，本轮合成测试不替代 Tier A/系统面板/人工验收。票 63 的同毫秒分支仍由票 63 负责。
