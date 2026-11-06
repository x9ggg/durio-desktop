# 75：价格作用范围使用稳定服务身份

分支 `codex/p1-fix-75-service-prices`，初始基线 `5f48b50fc7c59b00c722a27407930c65f76bc388`。按协调者授权，先后 FF 吸收 `8c9e81a00f19a1c167088d0aaafa78875e9c81a0` 和固定 `53d57777a195e6f1924ca6bcd086ab0056dea18e` 的既有修复，继承内容不算本票实施。正常完整 hook 已通过，代码提交 `468f1a29a1667c57f0f1e4e71e8070a0f50805d9`。本票保持 open，交独立 merger 整合核对；只本地实现、检查与提交。

## 变更与旧数据

- 价格配置入口选择当前已保存的模型服务。请求携带现有 `service_id`，名称由宿主从设置取得，仅作展示；删除重建后旧表单请求拒绝。服务 ID 变化时界面重置价格表单。
- 价格版本、唯一约束、历史 Run Binding、请求与 Task 费用匹配共用该身份；同 ID 改名延续版本，新 ID 同名重建从自己的 v1 开始。保存和版本分配在同一存储锁／事务中完成。
- 仅追加 1 条迁移（本树第 35 条，首行标票 75）。旧名称价格全部保留原值、版本、时间，`service_id = NULL`，显示未绑定且不参与估算。配置入口可明确为已保存服务保存新规则，不把旧规则静默归并。
- 旧 Run 只按其持久 `model_source.settings.revision → model_settings.service_id` 精确回填。没有来源、修订为空/不存在和开发环境接缝保持未知，不用当前名称、地址或时间猜身份。
- Q1/Q2/Q3 不变：手工追加价格、手工汇率、按发送时有效版本计价，旧价格不被改价重估；真实零、缺失、partial、迟到报告沿原口径。

## 验证与证据

- `review75-preflight.md`、`review75-pinned/`、`review75-repro/` 为独立审计原字节归档；`archive-manifest.json` 记录全部 SHA256，保留原候选复现结果。
- 有效 RED：`checks/red-identity-ui`（同 ID 改名失配）、`checks/red-price-boundary`（同名重建后旧表单仍可写价格）、`checks/red-identity-history-2`（真实受理/发送/历史 Binding 缺 ID）。
- 首次历史 RED 在共享检查窗口协调时停止，`checks/red-identity-history` 的 `RUNNER_ERROR` 原件保留，不当作 RED。迁移首次 fixture 因旧 `turn` 列数改变失败，已修正为显式列名；未声称该失败证明产品缺陷。
- TDD 偏差：Run 新列和旧修订回填先于迁移专用 RED 实施；迁移回归及变异是后续正确性证据，不追认先行测试。接口 RED 与迁移先后分别记录。
- 已运行 8 项价格/迁移回归，涵盖改名、重建、过期表单、并发保存、原规则保留、未知身份和数据库唯一约束。前端完整 326 项通过，c8 原始输出在 `checks/frontend-coverage-2.txt`。
- TS CRAP：`checks/crapper-ts-2.txt`，改动函数均 <10，包含 TSX（未运行原生 UI，TSX 行覆盖为 0，CRAP 仍 <10）；Dryer：`checks/dryer-final.txt`，阈值 0.8 无重复。
- TS mutator 工具：`checks/mutator-ts-cost.txt` 6/6、`checks/mutator-ts-form.txt` 5/5、`checks/mutator-ts-history.txt` 1/1；无超时/编译失败。手工字段复核 `manual-name-match`、`manual-form-revision` 采用每体 300s 计划并经 compare 判定 KILLED，保存原始失败和恢复哈希。
- `checks/schema-prefix.json` 证明原 34 条迁移前缀原字节未改。

## 接口与整合冲突

