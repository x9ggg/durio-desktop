# 票 91 行动记录

- 2026-11-14：读取 SESSION、适用项目约定、ub-mode、tdd、implement-spec 与票 86／91、41 决议及引用依据。由集成 f0696e74d83292097e12280f1af4e87cb527c7a9 建立独立票树，主仓库工作区无未提交改动。
- 2026-11-14：确认现有批次通过 baseline_id 唯一关联基线检查点；捕获 Git 位置放在检查点上，批次复用该关联，避免两份事实漂移。每个结果检查点独立记录其实际捕获位置。
- 2026-11-14：与 90／92 协调共享文件：90 的 ReviewPanel 范围切换与本票恢复提示分离；92 的观察快照独立子模块。GitCapture 保留 branch／head 两个可空字段以表达 unborn 与 detached；宿主只读取，不运行 git。迁移均追加，merger 排序。
- 2026-11-14：恢复当前只有执行入口、没有用户可见预检。新增只读预检入口，在实际恢复前展示位置差异；继续后仍走原有文件版本规则，不以 HEAD 差异拒绝。
- 2026-11-14：锁文件依赖从 pnpm 本地存储安装；随包运行时从主 checkout 用 APFS clone 复制，未下载或读取用户配置。全部重型命令执行前磁盘约 90 GiB，经 heavy.sh 共享锁运行。
- 2026-11-14：`red-capture` 在宿主接口断言中因 gitCapture 为 Null 有效失败；最小持久化实现后的 `green-capture-first` 通过。`red-precheck` 在相同真实仓库接口因返回 Unrecorded 而非两边位置有效失败；`green-precheck-first` 五个用例通过，含 HEAD 差异单独不拒绝、文件版本冲突仍暂缓及 index 原字节保留。
- 2026-11-14：前端 `red-view`、`red-unavailable`、`red-flow` 分别覆盖位置提示、读取失败提示、确认与迟到请求隔离；`green-view-flow` 五个用例通过。将可测的异步预检流程提取到纯视图模块，使呈现组件保持薄层，初步 crapper 的 ReviewPanel CC 从 5 降到 2。
- 2026-11-14：HEAD 读取改为从同一个解析后的 Reference 得出分支与提交，避免两次 HEAD 查询混合不同位置；捕获入口仅在 Workspace 根已成功打开时读取 Git。增加旧库迁移后仍能恢复的回归，复用现有旧 schema 夹具并撤去新列。
- 2026-11-14：TypeScript 检查曾报 `restoreGitView.test.ts(62,29): Property 'batchId' does not exist on type 'never'`：assert.deepEqual 空数组把回调写入的测试收集器缩窄为 never[]；改成断言 length，类型检查通过。该静态诊断不是 RED。
- 2026-11-14：`green-rust-first` 通过：124 passed／0 failed／1 原有 ignored，覆盖恢复、审阅、基线、批次持久化与 Git 读取。旧 Git 仓库检查点去掉新列后由真实前向迁移恢复，既有版本与审阅保持，gitCapture 仍为空并能实际还原文件。dryer 初轮唯一 ≥0.8 候选为未改动的 main.rs toolchain_status／model_settings；后续范围核对保留原件。
- 2026-11-14（Attack the Premise）：首轮 capture／precheck 两个变异同样没有 receipt。错误前提是「overlay 中的证据入口保留 symlink 也会运行 CLI」；Node 的 argv 路径与 import.meta.url 实际路径是两个不相等的入口身份，脚本 guard 因而跳过 main。移除该路径假设：证据脚本加入实体化输入，并用 Node 直接调用同一个 evidence.mjs 入口，避免 pnpm 在 overlay 自动安装依赖。首轮工具标签全部作无效尝试，原始 wrapper-failure 与 mutator 日志保留，不计 KILLED；产品和锁文件未改变。
- 2026-11-14：第二轮工具产生真实 receipt／compare：Rust 两点有效 K，TS 六点有效 K、两点存活。两点分别为非空 Git 分支上的 `?? → ||`，以及仅作相对令牌的计数初值 `0 → 1`；未当作覆盖成功。后续等价表达改为显式 null 分支与唯一 Symbol 令牌（也去掉计数溢出边界），旧点保留为 retired，当前代码重新变异。
- 2026-11-14（自主裁定）：再次对照票 91 What to build 与票 86 用户故事 41 的「另一个分支或提交」，在不同分支指向同一提交时也提示分支差异，并明确 HEAD 相同。票 41 Answer Q4 要求 HEAD 不同时明示、文件版本冲突才暂缓，没有禁止分支差异提示；此补充不改变任何恢复拒绝规则。新增 `red-branch-view` 已有效失败；随后前端六项 GREEN 通过。宿主同样先补有效 RED，再局部修改，旧度量只复用仍适用部分。
- 2026-11-14：`red-branch-precheck` 在真实同 SHA 分支切换后有效失败，随后由宿主统一返回 headChanged 判定；最终仪器化回归 124/0/1 ignored 与协议检查通过。并发自查发现取消后迟到拒绝仍可能发布旧错误，`red-late-error` 先有效失败，再仅传播当前预检错误；最终前端 7/7 GREEN，类型检查通过。
- 2026-11-14：最终质量记录：22 个变更函数最大 CRAP 8.0291；dryer 无涉及变更函数的 ≥0.8 候选；17 个当前有效 K（工具 10、补充数据流 7），零当前存活／无效。capture／存储五点源码与行为未变而复用，其余预检与视图按最新源码重测；全部 raw receipt／compare 校验和、候选源码与历史无效／存活记录通过 audit-mutations.py 核对。
- 2026-11-14：第一次正常产品提交 hook 拒绝提交（HEAD 未变）。协议、格式、类型、Clippy、前端／Gateway／scripts 通过；Rust 宿主 1029 passed／1 failed／22 ignored。原始诊断为 `store::verification::tests::model_requests_restored_paths_and_the_task_scope_are_read_for_the_judgment` 的 `table code_checkpoint has 5 columns but 4 values were supplied`，在 fixture 的无列名 INSERT 即失败。全源码搜索只有这一处夹具使用该旧写法；改为显式列出原四列，新可空列走默认 NULL，所有原有行为断言原样保留。原件见 `product-commit.log`／`product-commit-result.json`；这是夹具对前向加列的兼容修复，不是放宽产品验收或用重跑代替归因。
- 2026-11-14：`green-verification-fixture` 精确命中上述用例并通过；只改一行夹具 SQL 的列清单。产品、所用 Git 夹具与 17 点质量证据的目标行为未变，复用原质量检查；随后按正常 pre-commit 重新执行完整检查，第二次提交日志独立保存，不覆盖失败原件。
