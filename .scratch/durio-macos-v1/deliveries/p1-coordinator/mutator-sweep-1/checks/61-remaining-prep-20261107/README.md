# #61 剩余变异的有限静态准备（2026-11-07）

状态：**仅静态准备，未编译、未运行夹具、没有 baseline／RED／K／S 结论**。当前包准备 8 个单点、5 个变异场景，另有 1 个必须先跑的独立 F2 终态回归。其余 12 点没有完整可执行夹具，不计作已测。F1 的 r30／32／33／34 沿用原归档，不重新测量。

产品 pin：`017b0a5b1eb6da79bf5c81d1f42c77198632d477`。工作树：`/Users/nineofour/.codex/worktrees/durio-p1-61-remaining-prep/Durio-desktop`，分支：`codex/p1-61-remaining-prep-20261107`。父树 tracked 产品没有改动。实际夹具只进入该树自己的 ignored worker；可审阅的完整补丁和源码前后原件保存在本档案。

当前候选是 [bound-017b0a5b-2](bound-017b0a5b-2/)。`bound-017b0a5b-1` 和对应的静态核对是收紧 F2 终态要求前的原件，保留历史，不用于后续执行。第一次没有编译或运行，其静态 PASS 不代表后续候选的检查。

本包沿用 `implement-spec`、`ub-mode`、`tdd` 的已授权阶段：只完成有限测量准备；root 持有执行、最终独立审阅和可能的产品修复。没有展开子审阅循环、关票、推送、主线／GitHub 操作或用户验收。

## 已准备的精确范围

所有 FQN 的前缀为 `run_manager::tests::measurement_file_remaining::`。

| 场景 | 单点 | FQN 后缀 | 有限到达和结束 |
| --- | --- | --- | --- |
| `wire-first` | RM 旧 ordinal 52、54 | `the_first_real_pi_file_step_is_consumed_as_new_work_before_stopping` | 真实 Pi `read-path` 的 step0 已被 `receive_tool` 消费；接受时等有限自然读取完成，具体拒绝事实冻结后正常 stop／shutdown |
| `wire-second` | RM 旧 ordinal 53、files r35 | `the_real_pi_second_edit_step_is_consumed_before_stopping` | 真实 Pi `edit-unmatched` 读取后产生 step1 `Abandon`；只读消费屏障冻结实际受理结果，随后正常 stop／shutdown，无须等一个被忽略的步骤产出回复 |
| `wire-output` | RM 旧 ordinal 88、89 | `a_real_pi_read_fetches_its_recorded_output_over_the_gateway_socket` | 真实 Pi 读取合成 marker，经实际输出 Unix socket 取得已记录 Blob；成功／拒绝路径均有限，正确契约要求最终实际模型输出包含 marker |
| `F2-choice` | files r28 | `a_real_pi_dirty_buffer_gate_keeps_its_originating_run_identity` | 真实 `gated-write`；观察实际 Asked 或终态，始终按实际门控 id 回答，正常结果后 shutdown |
| `F2-record-failure` | files r29 | `a_real_pi_write_with_an_unrecordable_buffer_gate_stops_only_its_run_without_dispatch` | 合成库只在 `buffer_decision` INSERT 注入失败；真实 Pi 写入被拒，要求原 Run 的缺口和未派发 ToolCall 的 `NotStarted` |

这里的 `rm52` 等包内标识对应原台账的 `run_manager.rs` ordinal，避免与 files 的 `r27` 等稳定台账 id 混淆。映射见 [source-map](bound-017b0a5b-2/source-map.json)：实际 token 范围、行、原／变异文件与函数 SHA、精确 FQN、补丁 SHA 全部从当前 fixture baseline 计算。RM 的消费观察会改变函数字节和行；没有把旧行号／旧函数 SHA 冒充新源码。

