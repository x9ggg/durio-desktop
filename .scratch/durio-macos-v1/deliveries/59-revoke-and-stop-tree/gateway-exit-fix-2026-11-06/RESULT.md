# 票 59：Gateway 退出窗口独立修复

分支 `codex/p1-fix-gateway-collection`，独立 worktree `/Users/nineofour/.codex/worktrees/durio-p1-fix-gateway-collection/Durio-desktop`，基线 `2008826c8cc9a8f31c3c93ea4af99d26175279eb`。票 59 保持 open。代码提交 `e1c985dee03639f87eac8db78f701918eaaa7574`（正常 hook 通过）。本次交付 Gateway、共享 terminate 的两个监督器调用者及必要的安全测试夹具，不宣告票 59 全范围、票 62 或 P1 已通过。

## 修复与依据

历史首失败是票 62 未提交树中的完整 hook：期望 `(OnTerminate, AfterKill)`，实际 `(OnTerminate, Unconfirmed(PermissionDenied))`。原材料路径见票 59 最后评论；本次未改动或借用票 62 的未提交测试。

Gateway 在 `stop_group` 后立即映射 Unconfirmed 并尝试回收 child，缺少监督器已采用的退出等待与最终只读确认。本次先经真实 `terminate`、真实有限寿命子进程，信号后的首次成员观察受控返回 PermissionDenied，得到[正式首 RED](checks/red-exit-window/receipt.json)：真实退出分别是 SIGTERM、SIGKILL，返回值却都是 Unconfirmed。历史失败未保存内核逐步调度，本次受控窗口证明同一消费者契约，不能追认历史完整调度已重放。

另一个[有效 RED](checks/red-ownership/receipt.json)证明旧 `terminate` 对已回收或不匹配的 child 仍向传入组号发送 TERM。错误组号只指本测试另一个已握手、忽略 TERM、带硬截止的 child，没有对未知 PID／组发送信号。

现在收束前同时核对 Child 对象的 pid 与 waitid 所有权；无法核实则不发信号。PermissionDenied 后独立最多等两秒，复用平台 `confirm_owned_group`，组长实际退出且整组可核实时才收束，保留实际强杀尝试事实。持续拒绝、仍活着或组归属不明仍未决。

`supervise` 的握手前与握手后退出选择都改用 WNOWAIT 观察；收束完成后才读真实退出状态。观察可随 select 取消，不留下阻塞线程。socket 关闭、握手超时及 shutdown 分支同样将未回收 child 交给最终收束。末尾统一收束与日志等待提为 `finish_collection`，消除本次触及的 CRAP 10.1。

审计全部生产 terminate 调用后，监督器握手前退出与控制通道关闭后的自行退出等待也会先回收 Child。cleanup 原两行先提取不改行为，以真实自然 exit 7 取得 [第三个有效 RED](checks/red-supervisor-caller/receipt.json)：Unconfirmed(NotFound)。现两处复用 WNOWAIT，握手前先收束再读真实状态；新增有限后代入口证明返回前确已收束。两个 caller 回退 child.wait 的比较均有效 KILLED。握手入口的专用用例在最小修正后补充，它的回退比较不追认为修正前 RED。

只读核对了票 72 的 `bc170bf2`／`codex/p1-72-crash-reconciliation`。该分支握手前 `child.wait()`，通道关闭后 300 ms `child.wait()`，合并时须接入本次非回收观察与收束后读状态；本树未提前合入 72。

## 证据与安全边界

