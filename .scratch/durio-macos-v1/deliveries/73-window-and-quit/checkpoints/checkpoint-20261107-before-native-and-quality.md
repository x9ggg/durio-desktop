# 73 当前进展 · 持续退出实现窗口

**73 仍在实施。** root 在 61 于 04:16:37.690Z 释放后，将 Rust、共享 target 和受控原生调试窗口持续交给 73。当前仅自身定向 Rust 检查，final/force、质量、隔离原生与正常 commit hook 仍须完成。

工作树 /Users/nineofour/.codex/worktrees/durio-p1-73-window-quit/Durio-desktop，分支 codex/p1-73-window-quit，HEAD **36ea3c89541c29478e8c5d9e31406d8fb9ab0daf**。73 WIP 未提交。最后已通过的 **186 输入**为 host-consumer-joins-green-1/binding.json **a5aac54e8d3b44e94b9b667eaea591abc061eaefb88433051e94899ab87e218e**，worker **f7ae411680061a971000512e54d0e5725c22856f301e6bbec03e3a605526c568**。随后当前 **187 输入**为 host-handshake-join-red-1/binding.json **58b877c9ab1008aa4cd95a86d2353b4131dd706d69fed8116c0feffd82d91fad**，仅新握手观察接缝和用例，真实 RED 正在取证。

## 持续窗口已完成的增量

Follow/Drive 182 两实际业务 RED 后移交真实 Handle，同两例与四直接控制全部 PASS。checks/task-joins-verification-1.json **c35c48323314599ae7ff60563e7a37b00e02e6329976439fd41e20aa97215504** 核 11 receipt/33 raw。Terminal 沿旧停止预算等待实际 Follow；RunManager 在真实 Gateway sender 结束后等待同一 Drive。

Gateway 183 以旧 Host::shutdown 入口取得真实晚失败 RED，marker.partial 目录触发真实错误。返回后旧 Connected/readiness 导致新 Run 被误登记（数量 0→1）。最小发布实际 Disconnected 后，同例及三控制 PASS，原文件、草稿和 marker 事实保留。checks/availability-verification-1.json **3f02e55f485ea2f9c94498e438e9526fe021e204a7e4dbbc91437336e25501d6** 核 7 receipt/21 raw。

Relay 184 的真实 exchange Id20 在响应 Completed200 落库和 Provider 已停止后仍被扣住，Host 旧实现清 marker、未观察 Join，端口仍开放，形成实际业务 RED。受理任务现拥有 JoinSet 连接，关闭监听并汇总连接 Join 后才移交 exchange，最后才移交这些父任务派生的 pump。同例和四控制 PASS。checks/relay-parent-verification-1.json **86aa871c546a85c943c55e751e3026e1af9043294d621e7744d1e8746d843972** 核 8 receipt/24 raw。

Tool/Job Watch 185 两实际消费者 Id25/Id34 在真实 exit3/Collected 或 Job 已结束后仍未返回，旧 Host 提前清 marker，两个业务 RED 成立。首 list 缺五旧 cfg 默认字段是 COMPILE INVALID，原件完整保留；只补 None 后另绑 source。186 同两例和 RunTool 停止、new epoch 取消、Job 确认、有效 72-A 历史四控制 PASS。checks/consumer-joins-verification-1.json **820344fb34901711927513a149c01da4a7ec4f3f391b7141ec54880ec17096cf** 核 12 receipt/36 raw。真实 Handle 归各自现有组件，RunManager 的工具结果、子阻塞读取/基线/批次记录与观察任务全部登记拥有，Terminal 的 Follow 派生 Watch/settle 共用其完成链。观察任务仅在最终关闭时取消并汇总实际 Join；持久操作失败的业务结果、握手与 final 尚待后续来源，不能把这些 PASS 外推为整票完成。

## 55 合流与两项控制

外部 WIP 备份 `/private/tmp/durio-p1-73-pre55-20261107-1` 的 manifest SHA **0870014aa344b16ed274cf4ae67d620c03e5119dd6e7618a0ba824f23fc1cd82**，逐项验证 7400 路径的字节、模式和链接。只恢复备份过的 `supervisor.rs` 以执行正常 FF，再三方恢复。保留 `mod probe` 和 `mod quit`、55 的实际 bind 接缝及 73 的 accept/Hub 真实完成链。新 probe helper 改为调用 `wait_completion` 并核对结果，两个原用例业务体字节与集成源相同。其余 7399 个 WIP 路径与合流前一致。

