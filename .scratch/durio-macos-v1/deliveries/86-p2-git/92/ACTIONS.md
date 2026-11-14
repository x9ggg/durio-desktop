# 92 行动记录

- 2026-11-14：读取 SESSION、仓库约定、implement-spec／ub-mode／tdd、86／92／41／22 与引用 08／09／21／25、P2 场景、ADR 0001／0002；仅承担实现者，不做原生验收或共享跟踪器写入。
- 核对主树干净，指定起点 `2a239255dd28f86ea0f587d7f4df9097ea38c60c` 的 tree 为 `522a830716e8466279f59b4f39365bda40604cb1`，建立 `ticket/92-git-effects-on-tool-calls` 与独立 worktree。磁盘 104,958,056 KiB 可用。
- 探索真实 Run／Pi／假上游夹具、ToolCall 逐步文件工具、派发锁、终端持久化及只读 Git 入口。决定以 ToolCall 为观察单位，文件工具跨步骤只保留首份快照；快照和错误均只读，Git 效果与 ToolCall 结果同事务保存。新协议置独立 git_effects 模块，减少与并行票90的冲突。
- 第一行为切片：脚本化 Run 连续提交、创建并切换分支、amend，真实仓库 SHA 与 ToolCall 的持久化投影相互核对。先用序列化记录检查缺失字段，确保 RED 来自行为缺失而非编译失败。
- 依赖按固定锁离线安装成功；`pnpm sidecars:fetch` 核验固定运行时成功。首条 RED 经 heavy 锁完成，`red-commit/` 为有效 TEST_FAILED：三条 ToolCall 真实执行成功而 `gitEffects` 均为 Null，非编译／超时失败。
- 最小实现增加本地分支引用及 HEAD 的观察、可达提交差集／分支切换／新建／改写效果、ToolCall 可选协议字段和前向迁移；实际派发后取结果时与 ToolCall 同事务保存。第一轮 GREEN 正在核对。
- `green-commit/` 因遗漏 ToolFact 的未派发初始化字段编译失败，未作为行为证据；补齐后 `green-commit-2/` PASS。`red-timeline/` 明确缺少 Git 效果事实，最小视图投影后 `green-timeline/` PASS。
- 三态切片以同一真实 Run 夹具分别验证非 Git、仅 index／stash／remote／config 变化、派发前 HEAD 损坏、执行末尾 HEAD 损坏。初次 `red-states/` 参数索引错误，不计 RED；更正后 `red-states-2/` 证明空差异被误标有效果。先修复无变化，再在 `red-not-collected/` 观察到快照损坏仍为空字段的有效 RED，然后补带原因的未采集。
- `red-timeline-states/` 证明未采集／无变化不能呈现；`green-timeline-states/` 两个相关视图用例通过。宿主三态 GREEN 正在运行。全部原始失败保留。
- `green-states/` PASS：四种真实运行条件均保持退出码0，前／后读取失败分别留下原因。`red-terminal/` 有效 TEST_FAILED：终端已在 ToolCall 内创建分支并结束，效果误标确定；以持久化起止时间做同 Workspace 交叠查询后 `green-terminal/` PASS，后续不交叠调用保持确定。
- 终端归属查询位于 ToolCall 结果事务内，使用终端历史实例，不依赖结束瞬间的内存活跃列表。后续票100可在同一处加入面板操作的时段判断。
- 新增真实冲突的四种操作起止与删除分支端到端 RED；前端相应文案在 `red-timeline-operations/` 明确缺失后补齐，`green-timeline-operations/` PASS。
- `green-operations/` PASS：分支删除和真实 merge／rebase／cherry-pick／revert 冲突的开始与 abort 结束均观察到，检出既有历史不会伪造新提交。
- `red-boundaries/` 的已有提交快进是有效行为失败；文件／服务三项因假上游前缀匹配误路由，不计作对应 RED。修正为独立场景名后 `red-boundaries-2/`：正常多步 edit PASS；停止在步骤之间、服务开始与控制缺观察、已有提交快进三项有效 TEST_FAILED。
- 观察移到实际进程派发的共用入口，服务控制也开窗。文件调用停止时把仍持有的观察随 InterruptedCall 移出锁，取完结束快照后写入原 ToolCall 的结局，不新增状态表。既有分支的祖先前移单独记录 BranchAdvanced，避免误作无变化；新提交与引用变化分别呈现。
- `green-all-1/` 缺少服务模块的 unpoisoned 导入导致编译失败，保留原件且不计行为结果。补导入后并入迁移回读、unborn／detached 回归，正在 `green-all-2/` 验证。
- 初步 crapper 指出 tool_call_row 加列后 CC=10；沿既有按列分组做法提取授权两列，降低至9。前端已有完整 runView 覆盖率（green-view-advance）；变异 runner 复用88经过实体化入口验证的结构并适配本票，尚未运行，绝不先记K。
- `green-all-2/` 的10项真实Run切片全部PASS，迁移测试搭建旧库时未使用迁移事务，触发既有迁移的外键约束；这是夹具错误。改用真实 CoreStore::open_migrating 构造前版库后 `green-all-3/` 11/11 PASS；增加持续运行终端及另一Workspace的排除断言也通过。协议生成、desktop TypeScript、假上游既有21个用例均通过。
- `green-coverage/` PASS：74 passed、1既有ignored（原声明未改），包含本票、文件工具、停止与暂停回归，协议生成器check亦通过；LCOV已复制到持久 coverage-rust/。36个变更产品函数 crapper 最高9.0，逐函数和输入哈希见 crap-changed-functions.json；dryer在改动源文件范围无≥0.8重复候选。
- Git差异检查仅生成的 packages/protocol/src/index.ts 继承 ts-rs 的尾空格输出；其他源码diff无空白错误。生成文件保持与Rust生成器原字节一致，不手改生成物来绕过protocol check。
- Rust mutator单点（observation.rs:48）已完成真实私有overlay试跑：baseline PASS，mutant TEST_FAILED，比较工具KILLED；原始 wrapper/receipt/comparison 位于 mutation-rust-runs/，未用工具摘要冒称执行。随后按源文件有界组逐次进heavy锁，给91的完整提交检查留出窗口。
- 只读核对91当前实现：capture_head失败经 `.ok().flatten()` 留空而不阻止文件基线，与92快照失败不影响ToolCall的契约一致；91树未被修改。两张票的尾迁移由merger排序，本票迁移测试按目标迁移位置定位，不硬编码版本号。
- `red-old-fixture` 有效失败为 `duplicate column name: git_effects`（原合成旧schema夹具漏撤本票新列）；在heavy锁空档同步该测试helper后 `green-store-migrations` PASS：193 passed／3原有ignored。不改变产品前向迁移。
- 检查固定 libgit2 1.9.7 的 `src/libgit2/repository.c:3718`：空rebase-apply目录属于 ApplyMailboxOrRebase，不能辨别git-am／rebase。`red-ambiguous-operation` 经真实Pi工具成功删除该目录后，错误显示「rebase结束」，为有效行为RED。改为带原因的NotCollected后 `green-ambiguous-operation` PASS，命令exit0保留。
- 为保证并发度量输入稳定，本轮新增测试、修复、cargo fmt与变异计划补充都在公共heavy锁的组间窗口原子完成，未打断任何候选。新用例随后纳入后续Rust变异计划；观察模块改动将重跑其4个候选，并刷新覆盖率。其余函数的既有K仅在代码与触发条件仍适用时复用。
- 前端11候选：10有效K、1存活等价（既有hostStop的??→||，宿主只写null或非空原因；详见equivalent-timeline.json）。当前已完成的Rust observer4／window2／attribution1均有真实receipt与KILLED比较；最终清单仍待余下组完成。
- `hand_back` 的4个变异均有实际K；`end_waiting_file_calls` 的4个谓词变异存活，未当作等价。补充真实 Gateway 丢失回归：第一条 edit 的读取结果已交回、Gateway 正在等该结果的Blob；另一Run的真实read仍在执行。用既有FIFO可观察地固定两种状态，再终止自有Gateway，核对等待调用收束原Git窗口且在途调用保留真实signal结局。没有增加生产或内部状态测试接缝。
- 协调者为票90保留连续heavy窗口，92在当前候选自然完成后只暂停外层dispatcher（PID35583），未打断测试进程；此间仅准备上述用例与核对差异。恢复后先完成原批次审计，再运行聚焦回归，避免重复队列或混入别组receipt。
- 01:43 UTC收到票90释放窗口后恢复同一dispatcher，原批次完成审计并按4个存活正常停下；无遗留暂停、无重复测试队列。`green-waiting-file` PASS，证明真实Gateway断开时等待edit与另一Run在途read的不同结局。后续最终stock组按316行四个旧存活、最终observer四点、pause／services／store依次执行，任何非K结论即时停组。
- 首轮等待窗口复验为3K／1存活（`==`→`!=`）：原回归有两条Run同时结束，错误筛选会在另一条Run结束时碰巧收束等待调用。保留全部receipt与`mutation-final-batches-first-waiting.json`。收紧夹具为同一真实入口的两种场景：仅等待调用、等待调用加另一在途read；前者防止跨Run代偿，后者保护在途真实结局。没有为存活改产品或猜测等价。
- 双场景聚焦回归`green-waiting-file-two-runs` PASS。随后21项变异baseline中的新生命周期回归亦PASS，但本票迁移重开用例遇到并发fork短暂继承flock（20PASS／1FAIL，尚未生成候选），不是K。原始`1794621135753839000-86027`及`mutation-final-batches-lock-reacquire-failure.json`保留。复用已有`AppDataArea::reacquire`测试入口重新取得独占权，仍实际关闭并重开连接／数据区；没有新加sleep、绕过锁或修改产品锁策略。
- 重新取得独占权后，最终21项变异baseline全部PASS；`end_waiting_file_calls` 原四个非等价存活全部由双场景真实Gateway断开回归杀死，并各有`KILLED`比较报告。最终observer刷新随后开始，其他产品函数的字节未变。
- 语义探针复用最终stock已通过基线：运行前核对同argv／测试范围／环境及每个输入SHA-256，运行后仍逐项由`check:evidence compare`检查实际变更、时间先后和同目标诊断；不重复执行未变化的确定性基线。协调者确认该复用范围。
- 最终observer4点全部K。pause组暴露两个证据问题：`237 delete !`使大量无关Run等待结束，mutator超时把它标K但未留下完整receipt，故本票记无效；`241 key.0→key.1`为真实存活，只在结束记录失败时影响缺口归属。保留原始stdout／stderr与`mutation-final-batches-through-first-pause.json`，不使用工具66.7%作为验收结论。
- pause组自然完成后于02:03:45 UTC释放全部heavy，给票90连续窗口；outer恢复仅审计并退出，无遗留暂停。窗口内补真实edit已读→用户停止→结束记录触发SQLite失败的回归，要求缺口显示在原Run且无伪造结果/观察。暂停变异收窄为三个直接相关入口用例，同参数各自重新建立baseline，避免不相关等待挤占外层时限；未减少正常全量检查或产品验收范围。
- 非重型文案核对发现：游离HEAD上的新提交同样改变GitHead，旧的统一「分支切换」摘要会误称detached→detached发生分支切换。扩展既有纯视图用例后`red-view-head-wording`是实际字符串差异RED；只把摘要改为中性的「HEAD／分支变化」，`green-view-head-wording`41/41及V8 LCOV通过。协议、Rust产品与观察逻辑未改；TS四点将刷新，Rust既有有效证据复用。
- 使用最终V8覆盖率与仍适用的Rust LCOV重新运行crapper／dryer：36个变更产品函数最大CRAP仍9.0，≥0.8重复为零；`crapper-final-v3.txt`、`dryer-final-v3.txt`、`crap-changed-functions-v3.json`及`metrics-final-v3/`保存原件。
- 90完整hook成功后恢复92队列。pause最终三个候选均有完整`TEST_FAILED`与`KILLED`比较：删除否定及错误暂停键由真实读取暂停回归杀死，错误结束Run ID由新增SQLite失败回归杀死；其3项实际入口baseline PASS。原超时标签和存活原件仍保留，未追认为有效K。
- 05:38 UTC恢复后回读实际manifest与原session：中断期间services1／store3／最终TS4已自然完成且均有有效K。最终35个工具候选为34K＋1已逐项证明的等价存活；未重复运行。用于语义探针的22项Rust最终baseline及223个输入哈希逐一核对仍相同。
- 开始语义探针后收到90 merger的完整hook窗口请求，仅暂停外层dispatcher，首个候选自然完成后让出锁；继续按有界组共享重型锁，不中断候选或把等待算作验证。
- 10个语义候选全部完成并逐项比较为K；冻结脚本核对35工具候选原字节、34个K比较与1项等价证明、10个语义K及当前源码哈希，产出`mutation-final-summary.json`和`evidence-summary.json`（21份关键检查、24个产品/夹具源文件哈希）。没有重跑同输入基线。
- 与93/95同步后续接点：93自然两段式操作记录由100接入不确定归属；95复用GitOperation四值与既有状态映射，在95实际接入时才将operation可见性调为pub(super)，避免重复枚举和误报ApplyMailboxOrRebase。

