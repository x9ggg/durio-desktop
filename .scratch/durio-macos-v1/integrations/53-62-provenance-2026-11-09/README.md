# 53／62 批次来源与 Agent 写入范围修复整合，附原生／76 静态准备

日期为 2026-11-09。fresh merger 是 INT 本次唯一写入者。51、53、61、62 保持 open，等最终独立复审。

## 身份与祖先

| 角色 | Commit | Tree |
| --- | --- | --- |
| INT 整合前（含 69、74、70 修复） | `b60ea3eb973589f7b6d252a3564f67d6c7f8c478` | `528b6d4fb456d6d511719117a6e1e5bd5f8b6fd9` |
| 53／62 交付（基于 `69d4f50b`） | `8cb9509b011e9ca164784cdba130d91ad54a8248` | `0a751f68d410809e22ffca1d16c289a80b11aa1f` |
| 合并一（父 `8cb9509b`、`b60ea3eb`） | `c66b8f9203e6f0b4fb78bd6b9df9946570f5c44c` | `8a48ae63044540ad896c4753b33569f7087e77c3` |
| 原生／76 静态准备（基于 `6a25861b`） | `50167533384e1578bf24c6ac5ae28db56ca9d065` | `bd56cdaebee1f2ab11369afd2737a977b8de0638` |
| 合并二（父 `c66b8f92`、`50167533`） | `7ac84e3eba25bb890ae21168728809cca69186d5` | `6bce900723b8a2dd097408e35d3765905f2ccc84` |

整合前 INT 在 `codex/p1-remaining`，HEAD `b60ea3eb`，工作区 clean。

合并一在 53 树 `durio-p1-repair53-batch-user-provenance`（分支 `codex/p1-repair53-batch-user-provenance`）内用普通 `git merge --no-ff --no-commit b60ea3eb` 暂存，没有改写历史，也没有冲突。自 `69d4f50b` 起两侧改动如下，产品文件不相交：

- 53／62 改了 14 个产品文件：`editor.rs`、`restore.rs`、`restore/tests.rs`、新增的 `restore/tests/provenance.rs`、`review.rs`、`run_manager/tests/files.rs`、`store.rs`、`store/restore.rs`、`store/review.rs`、`restoreView.ts`、`restoreView.test.ts`、`reviewView.ts`、`crates/protocol/src/app.rs`，以及生成的 `packages/protocol/src/index.ts`。
- INT 侧是 69、74、70 的 10 个文件：`diagnostics.rs`、`diagnostics/export.rs`、`gateway.rs`、`host.rs`、`instance.rs`、`model_service.rs`、`model_settings.rs`、`redact.rs`、`relay.rs`、`relay/tests/send_boundary.rs`。

协议文件只有 53／62 改过。合并结果沿用 `8cb9509b` 的 `app.rs` 和 `index.ts`，没有手改，也不需要重新生成：`pnpm check` 的第一步 `protocol:check`（`gen-ts --check`）在合并树上通过。`.scratch/` 下两侧只新增或修改各自不同的路径。

INT 随后执行 `git merge --ff-only c66b8f92`，再执行 `git merge --no-ff codex/p1-native-final-prep`，得到合并二。原生准备分支只新增 50 个 `.scratch/` 文件，与 INT 及 53 的 `.scratch/` 改动都不相交。

## 验证（合并一）

在 53 树执行，使用本树独立的 `CARGO_TARGET_DIR=<worktree>/target`（开始时为空），并设 `CARGO_BUILD_JOBS=2`、`CARGO_INCREMENTAL=0`、`umask 022`。sidecar 已在本树：`apps/desktop/sidecars/` 下有 `node`、`codex` 和 `runtime-provenance.json`，`fetch-sidecars.mjs --verify-only` 输出 `verified pinned runtimes`。没有从其他树克隆，也没有用共享 target。开始时根分区可用 12 GiB，结束时 9.4 GiB，53 树 `target` 约 2.5 GiB。

证据在 `.scratch/checks/int53-merge-20261109/`，含 `run.log` 和 `SHA256SUMS`。各次运行都经全局重型锁包裹。

- `check-1`（`run.sh`）：用 `pnpm check:evidence run` 包裹 `pnpm check`，对象是暂存的合并结果。HEAD 仍是 `8cb9509b`，`git write-tree` 为 `8a48ae63`。verdict `COMMAND_FAILED`，运行时间 06:51:55–06:57:20。Desktop Rust 973 通过、1 失败、22 ignored。失败项是 `run_manager::tests::services::when_the_gateway_is_lost_the_runs_server_is_taken_down_with_it`：`services.rs:343` 的 `the call's output` 处 panic，即 dev_server 启动调用没有以 0 退出，也没有输出。该用例和它的 `services.rs` 两侧都没改。脚本按设计在此停止，没有提交。
- 单跑复核（`rerun-single.sh`）：第一版脚本用了 `cargo test --lib`，`durio-desktop` 是二进制 crate，没有 lib 目标，cargo 没有运行任何测试；记录的 exit=0 其实是 `date` 的返回值。`rerun-single-1..5.log` 只有这个报错，在 `run.log` 中标为 INVALID。现存脚本是改用 `--bin durio-desktop` 后的版本（第一版没有另存）。改正后 `--exact` 单跑 5 次都通过（`rerun-b-1..5.log`），每次约 0.92 s。据此判断为整体并行负载下的偶发失败，不是合并引入的。
- `check-2`（`run-2.sh`）：重跑同一计划，对象和 write-tree 不变。verdict `PASS`，运行时间 06:58:15–07:01:04。Rust 1106 通过、0 失败、26 ignored，其中 Desktop 974／22 ignored；Desktop 前端 421、Gateway 48、脚本夹具 136 全部通过。
- `hook-1`：合并一的提交在同一个锁窗口内走普通产品 hook，结果为 `{"status":"PASS","checks":"pnpm check","exitCode":0}`，文档检查 PASS，计数与 `check-2` 相同。提交得到 `c66b8f92`，tree `8a48ae63`，与 write-tree 一致。

