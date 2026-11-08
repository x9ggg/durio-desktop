# 70 认证用途与请求目标同一解析修复整合

日期为 2026-11-09。fresh merger 是 INT 本次唯一写入者。70 保持 open：仍待受影响的独立 Spec／Standards 复审。

## 身份与祖先

| 角色 | Commit | Tree |
| --- | --- | --- |
| INT 整合前（含 74 修复） | `6a25861bd3f10db37188458bbc4d2708ba58c046` | — |
| 70 产品（基于 `e52036b9`） | `9c1996fa` | — |
| 70 交付记录 | `053f8f4ba7cecacf6faaef5f6ed6849490c52470` | — |
| 合并（父 `053f8f4b`、`6a25861b`） | `e5a62ee07988b5f350ca7386ab70a3e34f8070cd` | `32c12a50e927aceb83d31cbc70a121072825d510` |

整合前 INT 在 `codex/p1-remaining`，HEAD `6a25861b`，工作区 clean。在 70 树 `durio-p1-repair70-url-target`（分支 `codex/p1-repair70-url-target`）内以普通 `git merge --no-ff` 合入 `6a25861b`，没有改写历史，也没有冲突。自 `e52036b9` 起，70 只改 `model_service.rs`、`relay.rs`、`relay/tests/send_boundary.rs`，74 只改 `diagnostics.rs`、`diagnostics/export.rs`、`gateway.rs`、`host.rs`、`instance.rs`，两侧产品文件不相交；`.scratch/` 下两侧也只各自新增或修改不同路径。随后 INT 执行 `git merge --ff-only e5a62ee0`，没有新增合并提交。

## 验证

均在 70 树执行，使用本树独立 `CARGO_TARGET_DIR=<worktree>/target`，并设 `CARGO_BUILD_JOBS=2`、`CARGO_INCREMENTAL=0`、`umask 022`。下面三步由同一个 `run.sh` 完成，整个脚本只经全局重型锁包裹一次。开始时根分区可用 6.8 GiB，结束时 4.8 GiB。证据：`.scratch/checks/int70-merge-20261109/`，含 `run.log`、`SHA256SUMS`。

- `check-1`：`pnpm check:evidence run` 包裹 `pnpm check`，对象是暂存的合并结果。合并未提交时 HEAD 仍是 `053f8f4b`，回执 `git.head` 如此记录；当时 `git write-tree` 为 `32c12a50`，与随后合并提交的 tree 相同。verdict `PASS`。Rust 1092 通过／0 失败／26 ignored，其中 Desktop 960／22 ignored；Desktop 前端 419、Gateway 48、脚本夹具 136 全部通过。运行时间 06:21–06:25。
- `hook-1`：合并提交本身走普通产品 hook，结果 `{"status":"PASS","checks":"pnpm check","exitCode":0}`，计数与 `check-1` 相同，文档检查 PASS。
- 定向覆盖：`cargo llvm-cov -p durio-desktop`，过滤器与 70 GREEN 相同（`relay::`、`model_service::`、`model_settings::`、`run_manager::tests::model_policy::`），86 通过／0 失败。LCOV 存为 `llvm-cov.lcov.info.gz`，解压后 SHA-256 为 `c2001ab5fc9b7cff3f1b089773d2179d9ccb63941c9e0db6bd7b68cb7b6f1035`。
- 本次没有前置失败或重跑。

与来源对比：74 合并后 Rust 1091（Desktop 959），70 新增 1 项 Desktop 用例，得到 1092（960）；前端／Gateway／夹具计数不变。

## 产品字节核对

- 快进后 INT HEAD `e5a62ee0`，tree `32c12a50`。`git -c core.quotepath=off ls-tree -r` 去掉 `.scratch/` 后，INT 与 `e5a62ee0` 逐行一致：381 个路径，3 个 `100755`（`.githooks/pre-commit`、`scripts/keychain-acceptance/product-item.sh`、`run-seam-probe.sh`）。列表 SHA-256 为 `dca6f9ea2dd3880f5e1e6479e824d7f347fadaa2af4f929fccc48d8aa45cd06a`。
- 对每个非 `.scratch/` 文件做 `git hash-object --no-filters` 和执行位比对，全部一致。`git -c core.fileMode=true diff --quiet HEAD` 与 `git status --porcelain` 均为空。
- 70 的三个文件与 `9c1996fa` 无差异；74 的五个文件与 `43b1621d` 无差异。`6a25861b..e5a62ee0` 的非 `.scratch/` 差异只有 70 的这三个文件。

## 质量（实测 CRAP）

来源只做了复杂度模式。本次用上述同一次定向 LLVM 覆盖运行 `crapper --use-existing-coverage`，原始报告见 `crapper.txt`：

| 函数 | CC | 覆盖 | CRAP |
| --- | --- | --- | --- |
| `model_service::endpoint` | 2 | 100% | 2.0 |
| `model_service::credential_purpose` | 1 | 100% | 1.0 |
| `model_service::request_target` | 1 | 100% | 1.0 |
| `relay::Shared::forward` | 6 | 100% | 6.0 |

新用例 `an_old_run_receives_a_rotated_credential_only_when_both_addresses_reach_the_same_route` 在报告里显示 0%、CRAP 20.0。这不是实测值：`cargo llvm-cov` 默认忽略 `tests/` 路径，LCOV 中没有 `relay/tests/send_boundary.rs` 的记录，同目录其他用例也都显示 0%。该用例在本次运行中通过并全程执行，CRAP 应等于其 CC 4。同报告中的 `RelayTask::join`（CC 4，0%，CRAP 20.0）和 `ModelSources::environment_credential`（CC 3，0%，CRAP 12.0）是 70 未改动的既有函数，定向过滤器没有覆盖到，这里只记录。Dryer 与变异结果见[交付记录](../../deliveries/repair70-url-target-2026-11-09/README.md)，合并未改这些函数，不重采。

## 协调者决定

1. **v1 记录不升 v2（用户可推翻）**：修复前用非常规地址写入的 v1 记录或旧纯 token（例如 `https://h\`，当时实际发往 `//responses`），现在会随相同用途串发往 `/responses`。协调者决定不升级记录标记，理由是真实 Keychain 从未使用，P1 尚未交付，没有需要迁移的真实记录。用户可推翻；推翻时的备选做法是把记录标记升为 `durio-model-credential-v2`，让所有 v1 记录失效并要求重新保存。
2. **query／fragment 超出本票**：地址带 query 或 fragment 时请求目标仍不合常理，例如 `#f` 会吞掉路径。这是既有行为，不在 70 本次修复范围内；用途串保留它们，保守拒发不变。

## 未决

- 70：受影响的独立 Spec／Standards 复审。
- 新用例的覆盖受 `cargo llvm-cov` 忽略 `tests/` 路径影响（上节）。要得到实测值，可在下次覆盖采集时加 `--ignore-filename-regex` 覆盖默认值。
- 共享 target 污染：见[交付记录](../../deliveries/repair70-url-target-2026-11-09/README.md)，由协调者处理。
- 整合结束时根分区可用约 4.8 GiB，仍高于 4 GiB 硬线；70 树的 `target`（含 `llvm-cov-target`）约多占 2 GiB。