每个已准备场景均经过真实 Manager→Gateway→Pi→宿主入口。没有私调 `receive_tool`、向 `gate.tools` 写状态、SQL 伪造 proposal／ToolCall，或伪造 Provider 工具回复。`owns_output` 的两个点由真实 Pi 的实际输出读取路径覆盖候选，合成记录没有充当入口。

## F2 必须先核对终态回归

独立 FQN：

```text
run_manager::tests::measurement_file_remaining::an_unrecordable_real_pi_buffer_gate_finishes_its_undispatched_tool_call
```

它与 F2-record-failure 复用相同真实入口和相同的单一故障注入：只让 `buffer_decision` INSERT 失败，未禁止 ToolCall 结果记录。业务快照保留原始 `Running`；完成正常 cleanup 和独立资源证明后，断言未派发 ToolCall 必须为 `NotStarted`。

该要求同时保留在 r29 的变异场景中。将 `Running` 从资源 INVALID 条件中排除，是为了让真实业务缺陷可以在清理后被断言捕捉；它不意味着 `Running` 是正确终态。

先运行此回归。若在精确命中、正常退出和完整资源 proof 下失败，保存有效 RED 与原始记录，停止 F2 组，交 fresh implementer 修复。不得弱化该要求以获得变异 baseline PASS。本包没有实际 RED，也没有产品修复。两个 F2 场景的执行入口要求这条独立回归的 PASS receipt 和资源／artifact audit；它失败时不会继续进入 F2 baseline。

独立回归的初次计划使用 `phase: red` 收集潜在 RED。项目运行器在真实 `TEST_FAILED` 时返回 0，在实际测试 PASS 时返回 1；应回读 receipt 与 audit，不能把“没有出现所期待 RED”的 CLI 状态当作业务失败。若实际 PASS 且完整 audit 通过，其 PASS receipt 可作为 F2 前置；修复后的常规 green 由后续实现者在新的已提交产品源上保存。

## 剩余 12 点的真实限制

| 点 | 当前限制 |
| --- | --- |
| RM 55 | 需要同一调用的重复首步；当前 Pi Operations 串行路径不产生这个来源，尚无明确的真实 control wire 健壮性夹具 |
| RM 56、57 | 单独改 `match accepted` 的布尔 literal，静态上会留下未覆盖的 `Some(true)`／`Some(false)`；需要实际编译证据才能归档 INVALID，不能记 K，本包不运行它们 |
| files r27 | 首步 `in_step` 极性在当前 Pi 串行请求路径没有独立行为区分；现有 controls 私调不冒充真实 Pi，真实 wire 扩展范围尚未准备 |
| files r31 | 失败读取后 Pi 放弃、成功非读取已是 last；尚无真实 Pi 后续写入来观察错误 read 身份，不能用私有字段断言替代业务行为 |
| files r36–39 | F4 需要两个真实 edit Run 和按 Run 保序的原始 frame hold／release actor；尚未实现 |
| pause r40–41 | F3 需要 panic-safe 的真实 FIFO 写端释放，必须同时观察暂停或真实后续请求，不能等不到 Paused 就判 K；尚未实现 |
| pause r42 | F5 需要真实 nonlast FIFO 读取、暂停／停止和 `RunChanged` 身份观察；尚未实现 |

历史设计以原字节保留在 [historical-design.json](historical-design.json) 和 [historical-source-map.json](historical-source-map.json)。它们是设计来源，旧 pin 不是新绑定。当前 20 个单点补丁均可静态正向／反向检查；补丁存在不表示对应场景已准备、已编译或已测量。

## 实际源与运行时绑定

[fixture.diff](bound-017b0a5b-2/fixture.diff) 的改动仅为测量用途：F1 已验证的合成 home 注入和真实 owned process／dispatch outcome 观察、移除本 Fx 的额外 PID／组／数据库枚举清理、新的只读消费／门控 pending 观察，以及测试模块。没有修改目标逻辑或生产 Platform，没有通过改 `HOME` 假称隔离。

