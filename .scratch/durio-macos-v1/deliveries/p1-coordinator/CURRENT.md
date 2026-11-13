# P1 当前接续（2026-11-08，62／74 已整合）

总任务仍在进行：用户要求 implement-spec＋ub-mode 完成 P1 50–76，并指定所有子 agent fresh context、gpt-6.1-sol、max。不要把局部修复当总任务结束。完整按事件记录见[协调日志](coordination-20261107.md)；早前本文件可从 Git `65a8695f` 读取。

## 范围与固定入口

- INT `/Users/nineofour/.codex/worktrees/durio-p1-remaining/Durio-desktop`，分支 `codex/p1-remaining`。62／74 从 `4a30d04e2e104bdbe27a0af0da2494f61032230a` 本地整合，普通产品门槛通过的固定产品为 `af5b1966515abf2cf148853dc91db44514e32b63`（tree `a9113f75fa89fb39f5607a33fedceaee92b2c3e8`）。INT 的档案 HEAD 与 tree 以 Git 回读为准。默认 cwd `/Users/nineofour/Durio-desktop` 是独立 checkout。
- 授权实现、固定依赖、合成本机服务、正常本地提交、子分支及INT本地合并，50–75满足条件后技术关闭。禁止push/main/GitHub、真实Provider/Keychain、其他证书/签名/TCC、默认App数据；本轮临时合成HTTPS证书仅测试客户端信任已授权。47/76接受与关闭交用户。具体敏感验收先把候选和动作表准备可审阅，再请求当次授权。
- 初始交接 `/var/folders/2z/sxns83r94vl0_5wj2vtzwf800000gn/T/durio-p1-handoff-2026-11-06.md`。当前用户的模型要求覆盖旧 opus 指示。实现与 fresh merger 各自独立树，INT 单写。[实施简报](review-7dfd-20261107/IMPLEMENTER.md)
- 协调者的[本机接续记录](/private/tmp/durio-p1-01a1adb7-handoff-20261108.md)记录任务事实和资源交接。执行授权沿用本节及用户当前指示。

## 已整合与复审

- 第一轮固定 `7dfd0a07` 的[双轴评审与修复图](review-7dfd-20261107/README.md)，以及[后续57/75范围](review-7dfd-20261107/NEXT-REPAIRS.md)。53/62/63恢复、59/64/65/66生命周期、51/73缓冲退出、67/68 Verification、74资源首修都已整合。
- 第二轮只读固定 `ccf3f654`、tree `eba7333e`、80产品路径：[原始两轴与聚合](review-fixed-20261107/README.md)。Standards3／Spec4有重叠，全部静态；新缺口是51/63最终编辑交接、62展示对象身份、66再次Keep绑定旧批准、74HTML入口和staged固定运行时复核。非必需smell单列，不阻塞。
- 73退出修复无剩余发现，已在 `7a2c356f` 再次closed/completed，74 Host前置恢复。其余票按未完成发现/依赖保持open，未据本轮无新发现擅自关闭全组。
- 70模型发送来源 `0613960b` 已在 `63573bb5` 整合，产品 `5b54693f`，M39 credential_version。1042Rust/25ignored、584Node、91LLVM及test-only权限夹具2/2等按[整合报告](../../integrations/70-review-send-2026-11-07/README.md)适用；69/70/71待受影响独立复审。
- 57最终资源身份来源 `f42b7d49e8c12f09e5a6d5131a4144999649dc24`，tree `c91daec0`；产品 `b4b4dd72`。已由fresh merger整合18bb，375产品路径字节和执行位一致；[整合与审计](../../integrations/57-final-dispatch-2026-11-07/README.md)。5业务RED、22GREEN、4窄K，CRAP最高9、dryer>=.8无重复；普通hook Rust1048/25ignored、Desktop405/Gateway48/scripts131。57/61仍open待复审。
- GREEN曾链接51编出的同名平台产物；实际源码/manifest/lock/features/flags一致且无编译路径行为，已作跨树等价绑定并复用，未重跑22。初始仅支持“本树路径”的审计脚本失败保留，不误写成业务失败。

- 51／63 编辑器写入交接已在 `5dd165f2` 整合。两票待受影响独立复审及适用 74 候选的真实 Tauri/WebView 长 IPC 核验。此前写入交接准备、覆盖尝试与浏览器验证见[整合记录](../../integrations/51-editor-handoff-2026-11-07/README.md)。
- 66 重试 Keep 已绑定当前 ToolCall 的批准。[整合记录](../../integrations/66-current-keep-approval-2026-11-08/README.md)保留业务 RED、16 项 GREEN、KILLED、两轮普通 hook 及中间单例。66 仍 open，待受影响独立复审。

