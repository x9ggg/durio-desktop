# 票 58 交付：暂停与明确继续

分支 `codex/p1-58-pause-and-resume`，基线 `0cf5d3d3`。代码提交 `1debd1c2`（功能）、`57f8de58`（原生核对发现的主线程崩溃修复＋覆盖与变异驱动的补充用例）。测试只用临时数据区、合成 Workspace、合成凭证、假上游与真实 Pi SDK 1.4.0。未调用真实模型，未读写 Keychain，未改 TCC、证书或签名；未推送、未写 GitHub。

## 设计要点

- **暂停判定只在一处：** `RunManager::pause_holds`（`run_manager/pause.rs`）＝该 Run 有未结束的暂停且仍在执行（没有缺口、没有结束）。它与停止判定 `halted` 分开：暂停不是停止，等审批的操作不因暂停过时；Run 停止、出现缺口或结束时暂停不再扣住任何东西（缺口的停止照常收束 Run）。暂停受理与继续都在派发锁（`gate.tools`）内提交并生效；暂停集合 `DispatchGate.pauses` 只在派发锁内改变，锁序与 `gaps` 相同（`tools` → `pauses`／`live`／`gaps` → 核心库）。
- **扣住新步骤的三个位置：** ① 审批 `await_decision` 返回 `Ok` 之后、`write_batch` 之前（`until_resumed`，票 57 交接位置；暂停期间不取得写入归属、不开 Change Batch）；② 唯一派发点 `dispatch`（暂停在 ① 之后才生效时，`Undispatched::Paused` → 等继续 → 重新 `authorize_tool` 核对授权后再交出）；③ 结果交还 Provider 之前（`until_result_may_go`：结果已记下、交还即开启下一次模型调用，故暂停期间不交还）。在途的命令照常跑完、结果照常记下；在途的模型调用照常收完。
- **正在暂停 → 已暂停：** 受理后显示 `pausing`；`at_boundary` 判定 Provider 正等宿主答复本 Run 的工具调用，且它们都停在边界上（`Parked`：等审批、等继续、结果等交还）时记 `paused_at`。Pi 的 Agent Loop 等工具结果期间不发模型请求；没有等宿主答复的调用时 Provider 自己还在推进（模型调用在途或其前后），所以仍是正在暂停。
- **控制请求：** 暂停带幂等键（`command_receipt` 作用范围 `pauseRun`）；同键重复、已有未结束暂停时的另一次暂停都是 `repeated`；Run 不在执行中是 `refused`。继续指明暂停 `pause_id`：已继续过是 `repeated`（迟到的继续不会解除之后的另一次暂停）；Run 已结束／缺口／宿主重启是 `needsRebuild`（不另建 Run、不重放）；隔离与工具链（`execution_basis`）或 Workspace 目录（`workspace_usable`）核对不通过是 `refused`、暂停保持。继续不代替批准；交出前仍按此刻的有效授权核对（票 57 的声明资源核对照常）。每次请求及结果记一行。
- **持久化：** 暂停随 Run 结束（`release`）记为 `runEnded`；宿主启动时遗留暂停记为 `hostRestarted`，不再显示为已暂停。
- **界面：** Run 行以「正在暂停／已暂停」代替「运行中」并注明 Run 尚未结束、命令进程未挂起、资源与授权保留、批准不会让它继续；详情页暂停／继续按钮（暂停每次点击铸造新幂等键，继续带 `pauseId`）、宿主答复与全部控制请求历史。连接状态沿用既有 Gateway 状态行，等待审批沿用审批卡。

## 迁移与协议

- 核心库新增 **1 条迁移**（`MIGRATIONS` 末尾，`-- 票 58：`）：`run_pause`（每 Run 至多一个未结束的暂停：唯一部分索引 `run_pause_open`；结束方式 `resumed`／`runEnded`／`hostRestarted`）、`run_control`（每次请求与结果 JSON）。`store::batches::tests::upgrading_the_previous_core_store…` 一并撤掉这两表与索引。
- 协议（`pnpm protocol:gen`，`protocol:check` 通过；`PROTOCOL_VERSION` 未改）：新增 `app::RunPause`、`RunControlKind`、`RunControlOutcome`、`RunControlView`、`RunControlAnswer`；`RunSummary` 加 `pause: Option<Box<RunPause>>`（Box 为通过 clippy `large_enum_variant`：`RunAcceptance::Accepted` 携带 `RunSummary`）、`RunDetail` 加 `controls`。Gateway 协议（`control`）未改。Tauri 命令 `pause_run(runId, idempotencyKey)`、`resume_run(runId, pauseId)`。
- 假上游新增场景 `pause-gated`（在途命令写文件后正常结束）、`model-held`（提出调用的响应流停住，`POST /__fake/release` 放行）；`FakeUpstream::release`。

## 证据（`checks/`、`manual-mutants/`、`native/`）

