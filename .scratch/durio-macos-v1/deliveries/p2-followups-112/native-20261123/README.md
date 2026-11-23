# P2 跟进票 112 原生界面验收（2026-11-23）

在 `impl/112`（`9a7e8ef42`，产品提交 `89fc66b98`）的开发构建上做了原生界面验收。N-1…N-6、N-8 通过，没有发现违反验收条目的缺陷。N-7 未验证。所有快照都在点击调用返回之后才开始采，证明的是重读完成后的稳态；重读进行中的那一段（75 ms 合并窗口加宿主读取）一次都没有采到。

## 被测对象与环境

- `durio-desktop` sha256 `5b4b6a03a075244111463782c7a24b82bf9bcc178e0ee52394339d7798122e77`，`durio-supervisor` `0db8ccae53c0ca963845708cdfedebd1a41592af9e75d4e5131fe44f8664910f`。ad-hoc debug 构建，不代表 Tier A。构建与 launch exit 0，都经 heavy.sh。
- 隔离：`/private/tmp/durio-p2fu-native-112/`，自有 HOME、数据区与夹具仓库（`main` 65 个提交，另有分支 `other`）。没有读写默认应用数据区、Keychain、证书或签名，没有改 `~/.gitconfig`，没有推送。
- 没有 Run，没有调用任何模型，没有起假上游。
- 工具链：在界面上发现并登记了本机的 node 与 npm，面板操作因此真正执行。
- 驱动：cmux-cua，一名只做验收的执行者。没有出现 TCC 或授权弹窗。
- 证据目录 `/Users/nineofour/Durio-artifacts/p2-followups-112/native-20261123/`：`RESULT.md` sha256 `2267ab9e2f1fd84c267906bf0d971d3d937f6d1a692753f1a4fe1d1eac652214`，`evidence-sha256.txt` `0089f015ef42cdedb02671bed5b23dc829e3d167b2b082188119061bd7ea36fe`（81 个文件，记录者逐个校验通过）。下表路径相对于它。

## 结论

起点：翻出 65 行历史，点开 c63 的详情与 f0.txt 的 diff，新分支名「keep-branch-112」，提交信息「kkeep commit message 112」。

| 条目 | 结论 | 看到的 | 证据 |
| --- | --- | --- | --- |
| N-3 未启动的操作 | 通过 | 改动列表上方「Git 操作未启动：项目工具链未登记或与登记不一致，未启动」；已显示的内容都在；磁盘没有暂存。登记工具链后这条拒绝不再显示，只留在操作记录里 | `ax/n3a-*.tsv`、`ax/n3e-registered.tsv` |
| N-1 暂存 | 通过 | 「Git 操作已完成」；「已暂存 · 1」；65 行、详情、diff、两段输入都在；4 次快照里三种加载文字 0 次 | `ax/n1-*.tsv`、`n1-disk-after.txt` |
| N-2 取消暂存 | 通过 | 「Git 操作已完成 Unstaged changes after reset: …」；已显示的内容都在 | `ax/n2-*.tsv`、`n2-disk-after.txt` |
| N-4 提交 | 通过 | CommitBox 处「Git 操作已完成 [main 6f4a2a1] …」；提交信息框清空；历史顶端 6f4a2a18，回到 50 行，详情与 diff 清掉 | `ax/n4-*.tsv` |
| N-5 切换分支 | 通过 | 分支选择器处「Git 操作已完成 Switched to branch 'other' …」；状态头与分支变为 other；历史换成 other 的 50 行 | `ax/n5-*.tsv`、`n5-disk-after.txt` |
| N-6 手动刷新 | 通过（现状） | 点「刷新 Git」后回到 50 行，详情与 diff 清掉，新分支名清空 | `ax/n6c-diff-open.tsv`、`ax/n6-*.tsv` |
| N-7 重读完成前不能再发起操作 | 未验证 | 连点同一复选框，第二次 AX 点击报 `AXPress returned -25202`，操作记录只有一条；像素双击只执行一次，但第二下落在操作进行中，不在重读窗口里 | `ax/n7-*.tsv`、`ax/n7b-after-dblclick.tsv` |
| N-8 不回退 | 通过 | 外部改 `.git/config` 并新建文件后已显示的内容仍在；index 写成 17 字节时显示读取失败且不显示旧状态与旧结果，恢复后回来；切换分支换掉已打开的 f2.txt 后编辑器「已重新读取 f2.txt（外部修改）」 | `ax/n8*-*.tsv`、`n8-index-disk.txt` |

## 新观察（未修）

1. index 读取失败再恢复后，分支处重新出现更早那次切换分支的结果文字。与票 110 的第 2 种情形相同（推断）。
2. 点「刷新 Git」之后，上一次操作的结果文字仍然显示。
3. 结果文字原样带出 git 的标准输出（「Unstaged changes after reset」「Switched to branch」等）。
4. 提交和切换分支之后新分支名保留；手动刷新和 index 读取失败恢复之后丢失，后者与 108 那轮的新观察 2 相同。
5. 实现者提到的「Git 操作正在进行」在全部转储里 0 次；快照都在重读之后，不能据此说它不出现。
6. 工具链登记之后，「未启动」只保留在操作记录里。

## 限制

- N-7 未验证；「不闪」类结论每组 2～4 次快照、相邻间隔 0.11～0.35 秒，全部落在操作完成之后。
- 输入框首字符两次被吞、提交信息一次多出首字符，证据里原样保留。
- 结论由执行者观察并回读磁盘得出。记录者校验了证据清单的全部哈希，抽查了 N-1、N-3、N-4、N-6 的 AX 转储，没有逐条复核全部证据。

## 退出与锁

执行者结束时核对过（`exit-check.txt`）：没有残留进程，隔离数据区与 heavy 锁没有被持有，临时短链接不存在，夹具已复原，cmux 会话已结束，被测 worktree 干净、HEAD 未变。
