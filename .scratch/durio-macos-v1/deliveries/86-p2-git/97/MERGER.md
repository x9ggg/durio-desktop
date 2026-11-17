# 97 fresh merger：分支创建与切换

## 结论

97 已并入 `int/p2-git-86`，**不技术关闭**，State 保持 open。前七条验收和第八条中的「从这里创建分支」都有保存的自动证据；「游离 HEAD 时可以提交」的提交动作属于票 96，而 96 还没有并入，因此这一条没有证据。处理方式按协调者裁定执行，已记入[票 97 Comments](../../../issues/97-branch-create-and-switch.md#comments)：96 并入后补一条「游离 HEAD 下面板提交成功」的自动用例（经 heavy.sh 保存 RED／GREEN），然后再审计关票。只集成不关票的理由：关票条件要求每条都有证据；集成不会阻塞其他条目，也最容易撤回。

## 集成身份

- 起始 INT `6961343063ca90391f09b58c089a0b175b38b80d`，干净。
- 来源 `ticket/97-branch-create-and-switch`／`00fd256b59bd27c8ddf5c5d1ae156a3b6f7e8163`，产品提交 `d39a7302f54e3c2ed97d3ef9d006e27d92970bf8`（tree `24d7a9f03a969e2af4ab493b895995650b6d90ac`，正常完整 hook exit 0，见 `EVIDENCE/97/product-commit-2.json`）。实现者已把 INT `6961343` 合入来源，`00fd256b5` 就是这次合并提交，因此来源包含 INT tip，merger 无需再合并。
- `git merge --ff-only` 把 INT 正常快进到 `00fd256b5`，tree `a0f637825540aa485d6badcb904d6cd46e45c81a`。之后只追加记账提交。

## 检查：按哈希复用完整 `pnpm check`

合并提交 `00fd256b5` 的正常完整 hook（经 heavy.sh）记录在 `EVIDENCE/97/merge-commit-1.json`：exit 0，`stagedTree` 等于提交 tree，二者均为 `a0f637825540aa485d6badcb904d6cd46e45c81a`。日志 `merge-commit-1.log` 的 sha256 为 `de27ac48f6981629bfca833e936e9cea411dc08984b185799b60cba392915c43`，回读一致。日志中 Rust **1235 passed／0 failed／26 既有 ignored**，desktop **514**、Gateway **48**、fixtures **145** 全部通过，协议、格式、文档、类型与 Clippy 通过。末行为 `"checks":"pnpm check","exitCode":0`。

INT 快进后的 tree 与该 hook 验证的 tree 逐字节相同（同一 tree 哈希），依赖锁文件也在同一 tree 内。依据协调者授权、testing.md「`pnpm check`，复用仍适用的既有结果」以及 HANDOFF「相同源码、输入、依赖和环境下已通过的确定性检查继续复用」，本次不在 INT 重跑，直接复用该结果。合并提交里也有 9 个 `git_panel::tests::branches::*` 用例，全部 ok。

## 证据核验（只读）

- RED：8 份 receipt 均为 `TEST_FAILED`，测试实际执行并命中失败，不是编译失败或超时；对应的 GREEN 都是 `PASS`。3 份 `*-compile-error-1` 原样保留，不计为证据。
- 变异：`tool-batch-*.json` 中 Rust 11 个 KILLED；TS 两轮各批次合计 30 个 KILLED、1 个 INVALID、7 个未比较的存活。实现者交付把它归纳为：当前站点 TS 29 K（INVALID 已按预期用例诊断重新比较）、3 个等价存活（`??` 改 `||`）、第一轮 4 个存活在第二轮已杀死。本次只核对到批次汇总，没有逐站点重新审计；等 97 关票时再按当前站点逐条绑定。
- CRAP：`crapper-final.txt` 中变更函数全部 <10，最高 9.0（`GitPanel::dispatch`）。dryer：`dryer-full.txt` 显示没有涉及本票变更函数的 ≥0.8 候选。
- 逐条验收与证据的对应见实现交付 [README](README.md)。

## 场景

- 7：自动通过（创建分支后工作区与 index 原样；切换被拒时列出阻塞文件、工作区与 index 不变，只给「取消」「先去提交」）。
- 8：切换部分通过（Agent 持有写入归属或停止未决时切换不可用并说明；切换期间持有归属）；「中止」部分仍待 99，整场景未完成。
- 9：自动通过，由 91 的恢复预检／暂缓与 97 的切换后重载、脏缓冲冲突、审阅刷新、批次与检查点保持组合而成。
- 场景定义与 p2.md「结果」表未改。

## 原件保全与回收

来源树的 ignored 原件已复制到 `/Users/nineofour/Durio-artifacts/p2-git-86/97/merger/ignored-originals/`：`.metrics/`、`apps/desktop/src-tauri/gen/`、206 份 profraw，共 218 份文件，约 4.4 MiB，没有符号链接。逐文件 sha256 写入 `merger/ignored-originals.sha256`，与源文件逐项比对 0 处不一致。`target/`、`node_modules/` 和 `sidecars/` 属于构建缓存或依赖，不作原件保留；LCOV 已在 `EVIDENCE/97/rust.lcov`、`ts.lcov`。

来源树 tracked／untracked 都为空，已包含在 INT 中，lsof 和进程检查也没有发现占用。随后用正常的 `git worktree remove` 删除，没有使用 force；分支保留在 `00fd256b5`。可用空间从 `99707400192` bytes 增至 `106810241024` bytes。

## 边界

本次没有新增产品裁定。没有运行原生 UI、真实模型／Provider、默认应用数据或真实凭证／Keychain／TCC；没有推送、合并 main、写 GitHub 或开 PR。父票 86 只追加 Comments。实现交付列出的其余限制原样保留：读取阻塞文件失败时 `switchBlockers` 为空；面板自身未确认收束时不单独保留归属。

## 2026-11-18 关票审计（fresh merger）

### 结论

97 **技术关闭**（State closed，Resolution `completed（技术关闭，待用户接受）`）。八条验收逐条都有保存的自动证据，RED／GREEN、CRAP、变异均已核对；集成后在 INT 跑的完整检查通过。

### 集成与检查

- 起始 INT `0c3accb688570636978a00422878446ccfc9e2f9`，干净。来源 `ticket/97-branch-create-and-switch`／`ed84a45859dc7d97cf04d93b3ee9647ea0605985`，它的父提交就是 INT tip，INT 期间没有前进，因此不需要先合并。`git merge --ff-only` 正常快进，tree `d91a70634f8dd6958bc44b85c5c298ce315e1a8c`。
- 来源提交的完整 hook 日志 `EVIDENCE/97/detached-commit.log`（sha256 `f3f931da…c44e`）末行 `pnpm check` exit 0，但没有记录 stagedTree，无法用哈希证明它检查的就是这个 tree，所以不复用。改为在 INT 经 heavy.sh 跑完整 `pnpm check`（前后磁盘可用约 92 GiB，工作区前后均干净）：exit 0，Rust **1244 passed／0 failed／26 既有 ignored**，desktop **518**、Gateway **48**、fixtures **145** 全部通过，新用例 `committing_on_a_detached_head_stays_detached_at_the_new_commit ... ok`。日志 `EVIDENCE/97/merger/close/int-pnpm-check.log`（sha256 `975c80b17e338790223c8bd626dd0e942bb61b99d5b3ceb09c7b80959e0ae32f`），HEAD／tree／退出码记在同目录 `int-check.meta`。

### 验收逐条

前七条沿用上一段的核对（[README](README.md) 逐项绑定，receipt 回读状态未变）。第八条分两半：

- 「从这里创建分支」：`green-create`（游离 HEAD 用例）、`green-branch-view` PASS；`green-detached-view` PASS，它的 3 项输入与 INT HEAD 相同。
- 游离 HEAD 下面板提交：`green-detached-commit` PASS（phase green，期望用例 passed，`inputsAfter` 等于 `inputs`），227 项输入与 INT HEAD 逐字节相同。用例经真实 GitPanel 提交，断言新提交的父是原 HEAD、内容来自 index、`symbolic-ref` 失败（仍游离）、`refs/heads` 不变，记录、BranchPicker、状态读取都指向新 SHA。首跑 `green-detached-commit-first-run` 计划写的是 phase red，结果 PASS，已如实改名保留，不算 RED。这一半没有 RED：行为由 96 原生提供，本票没有改产品代码。这与上一段「保存 RED／GREEN」的要求有出入，按实现者裁定 A3 和 96 A5 的先例接受（拿不出诚实 RED 时，不造一个假 RED）。

RED：8 份 TEST_FAILED，均命中预期，有对应 GREEN PASS；3 份 compile-error 保留，不算证据。CRAP：`crapper-final.txt` 中变更函数都 <10，最高 9.0；本次只加了测试，没有变更函数。

### TS 变异逐站点审计

脚本与完整输出：`EVIDENCE/97/merger/close/audit_ts.py`、`audit_ts.txt`（sha256 `caf9c5c2…da8a`）。逐个 run 核对 candidate 与 original 的 diff、receipt verdict、compare 结论；compare 引用的 baseline／mutant receipt 哈希与文件现字节一致（32/32）；baseline 的 candidate 等于 original，并与 mutant 的 original 相同。另外核对了 original 与产品提交 `d39a7302f` 及 INT HEAD 的源码是否相同。

| 文件（基线） | 站点 | 结论 |
| --- | --- | --- |
| gitBranchView.ts（`47199`…`48337`，original 等于提交字节） | 第 7、8、10×2、12×2、13、22、29×3、35、36、48×2、57、63 行 | 17 K |
| 同上 | 15 行 `unavailable ?? ''` 改 `\|\|`；46 行 `state.blocked ?? []` 改 `\|\|` | 等价存活：`unavailable: string \| null`，`''` 两种写法结果相同；`blocked: string[] \| undefined`，数组恒为真值 |
| gitPanelView.ts 第一轮（基线 `49707`，original 等于提交字节） | 151 行 `!action` 改 `action`（`49878`） | 自动比较 INVALID（选到的诊断来自其他失败用例），原件保留；`comparison-switch.json` 改用 97 用例 `switching passes the unsaved gate first…` 的诊断重新比较，结果 KILLED，计 1 K |
| 同上 | 153、192 行 | 2 K |
| 同上 | 189、194、197 行的 `?.` 去掉可选链 | 第一轮存活（`50000`、`50117`、`50175`），原件保留 |
| gitPanelView.ts 第二轮（基线 `52268`，同一源码字节） | 189、194、197 行同样的变异 | 3 K（补了用例 `an operation whose result was not recorded…`），第一轮的 3 个存活由此杀死 |
| editorView.ts 第一轮（基线 `50241`，original 与提交字节只差 1376／1385 两行） | 951 行 ×3 | 3 K，所在函数 `sendGateView` 字节没有变，仍适用于当前站点 |
| 同上 | 953 行 `purpose ?? 'task'` 改 `\|\|` | 等价存活：`GatePurpose = 'switch'`，取值只有非空串或 undefined |
| 同上 | 旧 1384 行 ×3 | 2 K 和 1 个存活（`sendGate?.purpose` 去掉可选链）；这一行已被改写，作历史记录，不计入当前站点 |
| editorView.ts 第二轮（基线 `52675`，original 等于提交字节） | 1376、1385×2 | 3 K，第一轮的存活已改到 1376 行，在这里被杀死 |

当前站点合计 **29 K**（17＋6＋6），每个 K 都有 receipt 和 KILLED compare；**3 个等价存活**；第一轮 **4 个存活**都在第二轮针对新代码或新增用例被杀死；INVALID 原件保留，没有改写。与实现交付的数字一致。Rust 两批 11 个候选各有 receipt 和 KILLED compare。

### 原件保全与回收

来源树的 ignored 内容只有 `apps/desktop/src-tauri/gen/`（4 份 schema）需要保留，加上 `target/`、`node_modules/`、`apps/desktop/sidecars/` 这些构建缓存和依赖。前者已复制到 `EVIDENCE/97/merger/close/ignored-originals/`，sha256 清单 `ignored-originals.sha256`，回验 4/4 OK。回收结果见下一行。

来源树 tracked 与 untracked 都为空，HEAD `ed84a4585` 已包含在 INT 中，没有锁定，lsof 和进程检查也没发现占用。用正常的 `git worktree remove` 删除，没有加 force；分支 `ticket/97-branch-create-and-switch` 保留在 `ed84a4585`。可用空间从 `98432155648` bytes 增至 `104018235392` bytes。

### 边界

本次没有新增产品裁定。没有运行原生 UI、真实模型／Provider、默认应用数据或真实凭证／Keychain／TCC；没有推送、合并 main、写 GitHub 或开 PR。父票 86 只追加了 Comments。
