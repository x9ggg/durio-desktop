# 75：展示有来源的费用与结果率

ID: 75
Type: task
Status: ready-for-agent
State: closed
Resolution: completed（2026-11-10 前置 68 关闭后复核，本地关闭）
Assignee: none
Blocked by: 68, 71
Parent: 47
Stage: P1
GitHub: none
GitHub last known: not-created
Sync: pending（追加 2026-11-09 K1 后复判：71 已关闭，仍待 68；追加 76 最终重跑核对；未同步远端；追加 2026-11-09 合并候选 60014fae 复判；追加 2026-11-10 Closeout record：68 关闭后复核并本地关闭）
Updated: 2026-11-10（前置 68、71 均已关闭，验收逐项有证据，本地关闭）

父规格：[47：P1 创建并运行](47-p1-create-and-run.md)。沿用其已确认范围、领域契约、验证规则与授权边界；编号为本地编号。

**What to build:** 参考价格、换算和用量保留来源与未知；Task 结果率使用 Verification 及明确分母。

**Blocked by:** [68：判断完成、复用证据与有限修复](68-verification-and-bounded-repair.md)、[71：重开后查询历史与完整 Trace](71-history-and-trace.md)。

## Acceptance criteria

- [ ] 在实际请求／任务范围展示可追溯的用量与参考费用，保留原始值、单位、来源和价格规则版本；缺失用量或价格显示未知，不填零。
- [ ] 启用可选币种换算时保留原币种、汇率来源及适用时间／版本，费用明确为参考估算，不冒充实际扣款或账单。
- [ ] Task 结果率按 Verification 事实及明确时间／对象范围计算，显示分子、分母和缺口；HTTP 200、Run completed 或重复 Run 不直接充当任务成功。
- [ ] 迟到 usage 去重后正确更新相应范围，partial／final 与估算不被重复累加，历史价格修订不偷偷重写原依据。
- [ ] 验证缺失／零值、迟到用量、价格修订、可选换算与不同 Verification 结果的分母；不猜摊订阅月费。

## Scope and verification

只交付 P1 单路径统计表达，不建设账单／余额同步、模型比较或排名。

