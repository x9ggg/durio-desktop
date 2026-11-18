# P2 Git 86 最终交付报告

日期：2026-11-18（Asia/Shanghai）。由最终 merger 撰写，用户离线。父规格 [86](../../issues/86-p2-git-operations.md) 保持 open。87–100 共 14 张子票都已并入集成分支，并在本地技术关闭，等待用户接受。P2「Git 操作面」行是否通过由用户判定，本报告不改 [p2.md](../../../../docs/acceptance/stages/p2.md)。

`EVIDENCE/` 指 `/Users/nineofour/Durio-artifacts/p2-git-86/`。

## 1. 集成分支与最终候选

- 基线：`main` 的 `02d829fcc949dd50e8da2da94be84eb95ce50741`，开工前工作区干净。本轮没有写 main。
- 集成分支：`int/p2-git-86`。集成 worktree：`/Users/nineofour/Durio-desktop/.claude/worktrees/p2-git-86-integration`，只由 merger 写入。
- **最终候选**：`747f937638e639f29722740177c951fa81b1ad8b`，tree `54dc33c7fadfc637b213d7fb8d9d8e00e96bfdf5`。它是 94 偶发修复分支 `fix/86-flake-94-history` 合入 INT `a7dfdcc0e` 后的合并提交，INT 正常快进到这里。第 4 节的完整 `pnpm check` 就跑在这个提交上。
- **第二轮评审修复后的当前候选**：`b20e2293bf09cf795d012c9353e767fa4562e74a`，tree `785f45c0a5525b8b67e4082b29fec935ad1742af`（见第 11 节）。上一条的 `747f93763` 是第二轮之前的候选；第 2–8、10 节描述的是那个候选，没有改写。
- 候选之后只有本报告这一笔记账提交（只改 `.scratch/` 下的票据和交付文档，不改产品、测试或构建配置）。它的 HEAD 记在提交说明和最终回复里。

产品源码的演进：两轴评审候选 `88559eb7a` → 评审修复 `e38975556` → 测试夹具修复 `e97815f07`（只改 `apps/desktop/src-tauri/src/test_support/git.rs`）→ 最终候选 `747f93763`。

## 2. 14 张子票

全部 `State: closed`，`Resolution: completed（技术关闭，待用户接受）`。没有搁置或被阻塞的票。

