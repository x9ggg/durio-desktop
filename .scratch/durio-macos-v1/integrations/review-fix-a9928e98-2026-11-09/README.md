# a9928e98 最终复审缺陷修复整合（2026-11-09）

fresh merger 是 INT 本次唯一写入者。51、53、61、62、70、74 保持 open。

## 身份与祖先

| 角色 | Commit | Tree |
| --- | --- | --- |
| INT 整合前 | `a9928e981c4473bd6d8e49eeab129ea818741d26` | — |
| 产品（父 `a9928e98`） | `8b15659e29a5ec29d4aa9fa8de107d4a13b32914` | `ef1491da06efcd39efab1290c17f0607cf9a2fad` |
| 交付记录（快进目标） | `8b14d6d6bca28faf7d25c4cecc238a8325b2ad7b` | `a8e13413e588ffb6998035fc6c27df51a5719905` |

来源分支 `codex/p1-review-fix-a9928e98`，树 `/Users/nineofour/.codex/worktrees/durio-p1-review-fix-a9928e98/Durio-desktop`，工作区 clean。该分支是 INT `a9928e98` 的直接后代。整合前 INT 在 `codex/p1-remaining`，HEAD `a9928e98`，工作区 clean。执行 `git merge --ff-only 8b14d6d6`，没有合并提交，没有冲突，也没有改写历史。

产品提交改了 15 个非 `.scratch/` 文件：`GLOSSARY.md`、`apps/desktop/src/reviewView.ts`，以及 `apps/desktop/src-tauri/src/` 下的 `diagnostics.rs`、`file_tools.rs`、`file_tools/tests.rs`、`host.rs`、`model_service.rs`、`model_settings.rs`、`project_files.rs`、`relay.rs`、`relay/tests.rs`、`restore/tests/provenance.rs`、`run_manager/files.rs`、`run_manager/tests/services.rs`、`store/review.rs`。`8b15659e..8b14d6d6` 只改 `.scratch/`。

## 产品字节核对

- `git -c core.quotepath=off ls-tree -r` 去掉 `.scratch/` 后，INT HEAD 与 `8b15659e` 逐行一致：382 个路径，3 个 `100755`（`.githooks/pre-commit`、`scripts/keychain-acceptance/product-item.sh`、`run-seam-probe.sh`）。两侧列表 SHA-256 均为 `deee19dc1d948726ccd534306d9777cadae32b0280e80b879654235f2a1486c6`。
- 对 INT 工作区每个非 `.scratch/` 文件做 `git hash-object --no-filters` 和执行位比对：382／382 一致，0 不一致。`git -c core.fileMode=true diff --quiet HEAD` 与 `git status --porcelain` 均为空。
- 上述 15 个文件在 INT 工作区、`8b15659e` 对象和来源树工作区三处的 SHA-256 一致。

## 验证：绑定复用来源 hook

按 `docs/agents/testing.md`「复用仍适用的既有结果」，不重跑重型检查。依据：

1. 来源普通 hook 是 `8b15659e` 提交本身触发的。日志 [`hook-2-pass.log`](../../deliveries/review-fix-a9928e98-2026-11-09/hook-2-pass.log) 末尾是 `[codex/p1-review-fix-a9928e98 8b15659e] fix(p1): repair the a9928e98 final review defects (53/62/74/70)`，结果 `{"status":"PASS","checks":"pnpm check","exitCode":0}`。计数：Rust 1117 通过／0 失败／26 ignored（Desktop 985／22 ignored），前端 421、Gateway 48、脚本夹具 136 全部通过；协议、格式、文档、类型、Clippy 均通过。
2. INT 快进后的产品字节与执行位与 `8b15659e` 完全相同（上节），hook 对象没有变化，结果仍然适用。
3. hook 原件已随分支提交进入 INT：`hook-2-pass.log` 只在交付目录 `.scratch/durio-macos-v1/deliveries/review-fix-a9928e98-2026-11-09/`；`hook-1-docs-fail.log` 在交付目录和 `.scratch/checks/review-fix-a9928e98/` 各有一份，SHA-256 均为 `30821ee54bb7c865ef2045a145bd50009e30f7b24f8010e367e53e5c12455aca`。`.scratch/checks/review-fix-a9928e98/` 下 117 个文件均已跟踪，来源树没有未跟踪或被忽略的证据。

RED／GREEN、CRAP、Dryer、变异结果见[交付记录](../../deliveries/review-fix-a9928e98-2026-11-09/README.md)，本次整合没有改动这些代码，不重采。

## 协调者裁定

1. **接受 D2 的偏离**：真实路径含已知秘密时不登记目标，按整根处理，不把秘密写入核心库。交付中「请协调者确认」的那一项就此确认，不改为存未脱敏路径。
2. **S1 行为差异接受**：无法解析的已存地址或环境地址，改为在选用时就判定不可用，不再等到发送时被拒。
3. **第 10 项只改进可诊断性**：`Asking::started` 失败时打印状态与记录输出，不再先 panic。`when_the_gateway_is_lost_the_runs_server_is_taken_down_with_it` 偶发失败的根因仍未确认。诊断原件已归档到本目录 [`gateway-loss-flake/DIAGNOSIS.md`](gateway-loss-flake/DIAGNOSIS.md)，连同 `checks/` 共 87 个文件，从 `/Users/nineofour/Documents/Durio-handoffs/2026-11-09/gateway-loss-flake/` 原样复制（`diff -r` 无差异）。逐文件 SHA-256 见 [`gateway-loss-flake.sha256`](gateway-loss-flake.sha256)。

## 两轴评审原文归档

`/Users/nineofour/Documents/Durio-handoffs/2026-11-09/review-a9928e98/` 下的 `STANDARDS.md`、`SPEC.md` 已复制到 [`deliveries/p1-coordinator/review-a9928e98-20261109/`](../../deliveries/p1-coordinator/review-a9928e98-20261109/)，附 `SHA256SUMS`，与源文件哈希一致：

- `SPEC.md`：`b4cbf35605ae320d3d3862be164db61b38249bc1c46e1607e3dfc252585ebc2a`
- `STANDARDS.md`：`81e32d0d972b39bd1e69b10aaf53542a08236db1ac9f9ff1cffe6385687e6d28`

## 未决

- 交付记录列出的限制不变：第 1 项按复审时的磁盘解析目录，别名在操作后被改指会影响结果；C-1 的 RED 用合成保存记录；未做原生 Tauri 走查；可选 smell O1–O8 与建议 S-1～S-5 未改。
- gateway-loss 偶发失败根因未确认。
- 六票均保持 open，待协调者安排后续复审与原生核验。
