# 72-A 续做日志

本日志续接 `LOG.md`；旧日志和旧 raw/profile/receipt 原字节保留。证据目录均相对于本交付目录。

- 初始真实 Host RED 保存为 `checks/host-red`；空列表行为失败，固定 binary/source 绑定在 `host-red-binding`，首次实现通过 `host-green-1`。
- 真实 Host 合成契约 `host-contracts-1` 为 8 PASS、1 ignored helper；覆盖保留 unknown/Pending、逐对象解除、重复重开/点击、失败保占用和提交后崩溃重开。后来新增的版本安全 Review/Restore 与并发边界仍需完成后续覆盖，不能用此早期结果概括全部新增测试。
- 前端完整覆盖先后保存至 `frontend-coverage-2/3/4`，最新旧基线为 332 PASS；UI mutator 首次存活保留，后续 23/23 KILLED；额外两项手工行为变异 KILLED、恢复校验通过。CRAP/DRY 原始输出保存；旧 `usageRows` 与 SQL 薄包装候选需按实际范围解释，不声称全文件全为零。
- 启动恢复登记失败曾只打印错误后暴露无实际恢复锁的 Host。`recovery-registration-red` 保存真实失败；改由 RunManager::start 既有 Result 在 Relay 建立前传播诊断，`recovery-registration-green-1` 通过，两次失败启动均保留原记录。
- `rust-coverage-receipt-1` 是 INCOMPLETE，首组 27 PASS、2 FAIL、5 ignored，并有重复结果 INSERT 的真实 SQL 日志；未运行的后组与 signal spy 不追认通过。
- 两处定位分别保存 `readiness-red` 与 `idempotence-red`。前者证明展示 canConfirm 先于实际恢复 lease；后者用 v3 Blob 捕获故障证明重复结算仍重新捕获。最小修复为 UI 资格同 held→store 锁序核对真实槽位，并在真实填槽后通知；结果入口先检查未决 writer，再对已有持久结果成功返回，不捕获/INSERT。`readiness-green-1` 与 `idempotence-green-1` 各 1 PASS，运行后向协调者释放 Rust 窗口。
- 准备并获审阅原生双 guard/独立 bundle/HOME/NoCredentials 方案和实际源码副本；launcher 7 项负例通过。没有原生构建、GUI 启动、真实模型或默认数据区操作。原生方案与实际用户接受分开。
- 同步前保护 234 个源码/交付文件、27 个 tracked WIP 与 7 个新增产品文件；执行经授权的 same-tree 三方切换到 85def。迁移解析和 exec 失败编排的偏差、原始阶段保护、精确重建与全部字节核对见 `SYNC-RESULT.md`。新 M36 保留原72 SQL 原文；前35条全等固定来源。
- 同步后 `frontend-integrated-1` 334/334 PASS、`typecheck-integrated-1` PASS。静态发现边界夹具在确认持 held 锁时调用 UI 查询会等待，改为公开 store 读取已提交事实，真实 writer 检查不变；该修改未当作实际运行结果。UI 不可确认说明补足“占用尚在恢复”的状态。
- 该 UI 文案修改后的精确检查 `ui-integrated-1` 为 6/6 PASS，8 个相关 TS/TSX 文件的 Prettier 检查通过。`git diff --check` 提示生成的协议文件 3 处尾空格，属于尚待重新生成的 Rust TS generator 样式；未手改生成物或声称该差异检查通过。
- 保留全部首次失败/无效运行和源码快照。当前不运行 Rust/spy/native，等待协调者串行窗口与最终 59/68 集成。
- 在协调者随后授予的短协议窗口，`protocol-gen-integrated-1` 和 `protocol-check-integrated-1` 均 PASS，4/0/2；实际检查结束立即释放窗口。生成物和 Rust 输入绑定在 `checks/protocol-integrated-binding.json`，4 个新 app 类型、2 个可选 userRelease 字段，control 11 保持。第一次 exec 返回运行 session 时没有继续依赖操作，poll 确认 exit 0 后才生成检查计划和执行 check。随后纯 TS `typecheck-integrated-2` PASS，绑定重新生成的类型。没有 Host、数据库或 GUI 启动。
- `mutator-rust-scan-integrated-1.txt` 只列出现有和新增源码的候选点，没有执行变异或 Rust 测试，不能当作 KILLED 证据。最终 coverage/spy/mutation/native 仍待最新集成候选和独立窗口。
- 核对 6 个现有旧 schema 降级用例均先经过扩展后的共享 helper 撤除 M36，再移除旧价格/生命周期 schema。另在现有 Host 事务失败用例中准备 deferred-FK 场景：UPDATE/结果 INSERT 可完成，但 COMMIT 因合成引用缺失失败；沿用同用例的持久事实/结果/检查点回滚、实际 lease 保持和移除 trigger 后重试检查。未改产品代码，尚未运行该新增场景；`sync-85def-product-1` 是此扩展之前的源保护记录。
- 重新采集当前前端 c8，`frontend-coverage-integrated-1` 334/334 PASS。`crapper-ui-integrated-1.txt` 中 5 个相关 UI 文件全部函数 CRAP≤9；TSX 行覆盖仍为 0%，小函数复杂度使其分数低于10，不把该分数当作原生交互证明。
- `mutator-ui-integrated-1` 对文本变化所在 releaseLines 的6点重测，另17点由未变函数 hash 复用；prior/result cache 与产品源前后 SHA 独立保存。外部标签随后经普通源码副本的原始 TAP 证据核对：`manual-ui-clues-integrated-2` 6/6 有效 KILLED，自然 Node exit1，无 timeout/signal/编译失败；副本恢复后 PASS，产品源未改。
- 手工验证 driver 首次误以 phase:mutant 的 CLI 也应 exit1，实际 CLI 对已保存 TEST_FAILED 正常返回0；脚本在此断言停止，副本仍在 finally 恢复。保留首 driver 快照、PASS baseline 和真实失败，不改旧 receipt。修正依据是 evidence.mjs 的明确 phase 退出规则；首对使用原同 HEAD baseline 比较，其余使用快进后新 baseline，Git 身份均逐对一致。
- 按授权正常 ff 至 `65935cf00aea828eb946e307f59759d091f88335`，产品 incoming 只变平台 group.rs。33 产品 WIP 和全部新文件无碰撞；deferred-COMMIT 夹具先留增量快照。ff 后365项保护文件、旧200交付、store索引blob与原分支ref全等，M1–35/M36仍逐raw等来源。没有Rust/Host/GUI运行，明细见 `sync-65935-preflight-1`。
- 当前前端指标适用性见 `checks/frontend-quality-integrated.json`：全部66个覆盖输入在ff后仍逐文件同 SHA，故复用实际334项覆盖；6个手工变异均以同目标断言诊断核对。仍等待68整合后的Rust/spy/native窗口。
- UI dryer 对相同5个文件以0.8阈值检查，无重复候选，原输出 `dryer-ui-integrated-1.txt`。
- 协调者固定 `ee47848f95a3a4e659c269df0ac9d7031f0c43de` 后核对 incoming 只含 verificationView.ts 和测试，与33项WIP、索引和新增文件无重叠，正常ff。429个保护文件、旧200交付、store索引及原fcf ref逐项不变；M1–35/M36原字符串完全等来源。cargo fmt 只规范本票新Host测试文件。旧热harness先APFS clone留存，不覆盖此前的测试身份。
- 本轮 host-only LLVM 实际编译通过（4/0/2），binary SHA `6ff04907c9257824d5dd5b84beb9c11a53992126466c282d982ab80e0bcb5a6c`。最先6组84 PASS/0 FAIL/6 ignored，含全部新A/readiness/idempotence、真正deferred COMMIT失败回滚、提交后释放前边界和真实exit/版本安全审阅恢复。旧driver第7个不存在的store::tools::tests filter零命中，主动停止，outer `rust-coverage-receipt-integrated-1` 为 RUNNER_ERROR，原样保留，不称整轮通过。
- 下一小窗口保存原driver与完整实际--list，再只补3个未完成scope的计划；实际使用store::tests::子串filter还命中restore/blob_store，误重复20个Restore并额外跑3个BlobStore。原计划要求不重跑84项，范围核对违反该约束；第一时间更正首次错误计数并释放窗口，没有重跑来掩盖。预期21项已通过，但实际补测44 PASS/1 ignored。driver/计划/原输出与偏差说明均在 `rust-coverage-continuation-1`。
- 离线按真实集合合并10份profraw，保留重复profile但按用例去重：128次PASS执行、108唯一PASS，其中105预期唯一、3额外BlobStore；6唯一ignored。完整名集合、20重复及3额外、source/binary/LLVM绑定见 `rust-coverage-merged-1/combined.json`。同一编译的161输入仍逐文件同SHA；不混入--list的profile，不删除或改写错误记录。
- `crapper-rust-integrated-1.txt` / `rust-quality-integrated.json`：56个本票新建或直接受影响函数最高CRAP9，核心确认/门禁多为100%函数范围覆盖。相同文件中的其他未改函数未因该选择范围而全覆盖，Tauri薄入口仍0%，不以低复杂度分数追认原生交互。没有追加测试来提高无关函数指标。
- 新 `signal-audit-exact.py` / `plans/signal-spy-integrated.json` 只准备未执行：同一binary，先实际完整名+--exact+--ignored --list并断言单名，实际执行后再次断言单名；保存ownPID signal0阳性与独立确认marker窗口。等待协调者审阅/串行窗口，不运行spy/native/full。
- 随后获单次spy窗口。首轮 `signal-spy-receipt-integrated-1` 为INCOMPLETE：实际exact list只命中1名，但直接CLT clang缺少SDK include而找不到dlfcn.h，目标用例尚未运行。原driver51d7…及原输出留存；只读xcrun核得Xcode clang/MacOSX27.0.sdk，显式-isysroot并留版本/SDKSettings，未改全局选择或安装工具链。
- SDK修正后的 `signal-spy-receipt-sdk-1` 仍INCOMPLETE：C库构建成功，加载旧RTLD_NEXT观测器后harness tokio worker栈溢出/SIGABRT(-6)，driver退出250，无完整阳性/确认窗口。不是产品回归、有效RED或KILLED。全部原输出、原C c390…、库、SDK元数据及执行时driver c17a…快照保留；只读本树执行路径/CWD候选审计为0，未发清理信号。
- 原6ff…热harness再次APFS clone留存于target/72-user-release-ee478-harness-1，hash逐字节相同。产品源161项未因观测器排查改变。
- 按协调者要求停止完整harness，先查Apple dyld/LLVM主源与本机SDK header。公开ref API403限流原样记下，改为保存已核验原始URL的全文及固定本地SHA，不假称commit pin。主源说明interposing image自身可直接调用original，LLVM Apple分支也是直接REAL。详见OBSERVER-RESEARCH.md和observer-primary-sources-2。
- 准备C-only微探针 `plans/observer-c-probe.json`：原shim副本仅诊断RTLD_NEXT回指，不调用旧指针；新Darwin shim改直接original；子程序独立组、再验pgid==ownPID>0，只执行自身PID/自身组signal0，alarm3作有限失败自退出，父进程正常wait。当前尚未编译或执行，等待sweep窗口明确释放及root分配；不直接harness，不运行Host/Gateway或应用数据。
- 只读agent状态确认sweep四点已完成并明确释放、其他执行agent均完成，root系统状态为errored。依root最后“等它明确释放后再执行”的条件授权，仅执行C-only微探针：observer-c-probe-receipt-1 PASS。lookup子进程95589 mask3，证明旧两处查找回指replacement，未调用旧指针；新直接original子进程97014的pgid=pid，kill/killpg自身/独立组signal0均return0/errno0，log恰两行，二者自然exit0并正常wait。没有Host/Gateway/应用数据或非0 kill。
- 该结果只验证observer，未追认产品zero-signal。保留所有首失败，严格Host wrapper仅切到新C f54c0af2…；新计划signal-spy-darwin.json待root决定后执行，不自行启动完整harness。root通用内容风险系统错误未提供具体触发操作，后续harness/native/full排期待恢复。
- 在授权静态范围准备新native source-only overlay target/native72a-source-ee478-1；guard/launcher/test原字节等已审版本，161原编译输入仍同SHA、158未改overlay输入同SHA。Host前actual data/cache双守卫、environmentNone+NoCredentials仍在；只复制源及diff/metadata，无build、launch、seed或应用数据访问。旧overlay/原交付保留。
- 当前完整续做指针HANDOFF.md。代码未提交，72仍open；没有把资源等待或系统错误当成已交付，也没有运行未安排的full/原生。

