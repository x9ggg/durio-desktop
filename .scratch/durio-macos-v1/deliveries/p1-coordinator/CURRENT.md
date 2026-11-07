# P1 当前接续（2026-11-07 13:40 UTC 附近）

这是进行中任务的最新短入口，具体身份以实际Git和原件回读为准。总目标仍是 implement-spec＋ub-mode 完成P1 50–76；没有完成或暂停总任务。

## 最新调度（14:00 UTC 附近）

INT已纯档案提交至7a2c356f1ef1382a201eff5e4537f530e116573c；73正式再次closed/completed，74Host前置恢复。活动agents：

1. repair57_review_dispatch：树review-fix57-dispatch，63573基础；5业务RED、22GREEN，CRAP最高9、dryer无高重复。GREEN真实链接51编的同字节/同配置platform，经实际rustc输入等价审计后复用，不重跑。当前持唯一密集窗口做剩余窄变异及正常hook。
2. repair51_final_editor_handoff：树durio-p1-repair51-final-handoff，63573基础；2真实Host RED、Node reopen/owner RED。短期按目标编辑交接代码已写，153Node行为通过；一轮覆盖ENOSPC单列，不作覆盖PASS。准备Rust GREEN，等57释放。
3. continue74_host_and_assets：树durio-p1-74-host-and-assets，7a2c基础；3资源RED→初步GREEN，真实Vite构建；Host静态推进。重型stage Mutator不得与其他检查并发。

74三个并行stage夹具曾短时占满卷。所有当前stage子进程由finally清理，协调器精确结束exit143，21份部分run待分类；不能把未运行计K。恢复free约4.64GB，无旧材料删除。窗口现在统一覆盖Rust/full/native和大运行时Node staging/Mutator，单worker并fresh>=4GiB。顺序57→51→74，其他仅轻量Node/静态。root两份RED审计在/private/tmp/durio-review-fixed-20261107/，已交实现者并入delivery。未运行前守卫失败与实际业务失败分开。

待fresh：62接受对象身份、66实际Keep批准来源、75同毫秒版本计价。下一有槽且任务完成时派fresh merger串行合INT，再分配待办。不删48/49或独有未整合材料，不碰真实数据/凭证/签名/TCC/Provider。

## 最新增量（本节优先于下方保留的详细记录）

- 70已由fresh merger整合，INT `63573bb5cdbe75a13a2dc8fc537e2150d62fb75a`，tree `637fa3d663e346ff2c078cfd7617ee20efd8b087`，产品 `5b54693f`。来源归档 `0613960b`，源树clean保留。完整复用／输入审计见 `integrations/70-review-send-2026-11-07/`；1042Rust／584Node，91LLVM按最终test-only权限夹具差异及2/2定向适用。模型组仍open待受影响复审。
- 两轴固定ccf3复审已完成：`review-fixed-20261107/`。Standards 3项／Spec 4项有重叠，全部静态推导，新缺口为51／63最终编辑交接、62展示对象身份、66第二次Keep绑定旧批准、74HTML入口与固定运行时复核。73退出无剩余发现，协调者归档并再次技术关闭，恢复74 Host前置。其他票按依赖和发现仍open。
- `repair57_review_dispatch` 已获唯一Rust窗口，私有依赖已APFS克隆、锁验证，等收到新pin后从63573保存/三方重放3条测试WIP并跑5个真实RED。free最后实读约5.18GB，每次fresh≥4GiB。不要另开Rust/full/native。
- fresh `repair51_final_editor_handoff` 从63573建独立树，静态／Node准备。新方案为按目标短期编辑交接，UI先同步限制模型修改再回复，host RAII贯穿实际写入，再借长IPC回执释放；保留未选择不写与正常取消/退出。需要覆盖新打开目标、owner切换与renderer销毁后的交接事实，不能只重复probe。与57协调dispatch接口，不做迁移，Rust待窗口。
- 待fresh分配：74同票两项资源缺口与Host剩余；62接受身份；66Keep来源；75同毫秒计价。47/76接受与所有真实敏感动作授权边界不变。
- c090d906已提交下面所述CURRENT与第二轮重复归档去重材料；不再有待提交的去重档案。本次评审／73关闭是纯档案更新，产品不变。

## 范围与主树

