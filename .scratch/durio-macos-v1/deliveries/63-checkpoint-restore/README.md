# 票 63 交付：按检查点拒绝与恢复改动

票据：[issues/63-checkpoint-restore.md](../../issues/63-checkpoint-restore.md)。分支 `codex/p1-63-checkpoint-restore`，基线 `c93ac4d3`（集成分支 `codex/p1-remaining`，50–59、62 已关闭、60 已整合），worktree `/Users/nineofour/.codex/worktrees/durio-p1-t63/Durio-desktop`。只用隔离 HOME、合成项目目录、临时数据区；未调用真实模型，未读写 Keychain／凭证，未调整 TCC、证书或签名；未推送、未写 GitHub。

## 实现概要

| 部分 | 位置 | 说明 |
| --- | --- | --- |
| 恢复入口 | `restore.rs`（`Restore::restore`） | 拒绝＝恢复请求。逐文件（一项）或整批（全部改动），只恢复选定改动，不做目录快照回滚 |
| 写入者已收束 | `Restore::admitted`／`settled_batch` | 批次须有结果（写入者有了结局）；Workspace 中有 `tool_call.collection` 为 Pending 的命令时拒绝 `StopPending`（票 59 交接）；写入归属经与 Run 共用的 `WriteCoordinator`（`RunManager::writes()`）**此刻**取得，取不到即 `WriterActive`，不排队等待 |
| 预检 | `preflight`／`check`／`placement`／`material` | 每项：此刻磁盘须仍是批次结果版本（`current ≠ result` 即后续改动，票 62 交接）；重命名原路径须空着；上级目录在（或本次重建）且可写；基线内容按内容标识核对（缺失／不符为 `MaterialMissing`）；结果未确认为 `Unconfirmed`；新建目录里有本次之外的内容为 `DirectoryNotEmpty`。默认任一冲突整批暂缓（`HoldBatch`），用户明确选择 `CleanOnly` 才只恢复无冲突项 |
| 未保存缓冲门控 | `Restore::gated` | 写入前以全部目标（真实路径）调用 `Buffers::before_overwrite(workspace, None, targets)`（票 51 交接）；有选择后重新预检，「保存并继续」保存出的新内容成为冲突而不被覆盖；`Err` 不写 |
| 写入 | `write`／`put`／`stage`／`remove`／`settle_outcome` | 每项写入前再按此刻磁盘核对；文件经同目录临时文件写入内容、修改时间与权限位后改名替换，链接按目标原文（不跟随），目录只删空目录；写后读回判断结局：已恢复／未动（失败且磁盘未变）／冲突／未知。顺序：由浅到深写回、由深到浅删除 |
| 记录 | `store/restore.rs`、迁移 `-- 票 63：` | 两段式：一个事务记下恢复与各项（目标版本、恢复前此刻对象；依据检查点＝批次结果），逐项记结局，最后记结束；中断时无结局项读作未知、整体 `Interrupted`。整体状态按各项得出，部分恢复是 `Partial` 不是 `Restored`。不删改 `change_batch`、检查点、`change_acceptance` |
| 审阅联动 | `review.rs`（`sources`／`latest_writer`／`review_state`） | 恢复写入的内容标「已恢复」（票 62 交接：不再显示为「归属不确定」）；最近一次恢复写入该路径之前的接受只是历史，内容相同也不作用于现在（不继承旧通过） |
| Provider 上下文 | `restore::provider_notice`、`run_manager.rs` `accept_new` 一处 | 同一 Task 下一个 Turn 交给 Provider 的消息先说明上一 Turn 之后哪些路径被恢复、之前的认识已过时；记录的用户输入不变 |
| 界面 | `restoreView.ts`（纯函数）、`ReviewPanel.tsx` | 「拒绝此文件（恢复）」「整批拒绝（恢复）」；逐项真实结局；整批暂缓时「只恢复无冲突项」与冲突项「打开 Diff 手动合并」（durio 不写入冲突项）；批次卡片保留每次恢复的历史 |
| Tauri 命令 | `main.rs` | `restore_changes(request)` |

