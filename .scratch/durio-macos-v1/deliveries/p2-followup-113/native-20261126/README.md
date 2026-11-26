# 票 113 原生界面验收（2026-11-26）

在 `impl/113`（`303fb1a6e`，即 `main` `f0c3fe356` 加票 113）的开发构建上做了原生界面验收。B-1～B-5 全部通过，没有发现违反验收条目的缺陷。手动「刷新 Git」会重读 diff 并滚回顶部，这是原有行为，照实记录。

## 被测对象与环境

- worktree `/Users/nineofour/Durio-desktop/.claude/worktrees/impl-113`，分支 `impl/113`，HEAD `303fb1a6eee69466d0b4d13c76c0dcfec82755a4`。2026-11-27 `main` 快进到同一提交，见[并入记录](../main-merge.json)。
- `durio-desktop` sha256 `f4bb91386f09fe49b62acb46c22d0280934ff8030c2ac15dde93a5a4371ca25b`，`durio-supervisor` `daa5efa107c0cb36064723fadf8a47d59b1e886067bda0b14ff2b1567e470e51`。ad-hoc debug 构建，不代表 Tier A。构建、seed、launch 都经 heavy.sh，exit 0；构建记录在 `/Users/nineofour/Durio-artifacts/native-113-114/build/`，结束时两个二进制的哈希不变。
- 隔离：`/private/tmp/durio-native-113/`，自有 HOME、数据区与夹具仓库。夹具是 110/111 那轮夹具的 `cp -R` 副本，开工时用夹具身份提交了 600 行的 `long.txt`（`e39aff0`，供滚动检查）。没有读写默认应用数据区、Keychain、`~/.gitconfig`，没有联网装依赖。
- 没有 Run，没有调用任何模型。工具链在界面上登记了本机的 node 与 npm，面板操作真正执行。
- 驱动：cmux-cua，一名只做验收的执行者。点击用 AX element_index；提交信息键入、B-4 的 diff 滚动、「切走窗口再回来」和 ⌘Q 用 foreground。比较基线的原生 `<select>` 用「AX 点开 → 菜单项出现在 AX 树里 → 按 element_index 点选」切换。没有出现 TCC 或授权弹窗。
- 证据目录 `/Users/nineofour/Durio-artifacts/native-113-114/113/`：`RESULT.md` sha256 `6d382fa06c21ae0265240f71ffec650823b9cc0e2cb4dbc5a2b7d699d301e324`，`evidence-sha256.txt` `ec17f19fc30d7a81b1173caa991a24594790f786bcc8fa0f197e810e20961442`（198 个文件，协调者与记录者都逐个校验通过）。下表路径相对于它。

## 逐条结论

| 条目 | 结论 | 看到的 | 证据 |
| --- | --- | --- | --- |
| B-1① 面板暂存 | 通过 | 基线「工作区对 index」：index `588686c048ca · 80 字节` → `56014db56183 · 88 字节`，工作区不变 | `ax/b1-1-*`、`disk-b1-1-after-stage.txt` |
| B-1② 面板提交 | 通过 | 基线「index 对 HEAD」：HEAD `588686c048ca · 80 字节` → `56014db56183 · 88 字节` | `ax/b1-2-*`、`disk-b1-2-after-commit.txt` |
| B-1③ 外部提交 | 通过 | 基线「工作区对 HEAD」：HEAD `56014db56183 · 88 字节` → `a557cfd3314f · 95 字节` | `ax/b1-3-*`、`disk-b1-3-*.txt` |
| B-1④ 开始合并（外部） | 通过 | 两侧 blob → diff 区「文件尚有合并冲突，没有单一的 index 版本」 | `ax/b1-4-*`、`shots/b1-4-merging.png`、`disk-b1-4-after-merge.txt` |
| B-1⑤ 中止合并（面板） | 通过 | 冲突说明消失，diff 头回到 `a557cfd3314f · 95 字节` | `ax/b1-5-after-abort-*`、`disk-b1-5-after-abort.txt` |
| B-1⑥ 切换分支（面板） | 通过 | HEAD、工作区 `a557cfd3314f · 95 字节` → `588686c048ca · 80 字节`，「分支 · other」；外部切回 main 后也跟上 | `ax/b1-6-*`、`ax/b2-0-after-ext-checkout-*`、`disk-b1-6-after-switch.txt` |
| B-2 中止合并 | 通过 | 即 B-1④→⑤：冲突说明 1 次 → 0 次 | `ax/b1-4-after-merge-*`、`ax/b1-5-after-abort-*` |
| B-2 解决冲突 | 通过 | 外部去掉冲突标记并 `git add`：说明消失，两侧 `51d54421a6fb · 105 字节`，「0 个文件有合并冲突」 | `ax/b2-1-*`～`ax/b2-3-*`、`disk-b2-3-after-resolve.txt` |
| B-3 index 截成 17 字节 | 通过 | diff 区「Git 读取失败：index 文件内容无效：…只有 17 字节，短于 Git index 的最小长度; class=Index (10)」，与文件区、改动区头逐字相同；写回后约 1.5 秒 diff 回来，基线保留 | `ax/b3-0-*`～`ax/b3-2-*`、`shots/b3-diff-index-17.png` |
| B-3 签名被改（补充） | 通过 | 三处都是「Git 读取失败：invalid data in index - incorrect header signature; class=Index (10)」，与票 111 A-3 相同；恢复后回来 | `ax/b3-3-badsig-*`、`ax/b3-4-restored-*` |
| B-4 不闪 | 通过 | `long.txt` diff、基线「工作区对 HEAD」、滚到第 97 行；约 60 秒 53 次转储里，切走再回来、改无关已跟踪文件、新建未跟踪文件，都没有「正在读取比较内容」，diff 头不变；转储行数变化说明 Git 状态确实重读了 | `sampler-b4-summary.txt`、`ax/samp-b4/` |
| B-4 滚动位置与基线保留 | 通过 | 三件事之后仍从第 97 行开始；53 次都是「HEAD · 工作区对 HEAD」 | `shots/b4-1-scrolled.png` → `shots/b4-2-after-focus-and-files.png` |
| B-4 票 111 原因文字不变 | 通过 | 见 B-3 两种写坏方式 | `ax/b3-1-broken-*`、`ax/b3-3-badsig-*` |
| B-4 手动「刷新 Git」 | 照实记录（原有行为） | diff 重读，头部与基线不变，滚动回到第 1 行；AX 没有采到清空的那一刻 | `ax/b4-4-after-refresh-*`、`shots/b4-3-after-manual-refresh.png` |
| B-5 状态快速变化（实现者备注②） | 通过（顺带观察） | 外部每 0.3 秒追加一行、共 63 次；写入期间 18 次转储每次都是新内容，停止后约 0.35 秒即为最终内容并与磁盘一致；全程没有「正在读取比较内容」 | `sampler-b5-summary.txt`、`ax/samp-b5/`、`external-actions.log` |