- 正常产品提交 `e597eb9ec81fed280aa8c11e100b6896cfe47e15` 成功，完整pre-commit `pnpm check` PASS／exit0；暂存与提交tree `b0659d49e8e45cde518828846ee33b6eccf0e510` 相同，提交后工作树干净。原始日志与独立提交记录已复制/绑定到交付摘要，没有把预期Git HEAD改变当作SOURCE_CHANGED失败。heavy已释放并通知93/95及协调者。
- 追加本次提交/完整检查的文档绑定，按仓库正常docs-only hook检查；这一步不修改产品，也不重复已通过全量检查。

## Fresh merger（2026-11-14）

- 核对冻结来源374204aa与INT01cb8b5c均干净；读取授权、仓库约定与实现交付，只承担合并、核验、记账角色。独立核对116份receipt的348份原始产物、56份历史比较绑定、24份最终源码及44有效K／1等价存活，未发现哈希差异；13组RED为目标行为失败，原始编译／超时／存活记录照旧保留。
- 将当前INT合入来源：store.rs尾迁移与合成旧schema冲突保留双方，既有91迁移在前、92追加其后；91旧检查点夹具同时撤去其后的git_effects列，以真实重放迁移。协议冲突通过合并后的Rust源正常重新生成解决；其余自动合并经差异核对。未增加产品行为或重排INT已有迁移。
- 93与95在当前候选自然结束后让出有界heavy窗口；未中断测试或变异。准备经heavy.sh运行正常合并提交及完整pre-commit，所有原始记录保存在持久目录92/merger。