`checks/integration55-probes-1/` 的单次精确 list 和 queued loopback / Seatbelt 两项控制 **全部通过**。实际 worker SHA **39aef75768f268514f45ba1aa785361b0039f1662849391034dd17ef452e3845**。`checks/integration55-probes-verification-1.json` SHA **1a9bc943eef6e51dfc87d23cf179acc5b477b904a621271c8740ed954f40744a** 核 3 receipt、9 raw、180 输入与私有依赖。root 独立核对接受该范围。先前 179 的 Relay pump 结果仍绑定其原源码和 worker。

该 180 binding 的 HEAD 字段沿用了旧 50ce。实际 FF 的 head-after-ff 和步骤原件证明生成前已到 36ea。`checks/integration55-binding-head-amendment-1.json` SHA **c32d45e91b40b4d777e5159aa3946bf955b59685001621666f930f3749060936** 单列更正，并回读核对 180 字节和模式一致。原 binding、receipt 与 raw 保留。

后续两实际 Join 草稿为 `host-exit-joins-preparation-1/`，pointer SHA **ec4d58078ff865819833d798162fb4477d349716ccdb724653da21b270d1594a**。真实 exit7 和 Collected 已落库后的 Follow 最后通知，与真实正常模型 Run 完成、Gateway producer 已关闭后的 Drive 返回，分别在同一真实 Handle 边界观察 Host 和 marker。草稿有完整 panic 捕获、释放、真实 Join 与正常资源清理。当前没有应用 cfg 接缝或产品，没有编译或运行。

该原提案按原字节保留。后续 `host-task-joins-red-1/` 保存实际接入的两个永久 case 和 cfg observer、六文件增量及四个 180 旧源原件。实际 case 把 getter 收为 selected_task_id，身份分别取自真实 Handle 和实际 task，未把缓存的 is_finished 当作当前事实。Host 和所有生产等待仍原样。原 proposal 的 selected_handle API 仅是草稿。精确计划已准备 follow/drive 各 list/RED，等待 61 释放后的 root 租约。

## 本轮已完成的两组

先按root唯一窗口验证61合流5控制：61永久真实文件gate失败两项、Hub握手失败/取消两项、73实际RunTool停止/Ready一项，**5/5 PASS**。checks/integration61-controls-1原件及固定worker **b1e2843a2ee2be6398356669907706290f9a157a3c47e8432293c738ccf2db76**；checks/integration61-control-verification-1.json SHA **8900d147a616086c9aa760c9f3053e69290af480d3a204525d1b6823397e558f**核6receipt/18raw/175输入前后稳定。root已独立核验接受有限结论，02:04:47Z release13。它们保留175身份，不追认为177重跑。

随后按root已审history＋partial-stop方案只追加两个test child，原177 RED包 **host-history-partial-red-1** binding **c4cc7f54db8e37b2573cf94e8f66e12a4c1ff4dc947f4ce7d23f340dfae52de1**、worker **5de3e672551a5a9c95b686fcad22a1bd3db52f27a8685541ef3342bd96d268ba**。原件在checks/history-recovered-red-1、history-unrecorded-red-1、history-completed-control-1、partial-stop-red-1：3个有效业务RED均自然101，完成历史正对照PASS。

- Lost/ended/Pending实例：三owner（user/run/job）的当前Gateway/Hub都先正常收束，实际历史不变、无stop/自动72-A、异常marker保留；随后owner=user的resources=[]遗漏断言失败。其余owner投影断言在GREEN完整通过，不能说原RED分别命中了3个panic。
- Unrecorded Attempt：实际reopen保持原Sent合成持久事实、Unrecorded、无response/ended/usage、原request存在；正常当前Child收束后，实际Attempt ID遗漏断言失败。没有本轮真实Provider发送/历史重放；只覆盖投影，不把writer-only marker谓词外推到最终未知远端事实。
- 部分stop：stop.rs同一真实Run.stop_requested_at记录触发器失败，原Run实际stop已生效，Tool真实exit5/None/Collected forced=false/host_stop/DURIO_STOP_SEEN和原trace_gap/DB stop=None先通过；独立Terminal at-reply仍Running且stop=None，完整正常fallback/清理后自然断言失败。原UI状态已捕获，但其后Pending断言在RED因先一个业务失败尚未执行，在GREEN完整通过。

