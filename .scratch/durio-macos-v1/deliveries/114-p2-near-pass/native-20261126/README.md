# 规格 114 原生界面验收（2026-11-26～27）

补做规格 114「原生验收」一节，覆盖票 115、116、117（114-A）与票 121、120（114-B）。2026-11-26 接受 115–122 时原生验收记为未验证（会话没有界面驱动），这次在 cmux 里补做。

结论：
- 114-A：A-1～A-4 通过。**A-5 失败**：迁移期间启动页始终显示「阶段：保存迁移前快照…」，两次运行都没有出现「迁移 · 第 k 步／共 n 步」，违反票 117 第 1、2 条；「迁移结束前不进主界面」通过。用户裁定开修复票 [123](../../../issues/123-migration-progress-reaches-the-start-page.md)。
- 114-B：C-2（票 120）通过，但没有构造出「未知」项。C-1（票 121）的用户内容、HEAD、refs、两类 diff 在两种情形下都通过；**`.git/index` 字节两次都变了**（只有 stat 缓存，写入者没能确定），记为存疑；整批拒绝后 Git 面板两分钟以上不自动刷新。用户裁定开诊断票 [124](../../../issues/124-index-writer-and-git-panel-refresh-after-restore.md)。

## 被测对象与环境

- 构建与[票 113 原生记录](../../p2-followup-113/native-20261126/README.md)相同：worktree `impl-113`，HEAD `303fb1a6eee69466d0b4d13c76c0dcfec82755a4`（含 `main` `f0c3fe356`，即票 115–122）。`impl-113` 相对 `int-114`（`f59fe475b`）只多了票 113 的前端改动，Rust 与迁移没有变化，PREPARED 的夹具适用。
- `durio-desktop` sha256 `f4bb91386f09fe49b62acb46c22d0280934ff8030c2ac15dde93a5a4371ca25b`，`durio-supervisor` `daa5efa107c0cb36064723fadf8a47d59b1e886067bda0b14ff2b1567e470e51`。ad-hoc debug 构建，不代表 Tier A。构建经 heavy.sh，exit 0，记录在 `/Users/nineofour/Durio-artifacts/native-113-114/build/`。
- 隔离：
  - 114-A：`/private/tmp/durio-114-native-a/`，按 `~/Durio-artifacts/p2-114-int/native-a/PREPARED.md` 布置；开工时 20 个文件与 `fixtures-initial-sha256.txt` 逐一核对通过，此前没有被应用打开过。`tools/launch.sh` 的 `W` 改为 `impl-113`（PREPARED 里的 `int-114` 路径已不存在），`area-hash.sh` 输出目录改为证据目录，另加 A-5 的两个采样脚本。
  - 114-B：`/private/tmp/durio-native-114b/`。C-1 中样本是 `git clone --local --no-checkout` 本仓库后 `git checkout -b sample f0c3fe356`，44,898 个跟踪文件，没有装依赖；隔离 HOME `c1/`。C-2 小卷 `hdiutil create -size 24m -fs APFS`，`hdiutil attach -nobrowse -owners on -mountpoint …/c2/mnt`，Workspace 在卷上，核心库在 `c2home/`，不在卷上。
  - 没有读写默认应用数据区、Keychain、`~/.gitconfig`；没有联网装依赖。
- Run 一律经本机假上游 `scripts/fake-upstream/serve.mjs`（合成密钥 `synthetic-114-native-a`，port 52479），没有调用真实模型。114-A 只有 A-4 的两次 Run；114-B 发 `run durio-fake:shell-probe`，执行 Workspace 里的 `durio-probe.sh`，做法与 `existing_project.rs` 相同。
- 每次启动经 `scripts/agent-checks/heavy.sh … tools/launch.sh`；`request_restart` 起的新进程不在锁里（同 PREPARED）。
- 驱动：cmux-cua，一名只做验收的执行者。AX element_index 点击，键入与 ⌘Q 用 foreground。启动页上像素点击对「选择」「取消」不生效，改用 AX element_index（工具问题）。没有出现 TCC 或授权弹窗。
- 证据目录 `/Users/nineofour/Durio-artifacts/native-113-114/`，下表路径分别相对于它的 `114a/` 与 `114b/`：
  - `114a/RESULT.md` sha256 `35b58c2aa73cb8e026e5523f7043eab26ea7e465a846eeaa8675a1f3f64ed3a2`，`114a/evidence-sha256.txt` `de3ff1a8dde751766a4844dc244db87987c3aabd297ba04f7c3f0398345c92b2`（575 个文件）。
  - `114b/RESULT.md` sha256 `0c25629937f5bc5e1a6e7fd5b41bb59073a3d178fef4a38b71284d8867f9d0d0`，`114b/evidence-sha256.txt` `87408bb0d586eb8fdba51d6b69281a25a15ef47242531483904c80579cadd9ed`（133 个文件）。
  - 协调者与记录者都逐个校验通过。

