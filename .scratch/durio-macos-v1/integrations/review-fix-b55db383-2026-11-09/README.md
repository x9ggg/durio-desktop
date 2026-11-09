# b55db383 受影响 Spec 复审修复整合（2026-11-09）

fresh merger 是 INT 本次唯一写入者。53、62 保持 open。

## 身份与祖先

| 角色 | Commit | Tree |
| --- | --- | --- |
| INT 整合前 | `b55db38350f5a3896438553b697c5119596b0232` | — |
| 产品（父 `b55db383`） | `d530c3b2ea2f1a93fa087005b5722ae7fcbf4c4c` | `b4ba93e8c9736a703ab79f97f65d70268c7b5e7e` |
| 交付记录（快进目标） | `724385469999bb5ec220681a6f09a7e2465b5c26` | `568310c878d1e5ecab794f316ba2f8864729d1a9` |

来源分支 `codex/p1-review-fix-b55db383`，树 `/Users/nineofour/.codex/worktrees/durio-p1-review-fix-a9928e98/Durio-desktop`，工作区 clean。该分支是 INT `b55db383` 的直接后代。整合前 INT 在 `codex/p1-remaining`，HEAD `b55db383`，工作区 clean。执行 `git merge --ff-only 72438546`，没有合并提交，没有冲突，也没有改写历史。

产品提交改了 3 个非 `.scratch/` 文件：`GLOSSARY.md`、`apps/desktop/src-tauri/src/restore/tests/provenance.rs`、`apps/desktop/src-tauri/src/store/review.rs`。`d530c3b2..72438546` 只改 `.scratch/`（`hook-1.log` 与交付 README）。

## 产品字节核对

- `git -c core.quotepath=off ls-tree -r` 去掉 `.scratch/` 后，INT HEAD 与 `d530c3b2` 逐行一致：382 个路径，3 个 `100755`（`.githooks/pre-commit`、`scripts/keychain-acceptance/product-item.sh`、`run-seam-probe.sh`）。两侧列表 SHA-256 均为 `82de31aa096fef3eaea8fc3309ea338b77a93200156edda19e186fdea1e558df`。
- 对 INT 工作区每个非 `.scratch/` 文件做 `git hash-object --no-filters` 和执行位比对：382／382 一致，0 不一致。`git -c core.fileMode=true diff --quiet HEAD` 与 `git status --porcelain` 均为空。
- 上述 3 个文件在 INT 工作区、`d530c3b2` 对象和来源树工作区三处的 SHA-256 一致：
  - `GLOSSARY.md`：`bcd446c1645823a9a43ed39cd3b0c03a8728f64f7206471ca7ac67eefbb5c347`
  - `provenance.rs`：`3017fecddf284e6b57a83ccc89128e32f968276dbd7f0e4a22bd8e56d1ca1c66`
  - `store/review.rs`：`16dd2778309c66e473038c9ae1a9676e0731bb35c61253cba8ea63755482d5a2`

## 验证：绑定复用来源 hook

按 `docs/agents/testing.md`「复用仍适用的既有结果」，不重跑重型检查。依据：

1. 来源普通 hook 是提交 `d530c3b2` 时触发的。日志 [`hook-1.log`](../../../checks/review-fix-b55db383/hook-1.log) 结尾为 `{"status":"PASS",...,"checks":"pnpm check","exitCode":0}`，文档检查只涉及 `GLOSSARY.md`。计数：Rust 1122 通过／0 失败／26 ignored（比上一轮 1117 多 5 项），前端 421、Gateway 48、脚本夹具 136 全部通过；协议、格式、文档、类型、Clippy 均通过。
2. 与上一轮不同，这份日志末尾没有 `[branch sha] subject` 行，所以与 `d530c3b2` 的绑定靠以下三点：来源分支 reflog 中 `b55db383` 之后只有 `d530c3b2`（08:31:02）和 `72438546`（08:34:51）两次提交；pre-commit 阻断式执行，`d530c3b2` 存在即说明该提交的 hook 通过；日志中出现交付列出的 5 个新增用例名（各 1 次），文档检查对象正是本提交改动的 `GLOSSARY.md`。
3. INT 快进后的产品字节与执行位与 `d530c3b2` 完全相同（上节），hook 对象没有变化，结果仍然适用。
4. hook 原件已随分支提交进入 INT：`.scratch/checks/review-fix-b55db383/hook-1.log` 已跟踪，SHA-256 `2e652d9203c68535d930dcacd670905903640e41954e8e39d5af909c99313b0b`，与来源树副本一致。该目录 80 个文件全部已跟踪，来源树 `.scratch/` 没有未跟踪或被忽略的文件。

