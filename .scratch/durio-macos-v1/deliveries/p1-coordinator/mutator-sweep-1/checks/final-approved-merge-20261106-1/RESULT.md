# 57 approved 六点归档：本地整合核对

来源 `codex/p1-mutator-sweep` / `721ae547d43d4a3b73355fa5969adfce592d52a5`，整合起点 `codex/p1-remaining` / `21cfa6240a349b14922cd568acb951fc4b99e935`。临时 merger 分支为 `codex/merger57-approved-archive`；原 source 分支及工作树保持不变。正常 merge 无冲突，不改变产品代码。

## 归档与测量核对

- 来源未整合范围实际为 297 份纯新增 `.scratch/` 文件：`6fd9ed27` 的 79 份静态准备、`9adbb068` 的 85 份当前产品绑定及 `721ae547` 的 133 份 approved 执行归档；三层材料全部纳入，旧准备不覆盖。
- `source-added-files.json` 逐文件绑定 mode、Git blob、字节数和 SHA256；`source-sweep-tree.json` 绑定来源全部 3453 份 sweep 归档。`int-before-tree.json` 绑定原 integration 全部 20005 个跟踪条目；除本轮授权的主题 README／SYNC 更新外，全部原条目的 mode／blob 保留。包括既有 51 新 RED、72 原始材料及 73／74 准备，不将已披露的历史完整性缺口改写为通过。
- `measurement-audit.json` 重算 8 份 receipt、24 份原始 plan／stdout／stderr 与 6 份 compare 的 SHA256，核对同一 exact FQN、固定 argv／scope／ENV／runtime 输入、稳定前后输入、无 timeout／signal、baseline 先于六 mutant 和最终恢复；同目标默认捕获中的自然 panic 命中各自指定诊断，未仅凭 K 标签接受结果。baseline／恢复 PASS，a01／a02／a04／a05／a06／a07 六点均有效 KILLED。
- 每个实际源码变化由原始 byte range、原 token／replacement 和 mutant SHA 重建确认，原始 applied diff／finally 恢复 SHA／sequence／window-release 都保留。原始 receipt Git 身份始终为 `9adbb0683a75d0e1f56839d524fa17276a924cd8`，没有改写旧 receipt。
- 306 份产品源从 `9a569dbe`／`93e596a9` 复制，与最终 `9a7e15f9` 及本次 integration 起点逐份一致；再应用归档 fixture `f12cc56cc22f0e933058c40492b3359419ba6219a871d42140f2b359e44835dd`。这不表示 source sweep 的旧产品工作区已经成为当前产品。fixture 前后原字节、完整 source manifest 与 runtime manifest 的绑定单独核对，未访问 target 或重新核验正在使用的 runtime 文件。

正常消费 `Fx.shutdown` 后，baseline／a01／a06／恢复四次实际派发均保留 `Collected { forced: false }`、正 leader PID 及已登记、归属本 fixture 的 supervisor 正 PID 不 live 只读观察；原始 Run／Tool 关联在同目标捕获中。四个无派发点保留独立 no-dispatch 快照；业务持久状态与真实资源分别解释，不因 Running 记录就自动 INVALID。八份原件均为 `registered_before=[] registered_after=[]`，没有登记 fake live；无额外 cleanup，wrapper `signals_sent=0`。未据此声称生产 OwnedChild 的正常停止／drop 信号不存在。

最终恢复于 `2026-11-06T15:10:23.095Z` 完成；原 `15:10:59.104588Z` window-release 已将 Rust 释放给 73。本次只读取这份归属回执，没有再次取得或使用 Rust 窗口。释放后的首次归档写入 ENOSPC 失败原件独立保留，运行结果与原始产物不改写，也不重跑。

## 当前范围

剩余 33 Fx（57 五点、56 两点、61 二十四点、55 两点）及 55 home1 未执行，后续需新窗口。更早 ordinary4／context3／memory10／59／64、4 compile INVALID 与 m11 LEGACY_INVALID 均保留原范围。此次没有 Rust／full／native 或真实模型调用，也不覆盖真实 M36 恢复／用户解除。

主题 README 的负责人计数更新为 33 Fx＋home1，并将 51 子票表行同步为既有 reopened／fresh fix51_workspace_owner，链接原始 RED，保留原接受／关闭历史。51／73／74 未由本 merger 关闭。未推送、未合主线、未写 GitHub，未访问真实默认 data／cache、Keychain、签名或 TCC。

## 检查入口与原件

`audit_archive.py` 仅执行 Git／归档只读核对；before 阶段与 staged／committed 保留核对结果分别归档。正常文档格式化、`pnpm docs:check` 与未 bypass 的 docs hook 原件保留在本目录。原始 merge stdout／stderr、完整清单及最终保留回执共同限定本次结论；没有把文档检查扩展成产品验收。