与来源对比：INT `b60ea3eb` 为 Rust 1092（Desktop 960）、前端 419。53／62 自 `69d4f50b` 起新增 Rust 14 项（Desktop 14 项）和前端 2 项。合并后 Rust 1106（974）、前端 421，Gateway 和夹具不变。

## 验证（合并二）

合并二由 `git merge` 直接生成。本仓库只有 `.githooks/pre-commit`，没有 `pre-merge-commit`，所以生成合并提交时没有任何 hook 运行。为补上文档 hook 的判定，事后用 hook 自身的 `affectsProductChecks` 和 `maintainedMarkdown` 检查 `c66b8f92..7ac84e3e` 的 50 个文件（`native-merge-doc-check.json`）：涉及产品检查的文件为 0，受维护 Markdown 为 0，判定为 `SKIP`。如果按 hook 运行，结果是 `no maintained content to check`。没有重做合并，也没有改写历史。原始输出见 `native-merge.log`。

## 产品字节核对

- INT HEAD `7ac84e3e`，tree `6bce9007`。用 `git -c core.quotepath=off ls-tree -r` 列出并去掉 `.scratch/` 后，INT 与合并一 `c66b8f92` 逐行一致：382 个路径（比此前多出新增的 `restore/tests/provenance.rs`），3 个 `100755`（`.githooks/pre-commit`、`scripts/keychain-acceptance/product-item.sh`、`run-seam-probe.sh`）。列表存为 `non-scratch-ls-tree.txt`，SHA-256 为 `58d7e1dc8a7d84ab6a849e4c4678428331ca5dae630801512bbecb220f914a8b`。
- 对每个非 `.scratch/` 文件，用工作区文件的 `git hash-object --no-filters` 和执行位与列表比对，382 个全部一致。`git -c core.fileMode=true diff --quiet HEAD` 与 `git status --porcelain` 都为空。
- 69：`model_settings.rs`、`redact.rs` 与 `5bdf4c00` 无差异。69 的 `model_service.rs` 随后被 70 修改，现等于 `9c1996fa`。
- 70：`model_service.rs`、`relay.rs`、`relay/tests/send_boundary.rs` 与 `9c1996fa` 无差异。
- 74：`diagnostics.rs`、`diagnostics/export.rs`、`gateway.rs`、`host.rs`、`instance.rs` 与 `43b1621d` 无差异。
- 53／62：上述 14 个产品文件与 `8cb9509b` 无差异。`b60ea3eb..7ac84e3e` 的非 `.scratch/` 差异恰好就是这 14 个文件。

## 质量

CRAP、Dryer 和变异的结果沿用[交付记录](../../deliveries/repair53-62-provenance-2026-11-09/README.md)。改动函数 CRAP 最高 9.0（`user_file_operations`），第 1 项追加的函数最高 8.0（`carry_out`）。手工变异 15 KILLED，第 1 轮的 2 个存活项补测试后在第 2 轮被杀。合并没有改动这些函数，所以不重采。

## 协调者裁定

1. **范围外改动作为保留项写入既有表，不新增迁移**：整批恢复把范围外改动列为保留项，作为普通 `restore_item` 行写入。结局放在既有 `outcome` 列（JSON 文本），新增取值 `RestoreItemOutcome::OutsideAgentReach` 只是该列 JSON 的一个新 tag。不新增表、列或迁移。旧版本读到这个 tag 会解析失败，但 P1 尚未交付，没有旧版本读者。这一条回应交付记录中「请协调者确认」的事项。
2. **三条已知限制，不改**：
   - 用户在 Terminal／shell 中、批次期间的外部写入没有逐文件记录，无法与 Agent 写入区分。在 Pi 精确批次中显示为范围外「归属不确定」，在 shell 批次中按 Agent 处理（票 09 竞争边界）。
   - 批次窗口按毫秒、取重叠判定，是保守做法。边界同毫秒的保存可能被判为混合来源，结果是暂缓，不会覆盖。
   - 升级前的旧保存记录用的是请求路径，经别名的旧记录可能匹配不到。P1 尚未交付，没有真实旧记录。
3. **两处 Dryer 候选不阻塞**：阈值 0.8 下的两处候选（`store/restore.rs` 的 `batch_workspace`／`unsettled_run`，以及 `json_col`／`enum_col`）都在本次没有改动的既有代码中，不是 53／62 引入的。

## 未决

- 51、53、61、62：最终独立复审。原生 Tauri 走查未做，交给最终原生候选。
- `services.rs` 中的 `when_the_gateway_is_lost_the_runs_server_is_taken_down_with_it` 在整体并行负载下偶发失败一次（上节），单跑 5/5 通过。是否需要派单查明，由协调者决定。
- 原生／76 只完成静态准备，最终原生运行仍待协调者调度。
- 整合结束时根分区可用约 9.2 GiB。53 树 `target` 约 2.5 GiB 保留在原处，没有清理。
