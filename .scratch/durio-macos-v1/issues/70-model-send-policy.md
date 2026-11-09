# 70：配置变更、重试与发送边界生效

ID: 70
Type: task
Status: ready-for-agent
State: closed
Resolution: completed（2026-11-09 前置 69 关闭后，INT `64397ee0` 逐项核对后本地关闭）
Assignee: none
Blocked by: 59, 69
Parent: 47
Stage: P1
GitHub: none
GitHub last known: not-created
Sync: pending（追加 2026-11-09 前置解除后的关闭记录，保留原关闭、重开、修复、复审与最终记账历史；未同步远端；追加 2026-11-10 候选 048ea270 两轴复审处置）
Updated: 2026-11-10（追加候选 048ea270 两轴复审处置；保持 closed）
Implementation commits: efdb93f2, 5c36f3ce, 45f9604c, 94aba9ea；记录见本票最后一个 docs 提交；凭证用途修复 c1d5e72d

父规格：[47：P1 创建并运行](47-p1-create-and-run.md)。沿用其已确认范围、领域契约、验证规则与授权边界；编号为本地编号。

**What to build:** 落实参数来源、轮换、停用及撤权；逻辑请求关联各次尝试，未知效果不重发，次数和 deadline 不重置。

**Blocked by:** [59：撤销授权与停止进程树](59-revoke-and-stop-tree.md)、[69：持久配置模型服务与 Keychain 凭证](69-model-settings-keychain.md)。

## Acceptance criteria

- [ ] 普通地址、模型与参数规则修订供后续 Run 使用，在途 Binding 保持原选择；实际发送参数、转换／限制和规则版本可追溯，不用 P0 固定 SDK 描述冒充已验证能力。
- [ ] 凭证轮换在下一实际发送使用有效版本；停用阻止旧 Run 后续发送及重试，撤权同时收束相关执行，删除配置保留历史和待处理依赖。
- [ ] 配置状态、授权及 SDK 缓存都在最终发送边界重验，与停止／撤销一致；失败不换秘密、账号、模型或服务。
- [ ] 逻辑 ModelRequest 与每次 Attempt 明确关联；如启用单路径重试，只限明确未执行或有适用幂等保障，SDK 内部重试纳入共享次数与 deadline。
- [ ] 部分流、未知效果、鉴权或参数错误不自动完整重发；终态缺失记失败，已知结果、首个失败、采集缺口和 usage 缺失保持原意。
- [ ] 通过假上游验证配置冻结、下一次发送轮换、停用旧 Run、取消／发送交错及重试边界；不依赖反复真实模型调用制造故障。

## Scope and verification

固定单模型／单路径，不建设 fallback、路由或模型排名。

