# 51／73 缓冲与退出草稿修复整合（2026-11-07）

[独立评审 Spec 6](../../deliveries/p1-coordinator/review-7dfd-20261107/spec.md) 的代码与证据已进入 `codex/p1-remaining`。[51](../../issues/51-buffer-and-external-changes.md) 和 [73](../../issues/73-window-and-quit.md) 保持 open，待 q2 隔离原生补验及受影响独立复审。

- 真实 Pi file-write 与 Restore 核对尚未落为草稿的脏缓冲。实际写入在归属、首次基线和授权准备后再次核对相同模型与修订。新编辑须重新获得用户选择。实际保存后只重捕尚未封存的首次基线，已有批次保留。SQLite 先提交首次封存和交出意图，再向 Supervisor 入队。晚暂停、停止及 COMMIT 失败均有实际入口回归。
- Quit Review 的“不保存”在仍可取消时保留已持久草稿。M38 `quit_completion` 将最终提交证明与按持久修订删除草稿放入同一事务。重开时用准确 token 核对正常退出。显式“仍然退出”沿用 73-A，未成功删除的草稿可恢复。协议版本仍为 11。[修复结果与日志](../../deliveries/51-buffer-and-external-changes/review-7dfd-20261107/RESULT.md)

## 固定来源和字节核对

- 集成父提交 `2216ed4d2fea3c5681a7ead480e4d647a6c40def`，tree `e852eec4e077715a5b97a902a7fe581a8f4e567c`。共同基点 `5206e138e32ebe7374cbe41f6d8dd7e7a9b103ec`。此后集成侧的 27 个变化路径均为协调档案及票据。
- 修复父提交 `6c3bd019522f6b64e64889137ddebb6c0aa8d4ce`，tree `c143719a9364cd2d1d34d30a270bc286b7c164e1`，分支 `codex/p1-review-fix51-buffers`。保留首产品 `12face33b36b69d2ce7449d6bd435d62522ba4f2`、首归档 `a6ade961e1d3cef0eaae6804ae6efd0e25c5750b`、最终产品和原始证据的完整历史。
- 从修复父提交创建私有 sparse worktree `codex/p1-merge-51-review-buffers`，正常合入固定 INT，再快进集成分支。37 个产品路径进入 INT，候选全部 373 个非 `.scratch/` 路径的 Git blob、执行位和实体文件字节与实测产品 `51298c75e1afb4eb438a7e4a5754d8d4554f68b9`（tree `2c09455553cb1815cc11898178d300034728fb77`）一致。861 份修复证据逐份比对并恢复来源权限。两侧共同基点之后的其余档案均按原 Git 对象保留。父规格 47、验收票 76、阶段验收文档及总览中的 18 行验收映射按原字节核对。[候选静态核对](candidate-audit.json)

## 检查与适用范围

- 复用固定产品的普通 `pnpm check`。最终 hook-3 退出 0，桌面前端 404、Gateway 48、工具夹具 130、Rust 1026 通过／0 失败／25 ignored。原件核对实际 20 个测试目标和 Supervisor 未含 q1 账户字串。首次 Clippy 失败、hook-2 串用 q1 平台库，以及同样受影响的旧覆盖和变异原样保留，适用性以重新绑定的运行记录为准。[正确平台 hook 绑定](../../deliveries/51-buffer-and-external-changes/review-7dfd-20261107/late-write-boundary-1/normal-hook-3/binding.json) · [首次失败和平台重绑](../../deliveries/51-buffer-and-external-changes/review-7dfd-20261107/late-write-boundary-1/README.md)
- 复用正确平台的受影响 LLVM 59 passed／1 既有 ignored。41 个运行时变化函数最高 CRAP 8.011，独立实测协议生成器 3.0。准确模型修订的窄变异为 KILLED，原字节恢复。最终原件、首业务 RED、首编译失败及后续 11 项 GREEN 的记录均保留，历史链接环境按上述限制使用。[重新绑定的覆盖与变异](../../deliveries/51-buffer-and-external-changes/review-7dfd-20261107/late-write-boundary-1/rebound/) · [质量与历史范围](../../deliveries/51-buffer-and-external-changes/review-7dfd-20261107/QUALITY.md)
- 本轮只新增静态一致性核对、维护文档格式化、`pnpm docs:check` 和普通文档提交 hook。交付与协调归档由文档检查排除，归档 Markdown 格式检查为 SKIP。候选的私有 Node 与 Prettier 通过 APFS clonefile 物化。首次 pnpm 脚本还从既有锁定缓存自动补齐候选工作区本地依赖，日志记录 0 下载。[文档检查](docs-check.json)
- q2 绑定固定产品，guard 4/4、launcher 3/3，类型及 Vite 检查已有原件。首次打包前实测剩余 4,100,235,264 B，低于 4 GiB，守卫拒绝，App 未生成或启动，marker 仍 disabled。后续在独占原生窗口内从固定 q2 接续打包和补验。旧 q1 未启动，历史 73 原生观察沿用其原始范围。[打包拒绝与释放](../../deliveries/51-buffer-and-external-changes/review-7dfd-20261107/native-q2/release-before-bundle.json) · [打包前独立核对](../../deliveries/p1-coordinator/review-7dfd-20261107/root-51-q2-prebundle-audit.json)

47／76 的接受与关闭由用户决定。同步记录继续 pending。来源和原始证据留在原位。
