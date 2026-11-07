# 51／73 缓冲与退出草稿修复整合（2026-11-07）

[独立评审 Spec 6](../../deliveries/p1-coordinator/review-7dfd-20261107/spec.md) 的代码与证据已进入 `codex/p1-remaining`。[51](../../issues/51-buffer-and-external-changes.md) 和 [73](../../issues/73-window-and-quit.md) 保持 open，q2 隔离原生档案已在后续合流，待受影响独立复审。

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
- q2 绑定固定产品，guard 4/4、launcher 3/3，类型及 Vite 检查已有原件。首次打包前实测剩余 4,100,235,264 B，低于 4 GiB，守卫拒绝，App 未生成或启动，marker 仍 disabled。当时计划在独占原生窗口内从固定 q2 接续打包和补验；实际结果见下节。旧 q1 未启动，历史 73 原生观察沿用其原始范围。[打包拒绝与释放](../../deliveries/51-buffer-and-external-changes/review-7dfd-20261107/native-q2/release-before-bundle.json) · [打包前独立核对](../../deliveries/p1-coordinator/review-7dfd-20261107/root-51-q2-prebundle-audit.json)

47／76 的接受与关闭由用户决定。同步记录继续 pending。来源和原始证据留在原位。

## q2 原生档案合流（2026-11-07）

在固定 INT `1c36db9744d64046cbc5f288067a0023b6c3d668` 上创建私有 sparse worktree `codex/p1-merge-51-native-q2`，普通合并来源 `ebe207944ab075fb8be3731b085fbb9e61225325`（tree `f6a295c9276bdfa192fca90475749cf6aecb3b77`），保留两层来源历史：原生 `ce91fb9d` 和其后的精确维护。合并 `291ec8cf55d6f26df4fac667d651ecffe51a7086`（tree `dde38bd10b0b20d4f9a0ed8b19be0a009cede324`）只引入 140 个档案路径。374 个非 `.scratch/` 路径的 Git blob、执行位和实体字节保持为当前 INT 产品 `3febaaad`；父 47／76 与既有 18 行验收映射逐字节不变。[档案核对](native-q2-archive-audit.json)绑定 23 份 `0600` 文件、1 个 `0700` 目录、17 份核心原件与 80 项释放记录中的原件哈希。

- 原生实测仍绑定 `51298c75`。q2 使用 `NoCredentials` 和固定短标识符、隔离数据／缓存／账户根。四轮 App 的实际 wait 为 `-9/0/0/0`，两轮合成服务均 `0`；退出后 marker 禁用，空环境 launcher 拒绝 `64`。见[包绑定](../../deliveries/p1-coordinator/review-7dfd-20261107/root-51-q2-built-audit.json)、[原生读回核对](../../deliveries/p1-coordinator/review-7dfd-20261107/root-51-q2-native-audit.json)与[实际释放](../../deliveries/51-buffer-and-external-changes/review-7dfd-20261107/native-q2/release-after-gui.json)。
- [退出与真实 Pi 写入观察](../../deliveries/51-buffer-and-external-changes/review-7dfd-20261107/native-q2/OBSERVED.md)记录“不保存”可取消时保留原草稿、强退后恢复、最终退出删除与后续正常重开；也记录待选择的写入门控先于首个草稿修订 202 ms，两个 `writeFirst` 后实际交出、落盘且保留用户缓冲。过强的整行比较失败、首次缺 AKI 导致 App 启动前的 TLS 拒绝、观察器 90 秒超时退出 `1` 均原样保留；最终写入取自后段独立读回。约 32 秒的原生强退间隔未覆盖 400 ms 窗口，未记录实时模型 token。Git 中保留[截图索引](../../deliveries/51-buffer-and-external-changes/review-7dfd-20261107/native-q2/screenshot-index.json)和 [AX 原始行摘录](../../deliveries/51-buffer-and-external-changes/review-7dfd-20261107/native-q2/AX-TRANSCRIPT.txt)，八张 JPEG 本体留在实际 CUA 记录；本次档案 merger 未重新查看原图。
- [源维护释放](../../deliveries/51-buffer-and-external-changes/review-7dfd-20261107/native-q2/reclaim-q2-and-owner-link-objects-2/release.json)记录首个字符串类型错误在 unlink 前，后续只回收 32 个确认已链接的临时对象。更早阶段的 [APFS 父目录 nlink 断言失败](../../deliveries/51-buffer-and-external-changes/review-7dfd-20261107/late-write-boundary-1/reclaim-hook-3.stderr.txt)与[只读重算](../../deliveries/51-buffer-and-external-changes/review-7dfd-20261107/late-write-boundary-1/reclaim-hook-3/after-recheck.json)继续保留。维护记录的可用空间仅对应各自记录时刻。档案合流未执行任何对象清理。
- 归档普通 hook 如实返回 SKIP；原始 Tauri stderr 的尾部空行保持来源字节，其余暂存差异检查通过。使用固定 Node 和锁定 Prettier 的项目文档入口检查四份维护 Markdown，归档报告按配置排除。本轮未重跑 Rust、全量产品检查或原生操作。

51／73 保持 open，待受影响独立复审。q2 只补缓冲／退出边界；当前整棵 INT、Tier A、P1 验收及真实 Provider、Keychain、签名、TCC、默认数据均没有新的验收结论。