共享 app 视图修改 `ProviderBinding.serviceId`、`PriceRule.serviceId`（均可空，代表未知），保存输入 `NewPriceRule.serviceId` 替代 `modelService`。通过 `protocol:gen` 生成 TypeScript；它们不在 `control.rs` 的 Host/Gateway 帧内，`PROTOCOL_VERSION` 仍为 11。

主要冲突文件：`crates/protocol/src/app.rs`、生成的 `packages/protocol/src/index.ts`、`store.rs` 迁移尾部、`store/runs.rs`、`run_manager.rs`、`runView.ts/test.ts`、`modelServiceView.ts/test.ts`。其余 Rust 测试夹具只为新增可空 Binding 字段补 `None`。整合时追加本票迁移至当时末尾，保留原迁移文本。

## 限制与日志

未启动 GUI、未操作默认应用数据区、真实模型、Keychain、签名、证书或 TCC。原生 UI 没有新增验收结论。空间耗尽与缓存回收见 `LOG.md`；只删除本树无活动编译时可重建的增量缓存。未运行危险 fork 变异或组信号清理。

真实跨层 GREEN 见 `checks/green-history-2`（3/3）：注册稳定 Binding、同 Task 的原服务 v1→改名 v2→同名重建独立 v1 经产品 `requestUsage/readTaskUsage` 验证，含未知小计与真实重试。`checks/green-history` 的首次夹具 E0382 编译失败保留，不计 GREEN。Rust 覆盖率 `checks/coverage-host-tests` 20/20：价格/迁移、真实登记/历史读取和安全 Binding 单例；`checks/coverage-compile` 记录只插桩 host 测试的构建输入。改动函数 CRAP 最高 9.0（`save_rule`、`binding_row` 100%），`accept_new` 8.1（89.3%）；报告和原始 LCOV 为 `checks/crapper-rust.*`，二进制 SHA 在 `checks/coverage-manifest.json`。未将未改动函数的高分当作本票通过或例外。

8 个 Rust 手工变异全部 KILLED，见 `checks/rust-mutation-summary.json` 及对应 `manual-*.report.json`/原始回执：身份门禁、SQL 按名称编号/唯一约束、旧 Run 回填、历史读取、价格返回及 Run 受理/持久列的身份丢失。每体固定 300s，先正常 baseline，普通依赖与 `CARGO_TARGET_DIR=<本树>/target` 共用，单个串行运行；所有失效均 `TEST_FAILED`，无编译失败、超时或信号。SQL/字段赋值没有自动变异点，因此复用 mutator 扫描并手工施加；没有运行危险 fork 的变异器范围。2 个 Binding 变异只用 `say hello`：先获得历史、正常 `Fx::shutdown(self)`，再确认没有 ToolCall/Terminal 并断言身份；失败不触发 fixture 的异常清理路径。全部源码哈希恢复并 touch，自有 PPID=1 孤儿为 0（`checks/own-orphans-after-mutations.json`），未发送清理信号。

最终 hook、输入绑定及代码提交身份见 `checks/fullhook-result-3.json`，完整行动日志见 [LOG.md](LOG.md)。

## 完整 hook 的夹具修正与整合基线

第一次完整 hook：协议/格式/文档/类型/Clippy/TS 通过，Rust 764 passed/6 failed/18 ignored。6 项都是由当前库伪降级的旧库夹具遗漏本票新列，发生 M35 重复列；原始 `checks/pre-commit-1.txt` 不改。新增仅 `cfg(test)` 的共同回退接缝：先断言价格/汇率为空，去掉新 Run 身份列，复用原票 75 建表 SQL 恢复确切旧价格表。6 个降级入口复用，`checks/green-upgrade-fixtures` 6/6。真实 v34 升级夹具及原迁移原文保留。辅助函数 CC=1，即使 0 覆盖 CRAP 上界也为 2；未用旧行号覆盖冒充它的测量。