- 62 重命名双侧绑定及 74 隔离失败降级、实际入包映射、七天日志保留已整合。组合产品普通门槛 Rust 1086 通过、26 ignored，Desktop／Gateway／脚本 419／48／136 通过。两票保持 open，待受影响独立复审和最终原生核验。[本次整合](../../integrations/62-74-final-repairs-2026-11-08/README.md) · [对象身份与无锁诊断历史](../../integrations/62-74-host-review-2026-11-08/README.md)

- 75 的 M40 已整合，75 保持 open 待受影响独立复审。最终产品普通 hook 绑定 `1baa4951`，Rust 1073 通过、26 ignored，Desktop／Gateway／脚本 418／48／135 通过。同次 LLVM／V8 对 16 个变更函数实测 CRAP 1–9。首轮类型错误、次轮缺少夹具目录及 Node 业务 RED 均随原件保留。[整合记录](../../integrations/75-pricing-order-2026-11-08/README.md)

## 当前活动子任务与顺序

1. 51／53／61 的 `453b7826` 已修同目标另存与首次写前正常保存。受影响 Spec 复审发现跨目标另存空占位进入全 Workspace 基线的 P1。fresh `repair53_publication_capture` 从 4a30＋af5 产品等价基线 `266841415c058cc659a884392944feb541ff4c0b` 重放，定向 GREEN 1/1 及普通 hook PASS 已回读。产品 `beab473c843141095dfd9072c707ba3d6a951ee2`，tree `8df9cd8c5d310b845fdd777d43aa31283d435315`，干净来源档案 `13811a941aa2c501d95b3d5469e824667beade05` 待独立整合。51／53／61 保持 open。[剩余 Spec 发现](/private/tmp/durio-p1-spec51-recheck-20261108-ZgpH63/SPEC.md)
2. 69／70 凭证用途与设置的前两项 P1 已解除。Standards 复审新增 P2，拒绝的输入可能永久进入已知秘密集合并阻塞后续有效设置。fresh `repair69_rejected_secret_admission` 已准备回归，等待串行 RED。69 保持 open。[Standards 报告](/private/tmp/durio-p1-review-standards69-70-20261108-6UOTh8vL) · [原评审与修复队列](review-final-20261108/README.md)
3. `prepare_final_native` 已做脚本小修。普通 unsigned Tier A 与 NoCredentials 无签名隔离壳仍处于构建前准备。固定最终适用候选后，核验 51／63 长 IPC、74 正常启动／二次聚焦／导出和无锁失败诊断／导出，同次采集 `setup`、`setup_window`、`claim_instance`、`export_diagnostics` 四个 Tauri 回调的 LLVM 覆盖。稳定签名重建、真实 Keychain／TCC 和 76 真实模型执行等待具体候选及当次授权。76 沿用既有 18 行验收，47／76 的接受与关闭交用户。

## 原生既有范围

51/73 q2固定产品51298c75，来源归档ebe20794，原生见51 delivery `review-7dfd-20261107/native-q2/OBSERVED.md`，root审计在首轮review目录。允许取消时草稿保留；取消后同内容新revision；约32秒后自有App强退再开恢复；确认正常退出删草稿并有M38同次证明，再开显示正常。合成真实Pi首次门控早于首草稿202ms，两次选择后实际落盘并保留Monaco编辑；缺实时token不推断二次门控原因。首TLS缺字段、90秒observer超时与后段成功分开。JPEG原件在CUA记录，Git只存SHA/AX摘录，root未独立看像素。App/服务都已结束；旧q2不是当前完整INT/新交接/TierA证明，不使用会无环境重开默认App的UI查询。

## 资源与归档

共享target `/Users/nineofour/.codex/worktrees/durio-p1-mutator-sweep/Durio-desktop/target/mutator-target`。所有Rust/full/native和会复制大型runtime的Node staging/Mutator严格同一窗口，每次新build fresh>=4GiB。窗口持有者以本页最新活动交接为准。只执行必要测试，复用仍适用的结果。空间不足时可清理已确认无用且已保全工作的 worktree，保留未提交工作与独有证据。已缓存headless浏览器可作轻量核验，但空间低于门槛先保现有检查。所有原binary/profile/raw保留；不通配清理、不碰未知孤儿，只按精确自有PID正常收束。旧guard对缺编译源不假称PASS；实际输入等价时不凭路径强制重测。

