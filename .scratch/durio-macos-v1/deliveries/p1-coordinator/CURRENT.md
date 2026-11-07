# P1 当前接续（2026-11-07 14:15 UTC 附近）

总任务仍在进行：用户要求 implement-spec＋ub-mode 完成 P1 50–76，并指定所有子 agent fresh context、gpt-6.1-sol、max。不要把局部修复当总任务结束。完整按事件记录见[协调日志](coordination-20261107.md)；早前本文件可从 Git `65a8695f` 读取。

## 范围与固定入口

- INT `/Users/nineofour/.codex/worktrees/durio-p1-remaining/Durio-desktop`，分支 `codex/p1-remaining`。最新整合 `18bb585c3675909d077b2bc3c77c678d183f8ae1`，tree `e04d4009c3b5152189b2857aa63b88ec11188974`，产品 `b4b4dd72e96585226a651cce7d100f60bd083baf`。之后的本记录为纯档案。默认 cwd `/Users/nineofour/Durio-desktop` 是旧48分支，不在那里实施。
- 授权实现、固定依赖、合成本机服务、正常本地提交、子分支及INT本地合并，50–75满足条件后技术关闭。禁止push/main/GitHub、真实Provider/Keychain、其他证书/签名/TCC、默认App数据；本轮临时合成HTTPS证书仅测试客户端信任已授权。47/76接受与关闭交用户。具体敏感验收先把候选和动作表准备可审阅，再请求当次授权。
- 初始交接 `/var/folders/2z/sxns83r94vl0_5wj2vtzwf800000gn/T/durio-p1-handoff-2026-11-06.md`；当前用户的模型要求覆盖其旧opus指示。实现与fresh merger各自独立树，INT单写；实施简报 [IMPLEMENTER](review-7dfd-20261107/IMPLEMENTER.md)。

## 已整合与复审

- 第一轮固定 `7dfd0a07` 的[双轴评审与修复图](review-7dfd-20261107/README.md)，以及[后续57/75范围](review-7dfd-20261107/NEXT-REPAIRS.md)。53/62/63恢复、59/64/65/66生命周期、51/73缓冲退出、67/68 Verification、74资源首修都已整合。
- 第二轮只读固定 `ccf3f654`、tree `eba7333e`、80产品路径：[原始两轴与聚合](review-fixed-20261107/README.md)。Standards3／Spec4有重叠，全部静态；新缺口是51/63最终编辑交接、62展示对象身份、66再次Keep绑定旧批准、74HTML入口和staged固定运行时复核。非必需smell单列，不阻塞。
- 73退出修复无剩余发现，已在 `7a2c356f` 再次closed/completed，74 Host前置恢复。其余票按未完成发现/依赖保持open，未据本轮无新发现擅自关闭全组。
- 70模型发送来源 `0613960b` 已在 `63573bb5` 整合，产品 `5b54693f`，M39 credential_version。1042Rust/25ignored、584Node、91LLVM及test-only权限夹具2/2等按[整合报告](../../../integrations/70-review-send-2026-11-07/README.md)适用；69/70/71待受影响独立复审。
- 57最终资源身份来源 `f42b7d49e8c12f09e5a6d5131a4144999649dc24`，tree `c91daec0`；产品 `b4b4dd72`。已由fresh merger整合18bb，375产品路径字节和执行位一致；[整合与审计](../../../integrations/57-final-dispatch-2026-11-07/README.md)。5业务RED、22GREEN、4窄K，CRAP最高9、dryer>=.8无重复；普通hook Rust1048/25ignored、Desktop405/Gateway48/scripts131。57/61仍open待复审。
- GREEN曾链接51编出的同名平台产物；实际源码/manifest/lock/features/flags一致且无编译路径行为，已作跨树等价绑定并复用，未重跑22。初始仅支持“本树路径”的审计脚本失败保留，不误写成业务失败。

## 当前活动子任务与顺序

1. `repair51_final_editor_handoff`，树 `/Users/nineofour/.codex/worktrees/durio-p1-repair51-final-handoff/Durio-desktop`。已保存scoped WIP、无冲突三方重放到f42，保留57的RegisteredRoot和最终资源核对。2真实Host RED（最终probe后键入、Restore等A时B变脏），root核271输入稳定／6测试路径；现有短目标交接把UI模型保护与Host RAII实际写入排序，长IPC释放，新WebView同步持有态，目标后开/owner切换、main/diff/EOL/save等已处理，无迁移。Monaco异步Rename绕过readOnly，已用固定0.57的IWorkspaceEditService薄包装，整组等待、原模型及版本重验后委派。
   - Node覆盖156 PASS，改函数CRAP最高8；抽样变异与真实token形状的bulk补测见其交付。一轮153行为PASS但coverage ENOSPC为RUNNER_ERROR，原件保留不计覆盖通过。
   - 缓存Chromium真实F2多文件Rename：B持交接时A/B不变，释放后一起更新。默认CLI找不到1247，显式用已缓存1243，无下载；浏览器证据不是Tauri原生。
   - 当前持唯一密集窗口，刚从fresh约4.7GiB开始f42组合20Rust入口GREEN；不要动其HEAD或共享target。GREEN后做必要质量/普通hook及受影响原生边界。最终INT18bb与其f42只差8归档文件，待安全阶段再合档案。
   - Lost/Pending沿用59未决事实：解除UI只读不代表物理写入停止；WriteSlot阻止新宿主写，保留缓冲/磁盘冲突，不新增永久只读或跨组解除政策。
