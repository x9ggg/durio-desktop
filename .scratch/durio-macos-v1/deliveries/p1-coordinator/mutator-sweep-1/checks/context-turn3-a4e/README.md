# 剩余42 Fx＋home1：分组完成，下一批context3仅准备

当前剩余43点全部按固定集成源码 `a4e346d4a4062e3635d6c511b0fdb0d4bd70158e` 重新定位：42 Fx＝60三点、57十一点、56两点、61二十四点、55两点；另55的home probe一点。43个目标函数体相对1122原字节均未变，当前token、字节范围、函数／文件SHA和旧归属保存在 [remaining43-ledger.json](remaining43-ledger.json)。这是未测量台账，未改写为K／S；历史交付及原始失败仍保留。

只选择票60的 `prior_turn` 一点及 `context_content` 两点，复用现有精确测试准备新的隔离fixture。静态准备首轮通过；Rust编译、类型检查、测试／baseline／mutant、native均未运行。所有运行授权为false，等待协调者读实际diff／命令并另给单次baseline窗口。

产品源未改。sweep的准备起点是 `e54f8687213a86251f6c284d2cdbc76db94e722b`，与固定集成存在归档分叉；未合并、FF或改写旧receipt身份。所选Rust、Gateway、protocol、锁文件及fixture基底相同；两版本在归档外仅 `verificationView.ts`／测试不同，它们不在本次输入范围。新的worker从固定a4e内容准备，包括这两份文件的a4e字节，不改sweep自身文件。

## 精简目标台账

`RM`＝`apps/desktop/src-tauri/src/run_manager.rs`；文件步骤在 `run_manager/files.rs`，等待在 `run_manager/pause.rs`。所有表中现成测试都是当前源码入口；除选中的context3外，没有可执行队列或fixture安全结论。精确候选测试名及每组证据缺口见 [group-plan.json](group-plan.json)。

| 责任票／点数 | 函数及当前行 | 已有证据 | 缺失／当前输入可复用范围 |
| --- | --- | --- | --- |
| 60／3 | RM `prior_turn` 1018×1；`context_content` 1345、1352×2 | 现有多轮测试含普通有限回复、历史、快照读取／删除／损坏；已完成ordinary4证明相同runtime／home／无工具收尾设计 | context3新fixture、argv与scope必须有新baseline；本批已静态准备。可复用合成文本／Workspace文件、已审helper、私有短根和固定Node/Pi |
| 56／2 | RM `event_fault` 1577、1579 | 现有replay测试从真实核心库事件记录故障触发；旧交付原件保留 | 仍需活跃／已结束分支、有限ToolCall路径及正常收尾证明。普通文本不触发该分支；仅依赖和合成环境可复用 |
| 57／11 | RM `answer_approval`×1、`authorize_tool`×3、`approve_access`×1、`ask_user`×1、`await_decision`×4、`decision`×1 | 现有审批、拒绝、迟到答复、超时及规则用例；历史RED/GREEN／手工变异属于原记录身份 | 仍需逐点有限审批／计时器输入、真正到达的分支与ToolCall／审批终态审计。不能用无工具gate；含显式kill的旧Run用例排除 |
| 55／2 | RM `authorize_tool` 2072×1、`execution_basis` 2326×1 | 现有受理后工具链漂移／真实执行边界入口 | 要冻结合成工具链与授权状态并审查有限命令／Child收尾；仅复用固定依赖、合成home及原生产Child策略 |
| 61／8 | RM `receive_tool` 1695–1708×6、`owns_output` 3003×2 | 当前真实Pi工具循环、输出引用归属测试；其余8点仍未有效测量 | 需重复／并行接收、文件／命令标志及错归属／未记录输出的真实入口。普通Turn和无工具gate不能覆盖；仅runtime／home可复用 |
| 61／16 | `files.track_file_call`×1、`buffer_gate`×2、`remember_read`×2、`hand_back`×4、`end_waiting_file_calls`×4；`pause.until_result_may_go`×3 | 当前文件操作／脏缓冲／审批／暂停／记录失败源用例；已完成take_step／Busy10只证明其原范围 | 逐条审FIFO／held响应的有限释放、迟到写入／重试、ToolCall终态与登记fake收尾；不运行整个files／pause，含显式杀Child的rebuild用例排除 |
| 55 home／1 | `supervisor.probe` 220 `true -> false` | 函数／token未变；合成home接缝与正常有限self_check已经审阅 | `set_nonblocking(false)` 后 `accept` 可能阻塞；合成home不解决此阻塞。只分组，未选运行方案，不读取真实home／凭证或启动native |

旧来源是 `summary/resume-12/remaining-site-checkpoint.json` 和 `summary/resume-13-prep/remaining62-static-map.json`，其状态不被当前源码测试名称替代。历史责任票交付在 `deliveries/{55-authorized-seatbelt-command,56-durable-command-replay,57-scoped-approvals,60-turn-context-snapshots,61-pi-coding-tools}/`。已核对的memory10、ordinary4、59／64不重测；4旧compile INVALID及m11旧LEGACY_INVALID保持，m11不重跑。

## 下一批的实际fixture与边界

新worker：

```text
/Users/nineofour/.codex/worktrees/durio-p1-mutator-sweep/Durio-desktop/target/mutation-workers/context-turn-a4e
```

[fixture.diff](fixture.diff) SHA256＝`4388bfd165a923a6ae9a028470d01d758c9e6cdce848e665025fd1d09e62d645`。只有四个fixture文件：