| 名称 | 内容 |
| --- | --- |
| `red-store`（RUNNER_ERROR：shell 未载入 cargo 环境，原样保留）→`red-store-2`→`green-store`→`green-store-2` | 核心库暂停：两态回读与只记一次的边界、每 Run 至多一个未结束暂停、Run 结束与启动时结束、控制请求按序回读、写失败不留半截（桩返回错误→实现）；`-2` 另含损坏控制记录、迁移撤表 |
| `red-host`→`green-host`→`green-host-2` | 真实 Pi→中继→宿主→监督器→Seatbelt 端到端 6 项（RED 为 `pause_run`／`resume_run` 桩）；`-2` 共 10 项＋宿主重启：在途命令＋文件写、在途模型调用、等审批时暂停与暂停中批准、最后一次等待之后派发之前、Gateway 消失后继续需重建、继续核对不通过、暂停中缺口、正在暂停时继续、主线程（运行时之外）请求暂停 |
| `red-restart`→`green-restart` | 宿主重启：遗留暂停不显示为已暂停，继续答复需要重建，不另建 Run（RED 在第一个断言：摘要仍为 Paused） |
| `red-off-runtime`→`green-off-runtime`（修复只做了一半时的 TEST_FAILED，保留）→`green-off-runtime-2` | 原生核对首次发现的崩溃：`pause_run` 在运行时之外调用 `tokio::spawn` panic；RED 复现同一 panic 文本，修复后 PASS |
| `red-ui`→`green-ui`→`green-ui-2` | `pauseView`：两态文案、Run 行、可用控制、答复、控制历史；`-2` 加幂等键与 `pauseId` 的请求参数 |
| `pre-commit-feature.txt`／`pre-commit-fix.txt` | 两个代码提交的 pre-commit `pnpm check` 均 PASS（暂存树＝提交内容）；最终代码 `57f8de58`：cargo desktop 438 通过／13 忽略，前端 38 项 |
| `crapper-rust.txt`→`crapper-rust-2.txt` | 首轮 `run_tool` 12、`resume_run` 12、`try_pause` 10 → 拆出 `finish_tool`／`resume_outcome`／`earlier_pause` 后本票函数最高 9.0（`run_tool`、`run_controls`）；`main.rs` 的 `on_run_event`／`setup`／`forward_status`（20／20／12）为既有、未改。第二轮之后只改了测试与一行任务派生（`runtime.spawn`），未重测 |
| `crapper-ts.txt`→`crapper-ts-2.txt` | 组件纳入（`RunsPanel.tsx`）：首轮 `ControlButtons` 12 → 改为纯函数 `controlButtons`／`controlRequest` 后本票函数最高 5（`pauseLine`、`outcomeText`），组件 ≤ 6 |
| `dryer-1.txt` | 1.00 三对：测试助手 `needs_rebuild`／`refused_with` 已合并为 `reason`；`mark_paused` 与既有 `mark_attempt_sent`（不同表、不同条件，只是形状相同）与 `main.rs` 既有两个命令保留 |
| `mutator-pause.txt` | `run_manager/pause.rs`＋`store/pauses.rs` 全部 36 个变异点 36/36 KILLED（在 `57f8de58` 的补充用例之后、运行时修复之前的源码上） |
| `mutator-run_manager.txt` | `run_manager.rs` 相对基线的改动行 3/3 KILLED |
| `mutator-ts-pauseView.txt` | 11/11 KILLED（对象字面量文案无变异点，由视图用例逐条断言） |
| `manual-mutants/` | 结构性变异（脚本 `scripts/manual-mutants.py`）：m1 派发点不看暂停、m2 暂停中照常交还结果、m3 去掉批准后等继续、m4 等审批不算停在边界、m5 继续不核对工具链、m6 Run 结束不结束暂停、m7 缺口后暂停仍扣住、m8 启动不结束遗留暂停、m9 忽略暂停的幂等键——最终报告全部 KILLED。m2／m3 首次比较 INVALID（`failureContains` 写成了另一断言的诊断），按实际失败断言另写 `-2.compare.json` 比较；m8 首次为编译错误（INVALID），修正变异后 `m8-…-2`；`baseline-host-2` 为 `spawn cargo EAGAIN`（本机进程数到上限，见下），改用 `baseline-host-3` |
| `native/` | 见下 |

## 原生观察（`native/`）

`desktop-check.sh build`（custom-protocol debug，代码 `57f8de58`，`durio-desktop` SHA-256 前 16 位 `69ea47b7003904b7`）、`seed` 预置 `scratchpad/t58/gui/proj/ws`、`launch` 以隔离 HOME 启动；`DURIO_MODEL_*` 指向本机假上游；经界面发现并登记本机 Homebrew node／npm（只读）；cmux-cua 驱动，GUI 锁已取得并释放。