| 子票 | 前置 | 状态 | 实现与集成提交 | 集成证据 |
| --- | --- | --- | --- | --- |
| [87 边界内的 Git 环境与 Agent Git 约定](../../issues/87-git-environment-and-agent-convention.md) | none | closed（技术关闭） | 产品 `33a327e0c`；诊断 `a1f22f185`；交回 `7e022bd32` | [87/MERGER](87/MERGER.md) |
| [88 Git 识别与文件树状态](../../issues/88-git-identification-and-tree-status.md) | none | closed（技术关闭） | 产品 `4595b66b9`；交回 `87ee8bc31`；整合 `2a239255d` | [88/MERGER](88/MERGER.md) |
| [89 编辑器里的冲突块](../../issues/89-editor-conflict-blocks.md) | none | closed（技术关闭） | 产品 `6b8cec79b`；清理 `2a9c3cab2`；交回 `ff0a5bb7d` | [89/MERGER](89/MERGER.md) |
| [90 未提交改动与 Diff 比较对象](../../issues/90-uncommitted-changes-and-diff-targets.md) | 88 | closed（技术关闭） | 产品 `2184ab90c`；交回 `a5da9770f`；整合 `4541715f4` | [90/MERGER](90/MERGER.md) |
| [91 批次与检查点的分支与 HEAD](../../issues/91-batch-capture-head-and-restore-precheck.md) | 88 | closed（技术关闭） | 产品 `932d5ff5b`；交回／整合 `9c1e57942` | [91/MERGER](91/MERGER.md) |
| [92 Git 效果记在 ToolCall 上](../../issues/92-git-effects-on-tool-calls.md) | 88 | closed（技术关闭） | 产品 `e597eb9ec`；交回 `374204aa7`；整合 `17bed633b` | [92/MERGER](92/MERGER.md) |
| [93 面板写操作：初始化、暂存、取消暂存、放弃](../../issues/93-panel-git-operations-init-and-staging.md) | 90 | closed（技术关闭） | 产品 `78961c09f`；交回 `ef071c93f`；整合 `ff5eeda2e` | [93/MERGER](93/MERGER.md) |
| [94 提交历史](../../issues/94-commit-history.md) | 90 | closed（技术关闭） | 产品 `0a73ba82f`；交回 `736224491`；整合 `76047883d`；夹具修复 `e97815f07` | [94/MERGER](94/MERGER.md)、[flake-94-history](flake-94-history/README.md) |
| [95 合并冲突的检测与呈现](../../issues/95-merge-conflict-detection.md) | 90 | closed（技术关闭） | 产品 `4cf4e8076`；交回 `de33f62aa`；整合 `34422e317` | [95/MERGER](95/MERGER.md) |
| [96 提交](../../issues/96-commit.md) | 87, 93 | closed（技术关闭） | 产品 `5b1bd7d66`；整合 `06a64d85e`；交回 `86c05ad5c` | [96/MERGER](96/MERGER.md) |
| [97 分支创建与切换](../../issues/97-branch-create-and-switch.md) | 93 | closed（技术关闭） | 产品 `d39a7302f`；整合 `00fd256b5`；游离 HEAD 提交用例 `ed84a4585` | [97/MERGER](97/MERGER.md) |
| [98 让 durio 解决合并冲突](../../issues/98-agent-assisted-conflict-resolution.md) | 95 | closed（技术关闭） | 产品 `ed1084fac`；交回 `15cefb658`；整合 `2fe439f6a` | [98/MERGER](98/MERGER.md) |
| [99 标记已解决、继续与中止](../../issues/99-resolve-continue-and-abort.md) | 89, 95, 96 | closed（技术关闭） | 产品 `99c8ccc21`；整合 `01caa266b`；交回 `4c36d9939` | [99/MERGER](99/MERGER.md) |
| [100 durio 标记与操作记录](../../issues/100-durio-commit-marks-and-operation-log.md) | 92, 94, 96 | closed（技术关闭） | 产品 `414ece7d7`；整合 `f6afbe281`；交回 `1c46de26b` | [100/MERGER](100/MERGER.md) |

评审修复：`fix/86-review-fixes`，产品／测试提交 `ccdf9a807`…`2c9986300`，文档 `e38975556`（[review-fixes/README](review-fixes/README.md)、[MERGER](review-fixes/MERGER.md)）。

## 3. 15 个场景

每条的证据以 [SCENARIOS.md](SCENARIOS.md) 为准，那里列出用例名和各票证据。下表是本报告核对后的结论。所有结论都是**自动层面**的：没有一条做过原生 UI 验收；12、15 只验证发出的实际请求，不验证真实模型是否遵守。

| 场景 | 结论 | 证据（交付目录，原件在 `EVIDENCE/<NN>/`） |
| --- | --- | --- |
| 1 已暂存与未暂存并存及各自 diff 标签 | 自动通过 | [90](90/MERGER.md) |
| 2 状态与 diff 不执行 hook／filter／fsmonitor | 自动通过 | [88](88/MERGER.md)、[90](90/MERGER.md) |
| 3 读取失败带原因、不显示旧状态 | 自动通过 | [88](88/MERGER.md) |
| 4 部分暂存后只提交 index，工作区余量保留 | 自动通过 | [93](93/MERGER.md)、[96](96/README.md)、[96 集成](96/MERGER.md) |
| 5 提交不改变待审阅、不含未保存缓冲 | 自动通过 | [96](96/README.md)、[96 集成](96/MERGER.md) |
| 6 hook／身份／签名失败：原始输出、index、记录 | 自动通过 | [87](87/MERGER.md)、[96](96/MERGER.md)、[评审修复 P-4](review-fixes/MERGER.md) |
| 7 创建分支保留未提交内容，切换被拒列阻塞文件 | 自动通过 | [97](97/README.md)、[97 集成](97/MERGER.md)、[评审修复 S-H3](review-fixes/MERGER.md) |
| 8 未收束写入 Run 时切换和中止被拒 | 自动通过 | [97](97/MERGER.md)、[99](99/MERGER.md)、[评审修复 P-2（接缝 ②）](review-fixes/MERGER.md) |
| 9 切换后缓冲／审阅刷新，另一 HEAD 恢复明示，冲突暂缓 | 自动通过 | [91](91/MERGER.md)、[97](97/MERGER.md) |
| 10 merge／rebase 冲突，含无标记类型 | 自动通过 | [95](95/MERGER.md) |
| 11 块级动作、标记警告、继续、中止 | 自动通过 | [89](89/MERGER.md)、[99](99/MERGER.md)、[评审修复 P-1](review-fixes/MERGER.md) |
| 12 辅助解决产出待审阅，可拒绝恢复，实际请求含四项约定 | 自动通过（不验证真实模型遵守） | [98](98/README.md)、[98 集成](98/MERGER.md) |
| 13 Run 的提交／切换／改写效果及历史跳转 | 自动通过 | [92](92/MERGER.md)、[94](94/MERGER.md)、[100](100/README.md)、[100 集成](100/MERGER.md) |
| 14 并发面板提交归属不确定，快照失败记未采集 | 自动通过（含已披露限制 A4） | [92](92/MERGER.md)、[100](100/README.md)、[100 集成](100/MERGER.md) |
| 15 普通 Run 实际系统指示含 Git 约定 | 自动通过（不验证真实模型遵守） | [87](87/MERGER.md) |