- INT `/Users/nineofour/.codex/worktrees/durio-p1-remaining/Durio-desktop`，`codex/p1-remaining`。当前最近整合 `ccf3f654d9e9550afb3add8f421b937724541e2b`，产品 `3febaaadfcb3d71f1766295cd732d5d9be2c9945`，其后的本文件/去重复记录为纯档案。默认cwd `/Users/nineofour/Durio-desktop` 仍是旧48分支，不在那里实施。
- 用户授权实现、合成夹具/本机服务、固定依赖、普通本地提交、子分支和INT本地合并，满足条件后50–75技术关闭。禁止push/main/GitHub、真实Provider/Keychain/其他证书签名/TCC/默认App数据；只允许本轮自有临时CA/localhost证书由测试客户端信任。47/76接受关闭交用户。
- 全部subagent按用户要求fresh context、`gpt-6.1-sol`、`max`；一票/修复组独立树，fresh merger串行合入。技能入口 implement-spec、ub-mode、tdd、code-review已沿用。完整历史在[协调记录](coordination-20261107.md)，初始发现和余项在[修复索引](review-7dfd-20261107/README.md)、[后续两组](review-7dfd-20261107/NEXT-REPAIRS.md)。

## 已整合与原生结果

- 74资源、53/62/63恢复、59/64/65/66生命周期已整合，等待受影响独立复审。51/73代码和native档案也已整合，仍open；67/68经`7b25a64c`整合，最终正确平台85 LLVM及普通full1033 Rust/25ignored、404/48/130，仍open。
- 51产品`51298c75`，来源最终`ebe207944ab075fb8be3731b085fbb9e61225325`（含native提交ce91fb9d），已由fresh merger纳入ccf3f654。产品full1026/25，正确平台rebound59pass/1ignored，变化CRAP最高8.011，gen-ts3，窄变异K。早期q1平台缓存串用的hook2/部分覆盖明确降级，原件保留并补测。
- q2 `/private/tmp/d51q2/Durio51ReviewQ2.app`，id `app.durio.t51q2`，App SHA `4a334ba21b5d8040a5703f28c199298be4db4c932ce5a592e8c66a34c9ba9075`；普通51 worker别名95be SHA `55f9d5686a07df83d6850a32abf7075b047b371b5db11a98267c3cb474bb91c8`。NoCredentials、私有data/cache/account，源码/guard/runtime/built均绑定。App现已结束，marker禁用/无模型端口，不可用会自动重开的UI查询。
- 四轮原生：Discard仍可取消时保留原持久revision；Cancel同内容重存新revision（原整行相等断言过强，失败保留）；精确App SIGKILL wait-9、重开恢复A；正常确认清草稿，真实再开显示正常退出。取消到强退约32秒，不称400ms命中。合成真实Pi门控同SQL事务早于首草稿202ms；两条writeFirst后实际写exit0，磁盘Agent内容、Monaco保留z。没有实时model token，不推断二次门控原因。首TLS缺AKI在App前被拒、90秒observer超时与后段成功读回分开。四App与两fake均wait/reap。
- 原JPEG只在CUA操作记录；Git有截图SHA/时刻索引和AX原始行摘录，root没有独立看像素。不用未记录API搬运或重拍假充原件。原生仅绑定51298缓冲/退出，不覆盖后来全INT或TierA。入口51 delivery `review-7dfd-20261107/native-q2/OBSERVED.md`，root审计在review索引目录`root-51-q2-{built,native}-audit.json`。

## 当前子任务与顺序

