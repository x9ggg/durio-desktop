# P2 跟进票 101–107 原生界面验收（2026-11-20）

在集成分支 `int/p2-followups-101-107` 的开发构建上，对 101–107 的验收条目逐条做了原生界面验收。没有发现违反验收条目的缺陷。未验证的条目有：102-2、107-2c，105 已在点击前禁用按钮，正常操作产生不了这两种情形，属预期；102-1 的隔离自检未通过子情形，原生环境构造不出来；105-3 账户层缺身份，按要求不改 `~/.gitconfig`，由自动用例覆盖。101-4 是在隔离 core.db 里模拟构造的。界面上的新观察列在「新观察」一节，都没有修。

## 被测对象与环境

- 源码：`int/p2-followups-101-107` `38e9bc2b8`（native-int worktree，detached HEAD，结束时 git status 干净、HEAD 未变）。
- 构建：开发构建，A 段经 heavy.sh 运行 `deliveries/50-edit-and-save/scripts/desktop-check.sh build`，exit 0；B 段复用同一产物，开始和结束时各核对一次 sha256，都一致。`target/debug/durio-desktop` sha256 `18e027903b2c1a79a91fb159b707d4d14b53fc65de9618f40004c8280c9da03b`，`target/debug/durio-supervisor` `ae4b5017f2ed7d605d24e9046e8f5be59b262c8a70af80a443efffa948593a32`。ad-hoc debug 构建，不代表 Tier A。
- 隔离：两段各用 `/private/tmp/durio-p2fu-native/<段>/` 下的隔离 HOME、数据区与夹具仓库；B 段的假远端是同目录下的 `remote.git`。seed 与 launch 都经 heavy.sh。外部 git 操作都带 `-c user.name=fixture`；B 段只改过夹具仓库的 `.git/config`，结束前已复原。没有读写默认应用数据区、Keychain、证书或签名，没有改 `~/.gitconfig`，没有推送。
- 模型：A 段的 Run 用 `DURIO_MODEL_*` 开发接缝指向本机假上游 `scripts/fake-upstream/serve.mjs`（127.0.0.1:47641），凭证是合成的，假上游共收到 10 条请求。B 段没有启动假上游，也没有派发 Run。没有调用真实模型。
- 环境补救：native-int 树缺少 `packages/gateway/node_modules`，A 段第一次启动时 Gateway 在握手前退出（`ERR_MODULE_NOT_FOUND @durio/protocol`），应用进入降级模式。在该树执行 `pnpm install --frozen-lockfile --offline` 后重启，Gateway 正常连上；锁文件未变，git status 干净。
- 驱动：cmux-cua。两段串行，每段由一名只做验收的执行者负责：A 段验 101、103、106，B 段验 102、104、105、107。

`EVIDENCE/` 指 `/Users/nineofour/Durio-artifacts/p2-followups-101-107/native-20261120/`。两段共 154 个证据文件（seg-a 76、seg-b 78），包括 AX 文本转储、截图、磁盘与 git 回读、应用日志和假上游请求。清单 `EVIDENCE/evidence-sha256.txt` 的 sha256 为 `a3f6abe7ded057accb0b0e31ca1250da7bf503187a904f0bf95545f1492df84e`。每段的执行者原始结果在 `EVIDENCE/seg-a/RESULT.md` 和 `EVIDENCE/seg-b/RESULT.md`。下表中的证据路径都相对于 `EVIDENCE/`。

## 结果

### 票 101

| 条目 | 结论 | 界面原文 | 证据 |
| --- | --- | --- | --- |
| 1 内容相同、对象被替换的普通文件照常恢复并给说明 | 通过（修改类改动） | 「durio-marker.txt · 已恢复（该路径上的对象在批次之后被替换过，内容仍是批次结果）」 | `seg-a/shots/101-1b-precheck.png`、`seg-a/shots/101-1c-restored.png`、`seg-a/101-1-disk-*.txt` |
| 2 符号链接身份不同仍暂缓，原因如实，不出现「读取失败」 | 通过 | 「link · 冲突：该路径上的对象在批次之后被替换过，不是批次写出的那个对象」 | `seg-a/ax/101-2d-held.tsv`、`seg-a/shots/101-2*.png`、`seg-a/101-2-disk-*.txt` |
| 3 内容不一致仍按冲突暂缓 | 通过 | 「durio-marker.txt · 冲突：批次结果之后又有改动（现在：文件 · 34cd4b2b763a · 8 字节）」 | `seg-a/ax/101-3d-after-click.tsv`、`seg-a/shots/101-3d-held-changed.png`、`seg-a/101-3-disk-*.txt` |
| 4 没有保存身份的历史批次，行为不变 | 通过（模拟构造） | 「durio-marker.txt · 冲突：结果未确认：读取失败：历史批次没有保存此对象的身份」 | `seg-a/101-4-db-simulation.txt`、`seg-a/ax/101-4e-legacy-held.tsv`、`seg-a/shots/101-4e-legacy-held.png` |

