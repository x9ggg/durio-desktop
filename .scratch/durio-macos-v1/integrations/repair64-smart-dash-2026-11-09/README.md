# repair64 智能破折号修复整合（2026-11-09）

fresh merger 是 INT 本次唯一写入者。64 保持 open；50、51、67 重开；74、76 的「打开文件夹」面板观察追加更正。

## 身份与祖先

| 角色 | Commit | Tree |
| --- | --- | --- |
| INT 整合前 | `721d54cf3a80ec5471dc0ebb6466c0fdebd3277a` | — |
| 产品（最后一个产品提交） | `7c6fdd20` | `2909a8c3949ce29bdfba365e44c1fd88870dcc96` |
| 来源分支 HEAD | `1664d01499527b1ca6e849748fc7a209307c6908` | — |
| 合并提交 | `0ecbe7ad790e456cd8c2d1f117b432d3954837b8` | `8a29f35503d614f5bb3437b862d5eddb48e88a22` |

来源分支 `codex/p1-repair64-smart-dash`，树 `/Users/nineofour/.codex/worktrees/durio-p1-repair64-smart-dash/Durio-desktop`，工作区 clean。分支从 `fa7a15fb` 创建，reflog 依次为 `4ccff6b4`（第一轮产品）、`33240369`（记录）、`7c6fdd20`（第二轮产品）、`1664d014`（记录）。INT 在 `fa7a15fb` 之后只改了 `.scratch/`（`git diff --name-only fa7a15fb 721d54cf` 去掉 `.scratch/` 后为空）。

整合前 INT 在 `codex/p1-remaining`，HEAD `721d54cf`，工作区 clean。执行 `git merge --no-ff 1664d014`，自动合并，没有冲突。合并提交不触发 pre-commit。

## 产品字节核对

- 非 `.scratch/` 改动 6 个文件：`EditorPanel.tsx`、`FilesPanel.tsx`、`TerminalPanel.tsx`、`VerificationPanel.tsx`，新增 `literalInput.ts`、`literalInput.test.ts`（均在 `apps/desktop/src/`）。`7c6fdd20..1664d014` 只改 `.scratch/`。
- `git -c core.quotepath=off ls-tree -r` 去掉 `.scratch/` 后，合并提交与 `7c6fdd20` 逐行一致：384 个路径，3 个 `100755`。两侧列表 SHA-256 均为 `9d4fe2eaf83e8c6ed81812b5744bcbb4dd66a41c5cda0482c004e997b32a5b61`。`git diff --name-only 7c6fdd20 HEAD` 去掉 `.scratch/` 后为空。
- INT 工作区每个非 `.scratch/` 文件做 `git hash-object --no-filters` 比对：384／384 一致，0 不一致。`git -c core.fileMode=true diff --quiet HEAD` 为空。

## 验证：复用来源 hook

按 `docs/agents/testing.md`「复用仍适用的既有结果」，不重跑重型检查。

1. 来源普通 hook 是提交 `7c6fdd20` 时经锁触发的（本树独立 `./target`，`CARGO_INCREMENTAL=0`）。日志 [`pre-commit-7c6fdd20.txt`](../../../checks/repair64-smart-dash/hook/pre-commit-7c6fdd20.txt) 第 1968 行为 `{"status":"PASS",...,"checks":"pnpm check","exitCode":0}`，第 1969 行为 `[codex/p1-repair64-smart-dash 7c6fdd20] fix(ui): one LITERAL for every typed command and path field`，提交绑定直接成立。
2. 计数按日志回读：`apps/desktop test: ℹ pass 423`（fail 0）、`packages/gateway test: ℹ pass 48`（fail 0）、脚本 `ℹ pass 142`（fail 0）；全部 `test result:` 行累计 Rust 1122 通过／0 失败／26 ignored。与交付说明一致。
3. 合并后的产品字节与执行位与 `7c6fdd20` 完全相同（上节），结果仍然适用。
4. hook 原件已随分支进入 INT 并跟踪，SHA-256 `b61b2233bc54a2206e1ce76618a5d7518d58efe95ea40565b1d93bc267954e51`；`.scratch/checks/repair64-smart-dash/` 共 33 个已跟踪文件。

RED／GREEN、CRAP、dryer、变异结果见[交付说明](../../deliveries/repair64-smart-dash-2026-11-09/README.md)，本次整合不重采。

## 记账

- **50、51、67 重开**：编辑器「另存为路径」「文件路径」和 Verification「改用的命令」与 64 同根因（WebKit 文本检查把 `--` 和引号替换掉）。仿照 64 的重开：State 改为 open、删去 `Resolution:` 行，原 Closeout record 与证据保留；Comments 追加缺陷、修复（`7c6fdd20` 改为共享 `LITERAL`，加扫描测试）与继续条件；`Sync:`、`Updated:` 更新。68、75 依赖链上的状态不变（68 前置 67 重开，68 原本就是 open）。
- **64**：Comments 追加两轮修复（`4ccff6b4`、`7c6fdd20`）结果与整合事实，保持 open。
- **74、76 更正**：「打开文件夹」系统面板点不动一项撤回。用户在无自动化干扰时复现，原话为「可以正常点」；当时是 cmux 全屏终端挡在前面，加上 agent 光标覆盖窗压在侧栏上，不是产品缺陷。原记录不删，只追加。74、76 保持 open。
- 所有改动只在本地；`Sync:` 均为 pending，未推送、未写 GitHub。

## 继续条件

最终候选重新冻结、重签后完整重跑 76 时，按交付说明「原生验证步骤」完成原生核验：步骤 7（编辑器另存为／文件路径）、8（Verification 改用的命令）对应 50、51、67、64；64 的终端部分另按步骤 1–6。系统设置「使用智能引号和破折号」保持用户当前设置，关闭时记为「未验证（系统设置关闭）」。

## 未决

- WebKit 替换无法在单测中复现，原生效果只能在 76 重跑中核实。
- 自然语言输入（Pi 输入、两处理由、恢复确认说明）按协调者裁定不改，仍会被替换。
- P1 整体未通过。