- `tests.rs`复用原合成home设置和移除Fx额外裸PID／组／DB枚举清理的适配；只更正允许scope注释。
- `supervisor.rs`复用cfg(test) home setter；所有已有生产函数体保持原字节。
- `measurement_no_tools.rs`与已审ordinary4 helper全文相同；正常消费Fx后查询终态和登记事实；caught body panic也先正常收尾再恢复原payload。
- `turns.rs`只替换既有多轮测试的fixture函数体：输入、文件和两次有限普通响应沿用原测试，先存所有内容回读的Result及请求／Run事实，再经完整shutdown／proof，最后做行为断言。

精确测试名：

```text
run_manager::tests::turns::follow_up_turns_keep_the_task_and_carry_instructions_history_and_frozen_attachments
```

| ID | 变异 | 真实观察／预定失败诊断 |
| --- | --- | --- |
| c01 | `prior_turn:1018` delete `!` | 第二次假上游请求必须携带第一轮回复：`turn 2 request carries SYNTHETIC_MODEL_REPLY` |
| c02 | `context_content:1345` `== -> !=` | 指定ordinal返回第一轮notes原快照：`the attachment sent in turn 1 still reads back as it was` |
| c03 | `context_content:1352` `== -> !=` | 已删除快照返回Ok(None)：`a missing context snapshot reads as absent` |

两轮都经真实Manager→Gateway/Pi1.4.0→本机假上游。只用 `SYNTHETIC_FIRST_INPUT`／`SYNTHETIC_SECOND_INPUT` 和自建AGENTS／CLAUDE／package／notes；package内脚本仅为原测试读取的合成字符串，没有执行项目脚本。普通回复不含ToolCall／Terminal。原真实startup有限self_check cat／写入、阴性cat／ls、loopback及合成工具链版本探测保留，全部使用合成home；未称整个测试没有命令或系统没有信号。

正常shutdown后，helper明确核对所有Run终态、没有InFlight Attempt、ToolCall／Terminal为空、登记fake无live，才输出同目标捕获内的 `measurement_fixture_complete`。正常拥有的Gateway／Supervisor／FakeUpstream Child策略全部保留；没有额外手工组信号／KILL／未知PID。

## 命令、绑定与预算

[baseline-command.json](baseline-command.json) 是完整待运行driver；实际被测命令为：

```text
python .measurement-ordinary/command.py cargo test -p durio-desktop --bin durio-desktop run_manager::tests::turns::follow_up_turns_keep_the_task_and_carry_instructions_history_and_frozen_attachments -- --exact --color never --test-threads=1 --show-output
```

使用原项目evidence.mjs，默认捕获加 `--show-output`，新输出位于本目录 `runs/`。原ordinary4的有效baseline属于不同FQN／argv／fixture，不能作为本批compare基线。新baseline／各mutant／最终restore必须共用同一实际HEAD、fixture、完整argv、ENV、inputs与runtime哈希；比较期间不提交或移动HEAD。[binding-plan.json](binding-plan.json) 的execution_head保留null，待本次归档后由协调者另给实际窗口冻结，旧receipt不改。

ENV复用incremental0、jobs2、threads1、LC_ALL=C、TZ=UTC、RUST_BACKTRACE=0及 `target/mutator-target`。TMPDIR仍是唯一真实私有根 `/private/tmp/d15-key84e7j/`（0700、uid501、device16777230、inode221021922），准备时重新核过身份。socket几何和实际拼接源码hash均复核，最坏UTF-8为74／71 bytes <104，见 `socket-source-applicability.json`。旧SUN_LEN INVALID、long环境／driver／raw均原样保留。

wrapper只改准入FQN，其余监督策略复用已审短根版：异常仅本次捕获后代＋正PID＋匹配start和记录／当前cwd，且位于worker／共享target／确切身份匹配私有根，才逐PID TERM；不扩至任意private/tmp。未知、TERM不退出或任何额外回收都INVALID。外层command_complete及捕获内完整proof不能缺少；编译失败、零命中、等待超时、信号、漂移或缺proof不当K。真实S／INVALID先保留报告，不改产品或自动重跑。

准备预算：新baseline约1–3分钟；三点加相同scope恢复约4–8分钟，总计约5–11分钟（共享target保持warm时）。wrapper固定上限900s／命令；若后续全获授权共5次exact cargo test。本条prepare授权不启动其中任何一次。实际前仍需独占窗口、target无其他使用、空间≥5GiB、HEAD及所有SHA／runtime／私有根身份复核；先单次baseline有效PASS，后续点由协调者再授权。

## 静态结果与保留记录

`prepare-first.stdout.txt`／stderr保存第一轮fixture准备成功；原生mutator发现器43点映射、四个fixture和三份mutant文本tree-sitter语法、Python AST、git apply --check均通过；没有Rust类型／运行结论。`source-manifest.json`绑定所有基底与worker文件SHA，`static-checks.json`保存生产函数／Child边界检查；3022份既有sweep归档的SHA全部未变，清单为 `preserved-archive-before.json`，旧worker／raw／coverage／target未删除。

补充group候选名检查第一次失败是我填入了不存在的home测试名，原工具诊断复制保存在 `group-validation-first.stderr.txt`，性质和修正见同名json；未伪装为receipt或重跑复造失败。随后读取实际源码，仅修正台账为真实self_check测试名，home仍只读；`group-validation-corrected.*`记录静态名称检查通过。该失误没有改变context3 fixture、产品或旧材料。

归档文本的全范围 `git diff --cached --check` exit2：统一补丁用单个空格表示空的上下文源行，Git把归档patch当新增文本时报空白／末尾空行提示。原patch字节及SHA保持，实际fixture和三份mutant的git apply --check均exit0；排除存档 `*.diff` 后的格式检查exit0。原提示、独立返回码和边界记录在 `archive-diff-check.*`，没有把它写成运行失败或隐藏为全检查PASS。