2. `continue74_host_and_assets`，树 `/Users/nineofour/.codex/worktrees/durio-p1-74-host-and-assets/Durio-desktop`，base7a2c。资源3真实RED→初始3GREEN、实际Vite已构建；前端startup/Gateway17/17、11K。正在静态Host五步、74-A首次1+3重试1/2/4每次5s、单实例/诊断；六条真实Rust RED已准备未运行。确切入口在其74 delivery `host-and-assets-20261107/RESUME.md`，无迁移。
   - 三并行stage Mutator曾占满磁盘；当前worker全部正常finally回收，精确结束自有协调器exit143，21份部分run逐条分类，未运行不算K。后续逐例清理、单worker、重型Node同占密集窗口。排51之后先6条Host RED，必要时阶段性释放。
   - 已只读核Tauri CLI2.12.4 `--no-sign`、Tauri2.12.5 appDirectoriesOverride与incognito；APP-BUNDLE.md有正式.dev/隔离候选区别与签名/Keychain/TCC动作表。未构建/启动/签名实际App，不能用隔离覆盖包证明默认配置；具体授权待候选准备完成。
3. `repair66_current_keep_approval`，fresh树从18bb开始，先静态和真实Keep B回归准备。依据第二轮Spec2及spec-evidence2。先批准A且窄background_job INSERT失败，再真正批准B成功；必须实际撤销B收束该实例。保留已决Stop/结束/记录失败语义，不按实例猜旧审批。Rust排74后；未给密集窗口。
4. 待fresh分配：62接受所展示对象身份（同字节文件/同名新目录）；75同毫秒价格/汇率保存与发送真实顺序（Q1–Q3=A、第一版历史补缺保留）。M39已用，后续迁移先协调，不能改旧SQL。后续独立复审覆盖实际新组合；74候选后才进入76既有18行和具体敏感授权，父47/76正文不改。

## 原生既有范围

51/73 q2固定产品51298c75，来源归档ebe20794，原生见51 delivery `review-7dfd-20261107/native-q2/OBSERVED.md`，root审计在首轮review目录。允许取消时草稿保留；取消后同内容新revision；约32秒后自有App强退再开恢复；确认正常退出删草稿并有M38同次证明，再开显示正常。合成真实Pi首次门控早于首草稿202ms，两次选择后实际落盘并保留Monaco编辑；缺实时token不推断二次门控原因。首TLS缺字段、90秒observer超时与后段成功分开。JPEG原件在CUA记录，Git只存SHA/AX摘录，root未独立看像素。App/服务都已结束；旧q2不是当前完整INT/新交接/TierA证明，不使用会无环境重开默认App的UI查询。

## 资源与归档

共享target `/Users/nineofour/.codex/worktrees/durio-p1-mutator-sweep/Durio-desktop/target/mutator-target`。所有Rust/full/native和会复制大型runtime的Node staging/Mutator严格同一窗口，每次新build fresh>=4GiB。现仅51持有。已缓存headless浏览器可作轻量核验，但空间低于门槛先保现有检查。所有原binary/profile/raw保留；不通配清理、不碰未知孤儿，只按精确自有PID正常收束。旧guard对缺编译源不假称PASS；实际输入等价时不凭路径强制重测。

磁盘恢复后root第三轮仅取消旧已整合68-requirement-view/71-usage-metrics/75-service-prices/64-session/59-group-eperm中的重复50归档物化，257/215/257/215/257文件；Git+INT+50-child-report原件保留，每树HEAD/index/clean及范围外tracked元数据不变。首次只读准备因原件0600与Git副本0644不同停止无修改；后续明确保留两者各自模式，不虚称模式相同。卷free最后5,088,223,232B，不当净释放量。原审计 `/private/tmp/durio-sparse-duplicates-20261107-3`，已APFS克隆入本目录 `cache-sparse-duplicates-20261107-3`，待本次纯档案提交。之前两轮见同名-1/-2，独有代码/证据/target均不动。

root RED审计 `/private/tmp/durio-review-fixed-20261107/root-57-red-audit.json` 和 `root-51-final-handoff-red-audit.json` 已交实现者并入delivery。全程本地，未发布或使用真实敏感对象。下一步收51组合GREEN/质量、给74真实RED，随后fresh merger与66/62/75推进。
