# 票 59：拒绝探测时不误报进程组收束

修复树：`codex/p1-fix-59-sweep`，起点 `fa42f7f84f08097c69e219026a9c002cb1751423`。仅本地工作；票 59 保持 open。行动与失败记录见 [LOG](LOG.md)。

## 行为与调用契约

成员枚举空但 `killpg(0)` 被拒时，旧 `running_members` 返回空列表，真实 `stop_group` 随即误报 `Collected { forced: false }`，因此宿主可能释放仍有 writer 的 Workspace。现在空列表继续核对：ESRCH 对应的 `Ok(false)` 确认组已不存在；EPERM/EACCES 原样保留为 PermissionDenied，不把探测失败当成成功。正探测后二次枚举仍不能证明退出也保留未确认。

macOS 对尚未回收的已退出成员也会报 EPERM。平台新增只读 `exited_member(pid, group)`，只有显式同组 zombie 才给出身份；默认不给证明。调用方对两次非空枚举里的每个成员核对 zombie、组号和启动时刻，整个身份集合相同才可确认已退出。成员消失、移组、刚出现活成员、身份变化、读取失败均不给证明；其他错误不使用权限拒绝的例外。BSD 信息至身份与组号只映射一次。

`stop_group`、`running_members` 的公开签名不变；`GroupStop::Unconfirmed` 新增 `forced`，只记录此前对核实身份实际尝试过 SIGKILL 的事实，没有新信号目标。`Leader::Recorded` 的身份检查保持生效，组合失败用例不发信号。宿主 `RunManager::hold_until_settled`、终端 `settled` 对 `Err` 都继续保留写入归属；监督器 `collection_of` 将 `Unconfirmed` 映射为 `Pending`；Gateway `terminate` 保留 Unconfirmed。无需迁移或 Gateway 协议变更；监督器的退出窗口处理见下节，宿主的 Pending/写入占用契约不变。进程组外 `setsid` 的既有范围限制不变。

## 监督器退出窗口的相关修复

第一次最终提交 hook [pre-commit.txt](checks/pre-commit.txt) 捕获既有真实入口用例 `a_leader_still_exiting_when_its_group_is_empty_reports_its_real_exit` 失败：600 MB Perl 组长已响应 TERM、仍在内核退出阶段；组观测为 Pending/EPERM，旧 `collect` 仅在 Collected 时等 waitid，因而丢掉实际退出。未产生提交。两个正式定向 RED：[初始](checks/red-supervisor-exit/receipt.json)、[含 Pending 诊断](checks/red-supervisor-exit-2/receipt.json)。

现在组长退出与组收束分别处理：监督器独立最多等 2 秒，仍在运行的 leader 不被该等待终止或无限等待；已观察过的 exit 不再轮询。平台集中提供只读 `confirm_owned_group`，仅对本进程持有、尚未回收的组长核对。此前状态必须是 PermissionDenied，且 child_exited 与 running_members 两层事实都确认后才返回 Collected；其他错误、身份不符、在途成员或无法观察均保持原状态。重核发生在 Child::wait 回收之前，组号不能被复用。

强制终止事实由实际发送路径记录，观察失败发生在首次 Kill 前为 false，确已尝试 Kill 后才为 true；不由进入 forced 分支、耗时或 leader exit 推断。该位用于本次收束期内的重核，不扩展 ProcessCollection/Gateway 协议。

[信号事实 RED](checks/red-forced-fact/receipt.json) → [GREEN](checks/green-collection-facts/receipt.json)；[独立等待上限与已观察退出](checks/green-leader-wait/receipt.json)；[真实监督器 GREEN](checks/green-supervisor-exit/receipt.json)及[当前原生基线](checks/baseline-supervisor-final/receipt.json)。既有原生用例改为通过 hang_up 正常结束监督器，令插桩子进程实际写出 coverage；正常退出记录见 [coverage-supervisor-finish](checks/coverage-supervisor-finish/receipt.json)。

## 本机依据