## 第 2 部分：114-A（票 115、116、117）

| 条目 | 票 | 结论 | 看到的 | 证据 |
| --- | --- | --- | --- | --- |
| A-1 新 schema 被拒的启动页 | 115 | 通过 | 「启动已阻止」「核心库为 v46，本构建只支持到 v45：拒绝打开，未写入」，下方「快照恢复」区 | `ax/a1-1-startpage-*`、`shots/a1-1-startpage.png` |
| A-1 快照列表 | 115 | 通过 | 三份快照带时间与版本；v46 一行「选择」灰色，旁注「v46 高于本构建支持的 v45，不能恢复」；显示列表后 `core.db` 与快照哈希不变 | 同上、`area-A-before.txt` → `area-A-after-list.txt` |
| A-1 确认框与取消 | 115、116 | 通过 | 写明快照时间与版本、之后的记录不在、被替换的库移到 `replaced/`、恢复后照常迁移、审批规则会停用；取消后数据区与之前完全相同 | `ax/a1-2-confirm-*`、`ax/a1-3-after-cancel-idx-*`、`area-A-after-cancel.txt` |
| A-2 重启交接 | 115 | 通过 | 旧进程在点「恢复」后约 0.5 秒退出、释放锁（远小于 3 秒），没有「另一个 durio 实例持有应用数据区」；新进程 `startup` 在点击后约 1.7 秒 | `da-A/pids.log`、`da-A/launch.log`、`clicks.log`、`ax/a2-1-after-restart-*` |
| A-2 替换、快照与迁移 | 115 | 通过 | `replaced/core-1795707192886/core.db` 等于恢复前的库；三份快照哈希不变；「v44 → v45；升级前的核心库已保存为迁移前快照」，新增一份 v44 迁移前快照；之后的记录（`later-ws`、`core-only-project`）不在 | `area-A-after-restore.txt`、`rules-A-after-restore.txt` |
| A-3 迁移失败的启动页 | 115 | 通过 | 「升到 v45 的迁移失败：duplicate column name: disabled；整个升级已回滚，核心库仍为 v44」，「快照恢复」列出两份 v44 | `ax/a3-1-startpage-*`、`shots/a3-1-startpage.png` |
| A-3 恢复失败 | 115 | 通过 | `chmod 555 replaced/` 后确认：没有重启，「快照恢复失败：无法建立 …：Permission denied (os error 13)」；`core.db` 与快照不变，没有 `.partial`、没有待处理标记 | `ax/a3-2-restore-failed-*`、`area-C-after-launch.txt` → `area-C-after-fail.txt` |
| A-3 恢复成功 | 115 | 通过 | `chmod 755` 后再恢复：重启进入主界面，迁移 v44 → v45 并另存迁移前快照；`replaced/` 下的库等于恢复前的库 | `da-C/pids.log`、`ax/a3-3-after-restore-*`、`area-C-after-restore.txt` |
| A-3 旧快照的规则同样停用 | 116 第 4 条 | 通过 | 恢复的 v44 快照早于 `disabled` 列；迁移后 #1、#3、#4 `disabled=snapshotRestore`，规则集版本前进 | `rules-C-after-restore.txt` |
| A-4 停用不删除、列表显示 | 116 | 通过 | #1、#3、#4 停用，#2 仍是已删除；列表「#4 … · 快照恢复后已停用」，旁边「重新启用」「删除」 | `rules-A-after-restore.txt`、`ax/a4-0-main-*` |
| A-4 停用的规则不放行 | 116 | 通过 | `run durio-fake:outside-write`：「等你确认 · 越界访问」，`written.log` 不存在；拒绝后「已拒绝 · 原操作未执行」 | `ax/a4-3-run1-*`、`ax/a4-4-run1-rejected-*`、`shots/a4-run1-awaiting-approval.png` |
| A-4 逐条重新启用并生效 | 116 | 通过 | #4「重新启用」后「Workspace 规则 · v3」；同样的 Run 不经审批执行，「Workspace 规则 #4 · v3」，`written.log` 为 `wrote` | `ax/a4-5-reenabled-*`、`ax/a4-7-run2-*`、`rules-A-after-reenable.txt`、`shots/a4-run2-ran-under-rule4.png` |
| A-4 只停用一次 | 116 | 通过 | ⌘Q 后再启动：「核心库 v45，无需迁移」，#4 仍启用，库与重新启用后逐行相同 | `rules-A-after-quit.txt`、`ax/a4-8-relaunch-*`、`rules-A-after-relaunch.txt` |
| A-5 阶段：保存迁移前快照 | 117 第 1 条 | 通过 | 两次都显示「阶段：保存迁移前快照…」 | `shots/a5-1-snapshot-phase.png`、`a5-run2/progress-E.log` |
| A-5 阶段：迁移，「第 k 步／共 n 步」 | 117 第 1、2 条 | **失败** | da-E 是 v6、100 万条 Run、969 MB、39 步迁移。迁移写库的约 97 秒里（WAL 活动），第二次 80 次转储与 80 张截图、第一次 82 次转储，全是「阶段：保存迁移前快照…」，没有出现「迁移」阶段或「第 k 步／共 39 步」 | `a5-run2/progress-E.log`、`shots/progress-E-run2/*.png`、`a5-run2/file-times.txt`、`a5-run1/` |
| A-5 不显示百分比 | 117 第 2 条 | 通过 | 全程没有「%」 | 同上 |
| A-5 迁移结束前不进主界面 | 117 第 3 条 | 通过 | 主界面在 WAL 最后一次写入之后约 1 秒出现 | 同上、`shots/a5-run2-after-migration.png` |
| A-5 迁移期间宿主不受理命令 | 117 第 3 条 | 未验证 | 启动页上没有可发命令的入口 | — |
| A-5 迁移前快照与结果 | 117 | 通过 | `backups/core-v6-…db` 936951808 字节，`core.db` 为 v45 | `a5-run1/host.log`、`a5-run1/file-times.txt` |

