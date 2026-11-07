# 51 → 73 静态整合与交叉核对

原 73 基线 `9a7e15f98c96efae1587924073c0e9f8237fe60c`，正常 fast-forward 到 root 指定的 `a8b290b397b18782eeb06a55cb54f95dcaab6395`（51 产品 `0ac2dbd6`）。未临时提交、stash、reset、rebase、绕 hook 或写集成树。

恢复前的 17 tracked／481 untracked 文件原字节、模式、SHA、Git diff/index/status 保存于 `/private/tmp/durio-p1-73-pre51-20261107-1`，manifest SHA `71a552c7208936c290572ce687cbf6d7ed0cd59d7a2550c63e313db32f28dffd`。逐项验证副本后只恢复该 tracked 清单，再 FF、`git apply --3way`。`editorView.ts` 与 `bufferView.test.ts` 的三方 blob、冲突原件和初次显式合并都保留在备份内。原 untracked 字节在 FF／三路应用后逐项相等；旧 native/source-red/RED 原件未改写。合并完成后只精确 unstage 本任务清单，没有提交。

沿用 51 的 `Tab.workspaceId`、选择 epoch、`currentTab`（owner/generation/file）、SaveAs 较早快照成功提示与原缓冲保留，以及 read/recover/gate/rename 的身份核对。73 的队列在受理时捕获 Tab、owner、generation、file 与 snapshot；执行和完成不再按 path 借用另一个 buffer。旧 put 后必须可靠 drop，失败不预清 drafted。失败任务按原恢复 namespace 保留，最后退出屏障等待全部在途任务，并由原操作真实重试成功解除旧失败。

`checks/integration51-queue-red` 复现旧路径删除漏掉、排队 put 借用新 buffer 的 base；green 同名两项 PASS，循环同时覆盖原 owner 与新 owner。原 51 late-ack 用例改用 SaveAs 的真实同步 move／异步 drop 窗口：73 的普通 discard 已必须等待 put，所以不能再用“await discard 后才放行 put”的旧等待顺序。

`checks/integration51-final-barrier-red` 中 old close／新 owner、另存后旧任务提前返回、已完成旧删除失败被漏掉三项为有效 RED。该次 rename 子项误传数组给单个 Move API，未走真实 rename，不算该项有效 RED；修正为实际单个 Move 后，`integration51-rename-red-2` 以新路径 put 在旧 put 未完成时已交出（2 != 1）有效失败。四项 `integration51-final-barrier-green` PASS。

`editor-regression-8` 保留 RUNNER_ERROR（整体 123 PASS／1 FAIL）：旧 rename 替换用例未报告 carry 后新模型的 loaded revision，73 的当前版本检查因此正确保留了旧 buffer。夹具补齐真实新模型代／revision 后 `editor-regression-9` 124/124 PASS。`integration51-quit-owner-control` 单名 PASS：inactive save 继续消费实际 `ReadOnly::OutsideWorkspace`、保留 buffer；取消后最新草稿仍属 w1，显式 discard 也只删除 w1，没有自动切换 Workspace 或重试跨项目写盘。

`frontend-coverage-quit-1` 当前全前端 380/380 PASS；`frontend-typecheck-quit-2` PASS。Host `Editor::save`／Buffers 协议与权限边界未改，51 已整合的真实 CoreStore 重开／OutsideWorkspace 证据按其未变 Host 范围复用；本段没有新 Rust 或原生交互结论。CRAP/变异及整票 Host/native 验收继续由 73 后续完成。
