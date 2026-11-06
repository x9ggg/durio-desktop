# 余62点静态准备：READY，尚未编译

只取resume-12剩余表中的55=3、56=5、57=11、60=10、61=33，共62点。工作树产品仍在1122a57c，HEAD299672ad；本轮通过git-show只读检查fb985336d31d1d58c5407a45da19062d03667212，没有FF、Rust编译、测试基线、mutant、信号或target操作。fb985不是最终测量候选，等待59就绪补修和协调者最终freeze／Rust窗口。

62点全部精确定位，旧／新变异token相同，所属28个函数体的原字节均一致。7个目标文件中files.rs、pause.rs、store/turns.rs、turn_context.rs全文未变；run_manager.rs、store/runs.rs、supervisor.rs存在周边修改。公共Gateway、test_support、RunManager测试夹具和protocol/app有变化；Cargo.toml、Cargo.lock、pnpm-lock.yaml与所核对的专项测试文件未变。函数体未变不能证明集成基线仍适用。

逐点行映射、函数与文件SHA、所选依赖SHA见remaining62-static-map.json和remaining62-sites.md。checks/prep13-fb985336保存7个目标文件的两个版本、关键支持文件的fb985版本、选中产品diff及依赖变更清单。没有重跑1–12批、64或其他执行者canonical，58两漏点亦不在本轮范围。

| 分组 | 点数 | 具体范围与下一步 |
| --- | --- | --- |
| 纯内存，可独立准备夹具 | 10 | 56 seq_range:151一处；61 files.take_step:54／56／57／62／63八处，Busy.drop:102一处。可在隔离测量副本附加只运行这些函数的单元夹具，不构造Fx、Gateway或SupervisorHub；当前只完成源码审查，夹具未创建／编译 |
| 纯临时Blob，旧timeout | 1 | 60 turn_context.truncated:281的1→0；现成an_instruction_file_over_the_limit_is_cut_at_a_character_boundary_and_marked_truncated只用tempdir、BlobStore和合成Redactor，无子进程。多字节字符下变异可能不终止；只在有效基线和受控窗口下测一次，超时仍INVALID，不能靠改标签或反复超时追认K |
| 保留编译INVALID，可复用静态判断 | 4 | 60 store/runs.claim_key旧586／587→fb985的588／589；store/turns.can_take_next_turn:176／177。true／false匹配臂变异产生重复模式并缺另一bool分支，函数体及变异token未变；保留旧编译失败类别，不为重复得到INVALID而安排新编译 |
| RunManager公共Fx清理边界待处理 | 46 | 剩余受理、审批、事件故障、文件交还与暂停等集成范围。专项tests/{approvals,files,pause,replay,turns}.rs虽未变，Fx构造／Gateway／Supervisor收束已变；不能直接沿用旧基线，也不能直接全run_manager |
| 原生自检入口不直接跑 | 1 | 55 supervisor.probe旧218→fb985的220，true→false关闭TcpListener nonblocking，accept可能阻塞。现入口通过SupervisorHub::start读真实用户home，并在probe中做用户home阴性对照；需临时home／受控监督器边界或实施者提供安全接缝，不能直接运行原native self_check |

Fx安全门槛有精确源码依据：fb985 tests.rs的Drop调用kill_fakes和kill_unended_terminals；test_support.rs:461–462对registry匹配的PID及其负PID发送SIGKILL，572–574按存储组长和session枚举结果发送Kill。因此筛选普通审批／文件测试仍不能保证失败析构不强杀。原pause测试a_resume_that_cannot_continue_the_original_run_asks_for_a_rebuild_and_starts_nothing、审批测试an_approval_whose_run_has_ended_is_stale_and_never_applies还含显式kill场景，不能以整个子模块作为安全scope。当前仅标记门槛，不写产品或夹具实现，也没有运行这些路径。

等待窗口期间不启动Rust。收到最终候选后，先检查它包含本次准备提交、工作树干净并确认祖先关系，方可FF；按函数、实际调用依赖和专项夹具精确重映射。75稳定服务ID／价格修复不会自动让不相关旧位点证据失效。旧57审批23点、60其余43点只在输入／依赖仍适用时复用或适度抽样，不整体重复。

实际测量采用本树共享target/mutator-target、CARGO_INCREMENTAL=0、CARGO_BUILD_JOBS=2、RUST_TEST_THREADS=4、max-workers=1。baseline与mutant参数、scope和环境必须相同，先通过baseline；预算min(max(60×baseline,180s),900s)，不足5GiB不调度。旧timeout／compile／signal／零命中继续INVALID。当前旧安全runner只记录后代链与start，实际续跑前还须加入本次要求的cwd／正PID身份核验，不能直接把旧runner当作满足新口径。

禁止危险fork／TERM-ignore变异、组信号／KILL清理、旧cap/cap2、真实默认宿主或默认数据区、遗留durio-probe.sh、真实模型／Keychain／签名／TCC。有限过程优先正常退出；必要回收只对本树自建、正PID、身份／cwd／start已核实的进程逐个TERM，TERM不足保留现场报告。没有全项目check或新行为覆盖结论。
