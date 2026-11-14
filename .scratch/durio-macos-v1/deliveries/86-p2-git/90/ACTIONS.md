# 90 行动记录

- 2026-11-14：读取 SESSION、实现／TDD／ub-mode 技能、责任票与 86／41／22 的相关决议及项目约定；从已通过并入检查的 `2a239255dd28f86ea0f587d7f4df9097ea38c60c` 建立 `ticket/90-uncommitted-changes-and-diff-targets` 与独立票树。仅写本人票树，父票／共享入口由 merger 维护。
- 第一切片：沿既有 Git 读取深模块增加三组改动，保留独立的文件树投影；对真实临时仓库先证明部分暂存的两份内容与忽略／嵌套排除。证据保存在 `/Users/nineofour/Durio-artifacts/p2-git-86/90/`，不留在待回收 worktree。
- `red-groups` 有效失败（尚无分组，返回 Null）；最小实现后 `green-groups` 1/1 PASS。一次读取保留独立的 staged／unstaged／untracked；部分暂存两组均存在，index 原字节不变。
- 依赖通过离线固定锁安装；随包运行时从已存在主仓库副本 APFS clone 到票树，未启动 App。重型命令前可用空间约 92 GiB，全部经过公共 heavy 锁。
- 第二切片：真实本地分叉历史对远端跟踪引用，预期领先 1／落后 2；远端 URL 明确不可达，代码仅使用读取库。与票 91 协调 ReviewPanel 改动：90 处理范围与 Diff，91 处理恢复预检，互不代改。
- `red-upstream` 有效失败（未返回领先／落后）；`green-upstream` 1/1 PASS，包含 detached HEAD 不显示上游。仅接受远端跟踪引用，本地分支上游不伪称「相对上次获取」。
- 纯视图三次切片：`red-groups-view` → `green-groups-view`，`red-pending-failure-view` → `green-pending-failure-view`，`red-diff-view` → `green-diff-view`。分别证明范围／分组与比较文案、待审阅和失败清空、Git Diff 内容和二进制／不可读展示。最后一轮同时回归既有审阅视图，均 PASS。
- 复用原审阅的文本与版本投影，Git Diff 永不带批次接受动作。第三个宿主切片用配置了 filter／fsmonitor／hook／credential helper 哨兵的真实仓库，验证 HEAD、index、磁盘三种内容，RED 正在共享锁内执行。
- `red-diff` 有效失败：尚无 Diff。首轮 `green-diff` 真实失败于 `RegisteredRoot` 的 Unverified，未绕过身份门控；改为通过真实 Workbench／核心库取得当前登记身份并在目录描述符上核对，测试亦直接走 `workspace_diff` 宿主入口。保留失败原件，后续用 `green-diff-2` 记录修正。
- 基线分组与异步内容切换分别完成 `red-baselines-view` → `green-baselines-view`、`red-diff-refresh` → `green-diff-refresh`。关闭／切换比较后迟到的内容不再发布，读取失败清除旧 Diff。
- `green-diff-2` 通过；后续 `red-diff-edges` 两个真实失败证明 unborn／缺失版本与嵌套排除尚未实现，`green-diff-edges` 3/3 PASS。`red-diff-kinds` 捕获重命名源路径缺失、Git symlink 被当作文本；修正后 `green-diff-kinds` 5/5 PASS，比较分别沿 HEAD→index→工作区的路径关系取内容，链接不解引用。
- 增加独立“批次结果检查点”读取：`red-checkpoint` 有效失败，`green-checkpoint` PASS；同一文件分别可看写入前批次基线和已保存的结果检查点，当前侧始终磁盘，审阅记录不变。
- 会话范围决定追加到本票 Comments「自主裁定」，并与协调者／91 同步。`red-session-scope` → `green-session-scope` 覆盖两个 Session 的同路径已接受／待审阅差异、同 Session 多 Task、跨 Workspace、新任务和列表尚未读到的 Run；`red-session-diff-scope` → `green-session-diff-scope` 保证已打开的前一会话批次 Diff 不继续显示。
- 统一 Diff 组件只渲染纯投影，并由已测试控制器拒绝迟到结果。为满足变更函数 CRAP，提取了既有 Workspace 事件活性守卫和 Task 清空投影，未改受理与存储。`red-view-workspace`、`red-comparison-availability` 等后续切片均有相应 GREEN。
- TypeScript 首次诊断发现测试直接索引可能缺失，改为可失败的可选访问断言；随后独立 typecheck PASS。`green-frontend-1` 保存当前纯视图／控制器回归与 V8 LCOV，未运行原生 UI。
- `red-copy-conflict` 保留两个有效失败：分组复制状态与文件树不一致、未合并 index 被误作空版本；修正复用既有复制判定并拒绝无单一 index 版本的比较。完整宿主 GREEN 正在执行。
- `green-copy-conflict` 23/23 PASS；`green-rust-coverage-1` 66/66 PASS，并执行协议生成器一致性检查。按工具覆盖率反馈，将新提取的 Workbench 生命周期与 Task 清空逻辑移到既有纯视图接缝，`red-view-lifetime` → `green-view-lifetime`，薄呈现函数没有积累额外业务分支。
- Patch 上下文重复失败后的 Attack the Premise：前提“格式化前的片段可直接复用”不成立，formatter 与补丁生成两处持有不同文本；停止使用旧片段，改为读取当前局部后按小锚点编辑。没有覆盖整文件或丢弃外部修改。
- 变异首轮：TS 首个逐行小组 3 个候选、Rust Workspace 身份候选均有实际失败 receipt 与 KILLED 比较报告。复用 88 的私有副本方法，但计划／测试范围均按 90 重建，`scripts/agent-checks` 实体化，未出现无 receipt 的假 K。逐行 tool 原始日志与 snapshot 均在持久证据根。
- 协调者要求给 91 完整 commit hook 窗口：暂停外层变异调度 Python PID `67022`、`70687`（仅外层进程 SIGSTOP，不触碰当前持锁子进程或候选）。已派出的小组自然结束，不改证据输入；91 已确认持锁执行全量检查。暂停身份见原始 `paused-mutation-orchestrators.json`；收到本次 hook 释放通知后须恢复并记录，不能遗留暂停调度器。
- 91 通知本次完整 hook 已释放锁后，逐个核对相同脚本进程身份，已对 PID `67022`、`70687` 发送 SIGCONT 恢复外层队列；记录见 `resumed-mutation-orchestrators.json`。91 的检查失败由 91 自行核对，本票继续原有串行锁与冻结输入。
- 手工语义补点 `staged-group-source` 实际 SURVIVED（`mutation-ts-runs/1794617987759209000-29018`）：把已暂存列表接到未暂存数组后，现有前端夹具因为只含同路径部分暂存而未失败。保留 receipt 与工具比较报告，不能计 K。产品当前接线是正确的；此结果暴露测试缺口。当前变异小组输入继续冻结，轮次结束后补独立的 staged-only／unstaged-only 可见条目测试，再重测该候选及相应视图范围。
- 协调者／91 merger 请求两次短聚焦窗口，再次暂停外层 PID `67022`、`70687`；当前 6 点语义小组与已排队的逐行小组继续到结束，不中断候选。暂停记录 `paused-for-merge91.json`；merger 通知结束后恢复并保存回读。当前已确认的 26 个有效 K 均有真实 receipt／比较，不含那一个存活补点。
- 本轮 6 个宿主语义补点均已自然结束；Rust 外层调度暂停且无子进程后，补强已有边界测试：先在仓库子目录正常比较，再请求实际存在于上级仓库的文件，断言拒绝原因指出 Workspace 路径边界。只修改 Rust 测试，仍在途的 TS 计划输入不包含 Rust 源码；没有修改任何在途检查的输入。后续 Rust 基线将包含此更强的有效输入场景。
- 随后 TS 当前小组亦已结束，回读两个暂停外层均无子进程后才更新 TS 输入：增加两组独有路径用例；将审阅夹具改为一致的文件版本／已保存结果，文本 Diff 夹具使用真实文本摘要；将两处短 SHA 的长度决定集中到 `gitHeadText`。`green-frontend-2` 通过 69 个纯视图／控制器用例。此轮更新及源码摘要见 `mutation-input-revision-2.json`；恢复后从新基线继续，已变产品文件的旧候选不会冒充当前候选，会补测当前字节对应的点。
- 91 merger 两个窗口均完成后，核对相同脚本身份并恢复 PID `67022`、`70687`；回读记录 `resumed-after-merge91.json`。本票外层没有遗留暂停。现有 6 个宿主手工语义补点已全部得到有效 K，包括方向、index 基线、嵌套／忽略边界、未合并 index 和检查点来源。
- `manual-batches-ts-round2.json` 的四个语义补点均已逐份回读 TEST_FAILED 与 KILLED 比较：此前接错数组的存活由新独立路径用例杀死；待审阅标记、Session／Task 区分、已暂存比较标签也各有实际失败。早期 SURVIVED 记录保留，未删除或改判原件。
- 对照起点，用 crapper 同一 AST 提取器逐函数字节比较，建立 `changed-function-scope.py` 与 `changed-functions-draft.json`：77 个实际变更函数，290 个原字节未变函数。现有指标均低于 10，新提取的 `gitHeadText` 待最终工具刷新；薄宿主／呈现接线纳入 CRAP 范围，不能因没有原生 UI 覆盖而从指标中漏掉。19 组 RED 的 receipt 均为目标用例 `TEST_FAILED`，各有后续 GREEN；责任票 `docs:check` 与工作区 `git diff --check` 均通过。
- 修订 2 改变了共享测试夹具和头部函数后，对早期 TS 点用当前原字节补跑一次 tool 分组（`mutator-current-ts-recheck.json`／log）：17 个候选约 16 秒完成，工具 exit 0；每点仍各有独立实际 receipt，最终审计核验比较报告。01:43 UTC 左右主动结束 #92 借出的连续 heavy 窗口，通知 92 自行恢复其原 dispatcher，90 继续使用普通共享锁队列。
- `chooseDiff` 的 `?? → ||` 实际存活：保留 `SURVIVED` 比较报告，并在 `equivalent-choose-diff.json` 逐项证明等价。内部选项值是五个非空字符串的闭集；查无结果为 `undefined`，不存在真假值与 nullish 判定不同的有效左操作数。没有添加非法值测试或将其记作 KILLED。
- 重新运行宿主最终覆盖率 `green-rust-final`，66 目标用例和协议生成均 PASS；输入前后及当前一致。前端 `green-frontend-2` 的 69 用例及输入仍适用，复用并保全 LCOV。共享 heavy 锁内运行真实 crapper／dryer 后冻结：77 变更函数均 CRAP<10、最高 9.375，无缺失行；最终 dryer 仍只有原字节未变的两对重复。脚本、原件和绑定表均在持久证据根。
- 两条外层变异队列自然结束后，当前源码重新扫描发现长驻 Python 的内存任务表未包含后来加入的 `gitTreeView`。不以编辑脚本文件冒充在途进程已经重载：另经 heavy 实际补跑该文件 6 行 10 候选，逐份回读 KILLED。最终当前扫描 100 点全部有不同候选 receipt，99 K＋1 等价；另 10 个手工语义补点全 K。当前不同候选合计 110（109 K＋1 等价）；原始 128 次运行（126 K、2 S）保留重测与已修复的历史存活。最终点表、逐份审计和汇总已冻结。
- 正常 heavy 产品提交成功为 `2184ab90c23444631843f0657b370389fe095432`；完整 `pnpm check` 的 hook 结果 PASS，Node 663 全过／零 skip，Rust 1165 passed／26 既有 ignored。立即通知 92 恢复 heavy 工作。包裹 `git commit` 的 `check:evidence` 因 HEAD 变化按其第 236 行规则记 SOURCE_CHANGED；实际 inputs／inputsAfter 无一项差异、无 snapshotError、子进程 exit 0。保留此原始判定和完整输出，另写 `product-commit-validation.json` 说明实际正常 hook 结论与绑定，没有重标回执或重跑已通过的全量检查。