这些场景的用例都在第 4 节最终候选的完整 `pnpm check` 范围内。

## 4. 最终 `pnpm check`

在最终候选上经 `scripts/agent-checks/heavy.sh pnpm check` 跑了一次完整检查，**exit 0**，候选通过。

- 跑前：HEAD `747f93763`，tree `54dc33c7f`，工作区干净，可用空间 103,146,124 KiB（约 98 GiB，不少于 4 GiB）。跑后 HEAD、tree 不变，工作区仍干净。时间 2026-11-18T01:31:09Z–01:35:08Z（UTC）。
- 协议生成核对、`cargo fmt`／Prettier、文档检查（工作区干净，自动选择为 SKIP）、TypeScript 类型检查、Clippy `-D warnings` 都通过。
- Rust 合计 1258 passed／0 failed／26 个既有 ignored；desktop 541／541、Gateway 48／48、fixtures 145／145。
- 94 的偶发用例 `git_read::history_tests::history_pages_show_real_commit_metadata_without_duplicates_and_reject_changed_head` 这次 ok。只跑了一次，偶发修复的证据是第 5 节的修前／修后循环，不是这一次通过。
- 原件：`EVIDENCE/final-check/pnpm-check.log`（sha256 `f452fa511d3494d36a12c6de1f45efeeedac2d676490744a4370f68047981393`），身份与退出码在 `EVIDENCE/final-check/identity.txt`。

## 5. Code-review

- **初评**（候选 `88559eb7a`，基线 `02d829fcc`，排除 `.scratch`）：两名互不知情的 fresh 评审者，Standards 轴与 Spec 轴并行。Standards 轴报 4 条硬违规 S-H1..H4 和 8 类气味；Spec 轴没有发现明文违背，列出 4 条可疑 P-1..P-4。原文见 [FINDINGS](review-20261118-FINDINGS.md)。
- **协调者裁定的修复范围**：S-H1..H4、P-1、P-2、P-4 修复；P-3、气味和范围蔓延单列，不修。
- **修复**：一名 fresh 实现者在 `fix/86-review-fixes` 完成（S-H1 宿主统一判定会移动文件的动作；S-H2 未解决冲突只有一种判定；S-H3 可用性由宿主给出；S-H4 游离 HEAD 文案只定义一处；P-1 子目录 Workspace 的写操作由宿主判为不可用并引导打开仓库根；P-2 补经接缝 ② 的端到端用例；P-4 缺作者身份在派发前拒绝的同时留一条「未启动」失败记录）。行为变化都有有效 RED；P-2 首跑即通过的拒绝部分记为回归证据。44 个变更函数 CRAP 最高 9.0；变异 108 K＋2 等价，s04 超时未判定。fresh merger 审计成立，INT `e38975556` 完整 `pnpm check` exit 0（[review-fixes/MERGER](review-fixes/MERGER.md)）。
- **复核**（diff `88559eb7a...e38975556`，两轴）：7 条修复都消除了原问题，没有新的阻断缺陷，也没有降低测试。
- **94 偶发修复**（复核之后）：根因是测试夹具里 git 2.54 的后台自动维护与夹具后续提交并发，删掉最新提交对象。修复 `e97815f07` 只改夹具，让夹具的 git 调用关闭 `maintenance.auto`。修前 8 并行 5/200 失败，修后 0/400；完整 hook PASS。不是产品缺陷，未改产品（[flake-94-history](flake-94-history/README.md)）。这笔改动只在测试夹具，没有再派评审。