- 条目 1：外部切到 other 再切回 main，文件 inode 改变。恢复前预检明示「HEAD 与捕获时不同」，确认后磁盘回到 MARKER。内容相同、身份不同的新建或重命名文件仍暂缓，这一点待用户裁定，见票 101 Comments，本次没有构造这种情形。
- 条目 4：原生界面构造不出旧批次。做法是退出应用后，在隔离数据区的 core.db 里把该批次结果检查点的 `checkpoint_entry.object_identity` 置为 SQL NULL（旧库就是这样表示的），再重启并恢复。显示的原因与 101 实现前的代码一致。第一次模拟时误把这一列写成 JSON 文本 `"null"`，审阅区报「读取审阅记录失败：…invalid type: null…」。这是模拟写错了，产品不会写出这种值，所以不算缺陷（`seg-a/app-launch3-json-null.log`）。

### 票 102

| 条目 | 结论 | 界面原文 | 证据 |
| --- | --- | --- | --- |
| 1 环境前提未满足时发起写操作，留「未启动」，git 不运行，仓库不变 | 工具链未登记：通过；隔离自检未通过：未验证（原生不可构造） | 「结果 Git 操作未启动：项目工具链未登记或与登记不一致，未启动 HEAD main @ab69f316 → main @ab69f316」 | `seg-b/ax/102-1b-stage-unregistered.tsv`、`seg-b/ax/102-1d-branch-unregistered.tsv`、`seg-b/102-1a-before-disk.txt` → `seg-b/102-1d-after-branch-disk.txt` |
| 2 缺作者身份的提交留「未启动」 | 未验证（属预期：105 已在点击前禁用按钮） | 「缺少提交者身份（user.name）；请在账户 Git 配置（~/.gitconfig）或仓库配置中设置」，按钮置灰，点击后不产生记录 | `seg-b/ax/105-1d-after-click.tsv`、`seg-b/ax/102-2a-stale-click.tsv` |
| 3 输入校验类拒绝不留记录，界面给原因 | 通过 | 「分支名「xbad..name」不合法」「分支「other」已存在」「请填写提交信息」 | `seg-b/ax/102-3a-invalid-name.tsv`、`seg-b/ax/102-3b-existing-name.tsv`、`seg-b/ax/102-3d-empty-msg-click.tsv` |
| 4 规则写入票 100 Comments | 通过（文档核对） | — | 票 100 Comments 中 2026-11-19「票 102 规则」一条 |

- 条目 1：暂存和创建分支各留一条记录，前后 index sha256、HEAD、分支都没变，也没有生成新分支。
- 条目 2：执行者还试过抢在刷新之前点击，以构造过期请求：先在外部把 user.email 置空，随即点击。结果刷新先到，按钮已被禁用，请求没有到达宿主。

### 票 103