## 第 3 部分：114-B（票 121、120）

### C-1 既有项目改动保护（票 121）

用户内容：AGENTS.md 未暂存修改；GLOSSARY.md 暂存一版后又在工作区改了一次；`user-notes.txt` 未跟踪。探针改写 AGENTS.md 和 GLOSSARY.md，删除 user-notes.txt，把 CODING_STANDARDS.md 改名，新建 agent-new.txt。`tools/state.sh` 记录文件哈希、index sha、HEAD、refs、两类 diff 和 status。

| 条目 | 结论 | 看到的 | 证据 |
| --- | --- | --- | --- |
| 情形 1 整批拒绝：三类内容逐字节不变 | 通过 | 「已恢复全部 5 项为写入前基线的版本」；磁盘与 `state-before/` 逐文件相同 | `ax/c1-4-*`、`state-after-reject/` |
| 情形 1：HEAD、分支引用 | 通过 | HEAD 仍是 `f0c3fe356`，refs 不变 | `state-after-reject/` |
| 情形 1：`.git/index` 字节 | 存疑 | 拒绝后约 2 秒的 sha 与 Run 前相同但 inode 已变；之后 index 被改写（mtime 在拒绝后约 8 秒）。这一轮 `state.sh` 的 git 命令没有加 `GIT_OPTIONAL_LOCKS=0`，可能是执行者自己刷新了 index，不能归给应用 | `state-before/index.sha`、`state-after-reject/index.sha`、`state-before-c1b/index.sha` |
| 情形 1：两类 diff 分开显示且不变 | 通过，但要手动刷新 | 恢复后 2 分钟多（其间一次窗口聚焦）「仓库未提交改动」一直是 Run 写入后的状态；点「刷新 Git」约 10 秒后正确，暂存 diff 与工作区 diff 两侧 blob 都与磁盘一致 | `ax/c1-5-*`～`ax/c1-9-*`、`expected-diff-sides.txt`、`shots/c1-2-git-panel-stale-after-reject.png` |
| 情形 2 逐文件恢复：五项依次「已恢复」 | 通过 | 有些点击在上一项的写入收束期间没有立即生效 | `ax/c1b-3-*`、`ax/c1b-4-*`、`ax/c1b-7-*`、`clicks.log` |
| 情形 2：三类内容、HEAD、refs、两类 diff、status | 通过 | `state-after-file-restores/` 与 `state-before-c1b/` 除 index 外逐项相同 | 同左 |
| 情形 2：`.git/index` 字节 | 存疑 | `state.sh` 改为 `GIT_OPTIONAL_LOCKS=0` 并另开 0.5 秒一次的 `index-watch.sh`。index 在 CODING_STANDARDS.md 改名恢复后约 28 秒被改写（inode 与 sha 都变）；`git ls-files --debug` 显示只有该条目的 ctime 被刷新，条目内容与两类 diff 不变。执行者的 `state.sh` 此时已不写 index；写入者没能确定 | `index-watch-c1b.log`、`index-copy-1795721983.bin`、`state-*-c1b*/index.sha` |
| 情形 2：重复恢复不覆盖（顺带） | 通过 | 对已恢复的重命名项又执行了一次恢复：「冲突：批次结果之后又有改动（现在：不存在）」，整批暂缓，没有写入 | `ax/c1b-mcp-file-*` |

