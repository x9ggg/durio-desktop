# 最小measurement-only夹具方案：待root检查，未运行

规划输入90a9c3a384994b7d04105b87a50bd74dc6dbf015；最终freeze、FF和Rust窗口尚未收到。本轮只生成归档diff，没有改产品／worker，没有Rust编译、类型检查、测试或mutant。主方案只看checks/fixture13-minimal-plan-90a9；先前fixture13-plan-90a9已撤销并明确标记禁止应用，原字节保留。

协调者已澄清安全边界：实际Child所有权、尚未回收PID下的正常kill_on_drop(true)可以保留和测试；本方案保持生产launch_supervisor及FakeUpstream原字节和Child语义。只处理Fx::drop的kill_fakes、kill_unended_terminals两条裸PID／组／数据库／枚举清理，不因SIGKILL字样重写生产逻辑。手工／孤儿清理仍只对归属、正PID、cwd与start均已核实的进程逐PID TERM。

| 批次 | 所选测试／目标 | 可观察事实 | 有限退出及边界 |
| --- | --- | --- | --- |
| 10点纯内存 | sweep_memory_ranges::one_sequence_is_a_number_and_a_range_keeps_both_ends；sweep_memory_files下3个测试。目标56 seq_range一处、61 take_step八处与Busy.drop一处 | 单序号与范围显示；shell无文件步骤、在途步骤不能被超越、错误序号不前进；下一步号码／read／last／in_step；重复写入者之一结束不清掉其他写入者及其UI busy通知 | 无Fx、Gateway、Supervisor、文件I/O、进程或信号。pure-memory.diff只附加测试模块，目标函数原字节不变 |
| 1点纯临时Blob | turn_context::tests::an_instruction_file_over_the_limit_is_cut_at_a_character_boundary_and_marked_truncated；目标truncated:281的1→0 | 超限UTF-8前缀处于字符边界，truncated=true，快照与注入内容一致 | 复用原测试和tempdir／BlobStore／合成Redactor，无fixture diff。旧超时不追认K；只在有效baseline和核准窗口下单次补测，仍超时则INVALID，不反复凑样本 |
| 首个普通Turn pilot | run_manager::tests::turns::the_same_key_replays_only_the_same_turn_with_the_same_attachments | 真实RunManager→真实Gateway/Pi→假上游；空键、超长键拒绝；最大长度键新受理，同提交重放原Run，换附件同键冲突；收集所有被受理Run的有限普通响应 | 先冻结Result事实；正常stop_gateway；再查询所有Run ToolCall集合、Workspace Terminal集合与未结束Terminal leaders均为空；只读核对test-fakes登记项无存活；完成Fx原有shutdown后才断言。内部panic先catch，再正常shutdown和范围核对，最后resume同一panic；不掩盖产品失败 |
| 4个旧compile INVALID | 60 claim_key两点、can_take_next_turn两点 | 相同bool匹配臂重复／缺失分支，函数与token未变 | 保留旧INVALID，不新增编译，不当K |
| 55 probe一处及其余集成范围 | 暂不排入首个pilot | probe的home参数可指向自建空对象；其nonblocking变异仍可能阻塞。其余46点按实际路径分组，不将首个pilot外推 | 不运行全run_manager、全pause、全approvals、全supervisor。FIFO／held响应／显式kill／开发服务器／终端范围另审；不借本次范围扩大到未知PID |

两个可审阅主diff：checks/fixture13-minimal-plan-90a9/pure-memory.diff；ordinary-turn-pilot.diff。后者只有4个文件：tests.rs移除额外裸PID清理并使用合成home；turns.rs先取事实后断言；新增measurement_no_tools测试辅助模块；supervisor.rs只增加cfg(test)的home参数setter，原有任何生产函数体、spawn／握手／停止／Child策略均未改。FakeUpstream与Gateway源文件不在diff中。

首个pilot拟只用于start_run两处、receipted一处、accept_new一处这4个候选归属；是否形成具体失败以运行证据为准。它不接管剩余审批／文件派发／暂停路径，亦未证明46点整体安全。普通请求输入是hi，附件是临时a.md／b.md，原Pi与假上游仍处理真实请求；未用替身绕开RunManager受理入口。错误受理的空键／超长键也只生成这种有限请求，逐一等其真实结果。

measurement_fixture_complete必须属于本测试捕获输出，并同时具备空Tool／Terminal和登记fake退出证明；出现measurement_fixture_invalid、进程超时／信号、零命中、输入漂移、缺少安全证明或未结束登记fake，一律不认行为K。测试内等待超时也需诊断，不能仅因产生panic就认产品覆盖。正常持有Child的生命周期信号与额外裸PID清理分别记录，不能把“无额外PID清理”写成“系统从未发送任何信号”。后续baseline与mutant同一fixture diff、scope、参数及环境，先baseline有效再mutant，保留恢复检查。

## home的精确操作

本轮只做pwd.getpwuid(getuid())账户查询，UID501返回/Users/nineofour；没有stat、list、open或canonicalize该路径。Rust生产路径通过getpwuid_r(getuid()).pw_dir取得同类账户字段，单纯取字符串不会读取用户文件。

未经适配的SupervisorHub::authorize会canonicalize(/Users/nineofour)；denied会拼接并尝试canonicalize(/Users/nineofour/Library/Keychains)，这已是路径元数据访问；probe还会在真实Seatbelt边界内执行ls -a '/Users/nineofour'，这是目录枚举尝试，虽然预期拒绝也不能归为只读账户身份查询。没有任何理由访问实际凭证内容。

最小适配在测试对象启动后、任何authorize／probe之前，将hub.home设为本次AppDataArea tempdir下的measurement-account-home，并自建空的Library/Keychains子目录；Workbench保护目录也用同一临时home。之后canonicalize、阴性ls与凭证禁区字符串全部指向该自建对象。SupervisorHub::start原本的账户字段查询仍保留，不改变生产实现；Gateway HOME仍是本次临时AppDataArea的gateway-home，不是默认应用数据区。probe原函数与set_nonblocking(true)不变；其变异如阻塞，不能靠Tokio timeout保证解脱，故该点仍需单独受控进程方案，不在本次执行队列。

验证仅限：两份主diff的git apply --check、静态Rust tree-sitter语法无error节点、旧生产函数体原字节核对及Python AST。没有Rust类型／链接／运行结论。实际执行前先等root检查，收到包含本提交的最终候选后再检查祖先／干净状态并FF、重映射；全量hook与重型Rust继续由协调者串行窗口管理。旧raw与target全部保留。
