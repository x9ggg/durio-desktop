# 94 行动记录

- 读取执行授权与必读约定；从 INT c665fb5669e56d5ffc9e404f7a846e61784f7304 建 ticket/94-commit-history 独立树，保留主树与其他票工作。
- 复用 git_read 的库读取与真实 GitFixture、既有 DiffView 呈现；用独立 git_history 协议模块避免并行票共享结构冲突。
- 先写有界分页及元数据真实仓库用例。游标携带 HEAD 和偏移，HEAD 变化即拒绝续页并要求刷新，以免混合历史。
- 独立安装锁定依赖，复用主树随包运行时的 APFS 克隆；所有 Rust 检查经 shared heavy 锁，构建前可用磁盘约 84 GiB。
- red-pages 有效命中「提交历史尚不可用」；green-pages 在 121 次真实提交上通过 50/50/21 分页、真实元数据、无重复及 HEAD 变化拒绝续页。
- 前端 red-view/red-flow/red-detail-view/red-time 分别捕捉缺列表、缺分页与失效处理、缺详情、超范围时间崩溃；对应 GREEN 已通过。详情 fixture 在 GREEN 前改为既有 DiffSide.version 形状，原始 RED 来自点击后详情未显示，非编译错误。
- 历史展示保留完整 SHA 用于读请求，短 SHA 8 位仅用于显示；时间以 UTC 明示。Git 异常时间保持 Unix 秒可见，不让单个提交破坏整页。
- 分页列出当前 HEAD 可达的全部提交（拓扑顺序），文件清单与 Diff 只展示当前 Workspace 内的主 Repository 路径；跨路径范围或嵌套仓库不扩展授权。此自主裁定沿用票 22 的 Workspace 范围及票 86 的读取入口契约。
- red-details → green-details 通过保存对象比较；red-empty 有效命中 unborn HEAD 被当作读取失败，后续 red-scope 同轮已验证 empty/detached 与 merge 回归通过。green-empty 的薄 Tauri 接线拼错 Host 类型导致 COMPILE_ERROR，原件保留；已按 main.rs 现有 Host 接口修正，不把该失败当 RED。
- red-scope 明确失败于返回仓库外及嵌套路径；green-scope 五个用例通过。后续加入二进制/symlink、跨 Workspace 重命名、无后续页边界、陈旧身份/损坏元数据/非法输入覆盖。
- 将 JSX 中的可用性与展示判定移入纯视图接缝，使组件只呈现；red-presentation → green-presentation 已通过。运行实际 mutator，逐行窗口释放共享 heavy 锁；独立候选与 receipts 保存在持久原件目录。
- 变异证据审计发现第一轮工具虽标 KILLED，候选没有 receipt：不是有效击杀，全部保留并排除。Attack the Premise：前提“工具 KILLED 表示候选测试实际执行”不成立；两个主体（mutator 退出码判定、外部 evidence CLI）持有不一致结论。撤销以工具标签代替 evidence 的赋值，只接受原始 TEST_FAILED 与有效 compare KILLED。
- 根因：候选 overlay 的 evidence.mjs 是 symlink，CLI 自身判断 argv 路径与 import.meta.url，不相等时不会执行 main；Node 退出 0 却无 receipt。修正 wrapper 以 resolved 的真实 CLI 路径调用、工作目录仍为私有候选。后续逐项核对 receipt 与 compare，初轮无效点将完整重跑；未修改产品或测试以伪造击杀。
- 修正后先暂停四个队列 driver，保留已在途候选自然完成。pilot `mutation-ts-runs/1794638229767887000-27520` 真实私有源码 `historyEmpty === → !==`，TEST_FAILED，compare KILLED，失败为 `'' !== '还没有提交'`，候选与原件 SHA 均绑定。确认后恢复队列。95 核实其 plan 会实体化 evidence.mjs；本票漏此输入造成区别，resolved CLI 路径解决。
- 覆盖率原始 profraw／profdata、对应宿主测试与协议生成二进制、两种 LCOV 共 60 份（96,891,881 bytes）已拷贝到持久 `coverage-originals/`，逐份 SHA-256 保存在 manifest；没有把构建二进制加入 Git。
- 前端 TypeScript 类型检查修正后 PASS；`green-frontend-current` 在生成的 number 时间声明与当前测试上 PASS。原始测试的数组取值已加实际存在断言／可选读取，不用类型强转压制编译器。
- 按协调者调度，当前四个已排变异片段自然完成后暂停 driver，06:43:08 UTC 起让出共享 heavy 给票 95 的有界变异窗口；未打断候选测试。期间完成 RED 索引、无效变异清单、覆盖率原件及 dryer 重复范围核对，待窗口结束恢复。
- 配合非 FIFO 的 lockf 调度：原四路队列在各当前片段自然结束、原件审计后退出；`retired-drivers.json` 记录精确 PID 与终止事实，确认没有旧子进程或遗留暂停。93 已取得真实 RED 窗口。后续只按候选 SHA 的未匹配项进入一个队列，组间释放 10 秒并支持边界暂停。
- 实际存活：`renames(true) → false`（receipt `1794639718466553000-72029`，compare SURVIVED）；默认仓库配置仍开启重命名检测。保留原件，给原有重命名夹具显式设置 `diff.renames=false`，检验产品的显式选项；产品逻辑不变。旧测试原字节另存，随后单点复测该存活。
- 将时间字段的说明从 Rust doc comment 改为普通注释，避免 ts-rs 在生成类型中带入行尾空格；不改变 JSON 或 Rust 字段。重新生成完成后检查差异与类型，保留此前检查输出。
- 最终所有 33 工具点与 10 个语义候选均有私有源码、实际 TEST_FAILED、有效 compare KILLED；当前 43 唯一候选全部 K，无存活。历史 1 次 SURVIVED 已用更有区分力的真实仓库配置夹具杀死；17 次无 receipt 均单列 INVALID，不计 K。唯一串行队列已正常退出，没有遗留暂停或后台候选。
- 最终 crapper 41 个变更函数最高 7.0、全部 <10；dryer 只有与起点逐字相同的 toolchain_status/model_settings 对。产品源码、当前工具点、逐候选审计、RED 索引与覆盖率原件已冻结，继续走普通 hook 本地提交，不跳过检查。
- 07:31:57–07:36:28 UTC 正常 `.githooks/pre-commit` 完整 `pnpm check` PASS，产品提交 `0a73ba82fbe112fdc25fa2870fdeea0bdf68a38b`、tree `7935fb24d34e68715bd6456a5c2c031fbeb51bce`。Rust 1194／0／26 既有 ignored，desktop 488、Gateway 48、scripts 145；13 个变更产品文件前后与 Git 对象指纹逐一相同。释放重型锁后立即通知 93／98 恢复。
- 所有 ignored 原始度量、覆盖率与候选证据均另存持久根；完整 `.metrics` 原件也保存在 `metrics-originals-final/`。最终只追加身份、原件哈希与交付文档，通过普通 docs-only hook 提交，不重复产品检查。新 INT 的票 95 Box／operation／conflicts 接口由 fresh merger 负责同步和复核。