### C-2 恢复时磁盘满（票 120）

卷上 a～d.bin 各 3 MB 作基线，探针把四个文件各改成 8 字节并新建 e.txt；之后在卷上写 19 MB 的 `filler.bin`，剩 4.4 MB。

| 条目 | 结论 | 看到的 | 证据 |
| --- | --- | --- | --- |
| 逐项列出，不显示全部成功 | 通过 | 「部分恢复（1 / 5 项已恢复），不是整批恢复」；a～d.bin「失败：磁盘仍是恢复前的版本：No space left on device (os error 28)」，e.txt「已恢复」；磁盘与界面一致 | `ax/c2-3-after-reject-*`、`shots/c2-1-restore-disk-full.png` |
| 写入失败的项显示「失败」 | 通过 | 同上 | 同上 |
| 无法确定的项显示「未知」 | 未出现 | 所有写入都在开始时失败，没有构造出状态不明的项 | — |
| 不自动重放 | 通过 | 40 秒后仍只有一次恢复记录，磁盘不变 | `ax/c2-4-no-replay-*` |
| 腾出空间后再恢复 | 通过 | 删 `filler.bin`、外部改 c.bin 后「整批拒绝」：「有冲突，整批暂缓：没有写入任何文件」；「只恢复无冲突项」：a、b、d.bin 回到基线，c.bin 保留新内容 | `ax/c2-5-*`、`ax/c2-6-*`、`shots/c2-2-restore-again-conflict.png`、`c2-after-sha256.txt` |
| 卸载小卷 | 完成 | `hdiutil detach` 成功，没有挂载残留 | `../DONE.md` |

## 新观察及其裁定

2026-11-27 协调者把编号裁定交给用户，用户在提问框中全部选了推荐项：