最小生产只改Host与私有host::quit：保留ended但Pending且无有效用户解除的实例为真实kind/id/root的Unresolved；Unrecorded Attempt保留实际身份/原因；每个捕获Run/Terminal的stop都尝试，原错误汇总在当前短期Targets，实际wait/refresh后按原Life complete_stop规则发布同id Pending。已生效停止不撤回，未写成Run意图不伪造，不新增时限/平台。**捕获/读取自身在Targets形成前Err的可见状态仍须后续真实失败路径，不在本例已证明范围。**

GREEN原件 **checks/history-partial-green-1/**；生产/小范围test diff与原件 **host-history-partial-green-1/**。新增一个直接72-A正对照验证实际runInstance/job确认后仍保留Lost/Pending OS历史、但不重新列作当前未决；这是行为保持回归，不制造RED。原四case函数字节/oracle不变，仅应用后静态文件头纠正。最终**11定向PASS**：3同例GREEN、2历史正对照（Completed/有效72-A）、6实际受影响控制（RunTool、heldAttempt完成、Run旧新epoch cancel、Job确认实际stop/收束、Terminal旧新epoch cancel、Terminal实际Ready）。未重复旧12admission、61/Hub组或owner日志全组。

**checks/history-partial-verification-1.json** SHA **868f5fe2952e9790d0e74f78a8799133a3ea9005136de8e3df9b5fdf6d4bb092**核20receipt/60raw、各阶段177输入与私有20067/605稳定。首静态复制plan的partial list文件名适配错误（FileNotFound，Cargo前）保留在RED包preparation-command-failure.json，不计测试/RED；实际20检查没有compile/fixture/timeout INVALID。无Relay/final产品修改、full/native/commit/cleanup。

## 已登记 Relay pump 的真实 Join

RED 包 `host-relay-pump-red-1/` 的 179 输入 SHA **78b005ede99cd43eb75ee48d30ef101307efa8db0c0a0ac6c54168441aaa267c**，worker **736c63e4b8c613cc80d3d9549c0122954b61469e9a224c750656c0f8515593dc**。精确 list 命中一项。`checks/relay-pump-red-1/behavior-1/stdout.txt` 保留自然退出 101。真实 Run 和 Attempt 已完成，Host 正常收束 Gateway 和 Hub 后返回干净报告，封存 `marker_kept=false`、`pending=None`。释放扣点后，同一个实际 task `Id(23)` Join Ok，正常资源审计通过后命中业务断言。

GREEN 的 4 个改动文件和逐文件 diff 在 `host-relay-pump-green-1/`。Relay 在登记锁内启动并保存真实 Handle。后续登记回收已完成结果，留下失败。Host 已有 memo 拥有收束 worker，worker 移交登记的任务并在锁外等待，清 marker 前汇总 Join 失败。cfg probe 观察真实 registry 与同一 Handle 的 poll。业务用例保持 RED 原字节。

`checks/relay-pump-green-1/` 中同例和三个直接控制 **4/4 PASS**。控制覆盖无 probe 的普通 Relay 响应和真实记录、取消等待保留原 Gateway 与日志失败、正常 Hub/日志及干净 marker。`checks/relay-pump-verification-1.json` SHA **6ea2ac5d7a3a101fe4ed786fc9713524e82d8420bcb6e5a74f44f2b712154c17** 核实 7 receipt、21 raw、179 输入、两个 worker 及固定运行依赖。覆盖范围为移交时已登记的 pump。accept/exchange 及迟到派生、其他 Join、final/force 和原生入口仍待后续验证。

**host-final-commit-preparation-1/** 已补两个必要真实入口case（仍未应用）：source-pointer SHA **95a420ab4fb6f4c93be444c4de7e35f1c81e5656557cf0d2543fb87ca4646952**。真实Ready后的前门cancel先赢与已登记worker实际Gateway.take前commit先赢；后者drop真实caller、只等已登记memo、不起新cleanup，先读自主Exiting/marker再重复finish。附晚失败真实marker.partial来源与真实可用性检查：orderly Gateway shutdown当前源码不更新旧Connected，晚失败回App需实际拒绝新Run登记并保持文件/草稿，root认可纳入该开发RED后最小修复。另附Unrecorded force重开Abnormal/原未知事实来源，不改73-A或时限。没有finish/force实际API，不能把静态/缺API当业务RED。

同目录 `HELD-FORCE.md` 与 `held-force-case.rs` 补当前真实在途响应的强退来源，pointer SHA **da153e4c9076b7e722724c12741efc6c032a66e2171684ec2bdebf9e66ab2d6c**。现有合成 upstream 发首 SSE 后继续扣住，同一实际 Sent Attempt 与未结束 pump 已存在。第一次选择验证真实 Pending 和原 Gateway 仍在。第二次 force 与同一 Handle 的实际 Join Pending 竞争；在释放响应前封存实际退出结果和原 marker。成功路径先结束旧 Host runtime，再由独立 fixture runtime 回收 upstream，最后用实际新 Host 重开同一数据区并核对原 Sent 请求、Unrecorded、无响应与原异常 marker。当前为静态草稿，尚无执行结果。

同目录 `availability-existing-entry.rs` 与 `AVAILABILITY-ENTRY.md` 的 pointer SHA **7c521f1aa8113a843c8ac7c7d216fd713e024e1034206ab9d18036b95bfff709**。它通过已有 Host::shutdown 的真实 marker.partial 失败和 cancel 返回观察已停止 Gateway 的实际 status/readiness、新 Run 登记前拒绝，以及文件和持久草稿仍可用。该入口无需不存在的 final API，准备在后续实际窗口独立取得已审可用性 RED。文件仍为 D 草稿，182 源不变。

## 原Relay静态提案（按原身份保留）

**relay-pump-join-preparation-1/** README/SEAMS/case/plans，source-pointer SHA **06b017198f404d013850c20ea415593014e0bcc129062da8ef5fd1b09b085c03**。原静态pointer引用175输入，后续应用必须按当前177增量适配，不覆盖新history/partialstop/owner。root已回读认可真实pump.finish后/自身返回前扣点、同一Join被实际poll Pending的只读观察、Host实际返回竞争、显式release后同一Join正常收束与资源清理；要求实际测试补panic捕获并先cleanup再业务断言。原无等待分支自然返回形成业务RED，不等不存在事件，不以send/Receiver拥有或sleep作oracle。

本提案只覆盖已spawn登记的一个pump，不证明accept/connection/exchange/Run.drive/Terminal/Tauri全Join；迟到exchange派生不能靠一次drain冒称闭合。final/cancel原子两序/晚失败/显式force/持久marker原则沿73-A，root接受顺序原则，不另造大规划；实际入口开发RED、Join所有权和原生统一gate仍待完成。以下保留前序合流/原件和适用授权，不将历史PASS追认当前新source。

## 61合流与原始下一组准备（已按后续实证推进）

详见 **INTEGRATION-61.md**。完整7064路径WIP/index/status/binary diff备份 `/private/tmp/durio-p1-73-pre61-20261107-1` manifest **cd7e90491ffec295dc6bb48cb06edd6c1ad55a0d8b373f3afd04ffa697ee1798**，3560原件验证复用、3504增量APFS保存。只恢复已备份27 tracked→正常FF50ce→三方恢复，唯一Supervisor两hunk将61只读TestProcesses观察移到73实际受管LaunchOwner，保留Lifecycle/所有Child及Join；原三方/首次冲突/全部原native与RED保留。25非重叠tracked与7036untracked原字节模式链接不变，61其余5源与固定INT相同；私有20067/605稳定，target/deps未操作，无Rust/full/native/commit。

只在本树sparse预排除D61/fix重复690 committed blobs（347325636B未物化），保留旧D57排除，7371保护路径不变，Git/INT/source61原件保留。**checks/integration-61-static-1/binding.json** 为当前实际175输入轻量绑定 **824c644cb95497a23ff9d3873d447ad01d5b15dd56a5c28c65e7277511ac977c**，没有新全量snapshot；binding本身静态生成，后续175五合流控制已实际PASS，见上段新记录。

**host-unresolved-next-preparation-1/** cases/README/FINAL-JOIN-SOURCES/plans，source-pointer SHA **db687f8aaf5ba26641b3b1f46a122cbb139090fcb00e516588982aa6e4435144**：2新RED提案（72恢复的user/run/job实例Pending不可因ended_at遗漏；71重开Unrecorded Attempt保留未知且列Unresolved）+1 typed已Completed历史正对照+5合流直接控制（61永久2、Hub握手2、73正常Run/Tool停止1）。原提案当时只静态；本轮已与partial-stop共同应用为177输入并完成下述RED/GREEN，原提案原件仍按原身份保留。没有历史进程重放、Provider调用或默认区访问。

root补充的具体部分stop失败来源在 **host-partial-stop-preparation-1/**，source-pointer SHA **72bd80764905399355589cb492932110b2f8450b1c82cc38c69302cecc5ecf10**。原提案当时只静态、175产品源未变；本轮已实际应用/验证：已运行Run explicit-exec trap +另一Workspace真实有限Terminal，注入stop.rs同一Run.stop_requested_at触发器失败；观察Run实际stop/原gap/不伪造DB意图，后续Terminal仍被实际尝试并exit7非强制、同id Pending/原错误、cancel再决策同Gateway可用。at-reply/fallback分开，正常资源审计后业务断言，不仅返回Err、不用timeout/expiry作RED。gateway.lock().ok()吞poison只列最终代码核对，不扩假想测试或改实现。本轮已获独占窗口、真实177绑定并取有效RED→GREEN，详见顶部当前组，不追认旧提案身份。

最终commit/cancel实际同锁两序、晚失败/force marker与实际Join最小来源已列，但无finish/force Host入口不能用不存在API、panic stub或reducer当业务RED。Relay pump 的实际记录后边界已完成上述 RED 和 GREEN。接下来的 Join 范围与 final 入口按各自真实来源推进。以下更早174/173/Node证据按原来源保留，不追认成175。

## 最新173源与本轮实际结果

- 原host-job-history-owner-red-1 **c2fe51a2d32174affca01d45c1a5129344e9c54296e485b4393cb339d903468a** 173源上，checks/job-history-job-red-1/behavior-1和job-history-unknown-red-1/behavior-1都是有效业务RED自然101。真实Job grant/keep/来源Run正常结束/cancel后HTTP200/自身exit0非强制收束零stop事实与正常身份审计先通过，然后只列Terminal而缺Job ID失败；Unknown历史在原72真实reopen后保持Unknown+Pending/无自动用户解除/异常marker，当前Child正常收束先通过，然后resources=[]漏项失败。显式72-A释放历史正对照checks/job-history-release-control-1先PASS，不伪造OS Collected。
- 最小生产修改只有Host/host::quit：同一SQLite行捕获短期Targets（资源投影+实际instance ID），Job按Job ID显示，停止/核对始终按captured instance；这个临时目标集不是第二套生命周期/执行平台。Tool Pending在无适用user_release时列Unresolved及真实detail，适用用户事实独立，不把已结束Run历史说成live。
- host-job-history-green-1 173源 binding **5c01d9587d56287e590878cc37247b90b8c7101e2d10f047c92b762031103570**，首artifactlist+3GREEN+5直接受影响原控制（Run/Tool、Attempt、Terminal review、Terminal Ready、confirm/cancel）均PASS；worker **3b1c4525053c426c509e5c1c83ea051e17682761fadc89175fb078cb2c3afc42**。原12Admission不机械重跑，owner未执行。
- root要求独立实际Job确认控制，新增回归/行为保持，**不制造RED**。提取原kept_service真实来源共用；首次artifact list有3个跨行fx未改self，checks/job-confirm-control-1保留为fixture/build INVALID（COMMAND_FAILED/101，E0599/E0609），无list资格、无测试执行。仅修这3引用，不改生产/业务oracle。
- 该组最终173源在 **host-job-confirm-control-2**，binding **c9a4f4bd1fd3bf1cb1ff12a833a6e12a1c8cfc9b9fb1bca88036eb1d9aa59acf**。新Job-confirm和受fixture提取影响的原Job review都PASS；worker **bda3e9b5390dacb355e6c40eeaf566668e71421bac5fd258a397c6a78d256b5e**。新控制的at_reply在cleanup fallback前已核同instance stop intent、实际Exited+Collection、Ready中同Job Ended；来源Run仍Completed且无stop，同Gateway/marker保留。root已逐读实际oracle并认可。
- **checks/job-history-verification-1.json** 核19receipts/57raw、2业务RED/1独立fixture compile INVALID、每阶段173前后源、20067依赖/605链接稳定。当前173再次回读无漂移。TS未变，仍 **ae118989bbd15997efcf0b9bcfa3154c038b60e4856cc2d03c42f104034a97d1**；不重复Node401或TSC。57 test_account_home unused warning保留，无为消warning删接缝。未full/native/commit。

## owner实际结果所有权：已有效RED→最小GREEN

原 **host-shutdown-owner-red-1** 173源binding **b9ba2ae1f175986064e7f81aa4d10218175d76b56d0ff44c547a2fe66463b398**上，checks/owner-red-1首artifact list确切1命中，worker沿用bda3e9…256b5e，actual own WT/空features/test=true。真实Gateway.log EISDIR、self_check Passed，实际Gateway8258正常OnTerminate/捕获identity消失、Supervisor8259正常结束后，业务自然101：重复shutdown的Gateway outcomes=[]、problems=[]且marker_kept=false。release_receiver_available=false仅诊断，不作为oracle；重复读取一致先通过。这是等待者取消丢真实结果，不把资源/编译失败当RED。

最小生产修改**只有host.rs**：既有shutdown memo改Idle/Waiting(受管JoinHandle)/Complete(实际ShutdownReport)。首次Gateway.take及任务登记在任何等待前同步完成，调用者借用memo中的Join等待；取消调用者只释放memo锁，任务和真实结果仍归Host，后续读取相同结果。Join任务异常返回明确problem，不误清marker。原Gateway→Terminals/Hub→持久未决→marker顺序原样移入受管任务，不增加新平台、产品时限或完整stop/final策略。

owner组最终173源在 **host-shutdown-owner-green-1**，binding **06a57ea1d00124255d8d718e601eccdcd107f640b1dab5d3309780e3390daf82**，red-to-green-host.diff可逐项审阅；worker **75323e5d2d5db804e667d7cbb3d27c03c7eb674c31c45222320e510d9872abb5**。首artifact为own WT/空features/test=true/fresh=false，protocol/platform/supervisor为本树实际正确源/fresh=true，未清cache。

**checks/owner-green-1**的owner GREEN及5个直接受影响真实控制全PASS：Gateway日志失败、Supervisor日志/Child Join结果、干净收束后清marker、marker替换失败、Unknown/Pending历史保持异常marker。**checks/shutdown-owner-verification-1.json** SHA **44fea17c6c87915cf4ecefbfe4e817f84bb355d5995cb4fbad28ea3e678e038c**核9receipts/27raw、各阶段173前后输入稳定、私有20067代码/605links最终稳定。无fixture/编译INVALID，无全量/full/native/commit或全部Join推论。

## 原始完整stop静态提案（原件保留，后续已增量实施）

**host-full-stop-preparation-1/**：README.md、cases.rs、refresh-seam.rs.txt及3组exact list/RED plans。source-pointer.json SHA **f63301959b5c6fc90db12664965a3d9f6ad2de9b4b70d088ce832c7b29db92df**引用owner修复前b9ba173真实字节，8个拥有实现源SHA，仅轻量引用不另建完整快照。此提案在owner执行前完成并交root；owner现已修复，后续只能在实际新基点增量应用/重新绑定，不能直接套旧Host整源。

3来源分别为：真实shell-probe确认Run/Tool停止、实际exit5/output/collection及Targets.work动态刷新；model-held把Run逻辑结束与已发送Attempt的真实Completed200响应记录分开，在首实际refresh扣点后显式放真实响应；确认停止后cancel，新Workspace/new epoch真实Run不被旧列表再扫描停止，正常exit0/零stop事实，旧stop不复活。所有业务断言放在正常OwnedChild/Host清理和所捕获identity审计之后；expiry91/setup/resource/timeout INVALID。没有新Provider假事件/PID backstop/产品时限。

必要锁序写明同Life.begin_stop_with内封受理/推进epoch/捕获/同步停止；先释放Store再调用既有Run stop，外层Life→现有tools/grants→Store，不逆向重取Life。所有await/Provider/collection/测试扣点在同步锁外；只按捕获身份和parent Run刷新实际结果、缺行未决，不重新枚举停止新对象。该静态原件不改；后续三来源按root授予的独占窗口增量应用/重新绑定并完成如下结果。final/cancel两序仍另待实现与实证。

## 捕获Run/Tool/Attempt停止与实际动态刷新：三来源完成

**host-full-stop-red-1** 174源binding **81bfddcbc59f24c8b007c4f9261747f991a3e5312ec671917ff4885241a3fadb**，只在owner GREEN上增加cfg(test)实际刷新扣点、resources/full_stop子模块与独立合成场景。`quit-exec-probe`明确`exec bash durio-probe.sh`，setup实际assert Tool.process_leader==脚本PID后才施加退出；原shell-probe整块字节不改，场景名称没有前缀选择歧义。finite12秒expiry91仍INVALID。owner shutdown实现原字节未动。

checks/full-stop-{run-tool,held,cancel-epoch}-red-1各首exact list命中，worker **eb7bcc889f6e439897a5cf48e2b34aafbf066b6630ab08b4b573ce413458620e**。三个真实业务RED均自然101：真实Run/Tool与sent/held Attempt已经存在，正常OwnedChild/Gateway/Hub收束及所捕获pid/start结束后，捕获Run缺同步stop事实失败；没有time/fixture/resource错误当RED。三个FQN与源码完整保留。

生产只改Host与私有host::quit：短期WorkTarget保留原资源ID与parent Run ID，同Life.begin_stop_with封受理/捕获，释放Store后沿既有stop_run同步停止捕获时active Run；旧Terminal/Job仍按captured instance停止。历史Tool/Job的已结束来源Run不当live，不重新扫描新对象。原Provider取消/宽限、工具停止与relay关闭endpoint原语复用，不把Run结束等同已发送Attempt完成。等待按原身份刷新Run真实终态、Tool实际结局/collection、Attempt实际终态/响应记录，缺行/Pending/Unknown不推定Ended；同步锁外才await，cancel后旧发布同id门禁返回当前Idle。

**host-full-stop-green-1** binding **d17131ec399759f103025415e717bae8111b8b75582cd443b359d6dcfc8a2569**，worker **b18c939140b6118980b1a868af41104e557322e8b4343bf5e07a506f55654be7**。前两真实同例GREEN：at-reply前Run/Tool已stop并有实际exit5/None/Collected forced=false与DURIO_STOP_SEEN输出，Ready按原ID；held Run先真实结束而Attempt仍InFlight，显式release后实际Completed200/响应记录才Ready，sent1/无followup。第三实际FAIL保留为**测试oracle对同步DB过度要求**，不是产品回归：现有ToolLife.stop内存同步记host_stop，finish_tool→record_tool_end才随实际结局持久化，原after-stop即时DB要求过早。

**host-full-stop-green-2** 为该组最终实际174源，binding **90bfa157831942c8ff7b07a2a3e96c3fb1c8270280e158acb4ec2ea3bf4c5d59**，worker **e9c78b35b9002867817e14483f0cb3d66626b53dffa681cf5bda79aedba97d62**。只改第三新case观察顺序，**不改生产/前两case/共同helper**；root认可。仍after-stop读Run.stop_request→立即cancel→另一WS新Run→放旧continuation→join返回，之后任何旧fallback前才在原Run stop事实存在时核旧Tool实际exit5/非强制/host_stop/输出；新Run仍活且go后exit0/零stop，旧stop事实保持且不复活。缺同步Run stop仍业务FAIL，没用一个必然不存在的等待制造RED。

修正第三及6个直接控制全PASS（review Run/Tool及Attempt不stop、Job确认stop/wait且不stop已完成来源Run、Terminal旧/新epoch取消隔离、Unknown与72-A已释放历史投影）。前两PASS按原d171/worker复用：生产/共用helper/前两函数字节不变，前缀SHA **eec85eb365ea6d945cc165d05f26f24b703e991755652b1ea542d6179f87022e**，不追认为新worker跑过。未重复旧12Admission/owner5日志全套。

**checks/full-stop-verification-1.json** SHA **c7ee67aa3307a8b391daf9ff9a7a141c758f4f4a8a6f41843f03ceaf8ce8971d**核18receipt/54raw、各阶段174输入稳定、私有20067代码605links稳定。3原业务RED、1oracle时点INVALID、最终9行为PASS区分，所有源/worker/首次FAIL保留。无新产品时限/历史类型/final/allJoin完整性推论，无full/native/commit。00:58:37Z release12无Rust/targethandles；当前只静态/Node，后续Rust需root排窗。

## 仍须完成的真实范围

Unknown Terminal/Job/Unrecorded投影及指定Run记录失败后的独立Terminal/公共Pending已按本组实证；捕获/读取自身失败与其他持久失败出口、持久/日志/消费者结果Join、final/cancel原子两序、重复finish/迟到marker失败/显式force、native CmdQ/menu/Dock与同WebView hide/reopen及实际GUI GREEN仍待完成。当前已按捕获身份刷新Run/Tool/Attempt与Terminal/Job，本组三正常停止/取消交错已通过，但不能说全部历史、失败路径和Run.drive/relay等Join已完成收束。下一实际来源沿HOST-STOP-NEXT，不另搭平台。正常hook/相关覆盖/CRAP<10/dryer>=.8/有限有效mutation仍待最终必要范围，新refresh_work也尚未声明质量门槛满足。

## 固定授权与隔离

用户授权本地实施/合成及原生检查/正常hook/本地commit/子分支整合，禁push/main/GitHub、真实默认app.durio.desktop.dev数据**任何读取/stat/list/打开/修复**、真实Keychain/模型/系统信任修改/应用签名/TCC。本轮内存CA/localhost仅test-client与child合成HTTPS明确获准，不追认旧授权。真实self_check保留但home/Library/Keychains/ProtectedDirs同自建目录；正常Platform不改。所有新fixture无Fx backstop/额外PID组信号/helper override，清理仅实际OwnedChild/Hub/Gateway机制，之后只读所捕获身份。

73-A不变：普通关窗隐藏同WebView/身份，Dock恢复；确认前取消不stop；最新Monaco/revision/generation/owner/file及draft逐项保留；确认后未决到期保持打开，第二次显式仍然退出才结束Host。返回不复活旧工作。72-A逐对象用户解除独立，不自动代办或认作OS Collected。first-stop保留控制面；final/cancel同Host原子门禁；latefailure保Pending/marker与控制面已停止真相，文件/草稿仍工作，不重启旧Run/Gateway。

固定Node26.13，全部pnpm/normalhook PNPM_CONFIG_VERIFY_DEPS_BEFORE_RUN=error；精确evidence直连scripts/agent-checks/evidence.mjs。新build fresh>=4GiB、jobs2/incremental0/threads1、无注入/无其他Rust/targethandles，外层前检失败必须阻断后续。依赖是自身private605链接；metadata旧锁2a2d/96411B而当前lockd36b…/96549B，不能自动install共享INT。root已批准full准备时本树offline/frozen/ignore-scripts刷新与74已SHA固定源APFS复制缺8Codex资产，保存实际代码/links/shims/metadata/lock前后，本轮未执行。

未来native独立target、新短identifier/新根/disabled marker、实际data/cache/account-home双guard+UTF8 socket预算，NoCredentials/明确合成环境，先绑定source/deps/assets/binary/controller再launch；退出后仅controller wait/reap，不CUA查询重开App。旧q1/原6ff/72/native首失败/所有raw与原件保留，绝不读真实默认.dev数据。

## 更早原件与合流

上一静态checkpoint在checkpoints/checkpoint-20261107-before-job-history-green.md，前一完整172状态在checkpoints/checkpoint-20261107-before-combined-fixture.md。更早51 owner/generation/model identity/draftTask队列、Node401/类型/c8/crapper6/dryer6/行为K、12Admission GREEN、首次stop/Ready、native dirty CmdQ REQUIREMENT_FAILED（未native GREEN）均按各自原来源保留，不追认当前新源。

57合流/空间见INTEGRATION-57.md：外部 `/private/tmp/durio-p1-73-pre57-20261107-1` manifest c2e7d92d…保存26tracked/3544untracked+模式/链接/diff/index/status，精确路径恢复→FF802→三方恢复，57not_started_for_gap/原原因与73门禁/Join共存。仅本树sparse收起D57/fix重复物化（原证据仍在Git/INT/source57），产品/D73/原native/raw/target全保留；首mode过严静态失败与后续实际1529blob核验/3879保护文件记录均在sparse-integrated-57-{1,2}。没有stash/reset/clean/绕hook或全debug复制。
