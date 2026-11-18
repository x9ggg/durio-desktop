# P2 Git 86 集成交付

本轮于 2026-11-14 初始化。父规格 [86](../../issues/86-p2-git-operations.md) 保持 open；87–100 共 14 张已本地集成并技术关闭（待用户接受）。详细规格只维护在责任票中。

- 基线：`main` 的 `02d829fcc949dd50e8da2da94be84eb95ce50741`，创建前工作区干净。
- 集成分支：`int/p2-git-86`。
- 集成 worktree：`/Users/nineofour/Durio-desktop/.claude/worktrees/p2-git-86-integration`，merger 单写。
- 两轴评审候选 `88559eb7a`；评审修复并入后当前源码整合 HEAD `e389755560afac61b390202084320ba1f19d8c18`，tree `1700c288733b71d1ff9afb6b51c7cc11cdf860b1`；后续记账不改变产品源码。
- 授权与限制：[SESSION](SESSION.md)；行动及理由：[ACTIONS](ACTIONS.md)。不推送、不合 main、不运行真实模型、不读取真实凭证或默认 App 数据、不做原生验收。
- 87–100 已全部完成并集成；两轴评审已完成，需修复项已由评审修复并入，INT 完整 `pnpm check` 通过（见文末）。前置关系不变，共享主题 README／SYNC 由 merger 单写。

## 子票任务图

| 子票 | 前置 | 当前状态 | 实现提交 |
| --- | --- | --- | --- |
| [87：边界内的 Git 环境与 Agent Git 约定](../../issues/87-git-environment-and-agent-convention.md) | none | closed；技术关闭，待用户接受 | 产品 `33a327e0c`；诊断 `a1f22f185`；完整交回 `7e022bd32`；[集成证据](87/MERGER.md) |
| [88：Git 识别与文件树状态](../../issues/88-git-identification-and-tree-status.md) | none | closed；技术关闭，待用户接受 | 产品 `4595b66b9`；完整交回 `87ee8bc31`；整合 `2a239255d`；[集成证据](88/MERGER.md) |
| [89：编辑器里的冲突块](../../issues/89-editor-conflict-blocks.md) | none | closed；技术关闭，待用户接受 | 产品 `6b8cec79b`；清理 `2a9c3cab2`；完整交回 `ff0a5bb7d`；[集成证据](89/MERGER.md) |
| [90：仓库未提交改动与 Diff 比较对象](../../issues/90-uncommitted-changes-and-diff-targets.md) | 88 | closed；技术关闭，待用户接受 | 产品 `2184ab90c`；完整交回 `a5da9770f`；同步／整合 `4541715f4`；[集成证据](90/MERGER.md) |
| [91：批次与检查点记录捕获时的分支与 HEAD](../../issues/91-batch-capture-head-and-restore-precheck.md) | 88 | closed；技术关闭，待用户接受 | 产品 `932d5ff5b`；完整交回／整合 `9c1e57942`；[集成证据](91/MERGER.md) |
| [92：Git 效果记在 ToolCall 上](../../issues/92-git-effects-on-tool-calls.md) | 88 | closed；技术关闭，待用户接受 | 产品 `e597eb9ec`；冻结交回 `374204aa7`；同步／整合 `17bed633b`；[集成证据](92/MERGER.md) |
| [93：面板写操作通路：初始化 Git、暂存、取消暂存、放弃更改](../../issues/93-panel-git-operations-init-and-staging.md) | 90 | closed；技术关闭，待用户接受 | 产品 `78961c09f`；正式交回 `ef071c93f`；同步／整合 `ff5eeda2e`；[集成证据](93/MERGER.md) |
| [94：提交历史](../../issues/94-commit-history.md) | 90 | closed；技术关闭，待用户接受 | 产品 `0a73ba82f`；正式交回 `736224491`；同步／整合 `76047883d`；[集成证据](94/MERGER.md) |
| [95：合并冲突的检测与呈现](../../issues/95-merge-conflict-detection.md) | 90 | closed；技术关闭，待用户接受 | 产品 `4cf4e8076`；正式交回 `de33f62aa`；同步／整合 `34422e317`；[集成证据](95/MERGER.md) |
| [96：提交](../../issues/96-commit.md) | 87, 93 | closed；技术关闭，待用户接受 | 产品 `5b1bd7d66`；同步／整合 `06a64d85e`；正式交回 `86c05ad5c`；[集成证据](96/MERGER.md) |
| [97：分支创建与切换](../../issues/97-branch-create-and-switch.md) | 93 | closed；技术关闭，待用户接受 | 产品 `d39a7302f`；同步／整合 `00fd256b5`；游离 HEAD 提交用例 `ed84a4585`；[集成与关票审计](97/MERGER.md) |
| [98：让 durio 解决合并冲突](../../issues/98-agent-assisted-conflict-resolution.md) | 95 | closed；技术关闭，待用户接受 | 产品 `ed1084fac`；正式交回 `15cefb658`；同步／整合 `2fe439f6a`；[集成证据](98/MERGER.md) |
| [99：标记已解决、继续与中止](../../issues/99-resolve-continue-and-abort.md) | 89, 95, 96 | closed；技术关闭，待用户接受 | 产品 `99c8ccc21`；同步／整合 `01caa266b`；正式交回 `4c36d9939`；[集成与关票审计](99/MERGER.md) |
| [100：提交历史的 durio 标记与操作记录](../../issues/100-durio-commit-marks-and-operation-log.md) | 92, 94, 96 | closed；技术关闭，待用户接受 | 产品 `414ece7d7`；同步／整合 `f6afbe281`；正式交回 `1c46de26b`；[集成证据](100/MERGER.md) |