| 条目 | 结论 | 界面原文 | 证据 |
| --- | --- | --- | --- |
| 1 Git 读取失败时不显示上次面板结果 | 通过 | 失败前显示「Git 操作已完成」，失败时只显示「Git 读取失败：…」 | `seg-a/ax/103-1c-staged-note.tsv` → `seg-a/ax/106-1-index-17b.tsv` |
| 2 外部造成 HEAD 或分支变化后旧结果不显示 | 分支变化：通过；同分支 HEAD 移动：旧结果仍显示，与待裁定项①一致 | 外部 `git checkout other` 后「Git 操作已完成」消失，分支显示 other；同分支外部提交（7a85a7b）后「Git 操作已完成」仍在 | `seg-a/ax/103-1b-staged.tsv` → `seg-a/ax/103-2-after-external-switch.tsv`；`seg-a/ax/103-2b-same-branch-commit.tsv` |
| 3 恢复结果提示只在所属批次上，切换批次或会话后不显示 | 通过 | 点「新任务」后显示「请选择一个 Run，或发送新任务，查看本会话批次改动。」，没有恢复提示 | `seg-a/ax/101-2d-held.tsv`、`seg-a/ax/101-3-run3a-done.tsv`、`seg-a/ax/103-3a-new-task-before-send.tsv`、`seg-a/ax/101-3d-after-click.tsv` |
| 4 「让 durio 解决」预填提示在发送或清空草稿后消失 | 通过 | 「已填入当前会话的输入框，可编辑后发送，或清空草稿取消。」清空和发送后都消失 | `seg-a/ax/103-4b-prefill.tsv`、`seg-a/ax/103-4c-after-clear.tsv`、`seg-a/ax/103-4d-prefill2.tsv`、`seg-a/ax/103-4e-after-send.tsv` |

### 票 104

| 条目 | 结论 | 界面原文 | 证据 |
| --- | --- | --- | --- |
| 1 分支创建、切换、跟踪被拒的原因显示在 BranchPicker 处 | 通过 | 「切换会覆盖这些未提交的文件，Git 已拒绝切换；工作区与暂存区未改动。」显示在「分支 · main」标题下，CommitBox 下面没有 | `seg-b/ax/102-1d-branch-unregistered.tsv`、`seg-b/ax/102-3a-invalid-name.tsv`、`seg-b/ax/104-1b-switch-refused.tsv`、`seg-b/ax/104-1e-track-refused.tsv` |
| 2 暂存、取消暂存、放弃、标记已解决被拒的原因显示在改动列表处 | 通过 | 「Git 操作失败（退出码 128）fatal: Unable to create '…/.git/index.lock': File exists.…」显示在状态头与分组之间 | `seg-b/ax/102-1b-stage-unregistered.tsv`、`seg-b/ax/104-2b-unstage-failed.tsv`、`seg-b/ax/104-2c-discard.tsv`、`seg-b/ax/104-2d-resolve-failed.tsv` |
| 3 工具链登记成功后「项目工具链未登记…」不再显示 | 通过（切走窗口再回来也一样） | 登记 Homebrew node、npm 后提示消失，只在操作记录的两条历史里保留 | `seg-b/ax/104-3a-before-register.tsv` → `seg-b/ax/104-3d-registered.tsv` → `seg-b/ax/104-3e-after-refocus.tsv` |
| 4 提交被拒的原因仍在 CommitBox | 通过 | 「Git 操作失败（退出码 1）seg-b pre-commit hook: refusing on purpose」显示在「提交已暂存改动」下方 | `seg-b/ax/107-2c-after-hook.tsv`、`seg-b/ax/105-1c-name-msg.tsv` |

### 票 105

| 条目 | 结论 | 界面原文 | 证据 |
| --- | --- | --- | --- |
| 1 缺姓名或邮箱时，点击前显示缺哪一项和去哪里设置，按钮不可用 | 通过（仓库层 user.name、user.email 各一次） | 「缺少提交者身份（user.name）；请在账户 Git 配置（~/.gitconfig）或仓库配置中设置」 | `seg-b/ax/105-1b-empty-name-refocus.tsv`、`seg-b/ax/105-1c-name-msg.tsv`、`seg-b/shots/105-1d-after-click.png`、`seg-b/ax/105-1e-empty-email.tsv` |
| 2 补上配置、切回窗口后原因消失，面板不闪 | 通过（尽力采样） | 原因消失，按钮恢复可用，已填信息保留；各次采样中各分区都在，没有出现「Git 读取失败」 | `seg-b/ax/105-2a-restored-s1.tsv`、`seg-b/ax/105-2a-restored-s2.tsv`、`seg-b/ax/105-2b-email-restored-no-focus.tsv`、`seg-b/ax/105-2c-focus-sample-*.tsv`、`seg-b/ax/105-2e-restore-sample-*.tsv` |
| 3 账户层缺身份 | 未验证（按要求不改 `~/.gitconfig`，由自动用例覆盖） | — | — |
| 4 有身份时行为不变 | 通过 | 按钮可用，提交成功（9f041bd、合并提交 5c233a2） | `seg-b/ax/107-1c-after-success.tsv`、`seg-b/ax/107-3e-after-merge-commit.tsv`、`seg-b/107-1b-after-success-disk.txt` |