FF 前完整备份 633 个本票工作文件、索引条目/原字节及 stage tree 到 `/private/tmp/durio75-before-int-1jrmq_lt`（摘要在 `checks/pre-int-backup.json`）。只有票文本不同及 10 个相同审计文件重叠；暂时回退该票后 FF，三方合回双方 comments/open 状态。其余 632 个工作文件及对应索引 blob 逐项不变，见 `checks/post-int-ff.json`。价格/历史绑定的四个 Rust 指标输入仍逐字节等于覆盖基线，见 `checks/metric-reuse-after-ff.json`；新增继承代码由最终完整 hook 验证。没有 stash、强制 reset 或修改 integration。

## 为什么按 Run Binding 计价

P1 票 70 的启用路径冻结 Run 的服务/地址/模型/协议：`run_manager::accept_new` 构造 `StartRun.model` 和 `Upstream`，Gateway `createSession` 仅注册所选单一模型，非 Responses 协议拒绝；压缩、SDK 重试和额外模型入口关闭，没有在 Run 内改模型/协议的控制操作。Relay 的连接重试使用同一个 `outgoing` 和冻结 `Upstream`，只重读凭证并重验使用状态。因此每个 ModelRequest/Attempt 的价格作用范围可沿其 Run Binding 查询，不增加另一套身份或不受支持的路由。

真实门禁 `a_revision_saved_while_a_run_is_in_flight_is_used_by_later_runs_and_not_by_that_run` 在首次完整 hook 中明确 PASS：旧 Run 两次仍发原 `fake-model`/原地址，新 Run 才用 `fake-model-2`/新地址；停用、撤权和删除门禁亦 PASS（原日志约 1002–1006 行）。本轮跨层用例另验证各 Run/重试的稳定 ID。这里只说明已启用的 P1 路径，不声明 Relay 会替任意外部/未来路由猜配身份。

第二次正常完整 hook（`checks/pre-commit-2.txt`）：Desktop 775 passed/0 failed/18 ignored，六个旧库夹具及本票全过；前序平台目标通过，停在继承的 `crates/platform/tests/session_members.rs::the_callers_session_lists_the_caller_as_a_positive_process`，查询 Codex 继承会话时返回 `EPERM`。该测试/实现均从 `8c9e81a0` 继承，75 未改动；原件保留并交所属修复，未跳过或盲重试。当次没有产生本票提交。

随后协调者交回已独立整合的 64 修复，本树按授权 FF 到固定 `53d57777a195e6f1924ca6bcd086ab0056dea18e`。本次 237 个 incoming 路径零重叠；639 个受保护文件及对应索引 blob 逐项未变，完整备份在 `/private/tmp/durio75-before-int64-gke_sqoe`，核对见 `checks/post-int64-ff.json`。平台修复为继承内容，不计本票实现。第三次正常完整 hook 使用原范围、`RUST_TEST_THREADS=4 CARGO_INCREMENTAL=0 CARGO_BUILD_JOBS=2`，不重跑仍适用的指标或变异。

第三次正常完整 hook 全部通过：协议、格式、文档、类型、Clippy、Desktop 326、Gateway 48、脚本夹具 106；完整 Rust 904 passed/0 failed/22 ignored，其中 Desktop 775/0/18。`checks/pre-commit-3.txt` 保留完整原始输出和成功提交尾部，`checks/fullhook-result-3.json` 记录 SHA256 与退出状态。原本失败的会话成员测试此次明确通过，真实 Keychain/手工原生探针仍沿用既有 ignored 边界。

代码提交 `468f1a29a1667c57f0f1e4e71e8070a0f50805d9` 的 tree 为 `686882163f161c0ee3837f35572495e9ed1ec368`，精确等于启动前固定索引；`checks/fullhook-input-3-bound.json` 绑定 38 个源文件 SHA，结束后与工作文件及提交 blob 逐项一致。提交通过原生 `.githooks/pre-commit` 执行，没有用 `check:evidence` 包裹 git commit。外层自然退出 0；只读 PPID=1/cwd 核对为 0，未发送清理信号。后续文档提交仅归档该轮记录并更新本票交付，不改变产品源码或测试。