## 证据索引

| 路径 | 内容 |
| --- | --- |
| `plans/host-red.json` → `checks/host-red` | 宿主 RED：11 项失败（`Restore::restore` 骨架返回 `InvalidRequest`、`provider_notice` 返回 None；协议、迁移与存储记录函数已写）；`an_interrupted_restore_reads_back_as_interrupted_with_unknown_items`（存储读回，存储层与骨架一起写成）与票 53 升级用例通过 |
| `checks/host-green` | 13 项通过 |
| `plans/ts-red.json` → `checks/ts-red`、`checks/ts-green` | 界面 RED（8 项，`restoreView.ts` 骨架）→ GREEN |
| `checks/rust-full-1-upgrade-fixtures-fail.txt` | 首次全量：票 58、票 60 的升级夹具未撤掉本票两张表而失败，补上后通过 |
| `checks/crapper-rust-1.txt`～`-3.txt` | Rust：首轮 `carry_out`／`restore` 15、`restores` 14、`sources` 14、`settle_outcome` 13.5、`restore_items` 12、`restored_writes` 11；第二轮仍有 `restore` 14 等；第三轮本票与改动函数全部 < 10（最高 `placement` 9.5） |
| `checks/c8-ts-*.txt`、`checks/crapper-ts-1.txt`、`-2.txt` | 全部前端测试 c8（组件纳入）：首轮 `RestoreNoticeView` 12，去分支后本票最高 `conflictText` 8 |
| `checks/dryer-1.txt`、`-2.txt` | 阈值 0.8：消除本票 `batch_workspace`／`unsettled_run` 重复（`one_text`）；剩余 `main.rs:224/249`、`reviewView.ts:57/150` 为既有代码 |
| `checks/mutator-ts-1.txt` | `restoreView.ts` 15/15 KILLED（隔离副本 `scratchpad/wt63t`） |
| `checks/mutator-rust-1.txt`、`-2.txt` | `restore.rs`、`store/restore.rs`、`review.rs`（隔离副本 `scratchpad/wt63m`，去掉 `.git`）：第一次 81/89，本票 3 个可杀存活由 `9b826429` 补用例；第二次 87/89，剩余 `review.rs:474`（毫秒边界等价）与 `review.rs:184`（票 62 既有） |
| `checks/pre-commit-tests-attempt1-docs-unformatted.txt`、`-attempt2.txt` | 用例提交 `9b826429` 的 hook：第一次 `docs:check` 拒绝工作区中未格式化的本票票据，格式化后 PASS（输入为暂存树＝工作区产品文件） |
| `checks/pre-commit-product-attempt1.txt`、`-attempt2.txt`、`rerun-gateway-dies-mid-command.txt` | 产品提交 hook：第一次在 mutator 并行负载下既有用例 `run_manager::tests::when_the_gateway_dies_mid_command_the_command_and_supervisor_are_collected` 失败（命令结局读作 Unknown），单独连跑 3 次通过；第二次 `pnpm check` PASS（输入为暂存树＝工作区产品文件） |
| `screenshots/`、`native/` | 原生走查，见下 |

## 原生 WebView 走查（真实 Tauri 应用）

构建：`deliveries/50-edit-and-save/scripts/desktop-check.sh build`（`custom-protocol` debug，工作区＝之后的产品提交 `fa5887a9` 内容加 ignored 种子用例；`durio-desktop` SHA-256 `1e14b17045f5c54e4952c7c515d92c5ac5b50c5de18c9d84828e4ea6e78b9425`，`durio-supervisor` `e9a90600fb2bfe4deb234d4d39bde3103fa6160e7e14b230bb15a52ba30fcba4`）。隔离 HOME `scratchpad/t63/iso`；`desktop-check.sh seed` 经产品打开流程预置 Workspace `scratchpad/t63/ws63`；再以 ignored 用例 `restore::tests::seed_a_settled_batch_for_a_desktop_check` 按宿主顺序（受理 Run、登记批次、捕获基线、改动、收束、记结果）留下一个已收束批次。**批次不是经真实 shell Run 产生的**（该路径由票 62 原生走查证明），所以 Run 面板显示该合成 Run「已接受 · 等待 Pi 开始」；恢复、门控与审阅都是真实宿主与 WebView。没有配置模型服务。cmux-cua 像素点击＋前台键入；GUI 锁取得后操作、结束释放。

