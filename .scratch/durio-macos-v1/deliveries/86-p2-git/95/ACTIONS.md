# 95 实施行动与理由

- 2026-11-14：读取 SESSION、项目约定、已确认规格与 88–91 接口证据。责任为检测与呈现，不包含解决动作。
- 从已核验的 INT `01cb8b5c2ff2da08825d784b15e36d5722e13446` 创建独立票树，保留主树与 INT；原件统一存入 `/Users/nineofour/Durio-artifacts/p2-git-86/95/`。
- 与 92 实现者协调进行中操作协议与读取判定，避免两个来源；沿宿主入口和纯视图两条已确认接缝测试。
- 前端 `red-view` 有效失败：缺少「合并进行中 · 4 个文件有合并冲突」；随后 `green-view` 与 `coverage-ts-initial` 通过。状态头共用纯摘要，`X` 独立标记；冲突列表不提供不存在的单一 index Diff。
- 初次 `pnpm sidecars:fetch` 遇 raw.githubusercontent.com TLS exit 35；按环境约定重试成功，固定运行时已验证。只下载允许的随包运行时。
- 92 正常产品 hook 优先完成；95 尚未启动 Rust 冷构建，不竞争共享重型窗口。前端 crapper 初测全部 <10、dryer 无 >=0.8 候选，mutator 已实际扫描，执行结果后续保留。
- 在独立临时仓库用系统 git 做 rename/rename 夹具勘验：同一基线文件分别改名为 current 与 incoming 后 merge exit 1，真实 index 分别出现 stage 2／3／1（AU／UA／DD）。后续用这一真实来源覆盖少见冲突类型，不通过伪造内部类型来测试分类。
- 宿主 `red-host` 已有效失败：真实 merge 已由系统 git 产生未合并 index，公开 `workspace_status` 返回 operation null，指定断言失败；冷构建成功，无超时或零命中。随后实现只读阶段分类与二进制读取，仍待 92 的共享操作判定并入后完成该切片 GREEN。
- 冲突类型直接匹配 libgit2 的 ancestor／our／their 三个 Option 阶段；不把它们转换成额外中间布尔状态。工具的枚举映射盲点将由逐项语义变异补充，实际工具扫描与执行分别留档。
- 前端第一轮工具候选执行完毕：22 个实际候选全部由 `check:evidence compare` 判为 KILLED，均有基线、候选源码、原始输出与同一失败目标的比较记录。不是仅据 mutator 的终端标签计数。
- 让出重型窗口给 fresh 92 merger；95 所有 heavy 命令均已结束，等待稳定集成 tip 后同步依赖。继续补充罕见 rename 类型视图与真实仓库回归夹具，不写 INT。
- 已用逐字节校验的自有补丁备份正常快进至 INT `17bed633badc6ed1aa1ce361ee83d89a99534ba8`，补丁三路应用全部干净。GitOperation 只引用 92 的类型与 `observation::operation`，函数体原样、仅开放模块内可见性。
- 宿主 `green-host` 27/27 PASS，包含四种真实操作、无标记冲突、rename 阶段、外部中止与完成、缺失 blob 失败；前端类型检查与最终视图覆盖率也通过。
- 首次覆盖率命令把过滤词置于 cargo-llvm-cov 的子命令位置，返回参数错误（`coverage-rust-final`，不算测试或 RED）；按帮助修正 `--` 后过滤，`coverage-rust-final-2` 27/27 PASS 并导出 LCOV。
- 实际 crapper 首轮发现 `read_tree` 新增操作读取后 CC=10（100% 覆盖仍 CRAP=10），需拆出仓库属性投影；协议生成函数因未计 CLI 执行覆盖率而为12，将用真实生成器一致性检查采覆盖。其余变更函数均 <10。原始结果改名保留在 `crapper-before-refactor.txt` 等，不覆盖失败记录。
- 在已有 27/27 行为基线下提取 `repository_status`，让 `read_tree` 只组装仓库属性与状态结果；不改公开协议值。随后跑 instrumented 真实读取回归，而非为内部 helper 新增镜像测试。
- 重型公平性协调：首个 Rust 工具候选已 K；第二个尚未派生变异进程、仅在 lockf 等待。为让 93／94 的有界 RED/GREEN 先执行，取消本人该等待（exit -9），保留空日志与批次记录，明确不计变异或失败测试；没有中断执行中的采证。后续循环每次释放后留出短间隔。
- Attack the Premise：两次覆盖率采集入口在参数解析阶段失败，错误前提是「cargo-llvm-cov 的参数能按 cargo 的形式及直觉跨子命令组合」。受影响的是本人编排脚本，产品行为测试均已实际通过。先撤掉该假设：按当前工具帮助与明确的互斥报错调整；先保留现有 profile／LCOV，再用单独的真实生成器命令合并覆盖，并核对原 profile 没被清除。第二次失败 `coverage-protocol` 明确是 `--no-report` 与 `--no-clean` 互斥，不能计作测试或有效覆盖。
- 与 93 对齐合并边界：普通暂存只作用既有三组／非 null comparison；95 的合并冲突组保持静态行。后续标记已解决／继续／中止属于[票 99](../../../issues/99-resolve-continue-and-abort.md)，须按[票 41 Q6](../../../issues/41-git-operations-surface.md#answer)先处理残留标记警告。早期协调消息误写96，已向93与协调者更正；96实际负责提交。
- 最终 CRAP：17 个变更产品函数全部 <10，最高 9.0609；生成器真实一致性检查 `coverage-protocol-2` PASS，之前的51个 raw profile逐个哈希核对未被清除。最终 dryer 对宿主、前端与协议源全扫描，没有与本票变更函数重叠的 >=0.8 候选，既有重复保留原报告与范围排除依据。
- 核对实际运行时：纯视图工具／语义变异的 Node 是本机 `v26.8.2`（每个基线与候选使用相同命令和环境）；项目覆盖率与正常测试使用已验证随包 `v26.13.0`。两种实际检查独立记账，不把纯视图测试描述为原生 WebView 验收，也不为稳定的纯 JS 判定额外重跑相同变异。
- 2026-11-14 06:43:08–06:49:27 UTC：93／94 已排片段自然结束后，使用协调者安排的连续窗口清完候选；结束即通知恢复，没有把产品 hook 混入该窗口。
- 最终审计：50 个唯一当前候选全部有效 KILLED（24 工具＋26 语义），26 个语义目标无遗漏，全部基线输入哈希与当前源码一致。共73个历史实际候选与所有原始失败保留；23个旧输入／重测候选不混入当前计数。准备正常产品提交，已核实 `.githooks/pre-commit` 使用随包 Node 并实际运行 `pnpm check`，不绕过 hook。
- 正常产品 hook 首次运行于06:53:41–06:54:13 UTC，协议／格式／文档／类型通过，Clippy 因 `GitTreeStatus::Ready` 达248字节拒绝，尚未提交。结束即释放并通知93／94恢复；`product-commit-1.log/json`保留真实FAIL，不重写。
- 修复严格只有两行：Ready.changes 改为 `Box<GitChanges>`，组装处 `Box::new`；不抑制lint、不改分类器或测试。`coverage-rust-boxed` 27/27、`coverage-protocol-boxed`逐字一致性、`clippy-boxed`全部通过；17函数CRAP仍max9.0609，dryer仍无本票重复。
- 布局之后新跑发生源文件变化的两个git_read候选，均K；另12个Rust候选的源文件与测试逐字未变，唯一输入差异被严格限定为上述透明Box两行，按公开JSON回归与TS输出字节不变证明复用。最终50项＝38项全输入逐字一致＋12项有明确适用性绑定的复用；无存活、无漏跑。原始75个候选均保留，不把复用说成新执行。
- 第二次正常产品hook于07:11:00–07:15:23 UTC完整PASS，创建产品提交 `4cf4e8076afef86008ce00e624d22ddf5e1a08b9`。382个产品输入前后相同，逐个匹配该提交，提交tree精确等于hook前暂存tree；未跳过任何检查。desktop483、Gateway48、fixtures145，Rust1190 passed／0 failed／26既有ignored。结束即通知93／94恢复。
- 最终只更新本票交付与责任票，保留open给merger；没有另开评审，也不修改共享README／SYNC、P2结果或父票正文。原件均持久化，准备正常docs-only提交后交回。


## 95 fresh merger（2026-11-14）

- 核对SESSION、职责与契约；起始INT c665fb566与来源de33f62aa均干净，merge-tree无冲突，当前INT相对来源依赖17bed633仅92记账文档。
- 独立核验1695原件、129回执的387原始产物、15源码文件、17函数CRAPmax9.0609及dryer范围。两份有效RED均命中需求断言。逐项50K为38当前输入＋12透明Box布局复用，精确两行差异、公开JSON回归、生成类型与Clippy绑定成立；保留75历史候选和首次Clippy失败。
- 来源正常docs-only同步提交34422e317；382完整hook输入逐字匹配，因此复用现有完整检查，无重复source产品检查。INT正常FF后独立target稳定27宿主／22视图PASS，188＋9输入及raw哈希一致。07:26:55UTC释放heavy，并通知root解锁98及93／94恢复与合并注意。
- 保全ignored度量／覆盖／候选源码／schema共9530份249920946bytes与487链接目标清单，不遍历候选到来源的.git链接；81处可重建缓存不作唯一证据。独立核对source干净、已集成、无占用后正常回收，分支保留。
- 技术关闭95、同步主题README／SYNC／任务图／场景10；保留93普通暂存排除null冲突组、Box／必填字段夹具、99全Repository继续门控指针。86只追加Comments，41和p2.md不改；无产品修复与新增裁定。最终文档检查另附。

- 回收实测可用空间增加12282068992bytes；normal remove成功、未force、分支保留。一次只读worker Git inventory因.git符号链接产生告警，改用不追随链接扫描保全；没有产品失败或源码丢失。收尾docs:check的4份受维护文档与diff --check通过，protected docs／main／产品不变核验通过。