### 未修的可选建议（待用户决定）

初评「不修」一节：

- P-3：继续或终端在 Run 期间产生的提交带 durio 标记并标「归属不确定」，与 100 验收字面「用户在面板或终端做的提交不带标记」相反；由 100 A2 依 41 Q8 裁定，99 已披露。
- 范围蔓延（已有裁定）：92 的 BranchAdvanced 效果；91 的「同一提交、不同分支」提示；96 A2 宿主拒绝空提交信息。
- Standards 气味：HEAD 解析两套（`git_read/capture.rs` 与 `git_read.rs`）；「找仓库，找不到报不是 Git 仓库」重复约 9 处；`current_root`／`current_registered_root` 重复；状态读取失败文案两份；`branches.rs` 自建 `StatusOptions` 未排除 submodule；`GitPanelAction` 多处 match 与 `unreachable!`；`(root, workspace, nested)` Data Clump；`"GIT_CONFIG_GLOBAL"` 字面量耦合；`GitCapture` 两个 Option 与 `GitHead` 重叠；`panel.rs` 的 `(String,u32)` 元组；`cfg(test)` 计时 `eprintln!`。

复核提出的可选建议：

- `gitCommitView.ts:68` 的原因顺序与宿主 `git_panel.rs:385-387` 相反（两边都拒绝，行为无差）。
- `in_progress` 里的局部闭包 `reach` 遮蔽同名函数。
- `restoreGitView.ts:7` 的 `capture.head ?? ''` 内部兜底。
- `gitBranchView.ts:36-37` 的占用后缀文案与宿主 `local_unavailable` 两份副本。
- P-4 的界面文案「Git 操作未启动：…」与 41 Q9「记录为失败」字面不同，待用户确认。
- P-2 用例以 40×25ms 轮询等待写入归属释放，时限偏紧，有偶发风险。
- 协议 `movedFiles` 的注释不精确：被拒或未启动时也为 true（无害）。

协调者观察（不修）：产品在用户仓库里的 git 写入同样会触发 git 的后台维护，与在终端执行相同命令一致，属于 git 自身行为。

## 6. 自主裁定清单

每条的依据和证据在对应票的 `## Comments`，下面是摘要。

**协调者**

- 子 agent 型号：原始请求指定 gpt-6-astra／xhigh／fast；用户在 2026-11-18 接续轮明确改为 Claude Opus 5.5／medium，本轮全部子 agent 照此执行（[协调日志](coordinator-20261118-ACTIONS.md)）。
- 97 先集成、不关票；96 并入后补「游离 HEAD 下提交成功」用例再关。
- 接受 97 第八条与 96 A5 只有 GREEN、没有 RED：没有产品行为变化。
- 评审修复范围：修 S-H1..H4、P-1、P-2、P-4；P-3、气味、范围蔓延单列不修。
- 并行派诊断实现者调查 94 偶发，再做最终 pnpm check。

**各票**

