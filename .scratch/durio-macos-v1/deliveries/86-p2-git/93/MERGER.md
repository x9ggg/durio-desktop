# 93 fresh merger：面板 Git 写通路

## 集成身份与核验

- 起始 INT `a9ae1b40d55c76d00dddc300020d855fc7a4bd34`，tree `ffdb33fbf0ed6cf1b647ba3455e83cdec296f202`；来源 `ticket/93-panel-git-operations-init-and-staging`／`ef071c93f302448ae0d3e5ca2c1d93f9c2d51aff`，tree `c3dd8e09abc8b32035481f9ab6190ea5a370a658`。两侧起始 clean；原产品 `78961c09ffce7135ec21e72ee0f189b643386e6a`。
- 当前 INT 先合入来源，正常合并提交 `ff5eeda2e6e283b605885abf4fb831d229b44023`，tree `503f23a4d5c0e923c666766b0c6431a1cff373e2`，再正常快进 INT。后续仅更新交付与票据。
- 独立核验 1,612 份冻结原件、149 份 receipt 的 447 份 plan/stdout/stderr 哈希；15 组 RED 都有指定目标的实际行为失败，完整诊断保存在 `merger/red-diagnostics.json`。生命周期失败来自真实 filter 已进入、已登记意图后的取消/撤销及真实结果缺口；没有拿超时或事件消费后调用代替派发顺序证据。
- 原 107 个变更函数 CRAP 均 <10，最大 9.0011；84 个唯一接受变异（66 工具＋18 语义）独立重比对全部 K。四条历史存活/未接受记录、初次协议11打包夹具失败及修正均保留。当前存活与等价为0。
- 监督器两点以实际 private harness/program 路径及 SHA 绑定修正后的接受记录为准，保留旧消费者绑定导致的两次非接受结果。stdin 存活由真实 fsmonitor 非阻塞读取的 EOF/OPEN 事实杀死，未判等价；原始绑定、诊断和候选源码仍在持久原件中。

## 合并与度量适用范围

九处显式冲突只组合既有模块、命令、迁移与接线。42 项既有迁移按原字节、原顺序保留，追加第43项 `git_panel_operation`，尾部依次为91 `git_capture`、92 `git_effects`、93面板记录；旧 schema 夹具同时撤去这些尾结构。94的只读历史面板与93的初始化/操作控件并存。

95的 `comparison: null` 冲突行仍为静态行，普通暂存/放弃控件仅在已有非空比较分支挂载。两处所有权返回按 `Box<GitChanges>` 既有契约解包；93视图夹具只补空 `operation`/`conflicts`，原断言不变。协议保持12，Gateway打包两处精确版本夹具也为12。

100个原变更函数字节相同；两个函数只有上述透明Box解包，复用原控制流覆盖率和CRAP（5.0729、4.5926）。其余5处组合函数实际刷新 crapper：`main` 2、旧schema辅助6、`ChangeGroup` 6、`ReviewPanel` 6、协议生成3。协议生成覆盖率100%；薄JSX和未执行的接线按0%保守计算，不冒充组件/原生覆盖。dryer唯一1.00候选仍是原有未变薄命令，无涉及本票组合函数的≥0.8重复。

84项变异复用原测试的有效失败与源码绑定；明确没有在完整新INT重跑全部变异。变异函数逻辑未改，两行Box及夹具新增空字段的逐字证明见 `merge-equivalence.json`，组合依赖由正常完整hook和INT真实回归验证。首次只读指纹脚本误用Rust不可用byte offset得到空hash的无效尝试保留，随后按原工具line fallback更正，未改产品迎合脚本。

## 两侧检查

来源正常 `.githooks/pre-commit` 完整 `pnpm check` PASS：Rust **1220 passed／0 failed／26 原有 ignored**，desktop **502**、Gateway **48**、scripts **145**，协议、格式、文档、类型、Clippy通过。外层receipt保留 `SOURCE_CHANGED`：提交成功改变HEAD，381份输入内容前后无变化，暂存tree等于提交tree；不改写该标签。443项非归档受控输入在来源、INT及提交中逐字一致。

INT在稳定 `ff5eeda2e6e283b605885abf4fb831d229b44023` 的独立target实际通过 **30监督器＋127宿主＋83纯视图，0失败、0忽略**；40／238／101份输入前后及当前哈希相同。覆盖真实GitPanel22例、Shell/PTY监督器30例、终端/Host退出、Git读取/历史/冲突、捕获和旧schema迁移，以及Git/文件树/恢复视图。并入后未增加产品改动，没有为收尾重复全量。

## 下游、技术关闭与边界

93八项自动验收、RED/GREEN、度量/变异及并入后检查成立，State closed，Resolution `completed（技术关闭，待用户接受）`。稳定PASS后立即交回产品HEAD/tree，96、97前置已满足；99与100仍等待96。给100的契约见[实现交付](README.md#给后续-git-效果票的记录契约)：意图先写，结果Blob后引用，`result: null`及`collection: pending`均不能当作无变化或进程已收束；普通面板动作无Change Batch且不取Agent写入归属。

P2场景4只新增“外部部分暂存展示/刷新保持”的前提，提交仅含index仍待96；不把整场景或Git操作面记通过。父票86保持open，只追加Comments；41和p2.md不改。全体候选固定后的Standards/Spec双轴评审与最终完整检查仍属总流程。未运行原生UI、真实模型/Provider、默认应用数据或真实凭证/Keychain/TCC；未推送、未合main、未写GitHub。

## 原件保全与常规回收

持久根 `/Users/nineofour/Durio-artifacts/p2-git-86/93/`，本轮在 `merger/`，机器索引见 [MERGER-ARTIFACTS.json](MERGER-ARTIFACTS.json)，行动理由见 [MERGER-ACTIONS.md](MERGER-ACTIONS.md)。冻结原件原样保留；另保全 **12244份ignored原件、332918253bytes** 与 **303条符号链接目标**，含非缓存候选源码、metrics、LCOV、profiles及覆盖二进制，逐项SHA复核。候选.git链接不遍历；固定sidecars、依赖及常规构建缓存不算唯一证据。

来源tracked/untracked为空、已被INT包含、lsof无文件或cwd占用后，正常 `git worktree remove` 成功，没有force；分支保留在 `ff5eeda2e6e283b605885abf4fb831d229b44023`。可用空间 `82023636992`→`91964964864`bytes，实测差值 `9941327872`bytes；可能受并发活动影响，属于常规集成回收，未触发低磁盘应急清理。