| 截图 | 观察 |
| --- | --- |
| `63-00` | Change Batch #1「4 项改动」：`edit.txt` 修改、`gone.txt` 删除、`made.txt` 新建、`new.txt` 重命名（自 old.txt），每行与批次都有拒绝按钮 |
| `63-01` | 宿主外改写 `made.txt` 后点「整批拒绝（恢复）」：红色「有冲突，整批暂缓：没有写入任何文件」，逐项「未动：同批有冲突，整批暂缓」与 `made.txt`「冲突：批次结果之后又有改动（现在：文件 · 61d9e8014937 · 38 字节）」，「只恢复无冲突项」「打开 Diff 手动合并：made.txt」；卡片历史「整批暂缓（有冲突，未写入）· 0 / 4」；`made.txt` 标「归属不确定」。磁盘三个文件哈希不变 |
| `63-02` | 在编辑器打开 `edit.txt` 并键入未保存内容（核心库出现 `buffer_draft`） |
| `63-03` | 点「只恢复无冲突项」：**宿主写入门控对话框**「durio 要写入你正在编辑的文件，你的修改尚未保存：edit.txt」，三选「让 durio 先写…」「放弃我的修改并继续」「保存并继续」。此刻 `buffer_decision` 有一行 `hostWrite`、选择为空，磁盘未变（票 51 第 3 项在真实写入者上的落地） |
| `63-04` | 选「放弃我的修改并继续」：红色「部分恢复（3 / 4 项已恢复），不是整批恢复」，`edit.txt`／`gone.txt`／`new.txt` 已恢复、`made.txt` 冲突；三项标「已恢复」「待审阅」，`new.txt` 磁盘现在「不存在」；历史两行 |
| `63-05` | 「打开 Diff 手动合并：made.txt」：批次基线（不存在）→ 磁盘现在的 Inline Diff，durio 未写入它 |
| `63-06` | 编辑器 `edit.txt` 磁盘版本 6ca9d5ed · 21 B（基线内容），未保存的键入已按选择放弃 |
| `native/core-db-readback.txt` | ⌘Q 后只读回读：两次 `checkpoint_restore`（`holdBatch`、`cleanOnly`，依据检查点＝批次结果）；`restore_item` 各项目标、恢复前对象与结局（第一次 3 未动＋1 冲突；第二次 3 恢复＋1 冲突）；`buffer_decision` 选择 `discard`；草稿已删；批次 `released`、结果与 6 个检查点条目原样、接受 0 行未被改动；磁盘 `edit.txt`／`gone.txt`／`old.txt` 的 SHA-256 与基线 `content_blob` 一致，**修改时间纳秒与基线 `modified_ns` 完全一致**，权限 644 |
| `native/app.log` | 应用日志 |

截图与回读哈希见 `screenshots/SHA256SUMS`、`native/SHA256SUMS`。

## 未覆盖与缺口

- **Verification**：仓库尚无 Verification 实现（票 67／68），没有可继承的「已通过」；恢复记录了写入版本与时间，供之后按版本判断。
- **竞争窗口**：每项写入前核对版本缩小但不消除与外部写入者的竞争，整批不是跨文件事务（票 09 Q5 已披露）。
- **门控期间持有写入归属**：用户回答门控前，重叠的 Run 写入排队等待。
- **权限位**：恢复写回基线权限位，但版本只比较内容，所以只改权限位的后续改动不算冲突；xattr／ACL 不恢复（票 09 支持矩阵）。
- **合并**：「合并」是打开 Inline Diff 由用户手工编辑，durio 不做自动合并、不写冲突项。
- **原生走查的批次**由宿主批次 API 合成，不是真实 shell Run；只在 ad-hoc debug 构建观察，不代表 Tier A。无待授权事项。