- 87：账户 Git 配置沿 SupervisorHub 的账户目录解析 `.config/git/config` 与 `.gitconfig`（XDG→Global）；每次授权生成独立快照，`safe.directory` 只列已登记 Workspace 根；读取失败拒绝派发。
- 88：游离 HEAD 显示 8 位短 SHA；删除条目只读；75 ms 合并触发窗口；元数据损坏显示原因并清空旧状态；未初始化 submodule 按 gitlink 识别。评审修复 S-H4：游离 HEAD 文案只在 `gitTreeView.ts` 定义一次，按 41 Q2 写作「游离 HEAD @短 SHA」。
- 89：导航从光标循环到上一／下一完整块；「两者都保留」按当前后传入拼接；只识别行首标准长度一致的标记；嵌套区域整体不操作。
- 90：「本会话批次改动」「待审阅」按当前 Session 过滤；增加可独立选择的「批次结果检查点」比较对象。
- 91：捕获位置只存在代码检查点上；同一提交不同分支也提示两边分支；仓库被移除或读取失败时说明并照常预检；8 位短 SHA。
- 92：新提交取本地分支及 HEAD 的可达差集，快进单列「分支前移」；游离 HEAD 上提交统一写为「HEAD／分支变化」。
- 93：面板只跑一条系统 git，literal pathspec 加 `--`；外部 gitdir 不自动获得执行授权；放弃未暂存重命名只删新路径；测试只走三处接缝。评审修复 P-1：仓库根在上级时面板写操作由宿主判为不可用并引导打开仓库根。
- 94：按 HEAD 可达历史展示；每页 50 条，HEAD 变了拒绝续页。
- 95：冲突标 `X`；子目录冲突列表沿 Workspace 范围，操作类型属于 Repository。
- 96：A1 范围外已暂存内容或冲突在派发前拒绝并引导打开仓库根；A2 宿主拒绝空 index 与空白信息；A3 身份预检读取边界内 git 实际用的配置；A4 Workspace 内未解决冲突在派发前拒绝；A5 hook／签名失败等由 git 原生满足，只有 GREEN。评审修复 P-4：缺身份留一条「未启动」失败记录。
- 97：A2 名称／目标等在派发前判定；阻塞文件由读取模块计算；切换与跟踪取写入归属；未保存门控沿发送任务。A3 游离 HEAD 下提交只有 GREEN。评审修复 S-H3：BranchPicker 行可用性由宿主给出。
- 98：专用附件 `AttachmentRequest::GitConflicts`；四项约定只进带该附件 Turn 的系统指示；单附件上限与秘密编码前后核对。
- 99：A1 继续／中止可用性由宿主一处给出，按整个 Repository 门控；A2 MERGE_MSG 去注释预填；A3 解决结果与 HEAD 相同仍可提交完成合并；A4 残留标记按磁盘文本警告；A5 中止与切换共用写入归属，继续不取；A6 继续／中止不追加 `--`；A7 为三种新动作补操作记录名称。评审修复 P-2：补经接缝 ② 的端到端用例。
- 100：A1 操作记录的时间取法与「无变化」不列出；A2 durio 标记取自 ToolCall 的新提交效果，Run 期间终端提交照样带标记并标归属不确定；A3 交叠判定一处 SQL；A4（已披露限制）收束 pending 时交叠不延长；A5 跳转经窗口事件。

**待用户裁定的偏差与限制**

- 99 偏差 R1：继续／中止的 RED 是实现写完后临时换入桩源补得的。RED 本身满足有效定义，但「先写失败测试」的顺序没有遵守。
- 100 A4：面板命令收束 pending 时，归属交叠不延长到 `ended_at` 之后。
- P-3（见第 5 节）与 P-4 的文案。

## 7. 磁盘清理记录

协调者本轮没有因为磁盘不足做清理：每次重型检查前可用空间都远高于 4 GiB（本次最终检查前约 98 GiB）。

merger 在并入后正常回收了各来源 worktree（`git worktree remove`，不加 `--force`，分支保留，ignored 原件先保全到 `EVIDENCE/`）：87–100 各票的 worktree（97 回收了两次，第二次是接续补测重建的）、`86-review-fixes`，以及本次的 `86-flake-94-history`。各次的路径、HEAD、保全份数和空间变化记在对应 `<NN>/MERGER.md` 的回收一节和 [review-fixes/MERGER](review-fixes/MERGER.md)。本次回收见第 10 节。

## 8. 剩余缺口

- 历史失败，始终未定因（原件保留，不声称已修）：87 的一次完整检查缺输出；98 合并提交首次 hook 因 `dscl` `eDSInvalidReference` 失败；96 合入时一次 `free_port` 竞态失败。
- 评审修复的变异 s04（`supervisor.input(..., true)` 改为 false）超时，未判定，不计 K 也不计等价。
- 94 的历史 INVALID 索引 17 条原样保留：16 条无 receipt，1 条已有独立有效 K 并计入 43 项内。
- 评审修复 merger 记下的两处记账瑕疵（变异摘要路径与改名后目录不一致；Rust 第一轮 K 在补测前取得），不影响结论（[审计五](review-fixes/MERGER.md)）。
- 未验证：原生 UI 验收、真实模型／Provider 行为、真实 Keychain／签名身份／TCC、默认应用数据区。原始请求不授权这些操作，本规格的自动证据也不依赖它们。