| 文件 | 观察 |
| --- | --- |
| `app-1-crash-1debd1c2.log` | 首次构建（`1debd1c2`）点「暂停」后应用 SIGABRT：`pause.rs:94 there is no reactor running`。暂停与回执已提交，之后 panic；重启后该暂停记为 `hostRestarted`（`store-rows.txt` 第一行）。修复见 `57f8de58` |
| `58-n01-paused-while-approval-waits.png` | `outside-write` 等审批时点「暂停」：Run 行与详情「已暂停 · 已到达可继续边界。Run 尚未结束：命令进程没有被挂起…」，审批卡仍「等你确认」，控制历史「暂停 · 已生效」 |
| `58-n02-approved-still-paused.png` | 暂停中批准：审批「已批准 · 等待交出」，Run 仍「已暂停」；此时 `written.log`、`durio-ran.log` 都不存在 |
| `58-n03-resumed-completed.png` | 点「继续」：「已继续：核对通过，原 Run 继续推进」，Run「已完成 SYNTHETIC_OUTSIDE_SEEN」，审批「已批准 · 已生效」；`written.log`＝`wrote`、`durio-ran.log`＝`ran`（各一次） |
| `58-n04-pausing-while-command-runs.png` | `pause-gated` 命令运行中点「暂停」：「正在暂停 · 已不再开启新步骤；在途的模型调用或命令到达可继续边界后才算已暂停」 |
| `58-n05-paused-result-held.png` | 放行命令后：`durio-paused-write.txt`＝`written`，Run「已暂停」；假上游只收到该 Run 的 1 个请求（结果未交还） |
| `58-n06-resumed-result-handed-back.png` | 继续后假上游收到第 2 个请求，Run「已完成 SYNTHETIC_PAUSE_RESUMED」，控制历史「暂停 · 已生效／继续 · 已生效」 |
| `store-rows.txt`、`app-2-57f8de58.log` | 核心库 `run_pause`／`run_control`／`run` 行与宿主日志；合成凭证 0 命中。⌘Q 后 Gateway 与监督器 `OnTerminate` |

## 偏差、首次失败与限制

- **TDD 偏差：** ① 宿主端到端 RED 只证明 `pause_run`／`resume_run` 不存在（桩返回未实现），各扣住点的效力由手工变异 m1–m9 补证。② 以下用例写在实现之后、由变异或覆盖驱动：暂停中缺口（m7 证明效力）、正在暂停时继续（覆盖 watcher 的「暂停已结束」分支）、`begin_pause` 幂等键已占用、损坏的控制记录。③ `a_pause_landing_after_the_last_wait_but_before_dispatch…` 在 GREEN 后加了「批次已打开」的等待，使暂停确定落在批准后等待之后（m1 在加之前已 KILLED，但依赖时序）；④ RED 之后删去了 `model_in_flight`（Attempt 在途）这一判定及其存储用例：Pi 等工具结果时不发模型请求，该条件不可观察、变异无法杀死（先减后加），`red-store-2` 里的那一项不再出现在 GREEN 计划中。⑤ `RunSummary.pause` 为通过 clippy `large_enum_variant` 改为 `Option<Box<RunPause>>`，测试相应 `as_deref`。
- **首次失败：** 原生核对的第一次点击即崩溃（见上），自动用例都在运行时内调用、未覆盖；已补 RED／GREEN 用例。`a_gap_while_paused…` 首次运行按我猜的 `Aborted` 断言失败（Pi 实际以 `Failed{Model,"This operation was aborted"}` 结束），改为「不是 Completed」。
- **环境：** 运行期间本机曾达到用户进程上限（数千个 `sleep 30`，ppid 1，来源不是本 worktree），`baseline-host-2` 因 `spawn cargo EAGAIN` 无效，原样保留。
- **限制与未覆盖：** ① Pi 的模型调用无法中途暂停：在途调用照常收完，「正在暂停」持续到它提出工具调用（停在派发前）或 Run 自然结束（此时暂停随 Run 结束、记 `runEnded`）。② 暂停期间保持写入归属与已打开的 Change Batch（票 10 允许「可释放」，本票未释放）；暂停在排队等写入归属时生效的，取得归属后在派发点停住。③ 被 Pi 超时或中止取消的调用，其「未执行」结果在暂停期间同样扣住；停止 Run（票 59）须先结束暂停，否则 Pi 的中止要等继续。④ 宿主崩溃留下的 Run 重启后仍显示「运行中」为既有行为（票 72）；遗留暂停已结束为 `hostRestarted`。⑤ 「需要重建」只给出明确答复与原因，重建入口（以新 Run 继续）属票 72。⑥ 模型在途暂停、Gateway 消失后继续、继续核对不通过、暂停中缺口只有自动证据，未做原生观察。
- **给 59／61 的接口：** 暂停判定只在 `RunManager::pause_holds`（`run_manager/pause.rs`），与 `halted` 分开；59 的撤销判定加在 `halted`，停止 Run 时应先 `gate.pauses.remove`／结束暂停（`store.end_open_pause` 已在 `release` 里），被取消调用的回复才不被扣住。派发点 `dispatch` 的顺序是 `halted` → `pause_holds` → 测试接缝 → 入队，合并时保持。61 的新工具只要经 `gate.tools` 登记、走同一 `prepare_tool`（批准后 `until_resumed`）→ `run_tool`（派发点）→ `answer_tool`（`until_result_may_go`）即自动受暂停约束；新的等待点用 `Parked` 标记「停在边界上」。