- [最终联合回归](checks/coverage-callers-final2/receipt.json)：Gateway／监督器／目标服务入口 48 通过、3 个既有 helper／本机人工用例 ignored；其中 Gateway 36 通过。含握手、超时、控制通道关闭、正常 shutdown、真实退出与子进程边界。
- 新的真实 Gateway 入口用例在握手前与握手后分别令组长主动 exit 7；就绪、忽略 TERM 的后代必须在收束返回前停止，任何自然截止标记都令用例失败。
- 被触及的三个终止夹具改成同一个单 Node 进程脚本：TERM 策略先安装、ready 握手、12 秒硬截止及失败标记、文件正常释放。Escapee 仍只证明合成成员逃过首杀的算法契约；真实信号／退出由相邻真实子进程用例证明。
- 边界覆盖包括 OS 拒绝核实 child 所有权、不同／已回收 child、活着的不可观测组，以及 leader 已退出但整组持续不可观测。非回收观察在 child 存活时保持等待、允许取消，退出后仍可由 waitid 确认归属。
- [CRAP](checks/crapper-final.txt)：涉及产品函数最高7.1，run_channel5.3、launch_supervisor5.0、reject_queued_ops5.0、collect_supervisor1.0；[dryer 0.8](checks/dryer-final.txt)无候选。联合48项回归之后，仅追加队列关闭用例覆盖（[1/1通过](checks/coverage-queued/receipt.json)），产品和原用例未变；[等价审计](checks/final-equivalence.json)三项均通过。
- [有限自然样本](checks/native-sample-result.json) 8/8 通过，不外推为所有负载稳定性结论。
- mutator 按绝对共享 target、timeout-factor 60、max-workers 1 运行；原始输出 [第一轮](checks/mutator-run.txt)与[日志分支](checks/mutator-log-drain.txt)共标 5 个 KILLED。两个 bool match-pattern 翻转实际是非穷尽模式的 [COMPILE_ERROR](checks/pattern-mutants-result.json)，不计行为杀死；其余三项为可编译的工具 KILLED；所有权 guard 与日志期限已抽样以实际断言复核。
- [九份手工比较](checks/mutation-review-final.json)均有效 KILLED：无最终确认、无独立等待、monitor 提前回收、强杀事实交换、无 OS 所有权核对、反转 Child guard、日志排空期限归零，以及监督器 cleanup／握手提前回收。每份有通过基线、实际源码 diff、目标断言及归属；恢复后的检查均通过。新增尾行用例之外，原产品与所选八用例逐字节不变，[复用审计](checks/manual-baseline-applicability.json)通过。
- 正常 hook 首次失败保留在 [code-hook-attempt1.txt](checks/code-hook-attempt1.txt)：desktop 708 通过、1 失败、16 ignored；唯一失败是服务启动未得到 exit 0，原断言未保存实际 start 值。补完整状态／输出后，定向与原 725 测试范围均通过（[完整诊断](checks/services-diagnostic-full/receipt.json)：709/0/16），实际 start 为 Exited 0 且真实 ready；同次仍有 NotFound 日志，不支持把该日志作为启动失败原因。历史具体原因未定，未清洗首失败。仅该服务夹具加20秒自然到期失败标记，断言保留完整状态／输出；临时 DEBUG 已移除。[第二次正常 hook](checks/code-hook-attempt2.txt)完整 pnpm check PASS：desktop 712 通过、16 ignored；平台 lib 32 通过、监督器 native 28 通过，其余 workspace 零失败。[提交核对](checks/code-commit-result.json)证明实际提交树等于被检暂存树，四份源码哈希未变。hook 后本树 cwd 与命令路径的孤儿清单均为空，未发送额外清理信号。

首次 Gateway 全组 32 通过、2 ignored，但计划误写一个 expectedTests 名称，回执 [INCOMPLETE](checks/green-gateway-attempt1/receipt.json) 原样保留；首次覆盖率命令缺本机 cargo-llvm-cov 的 `test` 子命令，工具拒绝参数，亦保留，均不冒充有效 RED 或通过。

## 限制与交接

退出后保留身份直至收束完成，因此对有后代的实际退出原因发布可能等待既有宽限／收束时间；没有新增无限等待。PermissionDenied 追加的独立等待上限为 `KILL_WAIT`（两秒）。真实 leader 退出不单独解除整个组的未知状态；`setsid` 脱离进程组的既有限制保留。

无新增迁移、无协议或共享接口变化；可能与票 72 相邻的生产文件为 `gateway.rs` 与 `supervisor.rs`；另改 `test_support.rs`（共用原有有限 Node 脚本）与目标服务用例（有限截止、完整失败诊断）。未开原生 app、未访问默认数据区、真实模型、Keychain、证书／签名或 TCC；未推送、未合主线、未写 GitHub、未添加虚假 coauthor。票 59 其他尚未有效执行的归属位点仍由协调者继续核对。

早期 CRAP 同名文件曾被后续结果覆盖，已从第一次暂存树无损归档为 [初始 10.1 报告](checks/crapper-initial-recovered.txt)，Git blob 哈希一致；恢复依据见 [metric-artifact-recovery.json](checks/metric-artifact-recovery.json)。未清洗首次指标不达标、服务失败、无效检查或编译无效变异。