1. **A-5 迁移进度不显示**（违反票 117 第 1、2 条）：开修复票 [123](../../../issues/123-migration-progress-reaches-the-start-page.md)；P2「迁移（开发构建内）」行改回「未登记通过」，修好后重新登记。
2. **C-1 index stat 缓存被改写，与整批拒绝后 Git 面板不自动刷新**：开一张诊断票 [124](../../../issues/124-index-writer-and-git-panel-refresh-after-restore.md)，两项一起查；面板刷新一项超出了票 121 的验收条目，是用户批准额外查的。P2「既有项目改动保护」行维持「通过」，备注「index 字节存疑，见票 124」。
3. 其余新观察记为现状，不开票：
   - 中样本上写入前基线约 4～5.5 分钟，批次收束约 7～9 分钟，一次 Git 状态读取约 10 秒；收束前批次区显示「写入者正在收束，或批次结果没能记下：没有可审阅的改动」。
   - 上一项恢复的写入收束期间，「拒绝此文件（恢复）」的点击被延后执行，结果为冲突、整批暂缓、没有写入。
   - C-2 里 e.txt 已恢复（删除），再次恢复时被标为「冲突：批次结果之后又有改动（现在：不存在）」，让整批暂缓。
   - C-2 没构造出「未知」项，由自动测试覆盖，记为限制。
   - 114-A 观察 2：快照文件在启动后约 4 秒写完，之后约 48 秒才开始写 WAL，界面上看不出在做什么。
   - 114-A 观察 3：启动页上像素点击不生效（工具问题）。
   - 114-A 观察 4：A-4 两次键入没有首字母大写，也没有吞字。
4. **100 万条 Run 迁移后主界面卡死**（114-A 观察 1）：进入主界面后 CPU 100%，「Gateway 连接」停在「正在读取宿主状态…」，⌘Q 无响应；`sample` 显示主线程在 `list_runs` → `RunManager::runs`（`run_manager.rs:1481`）→ `CoreStore::runs`（`runs.rs:361`）的 `summary_row` 逐行读取（`114a/a5-busy-sample.txt`）。超出 A-5 范围，不开票，记为接下来「数据生命周期」规格访谈的输入。

## 限制

- A-2 用 host.log 的 `startup` 事件计时；AX 第一次读到主界面在点击后约 25 秒，因为 WebKit 还没建好 AX 树。`request_restart` 起的新进程的标准输出去向没有核实。
- ws-a 的规则列表没有在界面上看，只用 `rules.sh` 核对。
- A-5 采样约每 1.2 秒一次，两次共 162 次一次都没采到「迁移」阶段；没有逐帧录屏。「迁移期间宿主不受理命令」未验证。
- C-1 情形 1 的 index 结论受执行者自己 `git status` 的干扰；情形 2 排除了这个干扰，写入者仍未确定。
- C-2 只验证了「成功」「失败」两种，没有「未知」。
- 结论由执行者一人观察并回读磁盘得出。协调者与记录者校验了证据清单的全部哈希，没有逐条复核全部证据。

## 偏离简报

- 三个实例用 SIGTERM 结束：A-5 的两个实例（迁移后主界面卡死，⌘Q 无响应，launch rc=143），以及 C-1 第一个实例（用量中断时）。其余用 ⌘Q。da-E 最后处于已迁移到 v45 的状态。
- 第一轮因用量中断，`DONE.md` 写过一版未完成的；续做补完了 C-1 情形 2「按代码检查点逐文件恢复」和 C-2，`DONE.md` 是重写后的版本。
- C-1 情形 2 之前把 `state.sh` 的 git 命令改为 `GIT_OPTIONAL_LOCKS=0`，并加了 `index-watch.sh`；114-A 的 `launch.sh`、`area-hash.sh` 改了路径，另加两个采样脚本。

## 退出核对

执行者结束时核对并写进 `/Users/nineofour/Durio-artifacts/native-113-114/DONE.md`（sha256 `eb3a5940c6909d21c0f2e27f0421a87ff974fa2f043efba0252fe64db0639ae8`）：没有残留的 durio、监督器、假上游进程；后台监视与采样任务已停止；heavy 锁可立即取得；`lsof +D` 对 `/private/tmp/durio-native-114b`、`/private/tmp/durio-114-native-a` 都是 0 行；短链接 `/tmp/d114A`、`d114C`、`d114E`、`d114bc1`、`d114bc2home` 都已删除；小卷已 `hdiutil detach`，没有挂载残留；cmux 会话已 end_session；`impl-113` HEAD 仍为 `303fb1a6e`、工作区干净；两个二进制结束时的哈希与构建时相同。

da-A、da-C、da-E 都没有复原；中样本、隔离 HOME 和小卷镜像 `c2/small.dmg` 留在 `/private/tmp/durio-native-114b/`。