## 9. 需要用户回来授权或裁定的事

- 把 `int/p2-git-86` 合并进 `main`；推送；同步 GitHub（按 `SYNC.md`）；开 PR。本轮都没做。
- 判定 P2「Git 操作面」行是否通过，并接受 14 张技术关闭的票。
- 裁定：99 偏差 R1；100 A4；P-3；P-4 文案；第 5 节的可选建议与范围蔓延项。
- 第二轮评审新增的裁定项（第 11 节）：子目录 Workspace 下面板写操作一律引导「打开仓库根」是否符合规格；「新提交」按可达差集计算时，Agent 合并进来的他人提交是否算新提交并带 durio 标记；孤儿面板记录在重启后的文字。

## 10. 本次 merger 行动

1. 核对 INT 在 `a7dfdcc0e` 且干净；flake 来源 `fix/86-flake-94-history` 在 `1cfd5be00`（基于 `e38975556`），只多 1 笔 INT 记账提交，双方没有重叠文件。
2. 在 flake 树把 INT `a7dfdcc0e` 合入，得到合并提交 `747f93763`（只带入文档）；INT `git merge --ff-only` 快进到它。
3. 固定最终候选 `747f93763`／tree `54dc33c7f`，经 heavy.sh 跑完整 `pnpm check`，exit 0（第 4 节）。
4. 检查结束后才写记账：票 94 的 Delivery record 追加偶发修复一行（State 不改）；票 86 只追加 Comments；重写本报告；把协调者 ACTIONS 与 FINDINGS 原件再复制覆盖到 `coordinator-20261118-ACTIONS.md`、`review-20261118-FINDINGS.md`。
5. 回收 `86-flake-94-history`：ignored 内容只有依赖、sidecars、构建产物和生成的 `src-tauri/gen`。两个诊断用测试二进制已在 `EVIDENCE/flake-94-history/bin/`（target 里现存的测试二进制 sha256 `d20b840f…` 与其中修后版本相同）；`gen/` 复制到 `EVIDENCE/flake-94-history/merger-ignored/`，并记下 ignored 清单和哈希。之后用正常 `git worktree remove` 删除，不加 `--force`，分支保留。详见提交说明与最终回复中的 worktree 清单。

## 11. 第二轮两轴评审与修复（2026-11-18，用户在线）

用户在候选 `d3f630f17` 上再次发起两轴评审（固定点 `main` `02d829fcc`，排除 `.scratch`，两名互不知情的评审者，不读上一轮结论），随后指示按协调者的推荐全部修复。

- **评审结论**：Standards 轴 2 条硬性违规（提交可用性在宿主与视图各判一遍且已不一致；Git 位置文案两种写法）、4 条判断题。Spec 轴 1 条部分实现、2 条实现有误、2 条可疑，没有范围蔓延，验收条款原文未被改写。
- **修复**：一名实现者在 `fix/86-review-fixes-2`（起点 `d3f630f17`）完成 F1–F6，逐条结论、证据、度量、变异、改动过的既有断言和限制见 [review-fixes-2](review-fixes-2/README.md)。F6（边界内 git 在缺身份时自行推断作者）在派发前由协调者用相同环境变量实测坐实。
- **审计与并入**：协调者读了全部产品 diff（32 个文件，+426／−100）和 F5、F6 的新用例；`8f94629a1` 之后只有文档提交。INT 以 `git merge --ff-only` 快进到 `b20e2293b`。本轮没有另派 merger，也没有再派评审者复核修复 diff。
- **完整检查**：INT `b20e2293b` 上经 heavy.sh 跑完整 `pnpm check`，**exit 0**。Rust 1262 passed／0 failed／26 个既有 ignored；desktop 543／543、Gateway 48／48、fixtures 145／145。原件 `EVIDENCE/final-check-2/pnpm-check.log`（sha256 `52800671edc35297b48554ecf5884bda8100a0f7831bdb80a9e798cd6c346650`）。
- **没有修、留给用户裁定**：
  - 评审 Spec (a)1：仓库根在上级时，暂存、提交、分支、继续、中止统一引导「打开仓库根」（上一轮 P-1 的修复）。票 86 §3 与票 93 没有给子目录 Workspace 留这个例外，而执行边界够不到上级 `.git`；两轮评审者读法相反。
  - 评审 Spec (c)2 即 P-3，没有新信息。
  - `git_read/observation.rs` 的「新提交」按可达差集计算：非快进合并带进来的他人提交是否算新提交并带 durio 标记，未核实、未改。
  - 第二轮修复的限制：孤儿面板记录重启后仍显示「结果尚未记下」；F1 连带的「能否暂存」分组仍是宿主与视图各一份；F5 没有加 `started_at` 上界。
