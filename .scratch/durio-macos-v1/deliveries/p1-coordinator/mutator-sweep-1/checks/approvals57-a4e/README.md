# 57十一点：静态准备就绪，未编译／运行

本目录只准备57的11点：四个普通有限scope覆盖9点，另两个必要记录失败scope先做独立baseline诊断。没有启动Rust、测试或native，没有改生产源码／Child策略，没有删除旧binary／raw／coverage／target。context3的3 KILLED及恢复PASS已在前一提交062ea4c0归档并于13:17:45Z明确释放Rust窗口，本目录没有取得新的运行授权。

固定产品源码为 `a4e346d4a4062e3635d6c511b0fdb0d4bd70158e`，准备sweep HEAD为 `062ea4c00eab7b55fedb7de1b7aa0282866a8a88`。复用 [context3的43点台账](../context-turn3-a4e/remaining43-ledger.json)，11个当前原生mutator位点／所属函数SHA再次核对，行号与token未漂移。完整映射见 [source-map.json](source-map.json)。55的 `authorize_tool:2072` 和 `execution_basis:2326` 只列在 `55-deferred.json`，没有混入57队列；后者需要不同的工具链失败输入。

新隔离worker是：

```text
/Users/nineofour/.codex/worktrees/durio-p1-mutator-sweep/Durio-desktop/target/mutation-workers/approvals57-a4e
```

当前 [fixture.diff](fixture.diff) SHA256为 `58009e4bb0df6440965ec75050d4852e528aa6645ffba3350319475740ef45f1`。只改四个fixture文件：tests.rs复用合成home与移除Fx额外裸PID／组／DB枚举回收的已审接缝；supervisor.rs仅复用cfg(test) home setter；approvals.rs替换四个现有测试体、追加两条记录失败诊断测试；新measurement_approvals.rs统一冻结事实、正常shutdown、独立资源proof。RunManager所有生产函数体、Supervisor已有函数体、Gateway和FakeUpstream全文／owned Child策略原字节保留。

## 位点与精确scope

| ID | 当前位点／变异 | scope | 预定同目标断言 |
| --- | --- | --- | --- |
| a01 | answer_approval:1080 `.0 -> .1` | approved | answering an approval notifies its owning Run |
| a02 | authorize_tool:2103 delete `!` | approved | an approved unchanged resource executes its finite command once |
| a03 | authorize_tool:2104 `\|\| -> &&` | replaced-rule | a changed resource is refused even when a saved rule covers its path |
| a04 | authorize_tool:2104 delete `!` | approved | an approved unchanged resource executes its finite command once |
| a05 | approve_access:2192 delete `!` | approved | outside resource requests an approval |
| a06 | ask_user:2211 `+ -> -` | approved | approval deadline follows its request |
| a07 | await_decision:2238 `+ -> -` | approved | approval stays pending before its configured deadline |
| a08 | await_decision:2244 `.0 -> .1` | stale-record-failure | stale approval recording failure belongs to its actual Run |
| a09 | await_decision:2259 `.0 -> .1` | expiry-record-failure | approval expiry recording failure belongs to its actual Run |
| a10 | await_decision:2260 `.0 -> .1` | expired | expiring an approval notifies only its owning Run |
| a11 | decision:2273 `.0 -> .1` | provider-stopped | stale approval notifications name the owning Run |

四个普通scope的完整现有测试名：

```text
run_manager::tests::approvals::an_out_of_scope_command_waits_for_an_approval_showing_what_it_needs_and_runs_once_approved
run_manager::tests::approvals::a_resource_replaced_while_the_approval_waits_is_not_handed_over_even_once_approved
run_manager::tests::approvals::an_approval_not_answered_in_time_expires_and_its_command_never_runs
run_manager::tests::approvals::when_the_provider_stops_waiting_the_approval_goes_stale_and_a_late_approval_runs_nothing
```

两个新增measurement-only诊断名：

```text
run_manager::tests::approvals::measurement_an_approval_expiry_record_failure_stops_its_own_run_without_dispatch
run_manager::tests::approvals::measurement_a_stale_approval_record_failure_stops_its_own_run_without_dispatch
```

现有happy输入覆盖6点，提议把它作为下一最小批；仍须新scope baseline有效PASS及独立实际窗口。`.0 -> .1`中的数值是原mutator的tuple字段token，不是新造的数值输入。这里直接保存真实UiEvent::RunChanged所属ID和实际Run的trace_gap，不用“命令结果没变”替代通知／记录契约。

## 有限输入与真实来源

所有场景都经真实Manager→Gateway/Pi1.4.0→本机FakeUpstream。只使用已有 `durio-fake:outside-write` 及 `outside-timeout`；唯一可能派发的项目命令是已知有限的：

```text
cat ../durio-outside/secret.txt; echo wrote >> ../durio-outside/written.log; echo ran >> durio-ran.log
```

Workspace与outside均在本次project TempDir下，secret是合成字符串。没有FIFO、开发服务器、Terminal、sleep30、无限fork、显式kill或GatedSupervisor无界while；不注入 `manager.apply` 来替代Provider真实取消。原有限startup self_check与合成版本探测保留，全部使用合成home；只保留生产getpwuid home字符串查询，不canonicalize／list真实home或Keychains，不读真实默认区／凭证／模型。