验证沿用[父规格的 Testing Decisions](47-p1-create-and-run.md#testing-decisions)与[18 行验收映射](47-p1-create-and-run.md#18-行验收映射)；本票通过只证明本切片，不自动宣告整个 P1 通过。领域依据：[票 15](15-model-services.md)、[票 11](11-trace-and-usage.md)、[票 12](12-verification.md)。以现行决议为准，原型与旧记录不覆盖父规格的收口顺序。

## 实施记录（2026-11-06）

Implementation commits:

- `0a5c33f4` feat(75)：请求与 Task 范围的 usage 汇总，以及按 Verification 计算的 Task 结果率。hook 通过（`checks/pre-commit-2.txt`），这是首轮代码提交上的 `pnpm check`；最终代码提交见下文「HITL 裁定实施」。首次提交时 hook 的环境里没有 cargo，失败记录保留在 `checks/pre-commit-1-failed-no-cargo-env.txt`。

交付目录：[deliveries/75-usage-cost-and-results](../deliveries/75-usage-cost-and-results/README.md)。

### 设计分歧（待裁定，未实现）

价格从哪里来、换算汇率从哪里来、改价后如何重估，验收原文都没有指定。代码里也没有任何价格或汇率入口。按协调者要求，这三项写入了 [design-question.md](../deliveries/75-usage-cost-and-results/design-question.md)，每项附推荐与选项：

- **Q1 参考价格**：推荐用户在模型服务面板手工维护追加式的价格规则（A）。不推荐内置价格表（B），因为那会冒充 OpenDesign 的单价。C 是 P1 不提供。
- **Q2 换算**：推荐用户手工录入汇率（A）。B 是 P1 不提供；C 外部汇率 API 不推荐。
- **Q3 改价重估**：推荐只按发送时有效的价格版本计价，另提示已修订（A）。

裁定前，参考费用一律显示「未知 · 没有适用的价格规则（不计为 0，不按订阅月费分摊）」。

### 验收项

1. **部分证明。** 用量部分已证明，参考费用部分在裁定前只显示未知。
   - 实现：Trace 中每个模型请求、以及选中 Run 所属的 Task，各有一张 usage 汇总卡片（`usageView.ts`、`UsageCard.tsx`）。逐字段只累加最终报告；某字段不是每个 Attempt 都报告时显示「已知小计 N · 另有 k 次 Attempt 未知」，一次都没有报告时显示「未知」。真实的 0 照常显示为 0。原始值、来源与各 Attempt 的明细沿用票 44／71 的 Attempt 卡片。
   - 测试：`usageView.test.ts` 的 8 个「票 75」用例。RED 见 `checks/red-usage-ui`、`checks/red-task-read-ui`，green 见 `checks/green-usage-ui`、`checks/green-task-read-ui`。
   - 原生观察：`native/ax-1…`、`ax-2…`，截图 `native/2-task-scope-subtotal-and-unknown-cost.png`。
   - 价格规则版本无法展示，因为还没有价格来源（Q1）。
2. **未实施。** 可选币种换算等 Q2 裁定。
3. **已证明。** Task 结果率取自 Verification 事实。
   - 宿主：`Verification::task_results` 把当前 Workspace 的每个 Task 计一次。有 Run 在受理或执行中的计为「未完成」；没有计划的计为「缺 Verification」；其余按此刻重算的 VerifyReport 归为通过、失败或待验证。带缺口结束的 Task 另行标注，但不改变归类。
   - 界面：显示分子与分母（通过 / 通过 + 失败）、对象和时间范围、未计入分母的各类数量。分母为 0 时显示「无可用结果」。
   - Rust 测试：`verification::tests::every_task_of_the_workspace_is_counted_once_by_its_verification_never_by_its_runs` 覆盖两个 Run 的 Task 只计一次、其他 Workspace 的 Task 不计入、证据过期后通过变为待验证。`a_task_outcome_follows_its_report_and_an_active_run_holds_it_open` 覆盖各归类。RED 见 `checks/red-results-rust`，green 见 `checks/green-results-rust`。
   - TS 测试：`verificationView.test.ts` 的 2 个「票 75」用例。RED 见 `checks/red-results-ui`，green 见 `checks/green-results-ui`。
   - 原生观察：`native/3-result-rate-two-tasks-pending.png` 和 `ax-5…`。界面显示 2 个 Task 都待验证、分母为 0。
4. **部分证明。** 迟到 usage 与重复累加部分已证明，价格修订部分待 Q1、Q3。
   - 按票 71 的裁定，迟到报告不参与汇总，范围汇总只显示「k 次 Attempt 有迟到报告（未采用…）」。
   - 部分快照与迟到报告都不会叠加到最终值上。用例「late reports and partial snapshots are not added…」覆盖这一点；原生观察见 `native/ax-4…`：终值 5／3／8 不变，迟到报告单列。
   - 估算类 usage 目前不存在，没有可叠加的对象。
5. **部分证明。** 已覆盖：缺失与零值、迟到用量、不同 Verification 结果对分母的影响、不分摊订阅月费。未覆盖：价格修订与可选换算，等 Q1–Q3 裁定。

### 实施时自行确定的口径（可推翻，已写入 design-question.md 末节）

- 请求范围包含同一 ModelRequest 下的全部 Attempt，重试也计入（票 70）。Task 范围包含该 Task 全部 Run 的全部请求，每个 Attempt 只计一次。
- 结果率的对象范围是当前 Workspace 的全部 Task；时间范围是这些 Task 的受理时间，从最早到最晚，截至判断时刻。暂不提供时间筛选。

### 检查与质量

- 每个行为变化都先取得 RED，再写实现。`readTaskUsage` 是因为 crapper 指出 `TaskUsageCard` 的 CRAP 为 20，才从组件中移出；移出时同样先取 RED（`red-task-read-ui`）。
- crapper：
  - TS：新函数都低于 10（`checks/crapper-ts-2.txt`），其中 `summarize` 7、`resultRate` 6、`coverage` 5、`TaskUsageCard` 2、`ResultRateSection` 6。`usageRows` 为 10，属于既有函数；本票只给它所在模块加了导出，没有修改它。
  - Rust：`task_results` 9、`workspace_tasks` 8、`task_outcome` 6（`checks/crapper-rust-1.txt`）。`main.rs` 中的 `on_run_event` 20、`forward_status` 12 是既有函数，本票未改。
- dryer：改动的 TS 文件之间没有重复（`checks/dryer-ts-1.txt`）。
- mutator TS（`checks/mutator-ts-1.txt`）：42 个 KILLED，1 个存活。存活的是 `usageView.ts:87` `?? -> ||`，属于等价变异：`modelRequests` 总是数组，`||` 与 `??` 结果相同。
- mutator Rust（`checks/mutator-rust-1/`）：口径为共享本 worktree 的 `target`、`--timeout-factor 60 --max-workers 1`、只变异改动行。报告全部 KILLED。手工抽样复核如下：
  - `verification.rs:681 delete !`：KILLED（`manual-compare-1b.json`）。第一次比较因计划里的环境说明不同，判为 INVALID，原样保留为 `manual-compare-1.json`。
  - `verification.rs:702 true -> false`：mutator 报 KILLED，实际是编译失败（match 不完整），比较判为 INVALID（`manual-compare-2.json`）。`task_outcome` 的 702–706 各变异都属此类，这些分支由单元测试逐一覆盖。
  - 另施加两个语义变异：Passed 映射为 Failed，KILLED（`manual-compare-3b.json`；首次比较的诊断串不对，判为 INVALID，保留为 `manual-compare-3.json`）；SQL 不把 `accepted` 计为进行中，KILLED（`manual-compare-4.json`）。
- 原生观察（`native/`）：
  - 环境：隔离 HOME（会话 scratchpad 的 `t75/native`），按简报取得并已释放 GUI 锁。开发接缝 `DURIO_MODEL_*` 指向本机假上游，使用合成凭证。工具链经产品「发现工具链」登记在隔离数据区。宿主是 `desktop-check.sh` 构建的 debug 版。宿主日志已核对，不含合成凭证值。
  - 第三轮在同一 Task 内发送 `durio-fake:late-usage`，落到的却是 no-usage 场景。原因在假上游：它按整个请求体匹配场景，而请求体里含有前一轮的 `durio-fake:no-usage`。这不是产品缺陷。之后改为在新 Task 中发送 late-usage。
  - 结果率没有在原生界面上做出「通过」：把 `script:test` 改为排除需要操作原生下拉框，自动化没能选中选项。那次提交的调整没有改变必需性，在隔离数据区留下了一个 v2 计划版本。「通过」与「失败」的归类由 Rust 测试证明。
- 收尾：没有遗留的孤儿进程（按 cwd 检查本 worktree 与 scratchpad）；已删除 `target/llvm-cov-target` 与 `target/mutation-workers`。

### 接口与冲突面

- 没有新迁移。
- 协议新增 `TaskOutcome`、`TaskResult`、`TaskResults`；它们不是控制帧，`PROTOCOL_VERSION` 仍为 11。新增 Tauri 命令 `task_results`。
- 可能与并行票冲突的文件：`RunsPanel.tsx`（`TraceDetail` 新增 `revision` 参数和两张卡片，约 8 行）、`runView.ts`（只加了两个 `export`）、`main.rs`（新增命令）、`crates/protocol/src/{lib,verification}.rs`、`packages/protocol/src/index.ts`、`store/verification.rs`、`verification.rs`。
- 没有改 `store.rs` 和 `run_manager.rs`。

### 未覆盖与继续条件

- 验收 1 的价格部分、验收 2、验收 4 的价格修订部分、验收 5 的价格与换算部分：等 design-question.md 中 Q1–Q3 的 HITL 裁定后，按 TDD 实施。
- 没有用到需要授权的操作：真实模型、钥匙串、签名、TCC 都未涉及。

### HITL 裁定实施（2026-11-06）

用户裁定 Q1–Q3 全部采用 A（经协调者转达，原文追加在 [design-question.md](../deliveries/75-usage-cost-and-results/design-question.md) 末尾）。超出验收原文的入口按裁定记入。所有行为变化都先取得 RED，再写实现。

Implementation commits（续）：

- `0c7be74b` feat(75)：价格规则与汇率的录入、按发送时刻计价、换算并列与改价提示。hook 通过（`checks/pre-commit-3.txt`），这是最终代码提交上的 `pnpm check`。

实现：

- **价格规则与汇率**：模型服务面板新增「参考价格与换算」（`PriceBookPanel.tsx`、`priceBookView.ts`）。
  - 宿主 `prices.rs` 在系统边界校验：服务、model ID、协议不能为空；币种为三位大写字母；单价与汇率为十进制数，汇率大于 0，原币种与目标币种不能相同。
  - 只追加：版本在作用范围内递增（价格按服务 + model ID + 协议，汇率按币种对），旧版本不改写。
  - 已有版本时，新版本的生效时刻不能早于保存时刻。这保证已按旧版本计价的 Attempt 不被改写；第一个版本可以从过去生效。
  - 新迁移 1 条（`price_rule`、`exchange_rate` 两张表），追加在末尾，首行注释 `-- 票 75：…`。
  - 新增 Tauri 命令 `price_book`、`save_price_rule`、`save_exchange_rate`。
- **计价**（`costView.ts`）：
  - 每个 Attempt 只用最终 usage 报告的输入、缓存输入、输出与发送时刻，按当时生效的规则版本计价：(输入 − 缓存) × 输入单价 + 缓存 × 缓存单价 + 输出 × 输出单价，除以 10⁶。推理 token 按 Responses 口径计在输出内。
  - 显示规则版本、生效时刻和来源「用户配置」。有更新版本时提示「此后价格已修订为 vN，未重估」。
  - 缺少字段、没有发送时刻或没有生效规则时显示未知，不计为 0，不按订阅月费分摊。迟到报告与部分快照不计价。
- **换算**：对汇率中出现过的每个其他币种，按发送时刻适用的版本换算，与原额并列并标为参考估算；没有适用汇率时为未知。
- **范围汇总**：请求与 Task 范围按币种列出已知小计和无法计价的 Attempt 数；不同币种分列不相加；按币种对汇总换算。Task 范围按各 Run 自己的 Binding 匹配规则。

验收项（更新上文）：

- AC1 **已证明**：请求与 Task 范围的参考费用，带规则版本、单位（每百万 token）、来源；缺价为未知。
  - 测试：`costView.test.ts` 5 个用例，RED `checks/red-cost-ui`，green `green-cost-ui`、`green-cost-ui-2`；`usageView.test.ts` 4 个用例，RED `red-usage-cost-ui`，green `green-usage-cost-ui`。
  - 原生观察：`native/hitl-2…`、`hitl-3…`、`hitl-ax-1…`。
- AC2 **已证明**：换算与原额并列、标参考估算；缺少适用汇率时为未知。
  - 测试：用例「conversion sits beside…」与 scope 汇总用例。
  - 原生观察：`hitl-2`、`hitl-3`。
- AC4 **已证明**：改价后旧 Attempt 仍按旧版本计价并提示修订；后续版本不能回溯生效，宿主拒绝。
  - Rust 测试：`prices::tests::a_later_price_version_cannot_take_effect_before_it_is_saved` 等 4 个，RED `red-price-book-rust`，green `green-price-book-rust`。
  - 原生观察：`hitl-3`；回溯保存汇率被拒，见 `hitl-ax-5…`。
- AC5 **已证明**：缺价、规则只按发送时刻生效（含恰好等于生效时刻、列表顺序、同一时刻取大版本）、改价、Task 汇总、部分有价部分未知、换算缺汇率、不摊月费、迟到报告不计价，都有用例。

原生观察（`native/hitl-*`）：

- 环境：隔离 HOME（scratchpad `t75/native2`），按简报取得并已释放 GUI 锁；开发接缝 `DURIO_MODEL_*` 指向本机假上游，合成凭证；工具链经产品「发现工具链」登记在隔离数据区。宿主日志已核对，不含合成凭证值。
- 运行的宿主：同一时间 Rust 变异在本 worktree 的 `target` 里重建测试二进制，所以我把 `desktop-check.sh build` 产出的二进制连同 `durio-supervisor` 复制到 scratchpad 再启动。第一次只复制了宿主，隔离自检失败（找不到监督器），日志见 `hitl-app-1-no-supervisor.log`；补上后正常。
- 经界面录入：价格 v1（2026-01-01 起生效，输入 2 / 缓存 0.5 / 输出 8 USD）和汇率 USD→CNY 7.1。
  - 第 1 轮：USD 0.000034，换算 CNY 0.0002414。
  - 再录入价格 v2（输入 4，从保存时刻生效）后，第 1 轮的 Attempt 仍按 v1 计价，并提示「此后价格已修订为 v2，未重估」（`hitl-3`）。
  - 第 2 轮按 v2 计价：USD 0.000044（`hitl-2`）。
  - Task 汇总为 USD 0.000078、CNY 0.0005538（`hitl-1`）。
  - 价格表与表单见 `hitl-0`。
- 结果率「通过」这次做出来了。cmux 的 `set_value` 对 WKWebView 的 `<select>` 仍然报错（没有 AX 子元素），但用 `press_key down` 聚焦并展开原生菜单后，菜单项出现在 AX 树里，按下「排除」即选中。
  - 随后填理由并调整，计划到 v3；再确认需求条目。
  - VerifyReport 变为「全部必需条件通过」，结果率显示「1 / 1（100%）」（`hitl-4`、`hitl-ax-4…`）。
- 顺带观察（不属本票，未处理）：需求条目卡片在确认后仍写着「未验证 · 需要需求审阅或用户验收」，而 VerifyReport 已据确认判为通过。这一处卡片文案属于票 67／68 的条目视图。

检查与质量（HITL 改动）：

- crapper TS（`checks/crapper-ts-5.txt`）：新函数都低于 10。
  - 首测 `PriceBookPanel` CRAP 56，`attemptCost` CC 13（`crapper-ts-3.txt`）。之后做了三处拆分：保存逻辑移入可测的 `savePrice`（先取 RED `red-price-save-ui`），计价拆出 `billable` 与 `convert`，答复处理拆出 `applySaved`。
  - 拆分后 `PriceBookPanel` 为 2，`applySaved` 6，`readTaskUsage` 由 9 降到更低。
  - `usageRows` 为 10，不是本票引起：本票对它只把 `COUNTS`／`Count` 改为导出。它的最后一次修改是 `682feb94`（票 71 原生观察的修正：未记录调用的 usage 显示为未知），复杂度由那次增加。
- crapper Rust（`checks/crapper-rust-4.txt`）：
  - `price_book` 原为 CC 25：`?` 太多（`crapper-rust-3.txt`），改为用 rusqlite 的元组转换读行（`rule_row`／`rate_row`）。
  - `save_rule`／`save_rate` 8，`rule_problem`／`rate_problem` 6。
  - `main.rs` 的 `on_run_event`（CRAP 20）与 `forward_status`（12）不是本票改的，只记录出处：最近一次修改分别是 `92cfd743`（票 48）与 `19266db1`（票 43）。
  - `host.rs` 的 `Host::start`（CC 6，覆盖 19%，CRAP 24.8）在本票中只多了一行无分支的 `Prices::new` 构造，复杂度没有变；它的覆盖不足属于既有状况，未处理。同文件的 `change_model_service`、`register`（各 12）本票未改。
- 第一次 Rust 覆盖率运行时，5 个旧库升级用例失败（`crapper-rust-2-invalid-upgrade-fixtures-failed.txt`）。原因：这些夹具逐条撤销后来的迁移来造旧库，本票新增的两张表没有被撤销。已在 5 个夹具里补上 `DROP TABLE exchange_rate; DROP TABLE price_rule;`。
- dryer：没有重复（`checks/dryer-ts-4.txt`）。首测发现 `priceRuleRequest` 与 `rateRequest` 重复，已合并为 `timed`。
- mutator TS：
  - 首轮 `mutator-ts-2.txt` 存活 8 个：生效时刻边界、排序与平局各缺用例；`?? null` 与 `rate && amount` 为等价写法；`usageView` 中两处 `??` 为等价变异。
  - 补了边界、顺序、平局用例，并改为判别联合与三元，消除等价写法。复跑 `mutator-ts-3.txt` 56 个全部 KILLED。
- mutator Rust（`checks/mutator-rust-2/`）：口径为共享本 worktree 的 `target`、`--timeout-factor 60 --max-workers 1`，整文件变异，负载约 100。
  - 结果 23 个 KILLED，2 个存活。存活的是 `prices.rs:37`／`69` 的 `0 -> 1`：交给核心库前的占位版本号，核心库会重算，属于等价变异。
  - 手工抽样两个 KILLED 复核，比较结果均为 KILLED：`54 < -> <=`（`hitl-manual-compare-1.json`）、`133 && -> ||`（`hitl-manual-compare-2.json`）。

接口与冲突面（HITL）：

- 新迁移 1 条（价格规则与汇率两张表）。
- 协议新增 `PriceRule`、`ExchangeRate`、`PriceBook`、`NewPriceRule`、`NewExchangeRate`、`PriceBookAnswer`，都在 `crates/protocol/src/app.rs`。它们是 Tauri 视图类型，不是控制帧，`PROTOCOL_VERSION` 保持 11。
- 新增 Tauri 命令 `price_book`、`save_price_rule`、`save_exchange_rate`。
- 可能与并行票冲突的文件：`store.rs`（迁移末尾）、`host.rs`（`prices` 字段，3 行）、`main.rs`（三个命令）、`RunsPanel.tsx`（`usePriceBook`、`AttemptCard` 的费用行）、`ModelServicePanel.tsx`（1 行），以及 `store/{batches,pauses,turns,verification}/tests.rs` 的旧库夹具（各 1 行）。

## Closeout record（2026-11-06，本地关闭）

集成分支从 `056f99be` 快进到 `1d17fb81b577c2037f75a1b58d2f0882b292b362`。代码提交为 `0a5c33f4` 和 `0c7be74b`。原有 32 条迁移保留，价格和汇率为第 33 条，控制协议 v11。

| 验收项        | 协调者复核的证据                                                                                                                       |
| ------------- | -------------------------------------------------------------------------------------------------------------------------------------- |
| 1 用量与费用  | `green-usage-ui`、`green-cost-ui-2`、`green-usage-cost-ui`。原生 `hitl-1` 显示两个 Run 按各自发送时有效的价格计价，合计 USD 0.000078。 |
| 2 可选换算    | `hitl-2` 和 `hitl-3` 将原额、汇率版本与 CNY 参考估算并列；相应测试覆盖缺汇率。                                                         |
| 3 Task 结果率 | `green-results-rust`、`green-results-ui` 和 `hitl-4`。确认必需条目后显示 1 / 1，另有待验证和缺口用例。                                 |
| 4 迟到与改价  | 71 的迟到报告单列，`green-usage-ui` 验证无重复累计；`hitl-3` 保留 v1 依据并显示 v2 修订提示；`hitl-ax-5` 记录回溯生效的修订被拒。      |
| 5 边界        | `green-price-book-rust`、`green-cost-ui-2` 及上述分母用例覆盖真实零、缺失、价格修订、换算与多 Run。                                    |

原始结果见[交付目录](../deliveries/75-usage-cost-and-results/)。Merger 核对了 28 份 receipt 的产物哈希。`checks/pre-commit-3.txt` 的 `pnpm check` 通过，暂存树与最终代码提交一致；后续提交仅含交付材料。保留旧库夹具首次失败和首次原生启动缺监督器的记录。原生观察使用隔离数据、debug 构建和本机假上游。最终评审仍需核对同名服务的价格范围、需求条目显示及上文列出的既有指标。票 76 的另一前置仍为 74。

## Comments

- 2026-11-03：用户确认 29 张纵向切片后，本票作为 47 的子票在本地发布；标题、范围与直接依赖沿用已确认方案。未认领、未实施、未提交、未推送或写 GitHub，父票 47 保持不变。
- 2026-11-06：票 68／70／71 交接（协调者登记）：71——Attempt 的可信终值只取首个终止事件，迟到报告单列（`attempt.late_usage`）且不参与汇总；usage 未知与 0 分开显示（未记录 Attempt 的 usage 为「未知」）。70——逻辑 ModelRequest 关联各次 Attempt，重试计入同一请求。68／67——Verification 计划、VerifyReport 与修复事实在核心库（`store/verification*`），Task 结果率的分子分母须取自这些事实。票 15：订阅制不按请求摊月费。
- 2026-11-06：前置已关闭，认领实施；本票分支 `codex/p1-75-usage-cost-and-results`。未推送、未写 GitHub。
- 2026-11-06：implementer 交付 `0a5c33f4`。用量汇总与结果率已实现；价格来源、换算与重估待 HITL 裁定（交付目录 design-question.md）。State 保持 open。
- 2026-11-06：HITL 裁定 Q1–Q3 全部采用 A（经协调者转达），已在同一分支实施价格规则、汇率、按发送时刻计价与改价提示；State 保持 open。

- 2026-11-06：独立定向预审固定在 `5f48b50f`，Standards 未确认硬性违反；Spec 证实按显示名匹配价格会将已删除服务的规则套给同名新身份，同一身份改名又失配。违反票 15 的稳定身份约定。审计与合成复现原件见 `deliveries/75-usage-cost-and-results/service-identity-fix/`，原 Closeout 保留。fresh implementer 从该基线在 `codex/p1-fix-75-service-prices` 独立修复录入、存储、历史绑定与估算。旧 Run 仅从持久配置 revision 取得可证明的 ID；缺乏身份的旧名称规则保留原值、明确未绑定且不猜配。修复与独立整合核对后再关闭，未新增真实服务授权。

## 稳定服务身份纠错（2026-11-06，重开）

独立预审发现同名不同服务串价、同一服务改名失配，违反票 15 的稳定身份和 Q1 的服务作用范围。此前关闭仅为当时证据，不能覆盖该缺陷。本轮在 `codex/p1-fix-75-service-prices`、基线 `5f48b50fc7c59b00c722a27407930c65f76bc388` 修复；保持 `State: open`，由协调者与独立 merger 核对后另行决定关闭。未推送、未改 GitHub 或主线。

交付与日志：[service-identity-fix](../deliveries/75-usage-cost-and-results/service-identity-fix/README.md)。审计、固定候选 blobs 和原始复现按字节归档，并保存 SHA256；原件未覆写。新实现仍沿用 Q1 手工价格、Q2 手工汇率、Q3 发送时有效版本且不静默重估，不重复实施 68／71 另修项。

旧价格没有用户选择服务的稳定身份记录，保留原名称、金额、版本和时间为未绑定，不参与估算。用户可在已保存服务下保存新规则；不按同名、地址、保存时间猜配。旧 Run 只从已持久的设置修订精确回填 `service_id`；开发接缝、缺修订或缺来源的记录继续明确未知。

TDD 偏差：Run 的新增列及旧 revision 回填先于专门迁移 RED 实施。后续迁移用例只作正确性／变异回归，不追认为先行 RED。前端匹配、保存边界、真实 Binding 接口均有实施前的有效 RED；中止的首个历史检查保留 `RUNNER_ERROR`，不计 RED。

本轮已证明：稳定服务身份配置/持久版本、Run 历史绑定和请求/Task 计价贯通；同 ID 改名不丢价格，不同 ID 同名不串价；旧规则保留为未绑定，旧 Run 仅按精确修订恢复身份。证据：`service-identity-fix/checks/green-history-2`（3/3）、`manual-baseline-prices`（8/8）、`coverage-host-tests`（20/20）、`frontend-coverage-2.txt`（326/326）。原有零值/未知/partial/迟到、换算和结果率语义未改变。

质量：TS 改动函数 CRAP ≤7（含 TSX），Rust ≤9；Dryer 阈值 0.8 无重复；TS mutator 12 个选定点均 KILLED，另有 2 个 TS 字段手工复核；Rust 8 个身份/SQL手工变异全部在 300s 预算内真实测试失败并经比较器判 KILLED。原始回执、失败、源码恢复哈希及无孤儿核对全部保留。迁移只追加 1 条（本树第 35 条），原 34 条原字节未改；共享 app 视图改 `ProviderBinding`、`PriceRule`、`NewPriceRule`，Host/Gateway 控制版本保持 11。

首次正常完整 hook 的原件为 `service-identity-fix/checks/pre-commit-1.txt`：Rust 764 passed/6 failed/18 ignored，失败只在由当前库伪降级的历史夹具遗漏新列。仅测试用共享回退恢复旧价格形态并去掉新 Run 列，6 个相关用例在 `green-upgrade-fixtures` 全过；真实 v34 迁移夹具与产品迁移原文不变。

按协调者授权，最终检查前本树 FF 到 `8c9e81a00f19a1c167088d0aaafa78875e9c81a0`，继承就绪/PID 夹具修复，不重复计为本票实施。FF 前完整备份源文件/记录与索引，票文本三方合回双方 comments 和 open 状态，其余本票文件/索引字节保留；见交付的 `pre-int-backup.json`、`post-int-ff.json`。最终完整 hook 待串行窗口，未在失败后无变更自动重跑。

第二次完整 hook 的 Desktop 775/0/18 通过，继承平台测试出现环境会话 `EPERM`；原 `pre-commit-2.txt` 保留，由 64 独立修复并整合。按协调者授权，本树再次安全 FF 到固定 `53d57777a195e6f1924ca6bcd086ab0056dea18e`，本次零重叠，639 个受保护文件和索引 blob 原字节不变（`post-int64-ff.json`）。继承修复不算本票实现，正常完整 hook 使用原测试范围与 4/0/2 新窗口；票仍保持 open。

第三次正常完整 hook 全 PASS，代码提交 `468f1a29a1667c57f0f1e4e71e8070a0f50805d9`：Rust 904 passed/0 failed/22 ignored（Desktop 775/0/18），Desktop/Gateway/脚本 Node 用例 326/48/106 均过，协议/格式/文档/类型/Clippy 全过。提交 tree `686882163f161c0ee3837f35572495e9ed1ec368` 精确等于检查前固定索引；38 个源文件与提交 blob 核对一致，原始输出和输入绑定见 `service-identity-fix/checks/pre-commit-3.txt`、`fullhook-result-3.json`、`fullhook-input-3-bound.json`。普通 git commit 使用项目正常 hook，没有 evidence runner 包裹；原失败记录与 TDD 偏差保留。只本地交付，未触碰默认数据、GUI、真实模型或真实 Keychain；等待独立 merger 核对后再决定关闭。

## 独立整合核对（2026-11-06）

来源 `27bc7720` 通过 fresh merger 正常合并为 `c5b68c019ebaa610bba5b72c79e694c4474c054c`，归档候选 `ee0bae943acddba00296ebd59addc5641ba9f085`。正常完整 hook 通过 Rust 904 项、忽略 22 项，以及 Desktop 326、Gateway 48、脚本 106 项 Node 测试。协调者回读 39 个源文件、原始 hook 与输入清单 SHA256，以及提交 tree 绑定均一致。组合 runView 35 项、类型与生成协议检查通过，原有效覆盖率和变异结果复用，完整证据见[独立整合记录](../deliveries/75-usage-cost-and-results/service-identity-fix/checks/merge-20261106-01/README.md)。

M35 保存稳定服务身份，原 34 条迁移保留。旧价格规则保持未绑定，旧 Run 仅按已存设置修订回填身份。此次未补原生界面观察。原失败、TDD 偏差及首轮原生限制保留。前置 71 已关闭，68 仍开放，因此本票继续 open，清除已完成修复者的认领。59 的旧进程门禁失败继续独立调查。

## Closeout record（2026-11-06，前置完成后再次本地关闭）

稳定服务身份修复已独立整合c5b68c01并按本票验收核对，68现于ee47848f需求审阅修复后再次关闭，71此前已关闭。各项价格／来源／未知值、换算、迟到用量与结果率证据适用，本票再次本地closed／completed，清除认领。

复用[75独立整合](../deliveries/75-usage-cost-and-results/service-identity-fix/checks/merge-20261106-01/README.md)及[68后当前完整门禁](../deliveries/p1-coordinator/merge-quality-20261106/serial-20261106/05-68-after-59/REPORT.md)，当前Rust907项、前端328／Gateway48／脚本106通过。M35稳定服务身份保持，原34条迁移保持，控制协议11。旧名称价格保留为未绑定，旧Run只按已持久设置修订回填身份。新稳定身份UI使用自动检查补证，原生观察沿用原明确范围；首次失败、TDD偏差和所有旧证据保留。75关闭属于技术交付，Tier A／固定样本及47／76用户接受继续等待。

## 独立评审后续（2026-11-07，候选 7dfd0a07）

本票保持或重新设为 open；原验收、关闭记录及检查证据按历史保留。当前待修：Standards 8：发送后同毫秒修订不得重估。来源为[双轴原始评审与修复索引](../deliveries/p1-coordinator/review-7dfd-20261107/README.md)。本轮评审只读、未执行新测试；后续须真实复现、修复、相关检查和受影响复审后再判断关闭，不以既有 full PASS 覆盖这些失效条件。

## 修订顺序修复整合（2026-11-08）

固定产品 `1baa4951d3635974d9b87b359541f97ab0001755`，来源档案 `ede720a1dd7018bdd2fda7341778980f6d398600`。价格和汇率各在追加事务中提交统一价格簿修订号，Attempt 在最终发送登记时捕获该修订号。计价先检查生效时刻，再用修订顺序判断该版本是否可用。首版可按生效时刻补缺；旧记录的适用修订无法确认时，界面显示未知。M1–39 与整合前字节一致，M40 追加，控制协议仍为 v11。

定向 Node 业务 RED 命中两个场景，早期 GREEN 9/9。最终普通产品 hook 绑定 `1baa4951`，Rust 1,073 通过、26 ignored，Desktop／Gateway／脚本 418／48／135 通过。同次 LLVM／V8 覆盖下 16 个新增或修改的产品函数实测 CRAP 1–9，Dryer 阈值 0.8 无候选。首轮类型错误与次轮夹具目录缺失均留原件。75 保持 open，待受影响独立复审。[交付原件](../deliveries/75-usage-cost-and-results/pricing-order-fix/RESULT.md) · [独立整合报告](../integrations/75-pricing-order-2026-11-08/README.md)

## 最终记账（2026-11-09，保持 open）

- 自身验收 1–5 有适用证据：[计价顺序修复](../deliveries/75-usage-cost-and-results/pricing-order-fix/RESULT.md)与[整合](../integrations/75-pricing-order-2026-11-08/README.md)；review-final-20261108 明确核对「75 M40 同毫秒计价顺序」无发现。`1baa4951` 之后 relay、model_service 又改过，hook 身份过时，由当前 hook 覆盖。
- 缺口：前置 **68、71 仍 open**。
- 继续条件：68、71 关闭后复核并关闭。

## K1 后复判（2026-11-09，保持 open）

- 候选 INT `64397ee0`。前置 [71](71-history-and-trace.md) 已于本日在 69、70 关闭后本地关闭。
- 仍卡在前置 **[68](68-verification-and-bounded-repair.md) open**：68 待 63，63 待 62，62 需在 76 的 Tier A 真实运行中由真实 Pi 产生两种来源标签后核验。
- 自身验收 1–5 的证据判断不变（见上节最终记账）。继续条件：68 关闭后复核并关闭。

## 76 最终重跑复判（2026-11-09，保持 open）

- 最终签名 A 上的 76 完整重跑（[76 最终重跑](../deliveries/76-final-2026-11-09/README.md)）S12：界面内可打开请求原文（已脱敏）和响应流，逐次 usage 可见，参考费用显示「未知」（不计为 0），结果率分母为 0，可在核心库回读。计数本轮 ModelRequest 28／Attempt 30。
- 仍卡在前置 **68 open**（68 待 63，63 待 62）。自身验收判断不变；继续条件：68 关闭后复核并关闭。[整合记录](../integrations/76-final-2026-11-09/README.md)。未推送、未写 GitHub。

## 合并候选 60014fae 复判（2026-11-09，保持 open）

- 前置 71 已关闭；前置 **68 仍 open**：63 已于本日关闭，68 现只等新 A 上 S6 原生复验。
- 60014fae 新增的产品改动（等宽字体、R5 断网说明、S6 命令比较）不涉及计价、usage 去重或结果率分母。合并后 INT `60014fae`（tree `ebe0ebf2`）上经 heavy.lock、本树独立 `./target`、`CARGO_INCREMENTAL=0` 跑完整 `pnpm check`，exit 0：Rust 1128／0／26 ignored（Desktop 996／22），desktop 425、gateway 48、scripts 142。自身验收判断不变。
- 继续条件：68 关闭后复核并关闭。[合并与签名记录](../deliveries/final-60014fae-2026-11-09/README.md)。未推送、未写 GitHub。

## Closeout record（2026-11-10，前置 68 关闭后复核并本地关闭）

继续条件「68 关闭后复核并关闭」已满足：[68](68-verification-and-bounded-repair.md) 于本日在候选 60014fae 签名 A 上 S6 原生通过后本地关闭，[71](71-history-and-trace.md) 此前已关闭。60014fae 相对上次复判没有新的产品字节（原生复核分支只改 `.scratch/`），完整 `pnpm check` 沿用 60014fae 回执：Rust 1128／0／26 ignored，desktop 425、gateway 48、scripts 142。

| 验收项                                                                                           | 证据                                                                                                                                                                                                                                     |
| ------------------------------------------------------------------------------------------------ | ---------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| 1 请求／任务范围的用量与参考费用保留原始值、单位、来源、价格规则版本；缺失显示未知不填零         | 沿用：[计价顺序修复](../deliveries/75-usage-cost-and-results/pricing-order-fix/RESULT.md)与[整合](../integrations/75-pricing-order-2026-11-08/README.md)用例；76-final S12 原生：逐次 usage 可见，参考费用「未知」不计 0，可在核心库回读 |
| 2 可选币种换算保留原币种、汇率来源与适用时间／版本，标明参考估算                                 | 沿用：同上计价与换算用例、[稳定服务身份修复](../deliveries/75-usage-cost-and-results/service-identity-fix/checks/merge-20261106-01/README.md)                                                                                            |
| 3 结果率按 Verification 事实与明确范围计算，显示分子、分母和缺口；HTTP 200／completed 不充当成功 | 沿用：结果率用例；76-final S12 原生结果率分母 0。本次原生旁证：S6 两个 Run 均 completed、请求全部 200，但 VerifyReport 仍「未完成」                                                                                                      |
| 4 迟到 usage 去重，partial／final 与估算不重复累加，价格修订不改写原依据                         | 沿用：计价顺序修复（M40 同毫秒修订）与迟到 usage 用例；review-final-20261108 核对「75 M40 同毫秒计价顺序」无发现                                                                                                                         |
| 5 验证缺失／零值、迟到用量、价格修订、换算与分母；不摊订阅月费                                   | 沿用上列用例                                                                                                                                                                                                                             |

- 判定：五项验收都有适用证据，前置 68、71 已关闭，**本地关闭**。
- 本次关闭是 50–75 授权内的技术交付，不代表 P1 整体通过；47、76 不变。未推送、未合主线、未写 GitHub。