- 条目 2：仓库 `.git/config` 改动后，不切窗口也会经文件事件刷新，所以切回窗口并不是原因消失的唯一途径。AX 采样间隔约 0.2～0.5 秒，更短的闪动采不到。

### 票 106

| 条目 | 结论 | 界面原文 | 证据 |
| --- | --- | --- | --- |
| 1 原地写入 17 字节，原因不说文件不存在 | 通过 | 「Git 读取失败：index 文件内容无效：'…/.git/index' 只有 17 字节，短于 Git index 的最小长度; class=Index (10)」 | `seg-a/106-1-disk.txt`（inode 不变，17 字节）、`seg-a/ax/106-1-index-17b.tsv`、`seg-a/shots/106-1-index-17b.png` |
| 2 读取失败时不显示旧状态 | 通过 | 改动区只剩失败行，分组、CommitBox、分支、历史都不显示；恢复 index 后状态回来 | `seg-a/ax/106-1-index-17b.tsv`、`seg-a/ax/106-4-recovered.tsv` |
| 抽查 正常长度（638 字节）的 index 设为 chmod 000 | 原因没有说「太短」，符合 S2 | 「Git 读取失败：failed to read index: '…/.git/index' no longer exists; class=Index (10)」 | `seg-a/106-3-disk.txt`、`seg-a/ax/106-3-index-chmod000.tsv` |

### 票 107

| 条目 | 结论 | 界面原文 | 证据 |
| --- | --- | --- | --- |
| 1a 提交成功后输入框清空 | 通过 | 输入框为空，下方显示「Git 操作已完成 [main 9f041bd] xseg-b identity probe EDITED-DURING」；合并提交后同样清空 | `seg-b/ax/107-1c-after-success.tsv`、`seg-b/ax/107-3e-after-merge-commit.tsv` |
| 1b 合并进行中预填 git 准备的信息 | 通过 | 输入框预填「Merge branch 'other'」，与 `.git/MERGE_MSG` 首行一致，提交后得到合并提交 5c233a2 | `seg-b/ax/107-3b-merging.tsv`、`seg-b/ax/107-3c-resolved.tsv`、`seg-b/107-3a-merge-conflict-disk.txt` |
| 2a 提交失败（pre-commit hook）时保留已填信息 | 通过 | 失败后输入框仍是原信息，HEAD 不变 | `seg-b/ax/107-2c-after-hook.tsv`、`seg-b/ax/107-2f-run3-after.tsv`、`seg-b/107-2c-after-hook-disk.txt` |
| 2b 刷新期间继续编辑的内容不被覆盖（评审修复 S3） | 只验证到失败之后的时段 | 失败、刷新之后追加的「 EDITED-DURING」仍在；提交进行中界面显示「Git 操作正在进行」，输入框不可编辑 | `seg-b/ax/107-2c-after-hook.tsv`、`seg-b/ax/107-2e-run3-during.tsv`、`seg-b/shots/107-2d-run2-after-hook.png` |
| 2c 未启动时保留已填信息 | 未验证（属预期：105 已禁用按钮；工具链未登记时，提交之前的暂存就已被拒） | — | 同 102 第 2 条 |

- 2b：hook 先 sleep 6 秒再失败。提交进行中输入框不可编辑（`GitCommitBox.tsx` 设了 `disabled={working}`），两次在运行中键入的内容都没有进入输入框。这些内容是根本没写进去，不是被覆盖了。

## 新观察（未修）

A 段（`seg-a/RESULT.md`）：