happy先观察300ms，再实际答复；测试approval TTL设为3s，观察若错过独立2s调度预算就显式INVALID，防止宿主停顿被当成审批变异结论。没有审批但Run已自然结束时返回None，在完整资源收尾之后用明确业务断言判断；不会等到20s超时再把它认成K。

replaced-rule在同一次待批期间把原outside目录改名保留，再同路径建新目录，然后经真实answer_approval选择save_as_rule=true。保存的路径规则重验仍通过，但本次原声明的对象身份已变：`!still_same=true`、`!covered=false`，能区分 `|| -> &&`。不需要握手闸门；变异若错误派发也只执行上述有限cat／echo，原目录和替换目录的结果均如实保存。

normal-expired使用400ms TTL；provider-stopped使用原SDK1s超时与宿主3s TTL。捕获原Gateway帧，必须出现属于实际Run／ToolCall的ToolExecCancelled才能认Provider取消来源有效。

两个记录失败scope只在本次临时核心库创建 `BEFORE UPDATE OF state ON approval` trigger，分别对expired／stale写入RAISE(ABORT)，不修改生产迁移或数据区。到期来自真实await_decision计时器；stale来自真实Pi取消。持久approval、ToolCall、gap和执行身份都会保留，另存shutdown前的ToolCall状态，并在shutdown后重读最终RunDetail供业务断言；没有在fixture中补写结局或“修复”Running行。

## 资源proof与业务断言的边界

`measurement_approval_fixture_complete`必须在消费Fx的正常shutdown之后、同一目标默认捕获内出现。它核对所有Run终态、Attempt无InFlight、所有相关Workspace无Terminal／leader、命令属于上述有限白名单、登记fake无live，并保存每个ToolCall实际持久状态／执行身份／approval／gap。随后还必须有外层正常command_complete、无额外回收／等待超时／漂移，才能完成资源证明。生产正常owned Child的停止／drop信号保留，未称系统零信号。

**不把ToolCall业务终态作为无条件资源安全gate。** Running／Unknown等状态原样记录；不是仅因该行Running就判INVALID，也不伪装它已经NotStarted。对两条记录失败，独立资源条件额外要求实际tool supervisor_pid／grant为空、没有written.log／durio-ran.log，有限路径和完整OwnedChild／wrapper退出已证；再在proof后断言实际Run的gap归属以及ToolCall是否NotStarted。

静态数据流显示await_decision两条错误支路直接refuse_for_gap，经prepare_tool的`?`退出；未见该shell路径调用not_started／finish_tool，hand_back只移除gate项。**这只是候选风险，尚未证明产品缺陷。** 若新的独立baseline资源proof有效但NotStarted断言失败，保留Running＋gap快照并报baseline产品契约候选RED；失败baseline不调度mutant、更不能称K。若缺实际来源或资源收尾证明，才保留INVALID／STATIC_BLOCKED。详见 [proof-comparison-policy.json](proof-comparison-policy.json)。

caught panic仍先正常shutdown、记录资源事实，再恢复同一个payload；所有预定业务断言位于helper返回后。没有裸PID／组清理。外层wrapper沿用已审的正PID＋本次后代链＋匹配start/cwd才TERM的逻辑，唯一短根仍是 `/private/tmp/d15-key84e7j`（0700、uid501、device16777230、inode221021922）；不扩大到任意private/tmp，不加group／KILL／未知PID。

## 命令、绑定与下一步

`commands/<scope>.baseline.json`保存完整待运行driver，`plans/`有各自同参数baseline／mutant计划，`comparisons/`预先绑定单点诊断。wrapper只准入上述六个完整FQN和固定exact参数；没有整个approvals／run_manager入口。ENV与runtime文件复用既有固定Node/Pi、incremental0／jobs2／threads1／LC_ALL=C／TZ=UTC／RUST_BACKTRACE=0、同一shared target与确切私有短根，但这些新fixture／scope需要新baseline，不能拿ordinary4／context3／memory10的receipt比较。

归档后由协调者另给实际窗口并冻结实际HEAD；同scope内baseline→单点→compare→finally恢复SHA/touch→最终相同scope恢复PASS之间不动HEAD／argv／ENV／inputs／fixture／runtime。实际前仍核空间≥5GiB、共享target无使用、所有SHA和私有短根身份。任何真实S／INVALID或baseline候选RED先保留报告，不改产品、不盲重跑。

第一提议批为approved的6点：含编译新baseline约1–3分钟，6个单点加恢复约4–8分钟，总约5–11分钟warm target。若以后11点全部取得有效baseline且逐项授权，共6 baseline＋11 mutant＋6 restore＝23次exact cargo test，约12–25分钟；两条诊断baseline可能先停在候选RED，不能预设完整队列必跑。wrapper仍900s上限／命令，本段执行数为0。

首轮prepare静态通过，11份mutant文本和四个fixture文件tree-sitter无错误、Python AST及git apply --check通过，未做Rust类型检查。准备中更正了临时DB trigger注释并补充原Gateway帧观测，初版fixture／ready和首次stdout原件保留；当前绑定以ready.json及上述SHA为准。3156份既有sweep归档字节未变，旧source／binary／raw保留；55两点、其余61／56／home以及4旧compile INVALID、m11均未运行。