- 用户 go on 后恢复72-A；原C-only PASS不重跑。signal-spy-receipt-darwin-1实际PASS，原harness SHA6ff04907及161编译输入前后相同。单个完整名--exact--ignored真实1 PASS；阳性raw为kill 29958 0，独立确认marker 1793969329040–1793969329042覆盖confirm到真实lease可用，确认log零字节；shutdown在marker外，不外推其信号。旧缺SDK/递归observer失败原样保留。root已实读新overlay守卫并授权guard定向编译/隔离native构建，GUI前另核实际bundle绑定。
- native-guard-receipt-ee478-1实际3 PASS：实际full-name --list后逐名--exact，guard/overlay/161源前后绑定一致，未启动Host。构建前查询Tauri CLI help经pnpm --dir触发自动依赖链接（207 reused、0 downloaded）；非计划依赖动作已记录，原161编译输入逐项仍相同。后续直接已安装CLI、--no-sign，前端在真实root正常build，不在overlay通过pnpm触发安装。最终full按实际当前依赖运行。
- native-build-receipt-ee478-1首轮COMMAND_FAILED：前端build成功，Tauri在Rust构建前因source-only overlay创建时没有dist而拒绝；未启动app/Host。原driver/输出保留。修复仅在overlay补指向本轮root/apps/desktop/dist的链接；新native-build-ee478-2核对既有前端输入/产物，复用前端成功，不重跑其检查，继续直接CLI --no-sign。
- root启动前审阅发现本轮native范围遗漏：Platform::user_home绕过HOME环境，Host/Hub与6ff seeder会canonicalize真实账户路径，自检有真实home阴性ls。没有运行旧包或seed。新native-plan-account-1/source overlay只把Platform user_home元数据固定到新BASE/account-home，空Library/Keychains；marker升级v2-account防旧backend通过，guard/launcher验证account路径/归属/无链接，完整真实自检保留。旧包、首binding、原产品macos.rs与161源保持原字节。自检synthetic cat/echo/ls/loopback命令将明确列入实际动作，不能声称整轮无命令。
- native account版实际4 guard PASS、7 launcher checks PASS、no-sign native build PASS、overlay supervisor build/prepare PASS。新v2-account marker/固定account-home在guard+launcher中核对，产品161输入原字节不变。旧实际bundle/launcher/disabled marker归档同BASE并有原始marker快照与首次binding，尚未运行任何seed/App。Rust窗口已向root明确释放供sweep context3；5个Rust mutations未运行，后排。
- 获root GUI窗口后适配热seed单名exact实际PASS。首次受管native启动PID89832，Host前data/cache/account guard通过，但SupervisorHub控制socket超过SUN_LEN，主线程setup panic后自然abort(-6)，controller正常wait/reap。未进UI、未查询App、未确认/新Run/配置模型；按停止规则立即停并禁用v2 marker，原前后字节与startup-failure.json保留。无seed前DB快照，后续不得追认。
- short-ID v3新guard5 PASS、launcher8检查PASS、no-sign build/prepare PASS；真实SHORT的Hub/Gateway路径90/87字节，BASE118/115在Host前拒绝，多字节负例有效。旧v2包/launcher/disabled marker和失败库原字节归档，原产品161输入不变；新app f2764d61、新热harness acc40e8e已独立APFS clone供seed。此前native-guard driver未clone旧1a43/65e测试artifact，下轮同package编译覆盖其路径；源码/hash/receipt/raw仍保留，不声称旧二进制原字节仍在。原产品6ff及既有clone未动。下一GUI待root对v3实际binding复核。
- v3热seed1 PASS后先保存seed库/计数；实际UI执行取消、未勾选/空说明门禁、明确合成说明与确认。随后两次正常重开，三次均exit0/wait/reap；原ToolCall确认前后整行相同、Pending保留，同一用户事实/时间/说明、结果恰1，未新增Run/模型请求/approval/acceptance/restore。已知9 PID全不在，v3 markerdisabled后空环境入口exit64，不query退出App。NATIVE-RESULT与verification.json/raw AX/PNG/DB备份完整保存，GUI窗口已释放。确认前旧Trace batch released文案风险另报root，不改原证据。
- 最终FF a54f5b3a前后1124文件/索引/旧ref/M1–35/M36逐项匹配；incoming327项仅元数据。5个Rust点有效KILLED且恢复5 PASS。新Trace纯文案有/无baseline同一实际Node断言RED→GREEN已存；旧334 c8范围限定修正前，原native新文字不追认。即将正常完整hook，真实结果待记录。
- normal-hook-1实际FAIL：协议/格式/文档/TS类型通过，Clippy await_holding_lock指向重启回归读store guard（已有显式drop仍被判跨await）。未进入full test、没有提交，不算行为RED。仅将该测试读锁断言改显式词法块，生产函数不动；首测试源码/完整输出/result hash保留。原161编译输入在此后有1个测试文件变化，不追认原harness为此新字节；生产函数/五个mutation目标及native发布构建cfg(not(test))源保持。新正常hook另存。

- normal-hook-2完整PASS并实际提交产品93e596a949f8928774d907c101f8b15f53918a01，父a54f5b3a。staged/committed tree同为ef4f441c90c9a1380299c4aed3560fa60f5fffef；Node336/48/106、Rust922 PASS/0 FAIL/25 ignored（desktop790/0/21）。首Clippy失败保留、仅cfg(test)锁词法块修正；源工作树与产品提交相同，M1–35/M36各raw不变。当前已知执行路径候选0，无手工清理signal。释放Rust窗口后只做docs-only归档，72继续open，交fresh merger。
