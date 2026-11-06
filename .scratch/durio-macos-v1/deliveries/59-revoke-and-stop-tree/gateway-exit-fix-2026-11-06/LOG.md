# Gateway 收束修复日志

- 2026-11-06：在独立分支 `codex/p1-fix-gateway-collection` 从 `2008826c8cc9a8f31c3c93ea4af99d26175279eb` 建树，初始干净。读取责任票、父规格相关实施／测试段、项目检查规则及 diagnosing-bugs、ub-mode、tdd；只在本树修复，不改 62 暂存工作。
- 读取票 62 首失败原始输出：Gateway stubborn 测试期望 `(OnTerminate, AfterKill)`，实际 `(OnTerminate, Unconfirmed(PermissionDenied))`。这份历史失败不作为本次新增测试的 RED。
- 先调整被触及收束测试的安全性：有就绪握手、硬截止和到期标记的单 Node 进程；正常收回用文件释放，不做未知 PID／组清理，不以自然截止冒充收束。
- 下一步：经真实 `terminate` 入口与真实有限寿命 child，仅在信号后注入一次观测拒绝以钉住窗口，保存首 RED；检查 monitor 的提前回收与相邻票 72 调用差异后最小修复。
- 首 RED `checks/red-exit-window`：真实 SIGTERM／SIGKILL 后返回两个 PermissionDenied；`checks/red-ownership`：已回收与不匹配 child 均向另一个本测试 child 发送了 TERM。均为实际断言失败，非超时／编译失败。
- 最小修复：收束前核对子进程对象与 waitid 所有权；PermissionDenied 后最多独立等两秒再复用 confirm_owned_group，只读重核；monitor 两个退出分支先非回收观察、收束后读真实退出码。读过票 72 的对应调用，未合并该分支。
- 第一次 Gateway 全组 32 passed／2 ignored，但计划误写一个 expectedTests 名称，正式回执 INCOMPLETE；原始材料保留，修正名称后重跑。运行期间瞬时可见 killed-test 夹具的三个六秒自退进程，完整退出后的 cwd／PPID=1 清单为空，未发清理信号。
- 最小修复后补强边界覆盖：OS 无法核实 child 所有权不发信号；child 已真实退出但整组持续不可观察仍未决。它们是修复后的边界验证，不冒充原始 RED。
- 覆盖率首次调用未带 cargo-llvm-cov 0.9.1 的 test 子命令，工具拒绝测试名（检查工具标 COMPILE_ERROR，实际未启动编译）；原样保存并按本机帮助改正，不作为 RED／产品失败。
- 最终改动产品函数 CRAP 最高7.1；dryer 0.8无候选。受控自然样本8/8通过。
- 工具四个位点均标 KILLED；实际手工复核发现两个 bool match-pattern 翻转不能穷尽枚举，均 COMPILE_ERROR，只记无效，不宣称行为杀死。六份手工 compare 均 KILLED（无重核／无独立等待／monitor先回收／强杀事实交换／无OS归属核对／反转Child guard），恢复后8/8。
- 工具指出提取的既有日志有界等待分支未覆盖，因此补实际尾行落盘的有限日志任务用例；只新增独立失败方式，不改产品语义。此前六份比较的产品和所选八用例保持原字节，补覆盖后沿用它们；追加该分支单独变异。
- 日志补覆盖后 Gateway 36/36、2 ignored；对应工具位点与第七份手工 compare 均 KILLED，恢复后通过。最终源码 SHA 与覆盖率、变异前快照一致；未留 DEBUG 标记。准备正常 hook 本地代码提交。
- 正常 hook 首次失败：仅服务撤销用例启动非 exit0（708/1/16），原断言无实际start内容；保留首输出。本树孤儿清单为空。
- 加20秒alarm/到期失败标记和完整start诊断，定向与原725项范围均真实Exited0/ready（709/0/16），仍有NotFound日志；cleanup结果只打印，未证明它与启动失败有因果。不继续无触发诊断，历史原因保留未定。
- 全部terminate生产调用审计发现Supervisor两个先wait回收路径。cleanup原块提取后取得真实exit7的有效RED，再改WNOWAIT；握手前退出复用收束后读状态。补握手有限后代入口（修复后边界用例，不追认RED）；两个caller回退比较均KILLED，恢复2/2。
- 联合48/0/3ignored通过；共享脚本仅从Gateway测试移到test_support，内容原样。run_channel CRAP12.3，提取原队列拒绝块降复杂度，不改派发／拒绝语义；再次联合回归后立即重提正常hook。
- 队列拒绝块单独提取后原覆盖不足，补一个无原生进程的队列关闭契约：两个公开命令入口均NotStarted，后续派发亦拒绝；每步等待有界。追加1/1通过，产品与原48用例未变，覆盖累计有据。最终所有触及产品函数CRAP<10，dryer无候选，九份compare均KILLED，三个源码等价审计为true。开始第二次正常hook。