磁盘恢复后root第三轮仅取消旧已整合68-requirement-view/71-usage-metrics/75-service-prices/64-session/59-group-eperm中的重复50归档物化，257/215/257/215/257文件；Git+INT+50-child-report原件保留，每树HEAD/index/clean及范围外tracked元数据不变。首次只读准备因原件0600与Git副本0644不同停止无修改；后续明确保留两者各自模式，不虚称模式相同。卷free最后5,088,223,232B，不当净释放量。原审计 `/private/tmp/durio-sparse-duplicates-20261107-3`，已APFS克隆入本目录 `cache-sparse-duplicates-20261107-3`，待本次纯档案提交。之前两轮见同名-1/-2，独有代码/证据/target均不动。

root RED审计 `/private/tmp/durio-review-fixed-20261107/root-57-red-audit.json` 和 `root-51-final-handoff-red-audit.json` 已交实现者并入delivery。全程本地，未发布或使用真实敏感对象。下一步按当前活动顺序推进并复审已整合修复。

## 2026-11-08：独立复审完成后的修复队列

51／53／61 [另存为目标与首次写前基线修复](../../integrations/51-53-61-save-as-target-2026-11-08/README.md)已从 `c84e0ce3` 快进整合。固定产品 `453b7826271bbdd2a3210067ffb587c0bc2ee907`，tree `5f332a8875662ae9294a0d9636c80212d2b2d279`。来源普通 hook Rust 1077／0／26 ignored、Desktop／Gateway／脚本 418／48／135 及 4 项定向 GREEN 按产品字节绑定复用。三票保持 open，待受影响独立复审及 51／63 最终原生长 IPC。当前无该组 Rust 窗口占用，后续组窗口由协调者串行调度。最终原生候选仍处于构建前。

## 2026-11-08：69／70 凭证用途修复整合

合并保留 `c1d5e72d` 的全部产品字节及 M1–40。五项业务 RED、普通 hook Rust 1081／0／26 ignored（桌面 949／0／22 ignored）、Desktop／Gateway／脚本 418／48／135 和同轮 LLVM／V8 已归档。修复的行为函数 CRAP 最高 8.0，`Host::start_in_account` 继承 CC 12，同轮 CRAP 12.0，交 74 的相关 Host 工作处理。合并只走文档 hook。两票保持 open，待独立双轴复审。[整合记录](../../integrations/69-70-credential-purpose-2026-11-08/README.md)

## 2026-11-09：本轮接续开始，69／53 已整合

- 本轮接续从 INT `fa714c1b` 开始，入口为 [2026-11-08 交接](/Users/nineofour/Documents/Durio-handoffs/2026-11-08/HANDOFF.md) 和 [共同简报](/Users/nineofour/Documents/Durio-handoffs/2026-11-09/BRIEF.md)。fresh merger 已把 `5bdf4c0001d31f3f7a8f9cf9ab1016b8cac7545b` 快进合入 INT。53 产品 `beab473c`、归档 `13811a94` 和 69 产品随之进入，没有另行 cherry-pick。非 `.scratch/` 共 381 个路径，字节和执行位与 `5bdf4c00` 一致。53 的 `archive.sha256` 59 项复核全部匹配。69 最终检查原件经多处搜索都没有可恢复副本，这一缺口如实保留，不补写原件。51、53、61、69 保持 open。[整合记录](../../integrations/69-53-admission-2026-11-09/README.md)
- 子 agent 模型要求改为 Claude Opus 5.5，effort medium。用户于 2026-11-09 指定 opus 5.5 mid，覆盖此前的 gpt-6.1-sol max 及总提示要求的最高 effort。
- 全局重型锁：Rust 构建／测试、full hook、native、大型 staging 和密集 mutator 一律经 `lockf /Users/nineofour/Documents/Durio-handoffs/2026-11-09/heavy.lock <command...>` 串行；触发产品 hook 的 `git commit` 也包在锁内。
- 当前派发：53／62 实现者在 `durio-p1-repair53-batch-user-provenance`，74 实现者在 `durio-p1-repair74-log-retention-scope`，70 待派。

## 2026-11-09：74 日志保留修复已整合

fresh merger 在 74 树把 INT `e52036b9` 正常合入 74 分支，得到合并提交 `1976336d1df96293c67fe8826318aea9bf981b4d`（tree `6e3309ecb21a30444e65b1961fef8fccbf14888d`），无冲突，INT 随后 `--ff-only` 快进。独立 target 上 `pnpm check` 证据与合并提交普通 hook 均 PASS：Rust 1091／0／26 ignored，前端／Gateway／夹具 419／48／136。非 `.scratch/` 381 个路径的字节与执行位与合并提交一致。既有 `RollingLog::write` 同次覆盖 CRAP 11.0，列为待处理项，未改代码。74 保持 open，待受影响独立复审与原生核验。[整合记录](../../integrations/74-log-retention-2026-11-09/README.md)

## 2026-11-09：70 认证用途与请求目标修复已整合