[source-manifest](bound-017b0a5b-2/source-manifest.json) 包含全部 333 个实际 worker 源文件的 SHA 和 mode，以及当前产品 Git blob 来源；补丁前后字节另存。worker 没有嵌套 `.git`，receipt 归属真实父工作树。产品 pin 与提交后的 receipt HEAD 是两种身份；正常提交后由 [seal.py](seal.py) 写入 ignored worker 的实际 HEAD，始终保持 `runtime_authorized=false`。

[runtime-manifest](bound-017b0a5b-2/runtime-manifest.json) 从 F1 已验证私有运行时独立 APFS clone 并逐文件复核，固定真实 Node `v26.13.0`、Pi coding-agent／ai `1.4.0`。私有 shim 的旧绝对路径只在新副本重定向；`@durio/protocol` 指向新 worker 的实际当前源码；所有解析链接闭包均记录。没有共享可变安装、下载或安装依赖，也没有克隆 Cargo cache／整个 Rust target。

安装树保留的是 F1 原安装 lock，和当前源码 lock **不同**，两份 hash 分别记录。当前差异来自 root package 增加 Tier A 的 esbuild／@types/node importer；`packages/gateway/package.json` 与 F1 pin 相同。私有目录包含完整已验证依赖闭包，不能描述为按照当前 lock 重新安装。本包只执行了本地 Node `--version` 和静态工具。

新短临时根为独占、真实、0700 目录，无 alias；inode／device／owner 和 socket 路径长度记录在 [short-tmp-identity](bound-017b0a5b-2/short-tmp-identity.json)。共享 Rust target 仅保存为未来路径字符串，准备过程没有 stat／列目录／读取／写入它。

## 执行和判定

[commands.json](bound-017b0a5b-2/commands.json) 给出 22 个精确检查计划及 8 个具体比较命令，包含 argv、cwd、独立的新输出路径、baseline／audit 引用和恢复后预期 SHA。它是逐阶段清单，`automatic_queue=false`。root 必须单独批准精确 FQN／source variant 和独占 target 窗口；任何构建开始前可用空间须 ≥4 GiB。`DURIO_TEST_SUPERVISOR`、DYLD、compiler wrapper／flags／Node options 注入被拒绝。

每组顺序：新 baseline→完整资源／artifact audit→一个单点→audit→只恢复该点并核对 SHA→同参数 restored 检查和 audit→项目 `check:evidence compare`。F2 还要求前述独立终态回归先 PASS。baseline 错误、编译失败、超时、信号、零／多命中、源码／运行时漂移、缺资源证明均 INVALID 并停该组。K 还须命中同一个精确失败目标和预声明的业务诊断，经 root 核对失败原因；工具通用标签不能代替业务断言。

[资源证明](resource-proof.md) 与业务快照分开。所有正常门控释放、正常 stop／shutdown 和只读进程审计先完成，最后执行业务断言。记录自身的 ToolCall 业务终态缺陷不会被资源审计提前吞掉。

本包当前 runtime 授权为 false，尝试执行会在证据／Cargo 启动之前以 125 拒绝。旧检查或静态 PASS 不授权新阶段。57／73 后续产品提交不能沿用此 pin 冒充等价：root 应在拿到新的已提交 tip 后调用 `prepare.py --tree ... --pin NEW_TIP --out NEW_DIR --worker NEW_WORKER --runtime NEW_RUNTIME`，保持旧目录原件。

本轮仅获允许的合成 HTTPS 范围：内存临时 CA／localhost 证书、测试客户端信任与 child 环境；没有系统信任、Keychain、应用／Node 签名、TCC、真实 Provider 或默认开发数据访问。

## 静态核对与交接

当前静态结果见 [static-verify-017b0a5b-2.json](static-verify-017b0a5b-2.json)。Rust 仅 tree-sitter 语法解析，没有 typecheck／编译证据。完整动作记录见 [LOG](LOG.md)。root 后续拥有实际执行与最终审阅；本包不宣告 #61 或 #62 的剩余测量完成。
