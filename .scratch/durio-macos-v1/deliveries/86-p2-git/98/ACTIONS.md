# 98 实施行动与理由

- 2026-11-14：读取 SESSION、根 AGENTS、编排／测试／环境／票据／领域／研究约定、ub-mode／tdd／implement-spec、编码标准与 ADR；核对 41 Q7、86、98 和 95 已交付接口。由 f3e68cd4dee9dd14fb33ec23bdef331a93e06769 创建自有 branch/worktree，起始干净。只写本人树。
- 实现裁定：复用下一 Turn 的附件与普通 Run；以专用 Git 冲突附件请求在发送时重新读取冲突清单／进行中操作并冻结，支持二进制和已删除文件，不试图把它们按文本文件附件读取。四项约定只加入带该附件的 Run；后续普通 Run 不继承特殊模式。入口只预填，发送走既有门控。
- 与94直接协调：尚无heavy排队，先让94完成full-hook；继续非重型测试准备。所有原始证据保留本目录。

- 前端 red-view／red-view-draft 实际命中缺失解决入口与未预填草稿断言；green-view 3/3 PASS。首次试跑仍使用 red phase 计划但测试已 PASS，保留 view-first-pass（不是新的RED；后续正确green计划已完成）。
- 依赖使用本地store frozen/offline安装，没有下载或改锁；随包运行时复用主树已固定的node/codex，只建本人ignored目录中的链接。
- 首次前端typecheck暴露新协议尚未生成及新夹具的类型错误；修正夹具，协议生成排在94窗口后；不将编译失败计作RED。

- red-host 有效TEST_FAILED：真实隔离自检/Gateway正常，受理返回“尚未支持 Git 合并冲突附件”；随后实现发送时只读快照、四项本Turn系统约定与持久化附件。没有修改Run授权、写入或审阅恢复路径。

- protocol:gen 完成，前端TypeScript通过；宿主首次GREEN因GitTreeStatus错误import路径编译失败，原件green-host保留。已改为durio_protocol::git后仅重跑受影响检查green-host-2。

- green-host-2 主切片PASS：真实模型请求五个限定句（只改工作文件＋四不）、同Session/Task、冲突元数据含二进制与删除/修改、待审阅标记基线、拒绝恢复及index/HEAD/MERGE_HEAD保留，后续普通Turn没有特殊系统约定。补充真实边界拒绝和既有未保存夹具回归。

- green-host-boundaries：真实状态失效/坏index/非仓库/合成秘密拒绝及主要隔离与审阅闭环PASS；新增未保存写门控用例失败，因为shell-probe不走文件工具的目标覆盖门控。改用既有gated-write真实write入口，并让真实merge冲突落在其固定目标durio-marker.txt；不改产品或既有断言。原件保留，随后让锁给94merger，暂无heavy排队。
- 前端保持旧的Workspace切换规则：仅清附件，保留用户输入；避免移动composer状态时意外丢失草稿。新“清空草稿”按钮和发送成功才显式清空输入与附件。

- 元数据附件沿既有附件契约还需单个READ_LIMIT门槛（当前只有既有TURN_LIMIT合计门槛）。先新增真实400文件merge冲突的公开Run入口RED用例，列表在测试64KiB单项与200KiB合计之间；暂不实现，等94完整窗口后先观察有效失败。

- 特殊约定的InstructionText来源标识采用durio:git-conflict-resolution，协议注释明确其为宿主固定约定；不把“Git 合并冲突”虚构为Workspace文件。现有指示数组与Gateway资源加载接口不变，仓库事实仍只在附件内。

- red-size 有效TEST_FAILED：真实400文件merge列表小于Turn合计门槛却被当作单附件受理。随后为生成附件复用READ_LIMIT上限，超限整次拒绝，不静默截断清单。下一步必要instrumented turn回归同时验证门控修正与该边界。

- coverage-rust：12个真实Turn回归全部PASS，含修正后的gated-write未保存门控、真实400文件超限拒绝与原有多轮/附件/幂等路径。实际LCOV已保全rust.lcov。crapper-measured实测15个变更产品函数全部CRAP<10（无缺行）；开始单候选隔离变异校验。

- 在已通过新附件大小行为后提取共用require_read_size，文件附件与生成附件不再各自解释同一上限。复用既有公开prepare附件边界回归（恰好到单项/合计上限及多1字节），不新造镜像断言；新增主验收继续走真实Run E2E。重新采受影响宿主覆盖并完成变异；之前覆盖原件保留。

- 首个mutator driver外层误包heavy，而driver内部已逐项用heavy；在外层仅排队、未创建候选或取锁时主动取消本人PID59139，避免嵌套锁。没有中断检查；不计变异。修正为直接启动driver、由其内部唯一heavy封装候选。

- 首个TS候选工具标签KILLED但没有receipt，driver按要求停下；原件mutation-ts-runs/1794643249358801000-63525-wrapper-failure.txt保留，不计有效K。根因是88旧runner用pnpm间接启动符号链接的evidence入口，worker里CLI主入口未执行。采用94已验证修正：node直接调用realpath入口，诊断从failureDiagnostics提取；保留v1脚本，仍先只重跑一个候选确认链路。

- 首候选修正后真实receipt与compare KILLED成立（1/1），旧无receipt候选仍INVALID不计K。现在按有界单队列展开工具候选与语义候选。