1. **不可读的 index 仍被说成「no longer exists」。** 对正常长度的 `.git/index` 执行 chmod 000，界面原因见 106 抽查一行；文件其实存在，只是没有读权限（外部 git 报 `index file open failed: Permission denied`）。S2 的取舍是正常长度时保留 libgit2 的原因，所以不算 106 失败，但用户看到的原因仍然不实。
2. **读取恢复后旧面板结果重新出现。** 暂存后显示「Git 操作已完成」，把 index 写坏后它被隐藏；恢复 index 且 HEAD 不变后，它又显示出来（`seg-a/ax/106-4-recovered.tsv`）。这符合「只在读取失败时隐藏」的实现，记为现状。
3. **两个批次都标「Change Batch #1」。** 同一会话里不同 Run 的批次都这样标（`seg-a/shots/101-2a-batches.png`），是票 109 的已知问题，仍然存在。

B 段（`seg-b/RESULT.md`）：

1. **票 100、102、105 的 Comments 引用的函数已经不存在。** 这些 Comments 写判定在 `git_panel.rs::recorded_refusal`，集成分支上已经搜不到这个函数。评审修复 T3（`67943453b`）之后，判定在 `Environment::hand_over`。本次已在三张票各追加一条更正 Comment。
2. **最终判为「未启动」的面板写操作，也会先拉起一个执行监督器进程组再回收。** 工具链未登记时暂存或创建分支，`app.log` 都会多出「执行监督器进程组 … 收束」。原因是 `dispatch` 先拉起监督器得出隔离自检结果，然后才核对工具链。git 确实没有运行，index、HEAD、refs 都没变，不违反验收，记为现状。
3. **CommitBox 和改动列表里的旧结果文字会残留，与 A 段观察 2、103 待裁定项①同类。** 外部删掉 `.git/index.lock` 之后，改动列表仍显示上一次的「…index.lock: File exists」（`seg-b/ax/105-1b-empty-name-refocus.tsv`）；外部提交并开始合并之后，CommitBox 仍显示「Git 操作已完成 [main 9f041bd] …」（`seg-b/ax/107-3b-merging.tsv`）。

另记 A 段的环境问题（native-int 树缺 gateway 依赖，已补，见上文「环境补救」）。B 段一处是已接受的取舍，没有单独构造：工具链不可执行期间派发前被拒的结果，在登记后一并清除（104 备注③）。

## 限制

- 102-1 隔离自检未通过、102-2、105-3、107-2c 未验证，原因见上表。101-4 用隔离 core.db 模拟旧批次，不是真实旧库升级。101-1 只覆盖修改类改动。107-2b 只验证到失败之后的时段。105-2 的「不闪」受 AX 采样间隔限制。
- 前台键入有时会吞首字符：分支名 `feat-a` 落成了 `eat-a`，证据里原样保留。
- B 段为了让 durio 失去焦点，执行过一次查询 System Events 的 osascript，AppleEvent 超时（-1712），可能弹出过「自动化」授权对话框。执行者没有处理任何 TCC 弹窗，之后改用 `open -a Finder`。桌面上有没有遗留的授权对话框，需要协调者确认。
- 结论由两名执行者各自观察并回读磁盘得出。记录者按两段的 RESULT.md 整理，没有逐条复核证据。

## 退出与锁

- A 段三次启动、B 段一次启动，都经界面 ⌘Q →「确认退出并停止活动」正常退出。
- 两段的 `exit-check.txt` 都确认：没有残留的 durio-desktop、durio-supervisor 或 gateway 进程；heavy 锁和隔离数据区的 `durio.lock` 都没有被持有；`/tmp/durio-check-*` 短链接已删除。A 段的假上游已停止。B 段结束时两个产物的 sha 不变，native-int 树干净、HEAD 仍是 `38e9bc2b8`。cmux 会话都已结束。

## 用户裁定（2026-11-23）

用户回复「都按推荐」，批准协调者对「新观察」的推荐：

- A 段第 1 条（不可读的 index 被说成「no longer exists」）：开为[票 111](../../../issues/111-unreadable-index-reason-text.md)。
- A 段第 2 条、B 段第 3 条（旧结果文字重新出现或残留）：与票 103 待裁定项①合成[票 110](../../../issues/110-panel-result-outlives-its-repository-state.md)。
- A 段第 3 条：属票 109，已批准实施。
- B 段第 1 条：三票的更正 Comment 已在 2026-11-20 追加，无后续。
- B 段第 2 条（「未启动」的面板写操作先拉起再回收执行监督器进程组）：不做，记为现状。

「限制」一节提到的桌面上可能遗留的「自动化」授权对话框，至今没有人确认过。