## 新观察及其裁定

1. 提交信息键入「ppanel commit 113」（多打了一个 p 防首字符被吞），这次首字符没有被吞。
2. 比较基线的原生 select 这次能用 AX 点开并点选，110/111 那轮记的「无法弹出」没有出现。
3. 基线「工作区对 HEAD」时合并冲突的文件不显示冲突说明，而是比较带冲突标记的工作区内容；只有涉及 index 的两种基线显示「文件尚有合并冲突…」。
4. 手动刷新后 diff 回到第 1 行（同实现者备注①，原有行为）。

2026-11-27 用户在提问框中选择推荐项：以上四条记为现状，不开票。

## 限制

- 「不闪」只有约 1 秒粒度的 AX 采样与前后两张截图，没有逐帧录屏。
- 「切走窗口再回来」用 cmux-cua 的 foreground 点击（瞬时置前再恢复），不是用户的 ⌘Tab；这一次是否触发了 Git 重读没有单独核实，之后两次文件事件确实触发了。
- 每项操作之后的第一次转储在约 1.5 秒后，没有采到重读进行中的那一段。
- B-5 只试了 0.3 秒一次、20 秒的变化。
- diff 正文只在 B-4 用截图核对；B-1～B-3 以 diff 头的 blob 号、字节数与 diff 区文字为准。
- 结论由执行者一人观察并回读磁盘得出。协调者与记录者校验了证据清单的全部哈希，没有逐条复核全部证据。

## 偏离简报

- 本部分实例用 ⌘Q 正常退出。同一轮验收中 114-A 的 A-5 两个实例与 114-B C-1 第一个实例用 SIGTERM 结束，见[114 原生记录](../../114-p2-near-pass/native-20261126/README.md)。
- 第一轮因用量中断，续做补完了 114-B 的 C-1 情形 2 和 C-2；本部分在中断前已完成。

## 退出核对

执行者结束时核对并写进 `/Users/nineofour/Durio-artifacts/native-113-114/DONE.md`（sha256 `eb3a5940c6909d21c0f2e27f0421a87ff974fa2f043efba0252fe64db0639ae8`）：没有残留的 durio、监督器、假上游进程；heavy 锁可立即取得；`lsof +D /private/tmp/durio-native-113` 为 0 行；`/tmp/durio-check-*` 已由 `desktop-check.sh` 退出时删除；cmux 会话已 end_session；`impl-113` HEAD 仍为 `303fb1a6e`、工作区干净。

夹具没有复原：结束时在 main（`1d9af01`），`f1.txt`、`long.txt` 有未提交修改，`u-b4.txt` 未跟踪；写坏 index 用的备份 `index-b3.bak` 留在 `/private/tmp/durio-native-113/`。