fresh merger 在 70 树把 INT `6a25861b` 正常合入 70 分支，得到合并提交 `e5a62ee07988b5f350ca7386ab70a3e34f8070cd`（tree `32c12a50e927aceb83d31cbc70a121072825d510`）。两侧产品文件不相交，没有冲突，INT 随后 `--ff-only` 快进。在独立 target 上，`pnpm check` 证据与合并提交的普通 hook 均 PASS：Rust 1092／0／26 ignored，前端／Gateway／夹具 419／48／136。非 `.scratch/` 381 个路径的字节与执行位与合并提交一致，70 的三个文件等于 `9c1996fa`。同一锁窗口内实测 CRAP：`endpoint` 2.0，`credential_purpose`／`request_target` 1.0，`forward` 6.0。协调者两项决定已记入整合记录：v1 记录不升 v2（用户可推翻）；query／fragment 超出本票。70 保持 open，待受影响独立复审。[整合记录](../../integrations/70-url-target-2026-11-09/README.md)

## 2026-11-09：53／62 批次来源修复与原生／76 静态准备已整合

fresh merger 在 53 树把 INT `b60ea3eb` 正常合入 53／62 分支，得到合并提交 `c66b8f9203e6f0b4fb78bd6b9df9946570f5c44c`（tree `8a48ae63044540ad896c4753b33569f7087e77c3`）。两侧产品文件不相交，没有冲突，协议文件沿用 53／62 原样，`protocol:check` 通过。独立 target 上第一次 `pnpm check` 证据有一项未改动的 services 用例偶发失败，单跑 5/5 通过，失败如实保留。第二次证据与合并提交的普通 hook 均 PASS：Rust 1106／0／26 ignored，前端／Gateway／夹具 421／48／136。INT 随后快进到该提交，再用 `--no-ff` 合入原生／76 静态准备 `50167533`，得到 `7ac84e3eba25bb890ae21168728809cca69186d5`。该分支只有 `.scratch/`，`git merge` 不触发 pre-commit，事后按 hook 规则判定为 SKIP。非 `.scratch/` 382 个路径的字节与执行位与 `c66b8f92` 一致，69／70／74／53 的文件分别等于各自的产品提交。协调者裁定已记入整合记录：范围外改动作为保留项写入既有 `restore_item` 表的 JSON 结局列，不新增迁移；三条已知限制不改；两处 Dryer 候选在未改动的既有代码中，不阻塞。51、53、61、62 保持 open，待最终独立复审。[整合记录](../../integrations/53-62-provenance-2026-11-09/README.md)

## 2026-11-09：a9928e98 最终复审缺陷修复已整合

fresh merger 把来源分支 `codex/p1-review-fix-a9928e98` 的 `8b14d6d6bca28faf7d25c4cecc238a8325b2ad7b`（产品 `8b15659e29a5ec29d4aa9fa8de107d4a13b32914`，tree `ef1491da`）从 INT `a9928e98` 用 `--ff-only` 快进进入 INT，没有合并提交。非 `.scratch/` 382 个路径的字节与执行位与 `8b15659e` 一致，因此按 testing.md 绑定复用来源普通 hook（提交 `8b15659e` 本身触发）：PASS，Rust 1117／0／26 ignored，前端／Gateway／夹具 421／48／136，没有重跑重型检查。协调者裁定：接受 D2 偏离（真实路径含已知秘密时不登记目标、按整根处理，不把秘密写入核心库）；接受 S1 改为选用时判定不可用；第 10 项只改进可诊断性，gateway-loss 偶发失败根因仍未确认。诊断原件归档在整合记录目录 `gateway-loss-flake/`，两轴评审原文归档在 [review-a9928e98-20261109](review-a9928e98-20261109/)，附 `SHA256SUMS`。51、53、61、62、70、74 保持 open。[整合记录](../../integrations/review-fix-a9928e98-2026-11-09/README.md)

## 2026-11-09：b55db383 受影响 Spec 复审修复已整合

fresh merger 把来源分支 `codex/p1-review-fix-b55db383` 的 `724385469999bb5ec220681a6f09a7e2465b5c26`（产品 `d530c3b2ea2f1a93fa087005b5722ae7fcbf4c4c`，tree `b4ba93e8`）从 INT `b55db383` 用 `--ff-only` 快进进入 INT，没有合并提交。非 `.scratch/` 382 个路径的字节与执行位与 `d530c3b2` 一致，因此按 testing.md 绑定复用来源普通 hook（`d530c3b2` 提交时触发）：PASS，Rust 1122／0／26 ignored，前端／Gateway／夹具 421／48／136，没有重跑重型检查。日志缺提交行，绑定依据见整合记录。协调者裁定：接受 `user_saves` 与文件树共用同一个 `USER_WRITE_WINDOW`，一个判定只放在一处。Spec／Standards 复审原文归档在 [review-8b14d6d6-20261109](review-8b14d6d6-20261109/)，附 `SHA256SUMS`。53、62 保持 open。[整合记录](../../integrations/review-fix-b55db383-2026-11-09/README.md)

