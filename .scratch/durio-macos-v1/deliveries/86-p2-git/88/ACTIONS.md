# 88 行动记录

- 2026-11-14：读取 SESSION、AGENTS、实施/TDD/ub-mode 技能、领域术语、平台 ADR 与 86/88/41/22/21/25/09 的适用契约。分支起点为集成文档提交 101da0f85，02d829fcc 为祖先；主工作区干净。
- 创建独立票 worktree，使用现有依赖和随包运行时的 APFS 克隆以避免共享可写构建目录。原始证据放在 /Users/nineofour/Durio-artifacts/p2-git-86/88。
- 按票 21 固定 git2 =0.21.0、关闭默认特性、启用 vendored-libgit2；已与 87 实现者对齐。来源：https://docs.rs/crate/git2/0.21.0/source/Cargo.toml 与 README；真实临时仓库的副作用哨兵测试仍是验收依据。
- 保存并核对 red-identification（真实仓库返回 NotRepository 的行为失败），最小实现识别 main；首次 GREEN 发现 libgit2 根路径尾斜杠，规范化实际根路径后通过。
- 前端分步保存 red-header、red-header-facts、red-marks、red-refresh-failure、red-refresh-burst、red-refresh-late；每次核对实际断言后最小实现。已验证头部、字母、失败清空、合并刷新和 Workspace 迟到读取。
- 仓库关系 RED 首轮计划误把测试过滤参数放到 argv[5]，工具判 COMPILE_ERROR（实际为命令参数错误），保留原始证据且不当作 RED；修正 argv 后另存 red-relations-2。
- red-relations-2 的三个指定用例均因仓库关系缺失而失败；实现上级仓库、linked worktree、游离 HEAD、unborn 分支和非仓库识别后四个宿主用例通过。适配 git2 0.21 的引用名称 Result API 时有一次编译错误，未当成 RED。
- red-tree-status 的三个用例分别因空状态、缺嵌套标记和损坏 index 仍显示成功而失败。读取真实 status、按 Workspace 和嵌套 Repository 裁剪、失败即清空；七个宿主用例通过。配置的 hook/filter/fsmonitor/helper 哨兵未执行，读取前后 index 字节相同。
- red-copies 证明复制被误标 A；增加 libgit2 的 index 对 HEAD 复制检测后九个宿主用例通过。冲突使用独立枚举，既定真实 merge 夹具已验证。
- 前端补 red-deleted-rows、red-host-rejection、red-open-root；显示删除行、失败原因与根目录动作。追加迟到刷新、取消排队和可见行映射回归。十个前端用例通过；初步 CRAP 最大 7.0，dryer 无 >=0.8 候选。
- 通过 mutator 生成真实候选；专用 runner 暂装候选到本票隔离树、经 check:evidence 保存原始输出和哈希后原字节恢复并 touch，避免 Node symlink overlay 绕回原源码。重型流程持公共锁，最多一个候选；证据位于持久目录 mutation-ts-runs/。
- TS 第二轮工具标签为 29 killed／1 survived，但回读原始记录发现部分异步变异使请求悬挂，外层工具终止前未写出 receipt。两轮原始输出保留，这些未完成运行不计作有效 K。
- Attack the Premise：旧前提是「所有变异后的异步请求都会结束，runner 的 finally 总能还原候选」。mutator 的外层超时、证据运行器、被测 Promise 三个主体各自持有结束条件；两轮已证明该分配不成立。移除对 finally 的安全依赖：候选仅在 mutator 私有 overlay 中运行，输入先实体化；测试先断言请求已完成，再 await，悬挂以有效断言失败呈现。票工作树不再承载变异体。
- 追加 red-inflight-refresh，证明慢读取期间原实现会并发启动第二次扫描；改为同一 Workspace 一次在途读取＋一次合并后续读取，切换 Workspace 仍立即开始新读取。用一个共享完成 Promise 代替等待者数组。13 个视图用例通过。
- 私有 overlay 首轮（mutator-ts-3）工具虽报 34 killed，实际仅有通过基线，无任何有效 mutant receipt，全部不计。诊断探针发现 evidence.mjs 本身仍为 symlink，Node 的 main guard 未进入 CLI；把同一仓库证据入口也实体化并纳入哈希后先验证探针。原始日志和 probe 输出保留。
- red-metadata-paths 中上级 .git 漏监听与错误 core.worktree 被当成上级仓库均为有效断言失败。补外部元数据路径、实际工作目录包含关系与文件监听动态增减；24 个宿主／文件监听用例通过，含真实 FSEvents、linked 初始化后重绑、损坏 Git 元数据仍有普通文件事件。
- red-submodules 证明 deinit 后丢失嵌套标记；按 index gitlink 补上未初始化 submodule。读取不访问嵌套 index（损坏它仍可读主仓库），普通与未暂存重命名、symlink 不跟随、clean 文件 stat 变化不写 index、旧 Workspace 路径被替换也已验证。26 个宿主／监听用例通过。
- TS 私有 overlay 第四轮得到 31 份有效 K 比较与 3 个存活。补“过时结果在后续读取排队时仍隐藏”和“没有触发不自行重读”的断言；把版本计数改为不透明 Symbol，避免把身份当成可计算数值。第五轮 31 个候选均有 TEST_FAILED receipt 与 KILLED 比较，零存活／零无效（mutator-ts-final.json）。冻结的 13 用例 GREEN 和 V8 覆盖率见 green-frontend/。
- Rust 覆盖率首轮参数把 --no-report 与 --no-clean 同时使用，工具拒绝，未运行测试，保留 green-rust-coverage-1/。按[官方合并覆盖率流程](https://github.com/taiki-e/cargo-llvm-cov#merge-coverages-generated-under-different-test-conditions)保留 --no-report（自身即保留产物）并先 clean，再跑宿主接口和协议生成器，另存第二轮。
- 第二轮 27 个 Rust 测试及协议生成器检查均通过，最终导出因未建 target/coverage/rust 目录失败；原始失败保留。创建输出目录后仅补做 report（coverage-report-2/ PASS），未重跑已通过的测试。变更产品函数 CRAP 最大约 8.0，前端最大 7.0；原始全文件报告也保留了未修改主入口函数的较高值，不把它们冒称为本票覆盖。
- Rust mutator 用一个真实候选先验证私有 overlay、私有 target、强制重编与 receipt 比较路径；有效 K 指向当前 Workspace 身份门控。只关闭本包测试 debug symbols，不更改优化、断言或测试范围。后续分文件运行以释放公共锁。
- 核对固定 libgit2 1.9.7 的 diff_tform.c:300–301，FIND_COPIES_FROM_UNMODIFIED 已包含 FIND_COPIES，删除重复设置。增强 C 与无关 A 并存、元数据增减必须触发完整重读的现有行为断言。
- 清查并按 PPID、PGID、完整命令与 cwd 核对了前两轮无效 TS 变异遗留的 8 个测试进程组；仅向本票这些孤儿组发 SIGTERM。记录见 orphan-test-cleanup.json。新私有 overlay 运行与完成断言不再依赖超时终止。
- Rust 首轮：读取模块 9／9、嵌套模块 10／10 有效 K；状态投影存活两处、监听存活一处。子模块排除开关会阻止无关的 .gitmodules 语法错误拖垮主仓库状态，补充真实文件变更断言；移除后的 metadata 缓存必须允许再次刷新，补第二次真实入口读取断言。复制补充只处理 status 仍判 Added 的条目，删除重复的重命名判定选项。
- 为如实表述可观察结果，submodule 用例由旧名 submodules_remain_nested_when_uninitialized_and_their_index_is_not_read 改为 submodules_remain_nested_when_uninitialized_and_do_not_hide_main_changes；原 red-submodules 的 deinit 失败断言保留，历史 receipt 不改。
- 生成 TS 的字段文档产生一处新增行尾空格；把同样的路径说明移到 Rust struct 文档后重新生成，类型／序列化未变，不手改生成文件。
- 按 merger87 的要求，仅临时暂停批次调度器、让已开始的 nested 原始运行完整结束；87 INT＋36项窗口结束后恢复。源树及运行中的变异体未被中断。
- 协议文档重新生成完成，`git diff --check` 通过。前端最终 13 个用例在 `green-frontend-final/` 通过；视图源码与测试未变，协议仅调整说明注释，复用第五轮 31 个有效 K 的变异结论。
- 状态第二轮用最终源码重跑全部候选；`.exclude_submodules(false)` 已由真实损坏 `.gitmodules` 的主仓库可见状态断言杀死，原因与原存活点一致。监听只重跑原存活点；原始存活记录保留。
- Rust 最终原始记录核对为识别 9、嵌套 10、状态 14、监听变更点 12，共 45 个有效 K，无当前存活或无效候选；加前端 31 个，共 76 个。每项保存 baseline／mutant receipt 与同一失败目标的诊断比较；`mutator-rust-final.json` 校验 receipt 哈希及最终源码字节。已删的复制补充 `.renames(true)` 为 retired，不混入当前 45 点。
- 按最终源码启动 27 个宿主／监听用例和协议生成器的覆盖率采集；测试与工具均经公共 heavy 锁，启动前可用磁盘 103,408,222,208 字节。最终计划为 `green-rust-final.json`。
- 最终 Rust 覆盖率轮完整 PASS（27 用例与协议生成器）；56 个变更产品函数 CRAP 最大 8.006、前端最大 7.0。dryer's 全文件范围发现一组旧 `toolchain_status`／`model_settings` score 1.00，逐字比对起点相同，保存 `dryer-scope.json`；本票变更函数无 ≥0.8 候选，不扩大范围重构两处旧接口。

- 产品提交 `4595b66b93e54835ec5aacd5ef6de9cd05eab59f` 经公共锁完成，mandatory pre-commit hook 的完整 `pnpm check` PASS：desktop 444、Gateway 48、scripts 145；Rust 1149 passed／0 failed／26 ignored。原始 `commit.log` 与 `commit-result.json` 留存；核对最终 17 份产品文件 SHA-256 与冻结清单相同。后续只补文档身份，不重复确定性产品检查。

## Merger 整合与回收

- 2026-11-14：回读 SESSION、项目约定与 86/88/41/22 的契约，核对起始 INT `62ee65556312d2798a802ac755bd913e58178dc9` 与来源 `87ee8bc315ee75952bf650284628d222d4c815cf` 均干净。只承担合并、核验、票据角色。
- 审计 2101 份原件、220 receipts 的 660 raw 哈希、17 份产品源码；无不一致。读取 RED 真实断言，18 个 TEST_FAILED 记录有效，错误参数的 red-relations 保持 COMPILE_ERROR；当前 45 Rust／31 TS 的原始 baseline/mutant/comparison 哈希及 KILLED 全部一致。
- 变更函数 CRAP 56 项均 <10，最大8.006；dryer 唯一旧包装函数重复保持旧问题，不扩大实现范围。原存活／无效运行保留。
- 先通过 heavy.sh 合 INT 到票树。两处冲突只涉及同版本同特性的 git2 注释和并列的测试模块声明；保留双方。merge-tree 审计 42632 个条目，无其他差异，无未暂存产品源码。正常 merge commit 保留强制完整 hook，取得锁后可用102506946560 bytes。
- 将 source ignored 的度量、LCOV、profraw/profdata、原始覆盖二进制及生成 schema 共24份（94247839 bytes）复制到持久目录，逐字节核对。通用 target/node_modules/sidecar 构建与依赖缓存不作为原始证据保存；未删除 worktree。

- 正常合并提交 2a239255dd28f86ea0f587d7f4df9097ea38c60c 的完整 pnpm check PASS（1155 Rust／455+48+145 Node）；INT正常FF后稳定GREEN35/35＋13/13，输入和原件哈希相同。告知协调者解锁下游，后续仅记账与回收。
- 验证原件持久副本、来源树干净且无占用后，正常删除来源worktree并保留分支；空间差值7094349824 bytes。按门槛技术关闭88、同步README/SYNC/任务图/SCENARIOS，86只追加Comments，未改41/p2.md。

- 收尾 docs:check PASS（4 份受维护文档，交付档案 excluded），diff --check PASS；核对非.scratch零差异、86正文/41/p2.md不变。协调快照登记90、92已经分派，91待root安排；正常文档hook提交，不追加产品测试。