[受控 C 实验](experiments/zombie-proof.c)只 fork 一个自然退出的自有子进程，以 WNOWAIT 保留并最终 waitpid 回收；没有发送终止信号。[原始输出](experiments/zombie-proof-3.txt)观察到两次相同的组成员、SZOMB、pid 与启动时刻；`arg=0` 返回 ESRCH、`arg=1` 返回完整 136 字节、`killpg(0)` 返回 EPERM。[系统记录](experiments/platform.txt)为 macOS 27.2 / Darwin 27.2.0，显式 SDK `/Library/Developer/CommandLineTools/SDKs/MacOSX27.2.sdk`（SDKSettings Version 27.2）。

机制核对采用 Apple XNU 固定提交 [`f6217f891ac0bb64f3d375211650a4c1ff8ca1ea`](https://github.com/apple-oss-distributions/xnu/blob/f6217f891ac0bb64f3d375211650a4c1ff8ca1ea/bsd/kern/proc_info.c#L2046)：BSD info 的非零 arg 启用 zombie 查找。该开源版本用于机制参考，不声称等于本机内核源码；本机适用性由实际实验和原生测试确认。

## RED、GREEN 与指标

- [正式首次 RED](checks/red-visibility/receipt.json)：旧产品代码上，真实 `stop_group` 返回 Collected，下一次枚举仍有 43，无信号；有效 TEST_FAILED。
- [边界 RED](checks/red-boundaries/receipt.json)：正探测后二次列表仍空、已消失成员遮住活成员，同样是有效断言失败。
- [初轮安全基线](checks/baseline-safe-3/receipt.json)：29 个 lib 用例及两个安全原生用例全部通过；覆盖 EPERM、EACCES、稳定同组 zombie、成员变化／身份复用／错误、未核实组长不发信号、协作／强制退出、精确截止时刻、EINTR 重试。原生 zombie 测试自然退出并回收子进程；另一个只等 0.2 秒子进程退出。
- [真实原生 zombie 测试](checks/green-native-zombies/receipt.json)与后续 [覆盖率运行](checks/coverage-5/receipt.json)还核对活成员、错组、回收后均不给 zombie 证明。
- [最终合成基线](checks/baseline-collection-final/receipt.json)：32 个平台 lib 用例与 2 个监督器等待用例通过；原生退出窗口另由上述当前原生基线证明。
- [crapper](checks/crapper-final-2.txt)使用 [本轮 LCOV](checks/collection-final-2.lcov)：触及产品函数最高 `running_members=9.0`，`bsd_info=6.4`，`forced=6.0`、`confirm_owned_group=5.0`、`wait_for_exit=2.0`、`collect=1.0`，其余均低于 10。报告中未改动的其他函数没有冒充已覆盖或已达标。
- [dryer](checks/dryer-final.txt)阈值 0.8，无重复候选。
- [mutator group 首轮](checks/mutator-group.txt)与[三处补测](checks/mutator-group-2.txt)：工具合计 21 个 KILLED 标签、无存活／未覆盖；其中 `Ok(false)`／`Ok(true)` 模式翻转两项会造成非穷尽匹配，人工分类为编译 INVALID，不能计作有效杀死。其余 19 个是工具标签，手工样本见下表。
- [macOS 改动行](checks/mutator-macos.txt)定向 13 个工具 KILLED；未选择的其他函数／位点未计作本票通过。工具使用本树绝对 `target/mutator-target`、`--max-workers 1 --timeout-factor 60`。仅运行合成 lib、自然退出 zombie 和 0.2 秒等待；未对 fork 风暴夹具运行变异。

工具和手工检查脚本在 [scripts](scripts/)。工具初轮使用的原安全脚本另存为 [original](scripts/safe-platform-tests-original.sh)，其 SHA256 与 baseline-safe-2 回执一致。现脚本在某个子命令失败后仍执行全部预期用例，并汇总失败码。

## 冻结盘点逐项处置

输入为 `70c82114` 冻结的 `deliveries/p1-coordinator/mutator-sweep-1/summary/resume-1/59.md`；不改写历史标签。

| 历史位点 | 本次结论与证据 |
| --- | --- |
| group:130 `< -> <=` 存活 | 模拟 Tokio 时钟恰好到宽限截止，不能额外等待；[手工 KILLED](checks/manual-grace-boundary-r2.report.json) |
| group:151 `>= -> >` 存活 | 恰到强制截止即返回 Lingering；[手工 KILLED](checks/manual-kill-boundary.report.json) |
| group:166 `\|\| -> &&` 存活 | 原表达式已被分开的观察判定替代；回植[原 OR 缺陷](checks/manual-old-group-or.report.json)与[历史 AND 变异](checks/manual-old-group-and.report.json)均由真实停止路径断言 KILLED。未判等价 |
| macos:215 `== -> !=` 存活 | 把不改变行为的重试提为同义接缝；合成序列证明 EINTR 重试、其他错误立即返回；[手工 KILLED](checks/manual-eintr.report.json) |
| gateway:598 / 599 两个布尔模式变异 | 仍为编译 INVALID：分别重复另一布尔模式并漏掉本模式，无法穷尽 GroupStop；不是行为杀死，不为提高数字改产品代码 |
| relay:321 `delete !` 历史超时 | 当前 line 502，单个假上游用例实际得到 409 而预期 200；[手工 KILLED](checks/manual-relay-final-check.report.json)，保留原超时为无效记录 |

没有以测试数量或历史指标例外代替上述契约；没有新增需要其他票裁定的存活。

冻结位点的上述手工结论先于监督器追加修复。未变的比较与观察判定复用已有证据；本次新增的信号事实、Owned 重核、独立等待另外保存定向变异与手工比较，不追认旧标签。

追加修复的 [平台 7 个定向变异](checks/mutator-collection-group.txt)与[监督器等待 1 个变异](checks/mutator-collection-supervisor.txt)均为工具 KILLED；对应安全脚本只执行合成用例，无真实进程。四份手工比较分别证明[真实 Kill 事实不能丢失](checks/manual-kill-fact.report.json)、[有 leader exit 仍须整组证明](checks/manual-owned-group-proof.report.json)、[监督器实际等待调用不能省略](checks/manual-supervisor-wait.report.json)、[实际重核调用不能省略](checks/manual-supervisor-recheck.report.json)。后两项经同一个真实监督器原生用例失败，不以单元接缝代替调用契约。

## 保留的失败与边界

`coverage` / `coverage-2` 为 llvm-cov CLI 用法无效，后续有效运行另存；它们不是 RED。首次手工 grace [INVALID](checks/manual-grace-boundary.report.json)虽已捕获目标断言失败，但原脚本提前退出导致后续预期用例未运行；更正脚本后在新目录比较 KILLED，不追认旧记录。C 实验最初缺显式 sysroot、随后 signed 比较报错；原输出保留，修正后才得到 PASS。

仅完成票 59 的这个修复与冻结项复核。原有验收 1、2、5 的历史证据保留，本次加强验收 3、4；父票 47 的 18 行定义未改，本票仍待协调者整合核对。无真实模型、真实 Keychain、签名、TCC 或默认应用数据区操作；无远端、主线或总览写入。进程清理仅能在核实归属后逐 PID TERM。

## 本地提交与最终核对

代码提交 `8187b0ac692c7c18e59d65b032d7d50c5d5fffec`。第二次最终 hook 的 [pnpm check 原始输出](checks/pre-commit-2.txt)通过；[提交回执](checks/code-commit-result.json)确认实际 commit tree 与检查前暂存树相同。[票据文档提交 hook](checks/docs-commit-hook.txt)也已通过。完整 workspace Rust 测试包含 desktop 693 通过、平台 lib 32 通过、监督器原生 28 通过及其他包／集成测试；既有 ignored 人工用例保持 ignored，不冒充已验证。

[hook 后本树 PPID=1 / cwd 回读](checks/orphans-after-hook.json)为空；未清理任何未知进程，也未向孤儿发送组信号或 SIGKILL。未推送、未合主线、未写远端或总览。票 59 保持 open，等待协调者整合核对；本次没有待授权动作。
