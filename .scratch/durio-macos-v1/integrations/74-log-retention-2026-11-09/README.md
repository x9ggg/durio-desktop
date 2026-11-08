# 74 日志按记录时间保留修复整合

日期为 2026-11-09。fresh merger 是 INT 本次唯一写入者。74 保持 open：仍待受影响的独立 Spec／Standards 复审和最终候选上的原生核验（正常启动、无锁失败诊断）。

## 身份与祖先

| 角色 | Commit | Tree |
| --- | --- | --- |
| INT 整合前 | `e52036b930e9766357d87d6ed2e2af415d933f41` | — |
| 74 产品 | `43b1621dcfde40bba19cd43259d0a9098935b6ae` | `aff270833d69595097867ba2d198750aa0c01a12` |
| 74 交付记录（基于 `69d4f50b`，不含 69 修复） | `3e2a5861b82e88c0e38649f8f3aefb5827e7a18c` | — |
| 合并（父 `3e2a5861`、`e52036b9`） | `1976336d1df96293c67fe8826318aea9bf981b4d` | `6e3309ecb21a30444e65b1961fef8fccbf14888d` |

整合前 INT 在 `codex/p1-remaining`，HEAD `e52036b9`，工作区 clean。在 74 树 `durio-p1-repair74-log-retention-scope`（分支 `codex/p1-repair74-log-retention-scope`）内以普通 `git merge --no-ff` 合入 `e52036b9`，没有改写历史。合并没有冲突：自 `69d4f50b` 起，74 只改 `diagnostics.rs`、`diagnostics/export.rs`、`gateway.rs`、`host.rs`、`instance.rs`，69 只改 `model_service.rs`、`model_settings.rs`、`redact.rs`，两侧文件不相交。69 把 `KnownSecrets` 内部改为 `SettingsSecrets`，`diagnostics.rs` 只持有和构造 `KnownSecrets`，不调用被移除的 `with_redactor`，下述全量检查编译通过。随后 INT 执行 `git merge --ff-only 1976336d`，没有新增合并提交。

## 验证

均在 74 树、本树独立 `CARGO_TARGET_DIR=<worktree>/target`、`CARGO_BUILD_JOBS=2`、`umask 022` 下，经全局重型锁执行。证据：`.scratch/checks/int74-merge-20261109/`，含 `SHA256SUMS`。

- `check-1`：`pnpm check:evidence run` 包裹 `pnpm check`，对象是暂存的合并结果（合并未提交时 HEAD 仍是 `3e2a5861`，回执 `git.head` 如此记录；当时 `git write-tree` 为 `6e3309ec`，与随后合并提交的 tree 相同，工作区与索引一致）。verdict `PASS`，318 项输入前后不变。Rust 1091 通过／0 失败／26 ignored（Desktop 959／22 ignored），Desktop 前端 419、Gateway 48、脚本夹具 136 全部通过。等锁约 5 分钟（53 组 mutator 占用），实际运行 05:57–06:01。
- `hook-1`：合并提交本身经锁走普通产品 hook，结果 `{"status":"PASS","checks":"pnpm check","exitCode":0}`，计数与 `check-1` 相同，文档检查 PASS。
- 本次没有前置失败或重跑。

与来源对比：74 的 `hook-4` 为 Rust 1089（Desktop 957），69 产品带来 2 项新增 Desktop 测试，前端／Gateway／夹具计数不变。

## 产品字节核对

- 快进后 INT HEAD `1976336d`，tree `6e3309ec`。`git -c core.quotepath=off ls-tree -r` 去掉 `.scratch/` 后，INT 与 `1976336d` 逐行一致：381 个路径，3 个 `100755`（`.githooks/pre-commit`、`scripts/keychain-acceptance/product-item.sh`、`run-seam-probe.sh`）。列表 SHA-256 为 `667e0797bc3886c9f408097193872e9b03e1df97895d2721f061bf63e213908b`。
- 在 `core.fileMode=true` 下对每个非 `.scratch/` 文件做 `git hash-object --no-filters` 和执行位比对，全部一致。`git diff --quiet HEAD` 与 `git status --porcelain` 均为空。
- 五个 74 文件与 `43b1621d` 无差异；三个 69 文件与 `5bdf4c00` 无差异。`3e2a5861..1976336d` 的非 `.scratch/` 差异仅为这三个 69 文件。

## 质量

- 74 来源的变更函数 CRAP 最高 9.0（`prune_open`），`Host::start_in_account` CC 8、CRAP 8.0；Dryer 0.8 无候选；变异 14 KILLED／5 SURVIVED，存活分析与手工变异 5/5 KILLED 见[交付记录](../../deliveries/repair74-log-retention-2026-11-09/RESULT.md)。合并未改这些函数，不重采。
- 待处理：既有、本组未改的 `RollingLog::write`。用实现者同一次定向 LLVM 覆盖（`repair74-20261109/llvm-cov-2.lcov.info.gz`，与覆盖克隆中的 `target/coverage/lcov.info` SHA-256 `59a4d666…` 相同，克隆内 `diagnostics.rs` 与本树字节一致）运行 `crapper --use-existing-coverage`，结果 CC 11、覆盖 94.7%、CRAP 11.0，超过 10。原始报告：`.scratch/checks/int74-merge-20261109/crapper-diagnostics-rollinglog.txt`。本次只记录，不改代码；需要协调者决定是否派单拆分。

## 未决

- 74：受影响独立复审；最终候选上的原生正常启动与无锁失败诊断。
- `RollingLog::write` CRAP 11.0（上节）。
- 整合时根分区可用约 6.1–6.9 GiB，低于独立 target 全量检查前建议的 8 GiB，但高于 4 GiB 硬线；本树 `target` 约 3.8 GiB。