## 94 fresh merger（2026-11-14）

- 从 INT f3e68cd4 与来源 736224491 干净接管；核对 1456 原件、113 receipts 的 339 份原始产物、13 产品源码，9 组 RED 确为指定行为断言失败；43 个当前 K 用原比较计划独立重新核验，保留 1 历史 SURVIVED 与 17 无 receipt INVALID。31 宿主／45 视图 GREEN、41 函数 max CRAP 7、完整 hook 1194／0／26 均核对。
- 先把当前 INT 合入来源，唯一冲突为 SYNC 末尾并列追加，双方记录均保留。95 Box／operation／conflicts 的适配已在其既有夹具中，94 的历史专用协议与夹具不引用这些结构；不凭假设改产品或测试。组合差异仅 git_read 模块声明、协议导出及生成函数，后续正常 hook 与受影响回归验证。

- 来源同步正常产品提交76047883完整hook PASS：Rust1198／0／26既有ignored＋desktop491／Gateway48／scripts145；434受控输入提交前后／对象／INT一致。40函数字节不变，组合typescript生成函数实际llvm-cov／crapper／dryer刷新为覆盖100%、CRAP3、无重复。
- INT正常FF后稳定35宿主＋48视图PASS，192＋96输入前后与当前一致、raw哈希一致；07:50:09UTC发root／93／98产品HEAD/tree并释放heavy，不再改产品。94独立历史协议不需为95的Box或必填字段增补夹具；没有产品缺陷修复。
- 追加核对发现旧17条INVALID索引中，run1794638456517670000-34785后来已有独立有效K且在正式43项内，旧wrapper-failure指针不存在；当前仍无receipt为16条。按协调者指示保留原索引和原判，活跃README／Delivery record明确历史截面与当前事实，不凭无效标签计K。
- 回收前3233份ignored原件152531419bytes、189链接目标清单及刷新后7份4793151bytes逐SHA保全；27处可重建缓存不作唯一证据。来源clean、已集成、lsof无占用后正常remove，分支76047883保留；磁盘83155771392→92653268992bytes，增加9497497600bytes，差值可能受并发影响。
- 技术关闭94并同步README／SYNC／任务图／SCENARIOS；100仍等96，场景13不整场通过。86只追加Comments，41与p2.md不改；不做native／Provider／凭证／main／remote。最终双轴评审由总流程承担。

- 收尾docs:check PASS（4份维护文档，交付归档excluded），git diff --check PASS；86 Comments前正文、41、p2.md、main和434产品输入不变核验通过。正常docs-only hook提交，不重复产品全量。