- 正常来源合并提交17bed633badc6ed1aa1ce361ee83d89a99534ba8完整hook PASS：Rust1186 passed／0 failed／26原有ignored，desktop480／Gateway48／scripts145全过。暂存与提交tree一致；425份非.scratch受控输入与INT相同。
- 35个本票度量函数字节不变；对合并后的typescript协议生成函数实际刷新llvm-cov／crapper／dryer，CRAP3、覆盖率100%、无≥0.8重复。不新增条件或变异点，原44有效K和1等价存活继续适用。
- INT正常FF后独立target首轮Cargo337 passed／4原有ignored，但我编排argv漏掉继承expectedTests中的两项顶层记录失败用例，receipt为INCOMPLETE并保留。只补缺失filters，保留所有预期用例，在新目录得到339 passed／4原有ignored＋41前端PASS；229＋4输入前后及当前一致，原件哈希一致。另一只读迁移核对脚本最初假定数组结束前有换行，修正提取边界后验证原41项迁移完全相同、92仅追加为42；未为核对脚本改产品。
- 稳定聚焦PASS后立即交回root／95产品HEAD/tree、通知93/95继续heavy队列；不再改产品。旧schema三项指定回归通过，保持91→92顺序与两列DROP，不重排迁移。
- 337份ignored原件104239893 bytes与刷新后6份4697397 bytes复制到持久目录并逐SHA复核。tracked/untracked为空、已在INT、lsof无占用后正常git worktree remove成功，未force、分支保留17bed633b。可用空间87622852608→96530202624 bytes，差值8907350016 bytes可能受并发影响；常规回收，非低磁盘应急清理。
- 技术关闭92，README/SYNC/任务图/SCENARIOS同步；场景13仅ToolCall记录、14仅未采集切片，历史跳转和面板并发归属待100。86只追加Comments，41与p2.md保持，父票open。汇入最新协调日志快照，保留所有历史INVALID/SURVIVED/INCOMPLETE，不宣称原生或真实Provider验收。

- 收尾 docs:check PASS（4份维护文档、归档excluded），diff --check PASS；86正文／41／p2.md原字节及非.scratch零差异已核对。正常文档hook提交，不重复产品全量。