- 2026-11-14 fresh merger：核验来源 a5da9770 与 INT ba1f5c2c 的干净状态；独立复核 RAW-MANIFEST 2763 份原件，全部 SHA-256 一致。预检有 git_read.rs、main.rs、ReviewPanel.tsx 三处接线冲突，将合并保留 90 Diff 与 91 恢复预检，不新增产品行为；原始 SOURCE_CHANGED、失败与等价存活保持原样。

## 90 fresh merger（2026-11-14）

- 仅承担 merger：从 INT ba1f5c2c 与来源 a5da9770 开始，独立核验 2763 原件、243 receipts／729 产物哈希和 128 次原始变异比较绑定，19 组有效 RED 均为实际断言失败。SOURCE_CHANGED、历史失败与等价存活保持原判定。
- 先同步 INT 到票树，三处冲突仅组合 git_read 模块、Tauri 命令及 ReviewPanel 两套接线；保留 90 Diff／Session 范围与 91 恢复预检。正常合并提交 4541715f4 完整 hook PASS：1172 Rust／0失败／26既有ignored，477＋48＋145 Node 全过／零skip，419产品／配置输入与提交tree一致。合并暂存差异的 git diff --check 指出三行 ts-rs 生成尾空格，均来自 91 原生成输出；生成器一致性和格式检查通过，未手改生成文件。
- 77变更函数中74个原字节未变；对组合后的main／typescript／ReviewPanel实际刷新覆盖／crapper／dryer，CRAP分别2／3／6，只有未变函数的原有重复。未改变业务条件，不增加变异点；沿用已绑定原逻辑的109 K＋1等价存活。
- INT正常快进4541715f4，稳定HEAD上独立target聚焦回归Rust148 passed／1原有ignored＋TS76 passed；208＋91输入前后及当前一致，raw哈希一致。PASS后立刻交回产品HEAD/tree，协调者已启动93；释放92重型窗口，root已确认原dispatcher49180恢复，没有遗留暂停。
- 先保全31份ignored原件95,167,933 bytes，再保全合并度量后的28份副本2,819,604 bytes；两份清单逐SHA核验。来源tracked/untracked为空、已在INT中、lsof无占用后正常git worktree remove成功，分支4541715f4保留。空间90,418,929,664→96,748,322,816 bytes，实测增加6,329,393,152 bytes，非应急清理。
- 技术关闭90并同步主题README／SYNC／任务图／SCENARIOS；场景1、2自动通过，父票86保持open且仅追加Comments，41与p2.md不变。原自主裁定与87历史限制保留，最终双轴评审仍待后续候选。

- 收尾 docs:check PASS（4份受维护文档，交付归档按规则excluded），git diff --check PASS；86 Comments前正文、41、p2.md原字节一致，非.scratch产品零差异。正常文档hook提交，不追加产品全量。