## 验证与待办

P2 Git 操作面 15 个场景均已自动通过（场景 8、11 随 99 补齐；无原生 UI 验收，12、15 不验证真实模型遵守）。见 [十五场景索引](SCENARIOS.md)。最终报告将逐项绑定完整证据，当前不改写 [P2 场景及结果](../../../../docs/acceptance/stages/p2.md)。每票交付存放本目录的 `<NN>/`，保留有效 RED／GREEN、CRAP、dryer、mutator、验收与集成后检查记录。

92 的 13 组有效 RED、36 个变更函数 CRAP 最大 9.0、dryer 无 ≥0.8 重复、44 有效 K＋1 等价存活与原件哈希已核验；合并后 35 函数字节不变，组合协议函数重新测量 CRAP 3／覆盖率 100%。来源正常完整 hook PASS（Rust 1186／0／26 原有 ignored，Node 480＋48＋145 全过），INT 独立聚焦 339 passed／4 原有 ignored＋41 passed；首轮遗漏筛选的 INCOMPLETE 保留，补齐后 PASS。迁移保持 91→92 顺序；343 份 ignored 原件／刷新副本保全，来源正常回收、分支保留，空间实测增加约 8.91 GB；[集成与回收](92/MERGER.md)。

90 的 19 组有效 RED、77 个函数 CRAP 最大 9.375、109 KILLED＋1 等价存活与原始证据已核对；合并后 74 个函数字节不变，3 个组合接线函数重新测量为 2／3／6。来源正常完整 hook PASS（Rust 1172／0／26 原有 ignored、Node 477＋48＋145 全过），INT 稳定受影响回归 148 passed／1 原有 ignored＋76 passed；[集成与正常回收](90/MERGER.md)。

