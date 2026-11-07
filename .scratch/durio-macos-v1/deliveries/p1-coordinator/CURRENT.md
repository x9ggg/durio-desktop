# P1 当前接续（2026-11-08，69／70 已整合，三组复审修复推进）

总任务仍在进行：用户要求 implement-spec＋ub-mode 完成 P1 50–76，并指定所有子 agent fresh context、gpt-6.1-sol、max。不要把局部修复当总任务结束。完整按事件记录见[协调日志](coordination-20261107.md)；早前本文件可从 Git `65a8695f` 读取。

## 范围与固定入口

- INT `/Users/nineofour/.codex/worktrees/durio-p1-remaining/Durio-desktop`，分支 `codex/p1-remaining`。69／70 从 `6d8f9a1adbe089bcd8b172245ecfce961f8cce38` 本地整合，普通产品门槛通过的固定产品为 `c1d5e72dc4866004564d4f6d440acc72ffa1acfd`（tree `745a80d0c41961f62b3aa79c276ccdd3b296c850`）。INT 的档案 HEAD 与 tree 以 Git 回读为准。默认 cwd `/Users/nineofour/Durio-desktop` 是独立 checkout。
- 授权实现、固定依赖、合成本机服务、正常本地提交、子分支及INT本地合并，50–75满足条件后技术关闭。禁止push/main/GitHub、真实Provider/Keychain、其他证书/签名/TCC、默认App数据；本轮临时合成HTTPS证书仅测试客户端信任已授权。47/76接受与关闭交用户。具体敏感验收先把候选和动作表准备可审阅，再请求当次授权。
- 初始交接 `/var/folders/2z/sxns83r94vl0_5wj2vtzwf800000gn/T/durio-p1-handoff-2026-11-06.md`；当前用户的模型要求覆盖其旧opus指示。实现与fresh merger各自独立树，INT单写；实施简报 [IMPLEMENTER](review-7dfd-20261107/IMPLEMENTER.md)。

## 已整合与复审

- 第一轮固定 `7dfd0a07` 的[双轴评审与修复图](review-7dfd-20261107/README.md)，以及[后续57/75范围](review-7dfd-20261107/NEXT-REPAIRS.md)。53/62/63恢复、59/64/65/66生命周期、51/73缓冲退出、67/68 Verification、74资源首修都已整合。
- 第二轮只读固定 `ccf3f654`、tree `eba7333e`、80产品路径：[原始两轴与聚合](review-fixed-20261107/README.md)。Standards3／Spec4有重叠，全部静态；新缺口是51/63最终编辑交接、62展示对象身份、66再次Keep绑定旧批准、74HTML入口和staged固定运行时复核。非必需smell单列，不阻塞。
- 73退出修复无剩余发现，已在 `7a2c356f` 再次closed/completed，74 Host前置恢复。其余票按未完成发现/依赖保持open，未据本轮无新发现擅自关闭全组。
- 70模型发送来源 `0613960b` 已在 `63573bb5` 整合，产品 `5b54693f`，M39 credential_version。1042Rust/25ignored、584Node、91LLVM及test-only权限夹具2/2等按[整合报告](../../integrations/70-review-send-2026-11-07/README.md)适用；69/70/71待受影响独立复审。
- 57最终资源身份来源 `f42b7d49e8c12f09e5a6d5131a4144999649dc24`，tree `c91daec0`；产品 `b4b4dd72`。已由fresh merger整合18bb，375产品路径字节和执行位一致；[整合与审计](../../integrations/57-final-dispatch-2026-11-07/README.md)。5业务RED、22GREEN、4窄K，CRAP最高9、dryer>=.8无重复；普通hook Rust1048/25ignored、Desktop405/Gateway48/scripts131。57/61仍open待复审。
- GREEN曾链接51编出的同名平台产物；实际源码/manifest/lock/features/flags一致且无编译路径行为，已作跨树等价绑定并复用，未重跑22。初始仅支持“本树路径”的审计脚本失败保留，不误写成业务失败。

- 51／63 编辑器写入交接已在 `5dd165f2` 整合。两票待受影响独立复审及适用 74 候选的真实 Tauri/WebView 长 IPC 核验。此前写入交接准备、覆盖尝试与浏览器验证见[整合记录](../../integrations/51-editor-handoff-2026-11-07/README.md)。
- 66 重试 Keep 已绑定当前 ToolCall 的批准。[整合记录](../../integrations/66-current-keep-approval-2026-11-08/README.md)保留业务 RED、16 项 GREEN、KILLED、两轮普通 hook 及中间单例。66 仍 open，待受影响独立复审。

- 62 的对象身份及 74 的 Host、资源与无锁诊断产品已整合。源组合最终普通门槛为 Rust 1072 通过、26 ignored，Desktop／Gateway／脚本 416／48／135 通过。原失败、四个 Tauri 入口的 unit 覆盖缺口与原生边界一并保留。两票均 open，待受影响独立复审及最终原生核验。[整合记录](../../integrations/62-74-host-review-2026-11-08/README.md)

- 75 的 M40 已整合，75 保持 open 待受影响独立复审。最终产品普通 hook 绑定 `1baa4951`，Rust 1073 通过、26 ignored，Desktop／Gateway／脚本 418／48／135 通过。同次 LLVM／V8 对 16 个变更函数实测 CRAP 1–9。首轮类型错误、次轮缺少夹具目录及 Node 业务 RED 均随原件保留。[整合记录](../../integrations/75-pricing-order-2026-11-08/README.md)

## 当前活动子任务与顺序

1. 51／53／61 的 `453b7826` 已修同目标另存与首次写前正常保存，受影响 Spec 复审仍发现跨目标另存空占位进入全 Workspace 基线的 P1。原报告 `/private/tmp/durio-p1-spec51-recheck-20261108-ZgpH63/SPEC.md`。fresh `repair53_publication_capture` 按实际根重叠准备发布与捕获边界，当前为静态准备。51／53／61 保持 open。
2. 62 的重命名源观察身份修复已静态就绪，等最终组合验证。74 以 `c1d5e72d` 为底验证隔离控制降级、实际打包映射及七天旧归档保留，当前持有串行验证窗口。69／70 已整合，等待受影响独立 Spec／Standards 复审。其余队列见[原始报告与修复队列](review-final-20261108/README.md)。
3. `prepare_final_native` 已做脚本小修。普通 unsigned Tier A 与 NoCredentials、无签名隔离壳均处于构建前准备。待固定最终适用候选，验证 51／63 长 IPC、74 正常启动／二次聚焦／导出和无锁失败诊断／导出，同次采集四个 Tauri 回调 LLVM。稳定签名重建、真实 Keychain／TCC 和 76 真实模型执行等待具体候选及当次授权。76 沿用既有 18 行验收，47／76 的接受与关闭交用户。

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