- **未验证**：与第 8 节相同（原生界面、真实模型／Provider、真实 Keychain／签名身份／TCC）。本轮没有合并 main、没有推送、没有写 GitHub。

## 12. 用户裁定（2026-11-18）

用户回复「裁定项目都按你推荐」。协调者的推荐如下，经此批准；都是按现状接受，没有产品改动，各条写在对应票的 Comments。

- 子目录 Workspace 的面板写操作引导「打开仓库根」：接受，作为票 86 §3 的澄清（票 93）。
- P-3：Run 期间终端或「继续」产生的提交带 durio 标记并标「归属不确定」：接受（票 100）。
- 「新提交」含 Run 期间进入本地分支的他人提交，同样带标记：接受；由读代码确认，没有实跑（票 92）。
- 99 偏差 R1：接受，不要求重做（票 99）。
- 100 A4：接受为已披露限制（票 100）。
- P-4 文案「Git 操作未启动：…」：接受（票 96）。
- 合并 main、推送、同步 GitHub：协调者推荐暂不合并 main，本轮未做。15 个场景都还没有原生界面验收；P2「Git 操作面」行是否通过、14 张票是否接受仍由用户判定；GitHub 账号不可用时推送与同步保持 pending。

第 9 节里仍未裁定的只剩：P2 行是否通过与 14 张票的接受；合并 main／推送／同步的授权；第 5 节的可选建议与范围蔓延项；孤儿面板记录在重启后的文字。

## 13. 用户接受与本地合入 main（2026-11-18）

用户回复「接受，合并」。

- 87–100 共 14 张子票由用户接受；P2「Git 操作面」行在 [p2.md](../../../../docs/acceptance/stages/p2.md#结果) 记为通过。证据全部是自动证据，没有原生界面验收。
- `main` 从 `02d829fcc949dd50e8da2da94be84eb95ce50741` 以 `git merge --ff-only` 快进到 `int/p2-git-86` 的 `7a33cf31902999efe886b536f2fcd917f7b57117`（tree `4deab08919ae9433c7d067f085c410068419701d`），无冲突，合入后工作区干净。相对通过完整检查的候选 `b20e2293b`，`.scratch` 以外没有差异，复用第 11 节的完整 `pnpm check`。回读见 [main-merge.json](main-merge.json)。
- 之后在 `main` 上有一笔只改文档的记账提交。父规格 86 保持 open。未推送、未写 GitHub。

## 14. 原生界面验收（2026-11-18）

用户在合入后要求做原生界面验收。在开发构建（`main` `fd6ab757a`）上用隔离 HOME、本机假上游和 cmux-cua 分四段走完十五个场景：十四个半通过，场景 6 的缺作者身份原生不可构造、记为未验证。没有发现违反票 41 Q9 的缺陷；九条界面现象没有修，待用户决定是否开票。记录见 [native-20261118](native-20261118/README.md)。第 8、11、13 节里「没有原生界面验收」是各自写下时的事实。

## 行动日志位置

- 本轮协调日志：[coordinator-20261118-ACTIONS](coordinator-20261118-ACTIONS.md)（原件 `EVIDENCE/coordinator-20261118/ACTIONS.md`）；交接与原始请求在 `EVIDENCE/coordinator-20261118/`。
- 早期协调快照：[coordinator-ACTIONS](coordinator-ACTIONS.md)；merger 日志：[ACTIONS](ACTIONS.md)。
- 每票行动：`<NN>/ACTIONS.md`；评审修复：[review-fixes](review-fixes/)；94 偶发：[flake-94-history/ACTIONS](flake-94-history/ACTIONS.md)。
- 评审结论：[review-20261118-FINDINGS](review-20261118-FINDINGS.md)（原件 `EVIDENCE/review-20261118/FINDINGS.md`）。
- 执行约定：[SESSION](SESSION.md)。