91 的 8 组有效 RED、22 个变更函数 CRAP 最大 8.0291、dryer 无涉及变更函数的 ≥0.8 候选、17 个当前有效 K 均已核对。来源与 INT 两侧稳定 HEAD 下宿主各 125 passed／1 原有 ignored、前端各 7 passed，完整 hook 的产品输入保持适用；首次旧夹具失败及显式列名修复原件保留。后续 90／92 merger 的 ReviewPanel 与迁移夹具协调点见 [91 交付](91/README.md#merger-协调)；[本次集成与正常回收](91/MERGER.md)。

88 的有效 RED、56 个变更产品函数 CRAP 最大 8.006、dryer 变更函数零 ≥0.8 候选、45 Rust／31 TS 有效 K 均已核对。同步 INT 后的正常完整 hook PASS，INT 并入后 35 个宿主／监听／Git 环境用例及 13 个视图用例全部通过；[集成、证据保全与回收](88/MERGER.md)。原无效 RED、存活／无效变异及工具失败保留。

87 的三组有效 RED、Git GREEN、23 个变更函数 CRAP <10、dryer、工具 1 K／2 等价存活及 11 行为 K 已核对；第二次诊断函数 CRAP 1，mutator 实际跳过测试文件，不计变异通过。最新完整 hook PASS 且 365 项输入仍一致，保留外层 SOURCE_CHANGED；INT 稳定 GREEN 36/36。历史单次缺输出失败仍未定因，不声称修复，交最终双轴评审回看；[本票集成与回收](87/MERGER.md)。

89 有效 RED／GREEN、CRAP <10、dryer 无 >=0.8 重复、56 KILLED／2 等价存活均已核对；并入前后稳定 HEAD 聚焦检查各 30/30，复用未变产品字节的正常完整 hook。Standards／Spec 最终评审尚未执行，后续全部产品候选仍须完成。最终候选固定后执行两轴评审与共享重型锁下完整 `pnpm check`。

自主裁定见各票交付，本次 merger 未新增产品裁定。95 的 9530 份 ignored 原件已保全，具体回收记录见 [95 merger](95/MERGER.md)。87、88、89、90、91、92、93、94、95 worktree 均已正常回收、分支保留；90 的 31 份 ignored 原件与合并后 28 份副本已保全，空间实测增加约 6.33 GB，见 [90 merger](90/MERGER.md)；91 的 17 份 ignored 原件和覆盖二进制保全，空间实测增加约 8.08 GB，见 [91 merger](91/MERGER.md)；88 的 24 份 ignored 原件和覆盖二进制另存，空间实测增加约 7.09 GB，见 [88 merger](88/MERGER.md)。89 的 6 份 ignored 原件已另存，空间实测增加约 4.84 GB，见 [89 回收记录](89/MERGER.md#常规-worktree-回收)；差值可能受并发活动影响。剩余授权边界按 SESSION 执行；未具备关票条件的其余票保持 open。

协调快照：[coordinator-ACTIONS](coordinator-ACTIONS.md)；既有 [ACTIONS](ACTIONS.md) 保留并追加 merger 行动。

初始化文档检查：`pnpm docs:check` PASS，3 份受维护文档通过；交付归档按项目规则 excluded，详见 [结果](initial-docs-check.json)。`git diff --check` 通过。


95 的六项自动验收、两组有效 RED、17 函数 CRAP 最大9.0609、dryer 与50项适用K已独立核验（38项当前全部输入一致＋12项透明Box布局明确复用）。来源完整hook的382项输入保持适用，正常文档合并hook通过；INT稳定回归27宿主＋22视图全部通过。1695来源原件及9530份ignored原件持久保全，首次Clippy失败与正常完整重试均保留；[集成、下游接口注意与回收](95/MERGER.md)。98已满足前置，99继续门控必须检查整个Repository。

94 已完成只读历史切片并技术关闭；9 组有效 RED、31／45 原 GREEN、41 函数 CRAP<10 与 43 项有效 K 核验成立。同步后正常完整 hook Rust1198／0／26既有ignored＋491／48／145通过，INT独立35宿主＋48视图PASS。40函数原字节复用，组合协议函数实际刷新CRAP3／覆盖率100%；3233份ignored原件＋7份刷新副本保全后正常回收。历史INVALID索引保留17条，其中当前16条仍无receipt，另1条过早分类已有独立有效K并在43项内；[审计、更正与集成](94/MERGER.md)。100仍等96，场景13不整场通过。

93已完成面板初始化、整文件暂存／取消暂存及确认放弃，并技术关闭；15组有效RED、107函数CRAP<10、84唯一有效K及1612原件已核验。来源正常完整hook1220／0／26＋502／48／145通过，INT稳定30监督器＋127宿主＋83视图PASS。100函数字节复用、2透明Box解包、5组合函数实际刷新CRAP；12244份ignored原件保全后正常回收。96／97前置满足，场景4仅部分暂存保持前提通过；[集成及记录契约](93/MERGER.md)。

98已完成「让 durio 解决」预填普通 Turn、`GitConflicts` 附件与四项约定系统指示，并技术关闭；七条自动验收、5份有效RED、18函数CRAP最高6、30项唯一有效K及原件核验成立。来源基线早于93／94，合入INT时 `GitChangesPanel`／`ReviewPanel` 冲突按双方保留（93暂存／放弃控件＋98预填回调），协议TS由Rust源重新生成且与自动合并逐字一致。合并提交正常完整hook（首次 `dscl` 环境失败原件保留）与INT完整 `pnpm check` 均 PASS：Rust1225／0／26既有ignored＋505／48／145。P2场景12自动通过；ignored原件保全后正常回收；[集成与回收](98/MERGER.md)。

97已完成BranchPicker列表、创建／切换、远端跟踪、阻塞文件、写入归属门控、未保存门控与切换后重载；**已集成但保持open**。来源已合入INT `6961343`，合并提交 `00fd256b5` 正常快进进入INT，tree `a0f637825` 与合并提交正常完整hook验证的stagedTree相同，按哈希复用该次完整 `pnpm check`（Rust1235／0／26既有ignored＋514／48／145）。8份有效RED、变更函数CRAP最高9.0、Rust11＋TS当前K与3等价存活见[97交付](97/README.md)。第八条「游离HEAD时可以提交」依赖96，96并入后补自动用例再关票（协调者裁定）。场景7、9自动通过，场景8切换部分通过；ignored原件保全后正常回收；[集成与回收](97/MERGER.md)。

96已完成CommitBox提交：原样提交index（`--cleanup=verbatim -F -`，信息经stdin）、派发前范围／冲突／空index／空白信息／身份预检、待审阅与未保存缓冲提示、hook与强制签名失败原样呈现；**技术关闭**。来源已合入INT `a45751dce`（合并提交 `06a64d85e` 正常完整hook PASS），INT正常快进到 `86c05ad5c`；因tree比hook验证的多一笔交付文档，在INT经heavy.sh重跑完整 `pnpm check`，exit 0（Rust1243／0／26既有ignored＋518／48／145）。9份有效RED、17函数CRAP最高9.0027、41有效K＋2等价存活（`add_file` force标志）经merger逐项审计成立；合入时一次 `free_port` 竞态失败作为历史失败保留。P2场景4、5、6自动通过；ignored原件保全后正常回收；[集成与变异审计](96/MERGER.md)。99、100已解锁。

97 补上第八条「游离 HEAD 时可以提交」的宿主用例 `committing_on_a_detached_head_stays_detached_at_the_new_commit`（`ed84a4585`，只有测试，首跑即 GREEN、没有 RED，裁定 A3），**技术关闭**。INT 正常快进到 `ed84a4585`；该提交的完整 hook 没有 stagedTree 记录，因此在 INT 经 heavy.sh 重跑完整 `pnpm check`，exit 0（Rust1244／0／26既有ignored＋518／48／145）。八条验收逐项有证据；TS 变异逐站点审计结论为当前站点 29 K（其中 1 个 INVALID 原件保留，重新比较后为 K）、3 等价存活、第一轮 4 个存活第二轮被杀死；Rust 11 K。场景7、9自动通过，场景8切换部分通过；[集成与关票审计](97/MERGER.md)。

99 已完成标记已解决（残留标记警告、删除同样暂存）、rebase／cherry-pick／revert 非交互继续、merge 经 CommitBox 完成与需确认的中止（写入归属门控），**技术关闭**。来源已合入 INT `a05b065ab`（合并提交 `01caa266b` 正常完整 hook PASS），INT 正常快进到 `4c36d9939`；tree 多交付文档，在 INT 经 heavy.sh 重跑完整 `pnpm check`：exit 0（Rust 1255／0／26 既有 ignored，desktop 537、Gateway 48、fixtures 145；协议、格式、文档、类型与 Clippy 通过）。八条验收逐项有证据；9 份计入的有效 RED，其中继续／中止两组为事后换入桩源取得（过程偏差 R1，输入哈希可证，如实记录）；41 函数 CRAP 最高 9.0；74 K＋4 等价（`??`/`||`、cherry-pick／revert 共用 sequencer）经审计成立。限制：子目录 Workspace 需打开仓库根；继续产生的提交在 Run 期间带 durio 标记并标归属不确定。673 份 ignored 原件保全后正常回收；[审计与集成](99/MERGER.md)。场景 8、11 自动通过。

评审修复：候选 `88559eb7a` 的两轴评审（[FINDINGS](review-20261118-FINDINGS.md)）中七条需修复项 S-H1..H4、P-1、P-2、P-4 由 `fix/86-review-fixes` 修复，INT 正常快进到 `e38975556`（tree `1700c2887`）；INT 经 heavy.sh 完整 `pnpm check` exit 0（Rust 1258／0／26 既有 ignored，desktop 541、Gateway 48、fixtures 145），94 已知偶发本次未出现。行为变化各有有效 RED（`red-p1-host` 编译失败不计）；P-2 只加测试、首跑即通过的拒绝部分记为回归证据；P-1 与 P-4 改动的既有断言由规格驱动（裁定见 93、96）；44 函数 CRAP 最高 9.0，108 K＋2 等价，s04 超时未判定。「不修」建议原样待用户裁定。777 份 ignored 原件保全后正常回收；[实现交付](review-fixes/README.md)、[审计与集成](review-fixes/MERGER.md)。场景 6、7、8、11 补证据路径，15 个场景仍自动通过。