## 2026-11-09：最终记账与本地关票

- INT 从 `78ce373d`（clean）`--ff-only` 快进到原生证据分支 `f6f6c36bd765fd45f35a35b804541e8aed2d457c`（只改 `.scratch/`），非 `.scratch/` 与 `d530c3b2` 字节一致。之后的记账提交只改 `.scratch/`。
- 归档：review-72438546 原文在 [review-72438546-20261109](review-72438546-20261109/)，附 `SHA256SUMS`（SPEC.md `486c73fd…`、STANDARDS.md `f8cfa314…`，与源文件一致）；[TICKET-AUDIT.md](TICKET-AUDIT.md)（sha256 `074edefe…`）与 [COORDINATOR-LOG.md](COORDINATOR-LOG.md)（`5d8929d0…`，截至第 65 步）按字节复制自 `/Users/nineofour/Documents/Durio-handoffs/2026-11-09/`。
- 更正：review-fix-b55db383 的[整合记录](../../integrations/review-fix-b55db383-2026-11-09/README.md)与[交付](../review-fix-b55db383-2026-11-09/README.md)末尾追加「更正」，说明新下界让结果未知的记录开始依赖墙钟，已裁定为已知限制 C-1；53、62 的 Comments 已追加 C-1；63 追加 OutsideAgentReach 改动说明；74 追加 Go to Folder 观察项并列入继续条件。
- 关闭（closed／completed，清除认领，Sync 已更新）：57 → 59 → 64 → 65 → 66（A 类），51、53、61（B 类，验收项不要求的点用自动用例并写明无原生走查），67（61 关闭后）。65 记录写明已接受 gateway-loss 残余风险；59、64、65、66、67、68 记录写明实际覆盖的复审轮次。
- 保持 open 及继续条件：62 在 76 的 Tier A 真实运行中由真实 Pi 产生两种来源标签后核验；63 待 62；68 待 63；69 待 K1 授权与 5bdf4c00 补证方式；70、71、75 依次待 69、70、68／71；74 待 R3／K2／T1、实际双击首次使用与 Go to Folder 复核；76、47 交用户。
- 已关闭的 9 张票不重开；50、73 的 Comments 追加了最终候选原生复核 PASS。
- P1 整体未通过：18 行中第 1、3、6、7、10、17 行未满足。

## 2026-11-09：K1 合成 Keychain 完成，69／70／71 本地关闭

- 授权：用户在聊天中原话授权「授权 K1，开始合成 Keychain A/B 测试」（2026-11-09），只覆盖 K1（P76-PLAN §5 已追记「已授权并完成」）。
- 整合：INT 从 `555cabe0`（clean）`--ff-only` 快进到 K1 证据分支 `codex/p1-k1-keychain-ab` `64397ee09cc260c6927bfdd6dbfdf58389a28cba`（只改 `.scratch/`），非 `.scratch/` 与 `d530c3b2` 逐字节一致。
- K1：A 接缝探测、B 产品路径每步 PASS，无系统提示；两个合成条目清理后精确查询 exit 44，47069 无监听，协调者已独立复核。5bdf4c00 受理用例当前候选补证 3/3 GREEN（`checks/k1-keychain-ab/02-69-admission-green-current/`），原件缺失事实保留。[结果](../k1-keychain-ab-2026-11-09/RESULT.md)
- 关闭（closed／completed，清除认领，Sync 已更新）：69（验收 4 判定双击构建设置与稳定 Keychain 归 74，验收 5 实际 Keychain 由 K1 满足、稳定性归 74）→ 70（v1 不升 v2 记为待用户确认）→ 71。
- 保持 open：75 待 68（68 ← 63 ← 62）；62、63、68、74 继续条件不变；76、47 交用户。
- 下一项待授权：按建议顺序为 R3。P1 整体未通过。

## 2026-11-09：74 Codex 入包布局修复与 R3 部分签名证据整合，全部授权记账

