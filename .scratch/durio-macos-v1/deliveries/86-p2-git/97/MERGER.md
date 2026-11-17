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
