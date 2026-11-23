# P2 跟进票 108、109 原生界面验收（2026-11-23）

在集成分支 `int/p2-followups-108-109` 的开发构建上分两轮做了原生界面验收。没有发现违反验收条目的缺陷。未验证的只有 109-2 的 `#2`：原生构造不出同一 Run 的第二个批次。108 的「不闪」各条受 AX 采样间隔限制，是尽力采样。界面上的新观察列在「新观察」一节，都没有修。

## 被测对象与环境

| 轮次 | 源码 | 验什么 | `durio-desktop` sha256 | 证据目录 |
| --- | --- | --- | --- | --- |
| 第一轮 | `a6571164d`（含 109 与 108 的 Git 状态保留） | 109-1…109-3、108-1…108-6 | `52bd3e818f7d4c82fd6b0008b3236a2118083215d83e99ce490d39e9d560de22` | `/Users/nineofour/Durio-artifacts/p2-followups-108-109/native-20261123/` |
| 第二轮 | `9777aafa7`（再含 108 的分支与提交历史重读修复） | R-1…R-7 | `b61accca5010bd0a9d2e3e69dd383aa448f5a5c4d24ab5a400974c6bb549e3dd` | `/Users/nineofour/Durio-artifacts/p2-followups-108-109/native-20261123-recheck/` |

- 两轮的 `durio-supervisor` sha256 都是 `4eadccdab51ec2a5a1d8a301923e9fb1e163371d11258257a8e23c9621746a9c`。ad-hoc debug 构建，不代表 Tier A。
- 构建、seed、launch 都经 heavy.sh；构建 exit 0，产物 sha 在每轮开始和结束时一致。
- 隔离：第一轮 `/private/tmp/durio-p2fu-native-108-109/`，第二轮 `/private/tmp/durio-p2fu-native-108-recheck/`，各自的 HOME、数据区与夹具仓库。没有读写默认应用数据区、Keychain、证书或签名，没有改 `~/.gitconfig`，没有推送。
- 模型：第一轮的四个 Run 经 `DURIO_MODEL_*` 开发接缝指向本机假上游（127.0.0.1:47651，合成凭证，共 11 条请求）；第二轮没有 Run。没有调用真实模型。
- 驱动：cmux-cua，每轮一名只做验收的执行者。没有出现 TCC 或授权弹窗。
- 证据清单：第一轮 `evidence-sha256.txt` 的 sha256 `ee4dfcf90f9d9d42433e83ace600b2f471362ae3f7acda5009d7ff52594f6928`（108 个文件），`RESULT.md` `349ff1b4d923180281c2086f1066660083782c352e5afaf50c0bfe3d3b6d49c8`；第二轮 `evidence-sha256.txt` `bebf2e4b93409f48a08938d25f369277a1098869e44753f53f90fb21341a7ce2`（80 个文件），`RESULT.md` `02e25f570eaceb31026eacadad1d6d0ec4730ebd2e4345e49d0dde137ce02181`。下表的证据路径相对于各轮证据目录。

## 票 109（第一轮）

| 条目 | 结论 | 界面原文 | 证据 |
| --- | --- | --- | --- |
| 109-1 同一会话两个 Run 的批次标题可区分 | 通过 | 「Change Batch #1 · 第 2 轮」「Change Batch #1 · 第 1 轮」；Run 列表「已完成 第 2 轮 …」「已完成 第 1 轮 …」 | `ax/07-run2-done.tsv`、`ax/109-1-batches-b.tsv`、`shots/109-1-batches.png` |
| 109-2 `seq` 显示不变 | `#1` 通过；`#2` 未验证（原生不可构造） | 四个 Run 各只有一个「Change Batch #1」 | `ax/109-2-session-batches.tsv`、`ax/109-2c-run4-final.tsv` |
| 109-3 不回退 | 通过 | Run 详情「Change Batch #1 · 批次已结束」；新会话只列自己的批次 | `ax/109-1-batches-b.tsv`、`ax/109-2c-run4-final.tsv` |

## 票 108：Git 状态在重读期间保留（第一轮）

| 条目 | 结论 | 看到的 | 证据 |
| --- | --- | --- | --- |
| 108-1 外部改 `.git/config` 时各区块不消失 | 通过（尽力采样） | 26 次采样里各分组、CommitBox、分支、提交历史、操作记录都在，「正在读取 Git 状态…」0 次。其中只有 10 次落在持续的文件事件里（后台每约 0.29 秒写一次，共 62 次；快照间隔约 0.02～0.5 秒） | `ax/108-1*-*.tsv`、`external-loop.log` |
| 108-2 已输入的文字不丢 | 通过 | 新分支名「keep-branch-108」与提交信息「keep commit message 108」在写未跟踪文件、touch、`git config` 之后都在；输入框仍有聚焦框和光标 | `ax/108-2c`→`ax/108-2d`、`shots/108-2d-after-events.png`、`shots/108-2g-branch-after-event.png` |
| 108-3 新状态会到达 | 通过 | 「未跟踪」从 1 变到 5；外部 `git checkout other` 后状态头与分支都变为 other | `ax/108-3b-after-checkout-other.tsv` |
| 108-4 读取失败不保留旧状态 | 通过 | 「Git 读取失败：index 文件内容无效：'…/proj/.git/index' 只有 17 字节，短于 Git index 的最小长度; class=Index (10)」，其余分区不显示；恢复后状态回来 | `108-4-disk.txt`、`ax/108-4a-index-broken.tsv`、`ax/108-4b-recovered.tsv` |
| 108-5 Run 进行期间不整块消失 | 通过（尽力采样） | Run 运行中、放行后、发送后共 16 次采样各区块都在；Run 状态切换的那一刻没有采到 | `ax/108-5-run3-*`、`ax/108-5b-release-*`、`ax/109-2c-run4-*` |
| 108-6 分支与历史重读（修复前现状） | 只记现状 | 点开提交详情和 diff 后，任何文件事件都会清掉它们，只改 `.git/config` 也会；「分支读取中…」「正在读取提交历史…」0 次 | `ax/108-6b`→`ax/108-6c`、`ax/108-6d`→`ax/108-6e` |