- 整合：INT 从 `4c75dd74`（clean）`--ff-only` 快进到 `codex/p1-repair74-codex-layout` `3ec4c3fbda13e5b5af922fd6c276311466bbc6e0`（产品 `8b0db90c`，3 个文件），再 `--no-ff` 并入 `codex/p1-r3-signing` `cd303b98`（只含 `.scratch/`，无冲突）。非 `.scratch/` 与 `8b0db90c` 逐字节一致（382／382），复用来源 hook：Rust 1122／0／26 ignored（日志实数；交付写的 1119 有误），desktop 421、gateway 48、scripts 138。[整合记录](../../integrations/repair74-codex-layout-2026-11-09/README.md)
- 布局：Codex 的 Mach-O 留在 `Helpers/codex`，非代码文件移到 `Resources/durio/codex`，包根放相对符号链接指向 `codex-package.json`；Tauri 2.12.4 实测保留符号链接。74、32 的 Comments 已追加，正文不改写。
- 授权：P76-PLAN §5 追记 2 记录 R3（已授权，部分完成，Durio Dev SHA-1 `EFC2B5B7F91074669E864535CF3863AA27F75C2A`，由用户本人导入）及 K2、T1、R7、R2、R1（按建议值；B6、B7、B8 待用户提供）、R6、R8、R9、R5（均已授权，未执行）。
- 74 保持 open。下一步：受影响复审后重新冻结 A，重做 R3，再按 K2／T1 → R7 → R2 → R1 推进。P1 整体未通过。

## 2026-11-09：74 Codex 布局复审修复第二次整合

