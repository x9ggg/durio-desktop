# P2 Git 原生界面验收（2026-11-18）

用户在接受并合入 `main` 之后要求「做原生界面验收」。十五个场景里十四个半在真实界面上走通并与磁盘回读一致；场景 6 的「缺作者身份」在原生环境里构造不出来，记为未验证，保留自动证据。没有发现违反票 41 Q9 结果的缺陷；界面上的不一致现象列在「观察」一节，都没有修。

## 被测对象与环境

- 源码：`main` `fd6ab757ae423bb7fa9ce7125643746b4ff4c811`（产品代码与通过完整 `pnpm check` 的候选 `b20e2293b` 相同）。
- 构建：开发构建（P2 清单规定被测构建＝开发构建），经 heavy.sh 运行 `deliveries/50-edit-and-save/scripts/desktop-check.sh build`，exit 0。`target/debug/durio-desktop` sha256 `f3e5a0f6a86cba2efd097889c4149c4ddd028067e4fe95d95702d9fbd726df4a`，`target/debug/durio-supervisor` `1fb520c9efbdb59988f856a4a705c6eb9a385c06a4de64ed952417301e225a2a`。ad-hoc debug 构建，不代表 Tier A。
- 隔离：每段各用 `/private/tmp/durio-p2git-native/<段>/` 下的隔离 HOME、数据区与夹具仓库；`desktop-check.sh seed` 预置 Workspace，`launch` 经 heavy.sh 启动并在应用存活期间持锁。没有读写默认应用数据区、Keychain、TCC、证书或签名，没有推送。
- 模型：涉及 Run 的场景用 `DURIO_MODEL_*` 开发接缝指向本机假上游 `scripts/fake-upstream/serve.mjs`（端口 47613、47631），合成凭证经环境变量传入。没有调用真实模型。
- 驱动：cmux-cua。四段串行，每段一名只做验收的执行者，各自 ⌘Q 正常退出并核对进程与锁。
- 账户 Git 配置：应用按账户记录的 `pw_dir` 读取真实主目录的 Git 配置，不受 `HOME` 环境变量影响。验收没有读也没有改它；面板与 Run 的提交作者因此是用户真实身份。
- 前置：面板 Git 写操作与 Run 的工具调用要求先登记项目工具链；各段都经界面「发现工具链」登记了 Homebrew 的 node 与 npm（只写隔离数据区）。

`EVIDENCE/` 指 `/Users/nineofour/Durio-artifacts/p2-git-86/native-20261118/`。四段共 394 个证据文件（AX 文本转储、截图、git 回读、应用日志、假上游请求），清单 `EVIDENCE/evidence-sha256.txt` 的 sha256 为 `6942ea887606de8df55a9cd5401a0565eb13d7df715b1268f823104b4eaa2827`。构建日志在 `EVIDENCE/build.log`。

## 结果

| 场景 | 结论 | 段 | 界面上确认到的要点 |
| --- | --- | --- | --- |
| 1 已暂存与未暂存并存 | 通过 | part1 | 「已暂存 · 1」「未暂存 · 1」「未跟踪 · 1」分开；同一文件两组都在并标「部分暂存」；两个 diff 分别标「index 对 HEAD（已暂存）」「工作区对 index」，内容与 `git diff --cached`／`git diff` 一致 |
| 2 hook／filter／fsmonitor | 通过 | part1 | 自动刷新、手动刷新、两种 diff、外部改文件后重读、重启后打开，哨兵目录始终为空；最后用外部 `git status`／`git diff` 触发出 5 个哨兵，证明配置有效 |
| 3 状态读取失败 | 通过 | part1 | 写坏 `.git/index` 或 `.git/HEAD` 后显示「Git 读取失败：…」，分组、字母、分支名、CommitBox、分支区、历史全部消失；恢复后状态回来 |
| 4 外部部分暂存后提交 | 通过 | part2 | 提交只含已暂存的那一处；工作区另一处修改仍未暂存；其它文件不变；「操作记录」记下前后位置 |
| 5 待审阅文件与未保存缓冲 | 通过 | part3b | CommitBox 提示「1 个将提交的文件仍待审阅；提交不会接受这些改动。」并列出未保存缓冲；提交内容是磁盘版本；提交后该文件仍「待审阅」；未保存缓冲保留、未写盘 |
| 6 hook 失败、缺身份、强制签名 | 6a、6b 通过；6c 未验证 | part2 | hook 失败与签名失败都显示 git 原始输出，index 与 HEAD 不变，「操作记录」记为失败，界面没有绕过入口。缺身份原生不可构造（账户配置读自真实主目录且有身份） |
| 7 创建分支与切换被拒 | 通过 | part2 | 创建后 status、diff、cached 逐字相同；切换被拒时列出阻塞文件，只给「取消」「先去提交」，工作区与 index 不变；不冲突的切换把未提交改动带过去 |
| 8 未收束写入 Run | 通过 | part3a | Run 进行期间切换分支与「中止…」置灰并说明「Agent 或恢复正在写入这个 Workspace，暂不能…」；Run 收束后恢复可用 |
| 9 切换分支后 | 通过 | part2、part3b | 干净缓冲重载；脏缓冲标「未保存（磁盘已改变）」并给三个选项，未写盘也未丢弃；待审阅读到新磁盘版本；另一 HEAD 上恢复时预检明示「捕获时：…；当前：…。HEAD 与捕获时不同。…」，冲突时「整批暂缓：没有写入任何文件」，不冲突时只还原工作文件、index 保留 |
| 10 merge／rebase 冲突 | 通过 | part1 | 状态头「main · 合并进行中 · 4 个文件有合并冲突」「游离 HEAD @… · 变基进行中 · 2 个文件有合并冲突」；「合并冲突」组逐个标类型，二进制与一方删除的文件标「需在终端或由 Agent 处理」；文件树标 `X` |
| 11 手动解决 | 通过 | part1、part2 | 三个块级动作结果正确且可 ⌘Z 撤销；残留标记时「标记为已解决」先警告，取消不暂存、确认才暂存；merge 经 CommitBox 完成；rebase「继续」完成；「中止」确认后与开始前逐行一致，「取消」不改变任何东西 |
| 12 让 durio 解决 | 通过 | part3b | 预填可编辑指示并带「Git 合并冲突（发送时快照）」附件；写入进入待审阅批次，基线是带标记版本；index 与 `MERGE_HEAD` 不变；整批拒绝后文件 SHA-256 与带标记版本一致；系统指示里的四项约定只出现在这次带附件的 Turn |
| 13 Run 的 Git 效果与标记 | 通过 | part3a | 三个 ToolCall 分别显示新提交、分支切换与新建、历史改写，SHA 与 reflog 一致；Run 期间的提交带「durio · 跳到 Run 与 ToolCall」，点击选中该 Run 并高亮对应 ToolCall；夹具提交不带标记 |
| 14 归属不确定与未采集 | 通过 | part3a | Run 期间面板提交后该 ToolCall 标「归属不确定」，面板提交不带标记，之后不重叠的 Run 不再标；探针写坏 `.git/HEAD` 后显示「Git 效果未采集：…」，工具结果保留 |
| 15 系统指示含 Git 约定 | 通过 | part3a | Trace 的请求原文与假上游收到的请求都含「Unless the user explicitly requests it in this Task, do not commit, switch or create branches, rewrite history, or push.」 |