RED／GREEN、CRAP、Dryer、变异结果见[交付记录](../../deliveries/review-fix-b55db383-2026-11-09/README.md)，本次整合没有改动这些代码，不重采。

## 协调者裁定

1. **接受 `user_saves` 与文件树共用同一个 `USER_WRITE_WINDOW`**：同一个窗口判定只放在一处，不保留两种口径。交付中「超出原清单」的保存记录改动就此确认，不回退到只改文件树。
2. **复审原文归档**：`/Users/nineofour/Documents/Durio-handoffs/2026-11-09/review-8b14d6d6/` 下的 `SPEC.md`、`STANDARDS.md` 已复制到 [`deliveries/p1-coordinator/review-8b14d6d6-20261109/`](../../deliveries/p1-coordinator/review-8b14d6d6-20261109/)，附 `SHA256SUMS`，与源文件哈希一致（`diff -r` 除 `SHA256SUMS` 外无差异）：
   - `SPEC.md`：`2b658deb46dfdf5b6279c209f3073fe19af0c1106c93d33a6e8759c0ac47b256`
   - `STANDARDS.md`：`72c4d81405248eec61021513b6ceaa8480755735ec0c491495a9075ad08fdce4`

## 未决

- 交付记录列出的限制不变：边界依赖墙钟毫秒；文件树操作的意图仍在复审时解析；P3 真实失败路径只覆盖 `open` 失败，磁盘满半写仍用合成记录；未做原生 Tauri 走查。
- 来源 hook 日志缺提交行，绑定依据见上节第 2 点。
- 53、62 保持 open，待协调者安排后续复审与原生核验。

## 更正（2026-11-09，最终记账追加；原文不改）

交付记录「限制」一节（`deliveries/review-fix-b55db383-2026-11-09/README.md:59`）称既有窗口判定都依赖同一时钟、「本次没有改变这一点」。这个说法不准确。

- 修复前，结果未记下（`ended_at` 为 NULL）的 `file_save`／`file_operation` 只需满足 `requested_at <= until`。时钟回拨只会让它更容易进窗口，因此这类记录原本不受时钟影响。
- 新下界 `coalesce(ended_at, requested_at) >= opened_at`（`store/review.rs:101`）让这类记录也开始依赖墙钟：开批后系统时钟回拨跨过开批时刻，用户保存登记的 `requested_at` 早于 `opened_at`，且该次保存半写后结果没有记下，记录会被排除，文件被判为 Agent 改动，整批恢复可能覆盖用户写了一半的内容。已记下结果的记录本来就受 `ended_at >= opened_at` 约束，这部分风险确属既有。
- 依据：review-72438546 Spec C-1（P3），原文归档于 [`deliveries/p1-coordinator/review-72438546-20261109/SPEC.md`](../../deliveries/p1-coordinator/review-72438546-20261109/SPEC.md) §四。
- 协调者裁定（COORDINATOR-LOG 第 51 步）：记为**已知限制 C-1**，不改代码。理由是需要「开批后时钟回拨」「结果未记下」「半写保存」三个罕见条件同时成立；原有窗口判定本来依赖墙钟；改用单调序号需新增持久化字段，超出 P1。已写入票 53、62 的 Comments。