- 整合：INT 从 `b556f149`（clean）`--no-ff` 并入 `codex/p1-repair74-codex-layout` `b5d98ea9843e2038a0fdb35230ce5110efbe4d96`（产品 `d347ecba`，`scripts/tier-a/` 3 个文件），合并提交 `e13d6f6b`，无冲突。非 `.scratch/` 与 `d347ecba` 逐字节一致（382／382），复用来源 hook：Rust 1122／0／26 ignored，desktop 421、gateway 48、scripts 142，与交付数字一致。[整合记录](../../integrations/repair74-codex-layout-2026-11-09/README.md#第二次整合)
- 复审 `3ec4c3fb` 的四项确定问题已修复：Stage 只精确放行 Codex 清单链接，`--verify` 按磁盘强制 `Helpers` 只含 Mach-O，manifest 条目边界解析，链接诊断带标签。
- 裁定回写：21、32 的 Comments 追加 Codex 布局裁定（21:109、32:43 原表述以此为准，正文不改写）；74 追加复审修复结果。
- 74 保持 open。下一步：在本修复上重新冻结 A，重做 R3，再按 K2／T1 → R7 → R2 → R1 推进。P1 整体未通过。

## 2026-11-09：Tier A 签名身份改为 Apple Development，R3／K2／T1 证据整合

- 整合：INT 从 `ccd84d80`（clean）`--ff-only` 快进到 `codex/p1-r3-signing` `3a2cf24264ba0742e3267d28b1e3abef97018eb7`（4 个提交，只改 `.scratch/`）。非 `.scratch/` 与 `d347ecba` 逐字节一致（382 路径），无产品改动。[整合记录](../../integrations/signing-identity-2026-11-09/README.md)
- 证据：Durio Dev（无 Team ID）签名 K2 FAIL（B 重弹钥匙串提示）、T1 PASS、Node 冒烟 PASS；Apple Development `97D3EFB6…`（Team `4WSZ5T33CY`）签名 K2 PASS、T1 PASS。
- 裁定：用户选择「改用 Apple Development（推荐）」。ADR 0003 修订（Tier A 改用本机 Apple Development 身份；代价为每年续签、签名带 Apple ID 标识、身份只在本机），GLOSSARY「开发构建」更新；p1／p4 验收与实现交接文档只追加注记，验收含义不变。
- 记账：74、21、32 的 Comments 追加；P76-PLAN §5 追记 3（R3、K2、T1 已完成；B6／B7／B8 已给出；R7、R2、R1、R6、R8、R9、R5 已授权未执行）。
- 74 保持 open，缺口：双击首启、R7 迁移观察、Go to Folder 复核。下一步 R7。P1 整体未通过。

## 2026-11-09：R7／R2 与 76 Tier A 样本运行证据整合，64 重开

- 整合：INT `fa7a15fb`（clean）以 `--no-ff` 并入 `codex/p1-r3-signing` `da074c12`（3 个提交，只改 `.scratch/`，新增 `deliveries/r7-r2-2026-11-09/`、`deliveries/76-run-2026-11-09/`）。产品代码与 `d347ecba` 逐字节一致；非 `.scratch/` 与 `d347ecba` 的差异只有 `fa7a15fb` 已提交的 5 个文档（ADR 0003、GLOSSARY、p1／p4 验收、实现交接），本次合并未改非 `.scratch/` 文件。
- R7：v33 分叉迁移在 v34 被拒、整体回滚、迁移前快照已生成（21:215 正面证据）；用户选择归档分叉（`.v33-fork-20261109`）；新 v40 数据区双击首启成功。R2 完成：`opendesign-p1` 可用，无提示。
- 76 运行：S1–S5、S7–S11、S13 通过，S6、S12、S14 未验证；ModelRequest／Attempt 31／31，超出上限 30，随后用户取消上限（「请求无上限限制，attempt也是」）；18 行仍全部未验证；R8 PASS；R5 待做。
- 64 重开（State open，原关闭记录与证据保留）：终端 WebView 输入框把 `--` 替换为破折号改写命令；修复在 `codex/p1-repair64-smart-dash`。
- 74 保持 open：双击首启已有 R7 证据，剩余缺口等最终候选重跑；「打开文件夹」面板问题记入 74、76，原因待复现。76 保持 open。P76-PLAN §5 追记 4。
- 下一步：64 修复整合后在最终候选上重新冻结、重签并完整重跑 76（含 R5、S6、S12）。P1 整体未通过。

## 2026-11-09：repair64 智能破折号修复整合，50／51／67 重开，面板观察更正

- 整合：INT `721d54cf`（clean）以 `--no-ff` 并入 `codex/p1-repair64-smart-dash` `1664d014`，合并 `0ecbe7ad`（tree `8a29f355`）。非 `.scratch/` 与 `7c6fdd20` 逐字节一致（384 路径，0 不一致）；复用来源 hook `pre-commit-7c6fdd20`：desktop 423、gateway 48、脚本 142、Rust 1122/0/26。
- 50、51、67 重开（State open，原关闭记录保留）：编辑器「另存为路径」「文件路径」、Verification「改用的命令」与 64 同根因，WebKit 文本检查把 `--` 和引号替换掉；修复 `7c6fdd20` 改为共享 `LITERAL` 并加扫描测试。68、75 状态不变。
- 64 追加两轮修复结果，保持 open。
- 74、76 追加更正：「打开文件夹」面板点不动撤回，用户无自动化干扰时复现「可以正常点」；原因是 cmux 全屏终端挡在前面加上 agent 光标覆盖窗压在侧栏，不是产品缺陷。
- 下一步：在含 `7c6fdd20` 的最终候选上重新冻结、重签并完整重跑 76，含交付说明原生步骤 1–8 与 R5、S6、S12。P1 整体未通过。[整合记录](../../integrations/repair64-smart-dash-2026-11-09/README.md)

## 2026-11-09：R3 final 与 76 最终重跑整合，50／51／64／67 再次关闭

- 整合：INT `9c8d8c95`（clean）快进到 `codex/p1-r3-signing` `9ebaf99f`（tree `b9d901e9`），只改 `.scratch/`，非 `.scratch/` 与 `7c6fdd20` 逐条目一致；复用 R3 final 在 `9c8d8c95` 上的普通 hook（Rust 1122/0/26，desktop 423、gateway 48、scripts 142）。
- 76 最终重跑：S6 失败（Agent 实际命令与计划命令不一致，必需条件未验证），S14 通过（用户按值计数 8 处 0），其余 S 步骤、K2、T1、64 步骤 1–8、R8、R5 通过；MR 28／Attempt 30，首个失败是上游 520。
- 50、51、64、67 再次本地关闭（原生步骤 1–8 全部通过）。62 保持 open（两种来源标签仍无原生证据），63、68、75 随依赖链保持 open；74 保持 open（Go to Folder、最终 A 空数据区首次使用、Tier A 上的诊断与降级未复核）。76 只追加事实，47 未改。
- 待用户决定：S6 命令不一致；等宽字体 ` --` 渲染；`offline-try1-noaction` 173 MB 截图去留；R5 三次 Attempt 约 5.4 s 与 relay 原始 JSON 错误文本。P1 整体未通过。[整合记录](../../integrations/76-final-2026-11-09/README.md)

## 2026-11-10：候选 048ea270 原生复核整合，74 本地关闭

- 本节之前的 2026-11-10 整合（60014fae 原生复核、048ea270 合并与签名）只记在 [SYNC.md](../../SYNC.md) 与 COORDINATOR-LOG 第 184–187 行，此处不补写。
- 整合：INT `79678e64`（clean）`--ff-only` 快进到 `codex/p1-native-048ea270` `ec42d0ea`，只改 `.scratch/`；产品字节等于 `048ea270`，复用其 `pnpm check` 收据（Rust 1128/0/26，desktop 426、gateway 48、scripts 142）。
- 74 本地关闭：验收 1、2、4、5、6 取 60014fae 首次使用轮（TCC 另取 76-final T1），验收 3 取本轮 Tier A 五步、D2 独占／无锁诊断、D1 二次转交与降级、3b 诊断导出。Go to Folder 记为观察：Return 关闭整个面板且静默，Escape 只关 Go to Folder（追加更正此前 Escape 说法），候选行双击可导出。
- E0 前置：50–75 全部 closed。47、76 保持 open，18 行未验证。
- 待用户决定：76 异常 (1) `open -a` 切换 Workspace 后发送区仍显示另一 Workspace 的「继续任务…第 4 轮」，可能是跨 Workspace 发送目标缺陷，未复现；Go to Folder Return 是否需要提示或修复。P1 整体未通过。

## 2026-11-10：两轴复审归档、18 行阶段判定、跟进票 77–83（Fable 协调者）

- 用户把 Opus 轮的收尾报告交 `code-review`，裁定「都按你建议」。比较基点 `fa714c1b`，HEAD `1ee2fa12`，候选 `048ea270`；两名 fresh 子 agent 分别只读 Standards／Spec，原文与协调者核对见 [review-048ea270-20261110](review-048ea270-20261110/README.md)。无阻断项：Standards 1 硬违规（测试命名）＋9 判断题，Spec 3 保守偏差＋1 遗留观察；均记为已接受偏差，不重开候选。
- 18 行阶段判定：在 048ea270 上逐行绑定，均通过，登记于 `docs/acceptance/stages/p1.md` 结果表；依据为未变代码复用 76-final（9c8d8c95）＋60014fae／048ea270 两轮原生复核，无单次端到端整跑；限制见[阶段判定](../76-stage-judgment-2026-11-10/README.md)。47／76 保持 open，接受与关闭交用户。
- 疑似跨 Workspace 发送缺陷：静态核对宿主 `store/turns.rs` 以 `TaskElsewhere` 拒收，有测试；缺陷为 RunsPanel `task` 状态不随 Workspace 重置，开票 77，不先复现。
- 新建跟进票 77–83；53、62、67、68、70、74 追加处置小节；README、SYNC 更新。173 MB 截图保留，不改写历史（只在本地分支，origin 仅 22298882；重写需用户另行授权）。
- 未运行测试、构建、原生操作；运行中的 A（pid 11208，048ea270）、数据区、钥匙串、TCC 未动。未推送、未合 main、未写 GitHub。Durio Dev 证书文件由用户自行处理。

## 2026-11-10：用户接受，47／76 本地关闭

- 用户回复「接受并关闭 47／76」。47、76 改为 closed／completed 并追加 Closeout record；76 七项验收勾选；p1.md 追加接受一句；README、map、SYNC 同步。
- 接受时保留三条限制（无单次端到端整跑；系统「打开文件夹」面板完整选择未在 Tier A 单独记录；S14 绑定 9c8d8c95 轮）。
- P1 的 47–76 全部本地关闭。剩余：跟进票 77–83（open，启动时间由用户决定）；GitHub 同步待恢复与授权。未推送、未合 main、未写 GitHub。

## 2026-11-10：离线备份、历史瘦身、main 合入

- 备份：`git bundle --all`（853 MB，verify complete，SHA-256 `dca6c549…`）与 13 个 worktree 的未提交内容，存 iCloud `project/durio-desktop/`。
- 瘦身：独立裸克隆按对象 ID 去掉 9 个 >50 MB 对象；847→847 提交，434 个 SHA 改变，产品树逐提交相同。[记录](history-slim-20261110/README.md)
- main：`e7c47be5` 快进到 `f118f47c`（主 checkout 的未跟踪目录全部为被忽略的构建产物，零冲突）。`codex/p1-remaining` 仍为 `bee5d1d6`，未移动。之后新工作从 main 开分支。
- 未推送、未写 GitHub；`gh` 令牌仍无效。

## 2026-11-14：84／85 集中验收接受并本地关闭

用户明确接受 #84／#85 集中验收，授权关闭两票并本地提交实现与证据，暂不推送。两票现为 `closed／completed`，P1 跟进 77–85 全部本地关闭；候选 `7eae4d735` 加 #85 补丁及签名 A `5dc67827…0542a` 的 [原生证据](../native-84-85-2026-11-14/README.md) 已归档。当前分支 `codex/84-relay-reason-by-stage`，不合 main、不写 GitHub；后续 P2 的票 41 仍待用户显式启动。前面的未完成队列均为历史记录，以当前 README 与逐票元数据为准。

## 2026-11-14：84／85 本地快进合入 main

用户新授权本地合入 `main`、暂不推送。主 checkout 已切到 `main` 并从 `042e74c6a` 快进到 `33d58189b`，包括 #84 实现、#85 实现、全部集中验收证据和两票关闭记录；[树身份与检查复用](../native-84-85-2026-11-14/main-merge.json)。来源分支保留，后续仅提交合入记账。两票 closed／completed 不变，P2 票 41 仍待显式启动；未推送、未写 GitHub。