- Attack the Premise（变异封装）：第二轮发现一个INVALID比较和两个RUNNER_ERROR；测试实际失败，但计划只声明新用例，诊断却来自回归用例。错误前提是“沿用runner并只列新增测试即可度量整个变更函数”。scope由计划、诊断选择与比较器三处不同口径持有。撤掉人工子集：从实际通过基线列出本次运行的完整测试集合，诊断只选同一集合中的失败目标；旧原件不重写，三个无效结论不计K。产品和断言未改。

- 最终共用大小门槛的26例host回归PASS；后续只增加“已发送且未截断”的强化断言，产品函数原字节未变。coverage-applicability.json逐字重建测量时输入并匹配receipt：Rust仅这条断言，TS仅三条协议注释，无需重复同一覆盖率采集。实际变异基线覆盖最终断言。
- 7个TS工具＋5个TS语义及5个Rust工具均已由真实compare判K；当前最后11个Rust语义按单队列运行。工具前两轮封装/计划错误及队列取消均保留，不当作产品RED或有效K。

- 按协调者安排让出93关键路径窗口：只SIGSTOP本人语义driver PID80606，正在执行的子候选runner90626/lock89670继续自然完成；driver不持重型锁，结束后不会再排下一候选。窗口结束用SIGCONT同一driver恢复缺项，不重跑已成立记录。

- 93于08:24:02UTC完成并归还窗口；SIGCONT原driver80606恢复同一缺项队列。没有重启serial、没有重复先前已通过候选。

- red-escaped-secret 有效失败：FakeCredentials的含引号合成凭证先被普通文件附件的阳性对照拒绝，真实Git分支名中的同一原值却因JSON转义被受理。只修新git_conflicts模块：编码前核对原始分支/路径值，保留编码后按值检查（编码也可能产生已知字节），新用例覆盖分支与路径、原值与编码值两个方向。旧28K严格审计和度量原件已按before-escaped-secret前缀保留。93首次完整hook已释放；继续本人受影响验证。

- quoted-secret修正的coverage-rust-escaped-secret 27/27 PASS；18变更函数CRAPmax6，dryer全扫描仍61既有候选、零变更函数重叠。只重跑新模块2工具+10语义；18既有候选复用＝12前端全部输入原字节一致＋6父模块原代码/原用例字节一致（精确重建与新27例GREEN见reuse-escaped-secret.json）。受影响模块2工具已实际K，语义继续。

- 93merger九处整合冲突已解决、实际重型检查就绪；核对85474为唯一98语义driver后仅SIGSTOP父driver。当前90616候选自然完成、90613锁释放后交出窗口；不重启或重跑。

- 93merger报告正常完整hook和INT稳定回归PASS并归还窗口；已回读85474仍是同一98 rust escaped-secret语义driver，再SIGCONT继续剩4项。没有新增driver或重复候选。

- 首次正常full-hook在scripts/tier-a/stage.test.ts实际失败，根因是本人sidecars/node、codex为指向主树的符号链接，被asset escapes sidecars正确拒绝；末尾ENOENT为未生成暂存目录的连带失败。14产品输入保持稳定、HEAD未变；协议/格式/类型/Clippy/desktop/Gateway已过，Rust全量尚未执行。把本人三个ignored链接保全后，用APFS克隆物化主树同一固定运行时，逐文件SHA和相对链接目标一致，runtime-materialization.json保留证据；不改产品或降低资产门槛。96冷RED已自然完成归还窗口，随后正常hook重试。

- 2026-11-18（接续实现者，正式交回收尾）：读交接 98 节、ORIGINAL-REQUEST、归档 SESSION、根 AGENTS 与 orchestration／testing／environment／issue-tracker，加载 ub-mode。复核票树干净（仅 delivery/98 未跟踪），HEAD ed1084fac、tree 54c6e036；旧 driver PID 85474／80606／59139 均已不存在，不恢复。不改产品代码，不重跑整套检查。
- 审计只读原件：product-commit-2 的日志 SHA-256 与回执一致、exit 0、378 项产品输入与 HEAD 逐字相同、stagedTree 等于提交 tree；日志内 desktop 486／Gateway 48／fixtures 145 通过，Rust 1195 passed／0 failed／26 ignored。product-commit-1（exit 1，sidecars 符号链接越界）与 runtime-materialization 原样保留。
- 五份 RED 回执均 TEST_FAILED、输入前后稳定、原始产物哈希一致，失败诊断命中预期（缺解决草稿、尚未支持冲突附件、超限被受理、JSON 转义秘密被受理）。coverage-rust-escaped-secret 的 228 项输入与 HEAD 完全一致、27/27；coverage-ts-frozen 26/26，唯一差异为生成协议三条注释（coverage-applicability.json）。30 行变异 comparison 全部 KILLED（13 工具＋17 语义），0 存活、0 等价；18 个变更函数源码与 HEAD 一致、CRAP 最高 6。
- 写 closeout-binding.py（只读）生成交付目录 full-check.json、acceptance-evidence.json、RAW-MANIFEST.json；七条验收逐项绑定到 PASS 回执及同一 HEAD 完整 hook 日志中的同名用例，无缺项。更新 README 开头与检查段、IMPLEMENTER_CHECKPOINT、票 98 Comments（State 仍 open）；本 ACTIONS 镜像到交付目录。随后 docs-only 提交，集成交 fresh merger。
