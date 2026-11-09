# 74 Codex 入包布局修复与 R3 部分签名证据整合（2026-11-09）

fresh merger 是 INT 本次唯一写入者。74 保持 open；32 只追加评论，状态不变。

## 身份与祖先

| 角色 | Commit | Tree |
| --- | --- | --- |
| INT 整合前 | `4c75dd742cdda1168270573cfbbc89b26fb1c484` | — |
| 产品（74 布局修复） | `8b0db90cb8f9833b7b7ca03205d6c34c2f59df20` | `003b15a10aea0dd891fd59f1693084058b4810d7` |
| 修复分支 HEAD（快进目标） | `3ec4c3fbda13e5b5af922fd6c276311466bbc6e0` | `1172a0a8e389ed5789166cc0ce82c3e60fbf2c1e` |
| R3 证据分支 HEAD（基于 `64397ee0`） | `cd303b9833b343c3855a800df81ba7a199ec0efb` | `59ccfa90f579ad8d22c0ce65ba4b08b7b9725faa` |

1. 整合前 INT 在 `codex/p1-remaining`，HEAD `4c75dd74`，工作区 clean。
2. `git merge --ff-only 3ec4c3fb`（来源 `codex/p1-repair74-codex-layout`）：无合并提交、无冲突。产品提交 `8b0db90c` 只改 3 个非 `.scratch/` 文件：`scripts/tier-a/stage.ts`、`files.ts`、`stage.test.ts`。
3. `git merge --no-ff codex/p1-r3-signing`：合并提交父为 `3ec4c3fb`、`cd303b98`。R3 分支相对 `64397ee0` 只新增 `.scratch/durio-macos-v1/deliveries/r3-signing-2026-11-09/` 下 10 个文件，INT 中原本没有该目录，无冲突，两侧内容全部保留。

## 产品字节核对

- `git -c core.quotepath=off ls-tree -r` 去掉 `.scratch/` 后，合并后 INT HEAD 与 `8b0db90c` 逐行一致：382 个路径，3 个 `100755`；两侧列表 SHA-256 均为 `7b99da53bb181775048f2f82119fa2b369c840a61e7643e9233c76e18de5e743`。
- 对 INT 工作区每个非 `.scratch/` 文件做 `git hash-object --no-filters` 与执行位比对：382／382 一致，0 缺失，0 执行位不符。
- 3 个改动文件在 INT 工作区与 `8b0db90c` 对象的 SHA-256 一致：`stage.ts` `0d818219…aa5e4`、`files.ts` `f7c55eb8…69c41`、`stage.test.ts` `b5c8faaa…d73f`。

## 验证：绑定复用来源 hook

按 `docs/agents/testing.md`「复用仍适用的既有结果」，不重跑重型检查：

1. 来源普通 hook 由提交 `8b0db90c` 触发，[`SUMMARY.txt`](../../../checks/repair74-codex-layout/09-commit-hook/SUMMARY.txt) 记 commit `8b0db90c`、tree `003b15a1`；[`hook.log`](../../../checks/repair74-codex-layout/09-commit-hook/hook.log)（SHA-256 `48d4f3ae…70ad4f`）末尾为 `{"status":"PASS",...,"checks":"pnpm check","exitCode":0}`、`exit=0`。
2. 计数：前端 421、Gateway 48、脚本夹具 138 全部通过。Rust 按日志 `test result:` 行逐项相加为 **1122 通过／0 失败／26 ignored**；交付 README 与 SUMMARY 写的 1119 与日志不符，以日志为准（与 `d530c3b2` 那轮的 1122／26 相同，本次没有 Rust 改动）。
3. INT 的产品字节与执行位与 `8b0db90c` 完全相同（上节），结果仍然适用。

## 记账

- 票 74、票 32 的 Comments 各追加一条：Codex 入包布局改为「Mach-O 在 `Helpers`，非代码文件在 `Resources/durio/codex`，包根放相对符号链接指向 `codex-package.json`」；原因是 R3 外层签名失败；已实测 Tauri 2.12.4 保留符号链接；正文中「附许可文件于 Helpers/codex」一类表述以该追加为准，正文不改写。两票只同步改了 `Sync:`／`Updated:` 行；74 State 仍为 open。
- [P76-PLAN](../../deliveries/p1-native-final-2026-11-09/P76-PLAN.md)「§5 状态追记」下追加「追记 2」：R3 已授权、部分完成（Durio Dev 由用户本人运行脚本导入，SHA-1 `EFC2B5B7F91074669E864535CF3863AA27F75C2A`）；K2、T1、R7、R2、R1（按建议值：ModelRequest ≤30、Attempt ≤40、截止 2026-11-09 23:59 Asia/Shanghai，费用上限未给；B6、B7、B8 待用户提供）、R6、R8、R9、R5 均已授权、未执行。授权原文取自协调者日志第 72–90 步；除 R3（约 14:55 +0800）外，日志只有日期没有时刻，未补造。
- `CURRENT.md`、`SYNC.md` 只追加。

## 未做与后续

- 未重跑 hook、未构建、未签名、未启动 App。
- R3 需重新冻结 A（含本修复），再从签名步骤重做；R3 证据中的半成品 A 克隆不得交 K2／T1。
- Spec／Standards 复审（范围 `4c75dd74..3ec4c3fb`）由协调者另行派发，本整合不包含其结论。