验证沿用[父规格的 Testing Decisions](47-p1-create-and-run.md#testing-decisions)与[18 行验收映射](47-p1-create-and-run.md#18-行验收映射)；本票通过只证明本切片，不自动宣告整个 P1 通过。领域依据：[票 15](15-model-services.md)、[票 11](11-trace-and-usage.md)、[票 8](08-security-boundaries.md)、[票 10](10-execution-lifecycle.md)。以现行决议为准，原型与旧记录不覆盖父规格的收口顺序。

## Delivery record（2026-11-05，本地提交、未推送；待协调者整合核对）

实施者：Claude Code implementer 子 agent，worktree `/Users/nineofour/.codex/worktrees/durio-p1-t70/Durio-desktop`，分支 `codex/p1-70-model-send-policy`，基线 `bb7876aa`。只用了合成凭证、凭证库替身、临时数据区、真实 Gateway／Pi SDK 和假上游。**没有读写真实钥匙串，没有调用真实模型，没有运行 `#[ignore]` 探测，也没有设置 `DURIO_KEYCHAIN_PROBE`。** 交付材料：[deliveries/70-model-send-policy](../deliveries/70-model-send-policy/README.md)，设计分歧：[design-question.md](../deliveries/70-model-send-policy/design-question.md)。

### 提交

- `efdb93f2` feat(model)：受理时选用并冻结上游；发送边界重读凭证、核对服务状态；停用／启用／撤权／删除；只在连接从未建立时重试；参数与来源记入 Binding；界面。hook `pnpm check` PASS（`checks/pre-commit-1`）。
- `5c36f3ce` refactor(model)：把改动函数降到 CRAP < 10，并放宽一处撤权用例的终态断言。其前一次 hook 失败，输出原样保留在 `checks/pre-commit-2`；修正后 PASS（`checks/pre-commit-3`）。
- `45f9604c` test(model)：补用例杀死修正口径下的 3 个真存活。hook PASS（`checks/pre-commit-4`）。
- `94aba9ea` test(model)：把 3 个只靠超时记为 KILLED 的变异改为由断言杀死；`product-item.sh` 增 `DURIO_ACCEPTANCE_ACCOUNT` 白名单及其合成测试。hook PASS（`checks/pre-commit-5`），这是最终代码提交上的 `pnpm check`。

### 验收项

1. **普通地址、模型与参数修订供后续 Run，在途 Binding 保持原选择；参数、限制与规则版本可追溯：已证明。**
   - 端到端用例 `run_manager::tests::model_policy::a_revision_saved_while_a_run_is_in_flight_is_used_by_later_runs_and_not_by_that_run`：在途 Run 的两次调用都发往修订 1 的 `/v1` 与 `fake-model`，新 Run 发往修订 2 的 `/alt/v1` 与 `fake-model-2`。两者的 Binding 各自记下 `modelSource` 与 `parameters`。
   - 参数来源为 `adapterDefault`，标明未经该模型验证；规则版本为无，因为 P1 没有参数调整规则。Gateway 改为使用宿主交来的限制，不再自行写死（`relayModel`；`checks/red|green-gateway-limits`）。
   - 持久化与升级见 `store::model_settings::tests::*`（`red|green-store-services`）。界面行见 `bindingFacts`（`red|green-ui-service`）。
2. **轮换在下一实际发送生效；停用阻止旧 Run 的后续发送与重试；撤权同时收束；删除保留历史：已证明。**
   - 中继：`relay::tests::a_rotated_credential_is_used_by_the_next_send_of_the_same_run` 与 `a_service_disabled_revoked_or_deleted_after_the_run_opened_refuses_its_next_send`。
   - 端到端：`the_next_send_of_a_running_run_uses_the_rotated_credential`、`disabling_the_service_refuses_the_next_send_of_a_running_run_and_any_new_run`、`revoking_the_service_stops_its_running_runs`、`deleting_the_service_keeps_its_history_and_leaves_nothing_for_new_runs`。
   - 重试之间停用或停止：`a_stop_a_disable_or_a_lost_credential_between_attempts_ends_the_retries`。
   - 证据：`red|green-send-boundary-unit`、`red|green-send-boundary-e2e`、`red|green-retry`。
   - 删除不删除钥匙串条目，见 Q2。
3. **配置状态、授权与凭证在最终发送边界重验，与停止／撤销一致；失败不换秘密：已证明。**
   - 首次发送与重试共用 `Shared::decide`：端点表锁内核对端点，同一把核心库锁内核对服务状态，再登记 Attempt。凭证在判定前按冻结引用重读，读不到不登记、不发送，也不改用其他引用名（`a_credential_that_cannot_be_read_at_send_time_is_not_replaced_and_nothing_is_sent`）。
   - SDK 缓存：Pi 只持有中继 token，端到端用例核对 Gateway 帧里没有新旧凭证；reqwest 客户端自身的重试关闭。
4. **逻辑 ModelRequest 与 Attempt 关联；重试只限明确未执行，SDK 内部重试纳入次数与 deadline：已证明，SDK 部分以关闭实现。**
   - 中继重试是同一 ModelRequest 的新 Attempt，至多再试 2 次，与 20 分钟总时限共用（`a_connection_that_never_opened_is_retried_as_another_attempt_of_the_same_request`、`retries_share_one_limit_and_one_deadline`、`the_wait_before_a_retry_keeps_to_the_jitter_the_count_and_the_deadline`）。
   - Pi 的重试原本就关闭，reqwest 的 NACK 重试已以 `retry::never()` 关闭，所以不存在未计入的内部重试。端到端 `pi_sends_each_call_once_and_only_the_relay_retries_a_connection_that_never_opened` 证明一次 Pi 调用只有一个 ModelRequest：连不上时有 3 个 Attempt，HTTP 错误时只有 1 个。
   - reqwest 关闭重试本身没有独立用例：HTTP/1 假上游无法产生协议 NACK。
5. **部分流、未知效果、鉴权与参数错误不自动重发；终态缺失、首个失败、缺口与 usage 缺失保持原意：已证明。**
   - `a_failure_after_the_connection_opened_is_never_resent`：HTTP 500、400、401、断流、半帧都只有 1 个 Attempt。这是不变量用例，旧代码下同样通过。
   - 重试时每个 Attempt 各自保留记录，第一次的真实失败不被覆盖（同一 ModelRequest 下的编号 1、2、3）。分类函数未改动。
6. **以假上游验证配置冻结、下一次发送轮换、停用旧 Run、取消／发送交错与重试边界：已证明。** 见上列用例。取消／发送交错沿用票 59 的 `stop_at_the_relay`，本票在重试路径上补了停止与停用交错。

### 新增迁移、协议与可能冲突的文件

- 迁移 1 条（`MIGRATIONS` 末尾，首行 `-- 票 70：…`），新增：
  - 表 `model_service`、`model_service_change`；
  - 列 `model_settings.service_id`（不带 REFERENCES，以便升级用例回退）、`run.model_source`、`run.model_parameters`（JSON）。
  - 已有修订归入同一个启用中的服务。四个回退式升级用例（batches／pauses／turns／verification tests）的回退语句前加了本迁移的撤销。merger 合入票 66 迁移时，这些回退串需要同样处理。
- 协议：`PROTOCOL_VERSION` 8 → 9（票 66 也会升到 9，由 merger 协调为 10）。
  - 新增：`ModelServiceState`、`ModelServiceChange`、`ModelServiceChanged`、`ModelParameters`、`ParameterSource`、`ModelLimits`。
  - 修改：`SavedModelSettings` 增 `serviceId`、`state`；`ProviderBinding` 增 `modelSource`、`parameters`；`RunModel` 增 `limits`；`HostFrame::StartRun.model` 改为 `Box<RunModel>`（clippy large_enum_variant，序列化不变）。
  - 新 Tauri 命令 `change_model_service`。
- 其他宿主接口：`RunDeps.model` 改为 `Arc<ModelSources>`，并增 `retry`；`RelayDeps` 去掉固定上游，改为 `sources`、`secrets`、`retry`；`Relay::open_run(run_id, Upstream)`；中继总是启动，accept 循环只持弱引用；`ModelConfig::new(store, Arc<ModelSources>)`。
- 可能冲突：`run_manager.rs`、`relay.rs`、`store.rs`（迁移），以及上述四个升级用例、`main.rs`、`host.rs`、`test_support.rs`（假上游接受两把合成凭证）、各测试里的 `ProviderBinding` 字面量（新增两个字段）、`packages/protocol/src/index.ts`。

### 设计分歧的裁定与偏差

- 用户裁定（2026-11-05，经协调者 HITL）：Q1–Q3 确认 A，现有实现不改；Q4 记为残留风险，不开票，是否另开票留到 P1 验收之后再定。原文追加在 `design-question.md` 末尾。
- **偏差**：派发要求先完成不依赖裁定的部分，再交 HITL。实际上 Q1–Q3 在裁定前就已按推荐实现。裁定结论一致，无需返工。

### TDD 记录与偏差

- RED／GREEN 见 deliveries README 表格。
- 偏差 1：`a_selected_revision_freezes_its_address_and_credential_reference_for_the_run`、`a_service_change_through_the_host_returns_the_settings_it_left`、`the_wait_before_a_retry_keeps_to_the_jitter_the_count_and_the_deadline` 在实现之后补写，没有 RED。
- 偏差 2：`a_stop_a_disable_or_a_lost_credential_between_attempts_ends_the_retries` 的 RED 无效：旧代码没有重试，失败在测试夹具。
- 被替换的旧行为用例：`model_settings::tests::the_view_shows_the_selection_this_launch_made_next_to_a_later_revision`（保存不改变本次启动）。它与本票要求相反，已改为 `a_saved_revision_is_what_new_runs_select_without_restarting`。`relay::tests::an_unreachable_upstream_…` 的 Attempt 数由 1 改为 3。

### 质量

- **crapper**：Rust 用 cargo llvm-cov 跑全部测试。拆分前 7 个改动函数 ≥ 10（`checks/crapper-rust-1.txt`），拆分后全部 < 10（`crapper-rust-2.txt`，最高 `relay::Shared::handle` 9.1）。未改动的既有函数 `on_run_event`、`into_event`、`forward_status` 仍 ≥ 10，不在本票范围。TS 按全部前端测试的 c8 覆盖、组件纳入：`Current` 从 20 降到 6，其余改动函数 ≤ 9（`crapper-ts-desktop-2.txt`）。Gateway 的 `limitsValid` 为 5（`crapper-ts-gateway-1.txt`）。`startFakeModel` 在基线就是 CC 10，本票没有提高它（`crapper-ts-fixture-1.txt`）。
- **dryer ≥ 0.8**（`dryer-1.txt`）：命中两处。一处是 `main.rs` 两个既有命令的重复，属基线代码。另一处是 `revision_row` 与 `workspace_row`（0.81）：两者读取不同表的列，结构相似而不是重复逻辑，保留。
- **mutator**（`checks/mutator-rust-1/`）
  - 口径：修正口径，`--timeout-factor 60 --max-workers 1 --mutate-all --no-coverage`，只变异相对 `bb7876aa` 改动的行。共享的 `CARGO_TARGET_DIR` 用本 worktree 已有的 `target`：磁盘约 10 GiB，不另建 `mutator-target`，也不写入其他 worktree。
  - 结果：共 32 个，27 KILLED、5 SURVIVED。
  - 3 个真存活已补用例杀死（提交 `45f9604c`）：`relay.rs:106` 的 `- → +` 与 `1 → 0`（后续重试的退避索引），以及 `store/runs.rs:764` 的 `get(0) → get(1)`（重试返回的调用序号）。
  - 2 个按等价或不可观察处理：`relay.rs:110` 的 `<= → <`（退避带 ±25% 随机，恰好等于总时限的边界无法构造）；`store/runs.rs:778`（损坏 JSON 时转换错误里的列号，没有覆盖，也不改变结果）。
  - KILLED 中有 2 个是变异体编译失败，判为无效：`redact.rs:83`、`:91` 的 `self.0 → self.1`。
  - 另有 3 个因超时记为 KILLED：`relay.rs:108` 的 `/ → *` 和 `:416` 的 `1 → 0` 让退避或重试拉满 20 分钟，是真实的行为变化；`:502` 的 `delete !` 让每次发送都被拒，既有用例 `a_tool_call_proposed_by_a_response_that_could_not_be_saved_is_not_registered` 等待缺口事件时没有时限，因此挂起。
- **修正口径补齐**（2026-11-05，协调者核对后，`checks/mutator-70-timeouts/`）：
  - 3 个只因超时记为 KILLED 的变异是 `relay.rs:108 / → *`、`:416 1 → 0`、`:502 delete !`。用票 69 的 `manual.py` 逐个手工施加，测试集与 mutator 相同，各运行 10 分钟上限。
  - pass-1：三者都 TIMEOUT，compare 为 INVALID，「已杀死」被**证伪**。原因是用例在中继卡住时没有时限：Provider 请求、事件等待都会一直等，次数用例的 20 分钟时限也把「次数不增长」掩盖成长时间重试。
  - 补测（提交 `94aba9ea`）：relay 测试的 Provider 请求加 60 s 客户端时限，事件等待改为 30 s 时限，次数用例的总时限改为 3 s。
  - pass-2：三者都在 70 s 内由断言失败杀死，compare KILLED。
  - 编译失败的 `redact.rs:83`、`:91` 判为无效，不计入 KILLED。
  - **最终**：有效变异 30 个，28 KILLED（mutator 直接 22 个，手工复核 6 个：3 个原存活加 3 个原超时），2 个按等价存活（`relay.rs:110 <= → <`、`store/runs.rs:778`）。
- **手工复核**（`checks/manual-mutants/`，`check:evidence compare`）：在同一基线上施加 6 个变异，全部 KILLED。其中 3 个是补用例后的真存活，另 3 个是从工具报 KILLED 中的抽样：`store/model_settings.rs:73`、`run_manager.rs:757`、`redact.rs:84`。
- **界面 mutator**（`checks/mutator-ts-1/`）：`modelServiceView.ts` 11／11 KILLED。`runView.ts` 有 2 个 `?? → ||` 存活，按等价处理：凭证来源描述不会是空串，设置修订号从 1 起。

### 未覆盖项、人工／待授权缺口

- **原生界面验收：已准备，待授权。** 方案见 `deliveries/70-model-send-policy/native-acceptance/README.md`，固定对象见同目录 `pinned-identities.txt`。该方案仿照票 69 的 B，使用合成条目 `durio-acceptance-70` 和假上游 47069，至多发送 3 条消息、产生 1 个上游请求。本轮没有执行，也没有运行任何 `security` 命令。下面一条是原记录：
- **原生界面未验证（原记录）。** 设置面板读到已保存的设置时会读取命名凭证，也就是真实登录钥匙串；没有设置时面板只显示「未配置」，看不到服务状态和操作按钮。所以在授权内无法有意义地在 Tauri 窗口里核对新按钮。
  - 继续条件：获得读取登录钥匙串的授权，或协调者决定接受视图测试与组件 CRAP 证据。
  - 计划：复用票 50 的 `desktop-check.sh seed/build/launch`，在隔离 HOME 中保存设置（会写钥匙串，须授权），依次点停用、启用、撤销授权、删除，截图核对状态行与说明。
- 票 15 的其余时限（首字节、流空闲、单 Attempt、全局并发）未实现，见 Q4。
- 开发接缝（`DURIO_MODEL_*`）没有服务身份，不能停用或撤权。它只是明确的开发入口。
- 撤权不断开已发出的那次调用（Q1）；删除配置不删钥匙串条目（Q2）。

### 原生验收执行（2026-11-05，用户授权；协调者执行）

证据：`native-acceptance/runs/N-20261105T142710Z/`（`stopped.txt`、`resumed.txt`、截图与请求摘要）。执行 HEAD `66f249d4`，构建提交 `221f95ec`，固定值逐项一致。

- 第一次执行在第 7 步停止：重开后 Run 面板显示「不可派发 Run：项目工具链未登记」，方案没有包含工具链登记。当时已发送 0 条消息，假上游收到 0 个请求，现场保留。
- 用户另行授权在原现场补登记工具链：经产品「发现工具链」选 Homebrew Node 26.8.2 与 npm，登记后两项显示「与登记一致」，Run 面板变为「可派发」。没有安装任何东西，也没有修改宿主环境。
- 7b 正对照：Run `01a1ac30-d08f-7698-bd93-597b5c7ac2f3` 完成，输出 `SYNTHETIC_MODEL_REPLY`；Trace 显示设置修订 1、凭证来源与参数行；唯一请求 `authOk: true`。
- 停用：状态行与按钮符合方案；提交被拒，原因为「模型服务已停用…」；没有新增 Run，上游请求数仍为 1。
- 启用：Run 面板恢复「可派发」，没有发送。
- 撤权：状态行含「本地撤权不代表服务商已撤销凭证」；提交被拒，原因为「模型服务的使用授权已撤销…」；没有新增 Run，上游请求数仍为 1。
- 删除：状态为「已删除」，新 Run 选用变为「未配置」，提示「钥匙串中的凭证没有删除」；正对照 Run 的历史 Trace 仍可读。
- 计数：界面提交共 3 次，上游模型请求共 1 个。
- 收尾：退出、归档完成；脱敏检查无命中；删除前复核条目属性与本轮一致，删除后确认明确不存在（`cleanup-confirmed`）；本轮 BASE 已清理。全程没有出现钥匙串对话框。
- 观察（交最终评审，不影响结论）：
  - 停用和撤权后，Run 面板顶部的 readiness 仍显示「可派发」，没有刷新；拒绝发生在提交时，提示原因正确。方案把这种情况列为可接受。
  - cmux-cua 前台键入时多次吞掉首字符，属驱动层现象，每次都在提交前更正。
  - 方案第 7 步遗漏工具链登记前提。

## Closeout record（2026-11-05，本地关闭）

- **整合**：
  - 实施提交：`efdb93f2`、`5c36f3ce`、`45f9604c`、`ad9ad560`。
  - 协调者核对后补做的工作：`94aba9ea`（3 个只靠超时记为 KILLED 的变异，改为由断言杀死）、`221f95ec`（记录裁定与原生验收方案）、`66f249d4`（固定清单）、`a91853a9`（原生验收记录）。
  - 经合并 `702f75f5` 进入集成分支，快进至 `319a5eed`。迁移为第 31 条，`PROTOCOL_VERSION` 为 10（与票 66 的 v9 取并集）。合并后 pre-commit `pnpm check` PASS（`checks/merge-1/`）。
- **用户裁定**：
  - Q1–Q3 确认 A：撤权与停止一致，不断开已发出的调用；删除配置不删钥匙串条目；只在连接从未建立时重试。
  - Q4 首字节、流空闲、单 Attempt 时限与全局并发等时限，记为残留风险，不开票。
  - 偏差：Q1–Q3 在裁定前已按推荐实现；结论一致，无需返工。
- **协调者核对**：
  - 验收 ①–⑥ 都有自动用例（`checks/red|green-*`）。
  - 原生验收在构建提交 `221f95ec`（执行 HEAD `66f249d4`）上通过：停用、撤权后提交被拒；正对照 1 个上游请求，`authOk: true`；删除后历史 Trace 仍可读。证据见 `native-acceptance/runs/N-20261105T142710Z/`。
  - 合并票 66 后的集成构建，由合并后的 `pnpm check` 覆盖。
  - Rust 变异按修正口径复核：有效变异 30 个，28 个 KILLED，2 个等价；3 个只靠超时记为 KILLED 的已改为由断言杀死。
  - CRAP：改动函数都低于 10。
- **保留，交最终评审**：
  - 停用、撤权后 Run 面板顶部 readiness 不刷新，仍显示「可派发」，拒绝发生在提交时。
  - 原生验收方案第 7 步遗漏了工具链登记前提。
  - 开发接缝不能停用。
  - 3 个用例是实现后补写的，1 个 RED 无效，另有 1 次 hook FAIL，都已原样保留。
  - 原生观察使用 debug 构建，不代表 Tier A。
- **交接**：
  - 给[票 71](71-history-and-trace.md)：ModelRequest 与 Attempt 的关联、Binding 记录的选用来源与参数。
  - 真实凭证与签名身份属票 74／76。
- 本次关闭不改父票 47，不代表 P1 阶段或 18 行验收通过；未推送、未写 GitHub。

## Comments

- 2026-11-03：用户确认 29 张纵向切片后，本票作为 47 的子票在本地发布；标题、范围与直接依赖沿用已确认方案。未认领、未实施、未提交、未推送或写 GitHub，父票 47 保持不变。
- 2026-11-04：票 59 交接（协调者登记）：Provider 停用／撤权判定可加在中继 `begin` 的端点锁内，与停止、撤销同一最终发送边界；`halted` 依次看 Provider 取消 → `not_running` → 已撤销来源。
- 2026-11-05：票 69 交接（协调者登记）：接口见票 69 Delivery record「给票 70 的接口」。设置是追加式修订，`revision` 可作 Binding 冻结的配置版本；凭证当前在启动时由 `model_service::select` 读取一次，需移到发送边界按 Binding 记录的引用名重读（`ModelSources.credentials: Arc<dyn CredentialStore>`）；`ProviderBinding.credential_source` 目前是文本。钥匙串接缝已有 `add_else_update`、`open_login_keychain` 注入点；真实钥匙串不在本票授权内，只用合成凭证库与假上游。
- 2026-11-05：前置 59、69 已关闭，认领实施；本票分支 `codex/p1-70-model-send-policy`。未推送、未写 GitHub。
- 2026-11-05：实施完成（提交 efdb93f2、5c36f3ce、45f9604c），记录见 Delivery record；设计分歧 Q1–Q4 在交付目录 `design-question.md`。State 保持 open。未推送、未写 GitHub。
- 2026-11-05：协调者核对后续做（同一分支）：记录用户裁定（Q1–Q3 选 A，Q4 记为残留风险），补齐 3 个超时变异的修正口径复核并补测（`94aba9ea`），准备原生验收方案（只准备、未执行，待授权）。State 保持 open。未推送、未写 GitHub。
- 2026-11-05：协调者在用户授权下完成原生验收（第一次在第 7 步因工具链未登记停止，续跑后通过并清理），证据见 Delivery record「原生验收执行」。State 保持 open，待合并与整合核对。未推送、未写 GitHub。
- 2026-11-05：merger 把集成分支 `codex/p1-remaining`（`65f557c6`）并入本票分支：本票迁移移到票 66 之后，最终为 `MIGRATIONS` 第 31 条（升级后 `user_version` 31）；四个回退式升级用例同时撤掉票 66 与本票的表和列。`PROTOCOL_VERSION` 与票 66 取并集定为 10。检查记录见交付目录 `checks/merge-1/`。未推送、未写 GitHub。
- 2026-11-05：协调者整合核对通过，本地 closed／completed，清除认领；见 Closeout record。

## 独立评审后续（2026-11-07，候选 7dfd0a07）

本票保持或重新设为 open；原验收、关闭记录及检查证据按历史保留。当前待修：Spec 7–8；Standards 4：凭证轮换与最终发送顺序、HTTP redirect 重发/采集。来源为[双轴原始评审与修复索引](../deliveries/p1-coordinator/review-7dfd-20261107/README.md)。本轮评审只读、未执行新测试；后续须真实复现、修复、相关检查和受影响复审后再判断关闭，不以既有 full PASS 覆盖这些失效条件。

2026-11-07 本地修复产品 `5b54693f412e68bc4643c8a935c1feb1d80db52b`。首发和重试在最终登记采用可读取的当前凭证，已派发结果按原材料收尾。中继停止跟随 307／308，并保留首响应事实。Q4 时限沿用原裁定。 State 保持 open，等串行整合及受影响独立复审。见[交付与原始证据](../deliveries/70-model-send-policy/review-7dfd-20261107/RESULT.md)。

## 评审修复本地整合（2026-11-07）

产品 `5b54693f` 与来源 `0613960b` 已进入 `codex/p1-remaining`。本票保持 open，待受影响独立复审。[整合记录与复用检查](../integrations/70-review-send-2026-11-07/README.md)

## 凭证用途与设置提交修复本地整合（2026-11-08）

旧 Run 保留受理时冻结的地址、凭证引用和服务身份。首发与重试在 Attempt 登记前核对认证用途。跨用途仅写凭证且设置事务失败后，重开仍拒绝旧地址，显式保存匹配用途可恢复。等价 URL、同用途轮换和已经登记的 Attempt 延续原语义。

`c1d5e72dc4866004564d4f6d440acc72ffa1acfd` 已本地整合。五项业务 RED 使用合成本机 HTTPS、隔离 SQLite 和内存 CredentialStore。普通 hook 在同轮覆盖率采集中还覆盖真实 Pi 的冻结与续发行为。本轮真实 Keychain／设置面板验收未执行。原有验收和关闭记录保留，本票仍 open，等待受影响独立 Spec／Standards 复审。[整合记录](../integrations/69-70-credential-purpose-2026-11-08/README.md) · [原始交付结果](../deliveries/69-70-credential-purpose-2026-11-08/original/RESULT.md)

## 认证用途与请求目标同一解析修复整合（2026-11-09，保持 open）

产品 `9c1996fa` 经合并提交 `e5a62ee07988b5f350ca7386ab70a3e34f8070cd` 与含 74 修复的 INT 合并，并快进整合，没有冲突。现在认证用途与中继实际请求目标都来自对 base URL 的同一次解析；用途相同，请求就必定发往同一目标。反斜杠、点段、`%2e` 等解析器视为等价的写法照常轮换，同源不同路由仍然拒发。合并结果的普通 hook 与独立 `pnpm check` 证据均 PASS：Rust 1092／0／26 ignored，前端／Gateway／夹具 419／48／136。实测 CRAP：`endpoint` 2.0，`credential_purpose`／`request_target` 1.0，`forward` 6.0。

协调者决定：一、修复前用非常规地址写入的 v1 记录不升为 v2，用户可推翻，推翻时的备选做法是升标记，让 v1 全部失效并要求重新保存；二、地址带 query／fragment 时的目标问题是既有行为，超出本票。仍待受影响的独立 Spec／Standards 复审。[整合记录](../integrations/70-url-target-2026-11-09/README.md) · [交付记录](../deliveries/repair70-url-target-2026-11-09/README.md)

2026-11-09：a9928e98 最终复审缺陷修复整合。产品 `8b15659e` 与交付记录 `8b14d6d6` 从 INT `a9928e98` 快进进入 INT。非 `.scratch/` 字节与执行位与 `8b15659e` 一致，来源普通 hook PASS 按字节绑定复用：Rust 1117／0／26 ignored，前端／Gateway／夹具 421／48／136。本票相关项：S1 base_url 类型化为 `model_service::Endpoint`。协调者裁定接受行为差异：无法解析的已存地址或环境地址在选用时就判定不可用，不再等到发送时被拒。本票保持 open。[整合记录](../integrations/review-fix-a9928e98-2026-11-09/README.md) · [交付](../deliveries/review-fix-a9928e98-2026-11-09/README.md)

## 最终记账（2026-11-09，保持 open）

- 自身验收 1–6 有适用证据：[发送策略交付](../deliveries/70-model-send-policy/)、[凭证用途](../deliveries/69-70-credential-purpose-2026-11-08/original/RESULT.md)、[请求目标修复](../deliveries/repair70-url-target-2026-11-09/README.md)（GREEN 身份被 `8b15659e` 改过同文件，过时）及 S1 类型化前后对照，均以当前 hook 为依据；复审由 review-final-20261108、review-a9928e98、review-8b14d6d6 覆盖。
- 缺口：前置 **69 仍 open**（真实 Keychain 待 K1 授权）；59 已于本日关闭。
- 需用户单独可见的裁定：v1 记录不升 v2，用户可推翻（[协调者决定 1](../integrations/70-url-target-2026-11-09/README.md)）；query／fragment 判为超出本票。
- 继续条件：69 关闭后复核并关闭。

## Closeout record（2026-11-09，前置 69 关闭后本地关闭）

候选为 INT `64397ee09cc260c6927bfdd6dbfdf58389a28cba`，产品字节与 `d530c3b2` 一致；「当前 hook」同 [69 本日关闭记录](69-model-settings-keychain.md#closeout-record2026-11-09k1-后本地关闭)。前置 59 已于本日关闭，69 在 K1 完成后关闭，本票卡点解除。

| 验收项                                                                              | 适用证据                                                                                                                                                                                          |
| ----------------------------------------------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| 1 修订供后续 Run，在途 Binding 保持原选择；参数、限制、规则版本可追溯               | Delivery record「验收项」1；[凭证用途](../deliveries/69-70-credential-purpose-2026-11-08/original/RESULT.md)（旧 Run 冻结地址、引用与服务身份）；当前 hook                                        |
| 2 轮换在下一发送生效；停用阻止旧 Run 后续发送与重试；撤权收束；删除保留历史         | 验收项 2；`5b54693f` 轮换与最终发送顺序（[交付](../deliveries/70-model-send-policy/review-7dfd-20261107/RESULT.md)）；2026-11-05 原生验收 `native-acceptance/runs/N-20261105T142710Z/`；当前 hook |
| 3 最终发送边界重验，与停止／撤销一致；失败不换秘密、账号、模型或服务                | 验收项 3；`c1d5e72d` 认证用途核对；[请求目标同一解析](../deliveries/repair70-url-target-2026-11-09/README.md) `9c1996fa`；S1 `model_service::Endpoint` 类型化（`8b15659e`）；当前 hook            |
| 4 ModelRequest 与 Attempt 关联；重试只限明确未执行，SDK 内部重试计入次数与 deadline | 验收项 4；当前 hook                                                                                                                                                                               |
| 5 部分流、未知效果、鉴权或参数错误不自动重发；缺口与 usage 缺失保持原意             | 验收项 5；`5b54693f` 中继不跟随 307／308、保留首响应事实；当前 hook                                                                                                                               |
| 6 假上游验证冻结、轮换、停用、取消／发送交错与重试边界                              | 验收项 6 所列用例；当前 hook。真实 Keychain 下的轮换前提由 69 的 K1 补齐                                                                                                                          |

- 复审：review-final-20261108、review-a9928e98、review-8b14d6d6 覆盖本票，无未决发现。
- **待用户确认（不影响本次关闭）**：修复前用非常规地址写入的 v1 记录不升为 v2，用户可推翻；推翻时的备选是升标记让 v1 全部失效并要求重新保存（[协调者决定 1](../integrations/70-url-target-2026-11-09/README.md)）。地址带 query／fragment 的目标问题判为既有行为、超出本票。
- 保留：Q4 时限残留风险、readiness 不刷新、开发接缝不能停用等原关闭记录中的保留项不变。
- 解除：[票 71](71-history-and-trace.md) 的前置 70 已满足。

本次关闭是 50–75 授权内的技术交付，不代表 Tier A 或 P1 整体通过；原关闭、重开与失败记录均保留。未推送、未合主线、未写 GitHub。

## 候选 048ea270 两轴复审处置（2026-11-10，保持 closed）

- Spec 复审 #2：`check_base_url` 不拒绝查询串与片段，`Endpoint::target` 会拼出 `/v1?k=1/responses`；用途与目标同源，本票第 205 行「用途相同，请求就必定发往同一目标」仍成立，缺口是保存时的边界校验，记为已接受偏差并开票 [82](82-base-url-reject-query-fragment.md)。大小写、默认端口、IDN、尾斜杠与同源不同路径拒发经复审确认。[处置记录](../deliveries/p1-coordinator/review-048ea270-20261110/README.md)