108-2 的一处工具干扰：焦点在别处时用 AX 点一个输入框会全选框内文字，接着键入会替换原值；在没有外部事件的对照里也能复现（`ax/108-2h-refocus-control.tsv`），不是文件事件造成的。

## 票 108：分支与提交历史的重读（第二轮）

夹具 `main` 有 65 个提交，`other` 指向 c64。

| 条目 | 结论 | 看到的 | 证据 |
| --- | --- | --- | --- |
| R-1 历史没变时详情保留 | 通过 | 点开 1d26b99e 的详情与 f0.txt 的 diff 后，依次只改 `.git/config`、新增未跟踪文件并 touch、修改已跟踪文件：详情、diff、50 行列表与「加载更多提交」都在；文件树与分组同时更新 | `ax/r1-*.tsv`、`shots/r1-f-after-modify.png` |
| R-2 历史没变时后续页保留 | 通过 | 翻出 65 行后同样三种事件，仍是 65 行，详情和 diff 仍在 | `ax/r2-*.tsv` |
| R-3 历史变了时换成新的第一页 | 通过 | 外部新提交后顶端出现「149212e3 c66-r3-external」，回到 50 行，详情清掉；外部 `checkout other` 后列表换成 other 的历史 | `ax/r3-a-after-commit.tsv`、`ax/r3-b-after-checkout-other.tsv` |
| R-4 显式刷新不变 | 通过 | 点「刷新提交历史」后回到 50 行，详情清掉 | `ax/r4-*.tsv` |
| R-5 分支不闪且会更新 | 通过（尽力采样） | 后台每约 0.31 秒写一次 `.git/config`、共 130 次期间，12 次快照（间隔 0.07～0.44 秒）里分支行都在，三种加载文字都是 0 次；外部新建 `new-108` 后出现，删除后消失 | `ax/r5-loop-*`、`ax/r5-b-branch-created.tsv`、`ax/r5-c-branch-deleted.tsv` |
| R-6 不回退抽查 | 通过 | 新分支名文字在文件事件后仍在；未跟踪文件出现；index 写坏时显示读取失败且分支、历史不显示，恢复后回来 | `ax/r6-*.tsv`、`r6-disk.txt` |
| R-7 读取失败恢复后与面板操作后 | 只记现状 | 两种情况下列表都回到 50 行，详情和 diff 被清掉 | `ax/r6-f-recovered.tsv`、`ax/r7-*.tsv` |

R-1 第①步只改 `.git/config` 没有可见变化；它确实触发了重读是推断，依据是第一轮同样的操作会清掉详情。

## 新观察（未修）

1. **面板操作之后，提交历史回到第一页并清掉详情；操作没有执行（「未启动」）时也一样。** 面板操作之后的刷新走 `gitTreeView` 的 `refresh`，仍会先清空 Git 状态，分支与历史随之卸载再挂载。这是票 108 备注②记下的、本次范围之外的入口（手动刷新同理），是否也保留由用户决定。
2. **index 读取失败再恢复后，新分支名输入框里的文字丢失**，提交信息还在。读取失败时不显示旧状态是既有决定（票 103／106），BranchPicker 在失败期间被卸载。
3. **Run 列表跨会话显示，会同时出现两个「第 1 轮」。** 审阅区只列本会话的批次，标题不会冲突；在 Run 列表里单看轮次分不出会话。与票 109 实现者的备注是同一件事。

## 限制

- 109-2 的 `#2` 未验证。108-1、108-5、R-5 的「不闪」受 AX 采样间隔限制，一次快照要走完整个 AX 树，更短的闪动采不到。
- 第二轮 launch 的退出码没有记下：作为 stdin 的 `tail -f /dev/null` 让后台任务一直挂着，执行者用 TaskStop 停了它；应用本身经 ⌘Q →「确认退出并停止活动」正常退出，`app.log` 末尾是「应用已关闭 Gateway 控制面」。
- 前台键入吞过首字符，证据里原样保留。
- 结论由两名执行者各自观察并回读磁盘得出。记录者按两轮的 `RESULT.md` 整理，抽查了 109-1、108-1、108-2、108-4、R-1…R-5 的 AX 转储，没有逐条复核全部证据。

## 退出与锁

两轮结束时都核对过（各自的 `exit-check.txt`）：没有残留的 durio-desktop、durio-supervisor、gateway 或假上游进程；隔离数据区的 `durio.lock` 没有被持有；`/tmp/durio-check-*` 短链接已删除；夹具仓库的 `.git/config` 与 index 已复原；cmux 会话已结束；被测 worktree `git status` 干净、HEAD 未变。

## 用户裁定（2026-11-23）

用户回复「都按建议，继续」，接受 108、109，并批准协调者对「新观察」的建议：

- 第 1 条（面板操作之后提交历史回到第一页并清掉详情）：开为[票 112](../../../issues/112-panel-operation-reread-keeps-git-status.md)并批准实施；手动「刷新」按钮维持现状。
- 第 2 条（index 读取失败再恢复后新分支名丢失）：不做，记为现状。
- 第 3 条（Run 列表跨会话显示两个「第 1 轮」）：不做，记为现状。