1. `repair70_review_send_boundary` 当前产品已提交 `5b54693f412e68bc4643c8a935c1feb1d80db52b`，tree `f8de833d7208a2b688e3a8aa9a99d92a18d4b21e`。树`durio-p1-review-fix70-send`。M39 nullable credential_version、实际凭证顺序/重试脱敏/禁redirect。91 LLVM全通过，39变更函数CRAP最高9，实际`with_current &&→||`变异4条业务失败K，平台extern/worker已绑定。hook1 desktop909pass/1fail：TraceGap夹具只chmod顶层blob，已有可写hash分片导致请求先成功而响应才失败；两处改为test-only Drop guard锁分片/恢复（含unwind），实际定向2/2后hook2完整PASS。405 Desktop/48 Gateway/131脚本，Rust全绿（最终计数等其交付）。源未改变的91/质量复用。已正式释放Rust，free5234589696B；只剩档案/票/纯文档合入ccf3。等其final clean完整HEAD，派fresh merger整合，不直接改来源，不跳hook。入口70 delivery `review-7dfd-20261107/RESULT.md`。
2. 两名fresh独立reviewer已运行：`review_fixed_standards`、`review_fixed_spec`。共同只读树 `/Users/nineofour/.codex/worktrees/durio-p1-review-fixed-boundaries-20261107/Durio-desktop`，固定ccf3f654/treeeba7333e，基线7dfd0a07。80产品路径；输出 `/private/tmp/durio-review-fixed-20261107/{standards,spec}.md`。仅复审上述已修复组，明确排除已知57/61、70（不在pin）、75同毫秒价格、74Host余项及47/76接受。不得互读结论、不跑checks/GUI。仅新增真实缺陷可开fresh修复；可选smell不是阻塞。review tree初始no-checkout空index导致准备assert，已只在新树read-tree正确物化并clean；原准备记录在输出目录。63原件实际目录review-repair-20261107已补入sparse。
3. `repair57_review_dispatch` 已结束准备段，等followup。自树`durio-p1-review-fix57-dispatch`/branch同名，HEAD已静态快进ccf3，8.6MiB，三处测试WIP未提交，生产原字节，尚无依赖/Rust。五个真实RED准备：明确批准bash、同Run继承未声明批准、首file-write换父目录不能封存、握手/授权后普通Workspace根替换、Node同路径替换并真实重新登记仍可用。最终须比较本次准备身份（RegisteredRoot与CheckedToolchain），不只看当前可用；path型Workspace规则/CLT系统例外和已接受hardlink残余不改。真实dev_server Start已核同步在最终锁内enqueue，没有后来await，可复用既有矩阵。入口其delivery `57-61-review-dispatch-2026-11-07/RESUME.md`。70合入后可唤醒先物化私有依赖、独占窗取5个真实RED，再释放做实现；不能跳hook提交故意失败代码。
4. 75价格同毫秒修订待fresh实施，优先70 M39合入后，按已选Q1–Q3=A且第一版历史补缺保留。之后/可并行准备74Host：五步启动、74-A首次1+3重试间隔1/2/4、单实例/诊断。73复审关闭可解除74；实际稳定签名/真实Keychain/TCC和76样本均先准备具体候选后请求当次授权。父47/76正文与18行不改。

## 资源与归档

共享target `/Users/nineofour/.codex/worktrees/durio-p1-mutator-sweep/Durio-desktop/target/mutator-target`。新build fresh≥4GiB；Rust/full/native严格一个窗口；当前70刚释放、无人有新Rust授权。正确平台库必须核实际compiler/extern/binary来源，不能只凭receipt源码SHA；q2壳三个专属Cargo包名避免污染普通平台。

已有binary/profile/raw/源保持。此前多次仅回收精确认领的已链接nlink1 `.rcgu.o`，before落盘fsync回读，父APFS nlink/size/time按精确unlink单列，范围外与保护SHA核对。67旧coverage维护的父nlink前值未持久化，为推导，不称实测。额外进程清理仅准确自有PID TERM；native cancel-crash的SIGKILL是具体测试例外。不得pkill/group/KILL未知孤儿。

空间已通过重复归档物化去重恢复：52/54，以及51/53/58/59/62/63旧sweep树，都clean且其HEAD是INT祖先；只对各树继承的同一50归档215文件做sparse排除。Git对象、INT和原50实体两个完整副本逐blob/SHA/权限保留，所有产品/各自独有交付/target不动，各HEAD/index tree不变。第一轮在`cache-sparse-duplicates-20261107-1`；第二轮原件 `/private/tmp/durio-sparse-duplicates-20261107-2`、已APFS克隆到同级`cache-sparse-duplicates-20261107-2`待root提交。第二轮free5573103616B，不将卷差值当净释放量。不要在fresh工作树物化这些大型无关metadata档案，Git/INT保留即可。

下一步：收70最终来源→fresh merger；等两轴报告，按实际发现修复或关闭相应票，推进74Host；唤醒57跑RED/实现；75按依赖启动。根协调者尚需提交本CURRENT及第二轮去重档案，之后保持INT clean。所有工作树保留，未作远端/真实敏感动作。