场景 12、15 只证明约定已送达，不证明真实模型遵守。

## 观察（未修；2026-11-18 已开为跟进票）

用户要求九条都开票：第 1 条 → [101](../../../issues/101-restore-after-branch-round-trip.md)，第 2 条 → [102](../../../issues/102-panel-refusals-in-operation-log.md)，第 3 条 → [104](../../../issues/104-panel-refusal-placement.md)，第 4 条 → [103](../../../issues/103-stale-panel-result-text.md)，第 5 条 → [107](../../../issues/107-commit-message-cleared-after-commit.md)，第 6 条 → [108](../../../issues/108-panel-sections-vanish-after-config-change.md)，第 7 条 → [106](../../../issues/106-git-read-failure-reason-text.md)，第 8 条 → [109](../../../issues/109-change-batch-label-collision.md)，第 9 条 → [105](../../../issues/105-commit-identity-reason-before-click.md)。票号按处理顺序排。

1. **切走再切回后，内容相同的批次仍不能恢复，原因文字不准。** 批次捕获后切到另一分支再切回，文件内容与批次结果相同，恢复仍「整批暂缓」，原因写「冲突：结果未确认：读取失败：路径上的对象已被替换」。读取其实成功了，被拒是因为 checkout 换了文件对象。票 91 写「HEAD 不同本身不构成拒绝理由」；这里不是按 HEAD 拒绝，但效果是切过分支的文件都恢复不了（part3b）。
2. **被拒或未启动的面板操作，进不进「操作记录」不一致。** 提交失败、缺身份的「未启动」会进；工具链未登记的「未启动」、分支名非法或已存在的拒绝不进（part1、part2）。
3. **不属于提交的提示也显示在 CommitBox 下方。** 分支创建被拒、工具链未登记都在那里，不在对应控件附近；工具链提示在登记成功后仍留着，直到下一次操作结果替换它（part2）。
4. **操作结果文字会残留。** 外部切换分支后、Git 读取失败期间，CommitBox 下仍显示上一次的「Git 操作已完成 …」；恢复结果提示不随所选批次或新会话清除；「已填入当前会话的输入框…」在发送后不消失（part2、part3a、part3b）。
5. **提交成功后提交信息框不清空**（part2）。
6. **外部改 `.git/config` 后，提交、分支、历史、操作记录整块有一次短暂消失**，几秒后恢复（part2）。
7. **`.git/index` 被原地写坏时原因文字不准**：显示「… no longer exists …」，文件其实存在。旧状态确实没有显示（part1）。
8. **同一会话里两个批次都标「Change Batch #1」**（part3b）。
9. **仓库配置里 `user.name` 为空时，CommitBox 提交前没有不可用原因**，点击后才显示「Git 操作未启动：缺少提交者身份…」并留一条记录。这是探索性旁证，不等同于账户层缺身份（part2）。

另记两条事实，不是问题：提交历史只列当前 HEAD 可达的提交，界面已写明；`gpg.program` 指向 Workspace 之外的程序时被执行边界拒绝。

## 限制

- 只覆盖票 41 Q9 的十五个场景。linked worktree、嵌套仓库、子目录 Workspace、「初始化 Git…」、放弃改动、取消暂存、上游领先落后、历史分页与提交 diff、跟踪远端分支、cherry-pick 与 revert 的继续，都没有在原生界面上走。
- 场景 6 的缺作者身份未验证。「先去提交」按钮没有点；写入 Run 期间的「标记为已解决」只记了外观可用。
- 编辑器缓冲内容以截图和保存后的磁盘内容为准（Monaco 的 AX value 不随编辑更新）。前台键入会吞首字符，几条提交信息因此多或少一个字符，证据里原样保留。
- 结论由四名执行者各自观察并回读磁盘得出；协调者抽看了证据清单和一张截图，没有逐条复核。
- 证据里出现用户的真实 Git 作者名（来自提交对象），证据只在本机。
