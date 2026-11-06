# 57 记录失败 RED → GREEN 计划

起点：int `a6b1f45d0ac33e521cb16290d403ce41e1537602`；本树 `codex/p1-fix-57-recording-failure`。旧失败 baseline 保持实际 phase green，不用作变异基线。Rust 窗口须协调者明确交接。

## 精确目标与触发

- `run_manager::tests::approvals::measurement_a_stale_approval_record_failure_stops_its_own_run_without_dispatch`：真实 Gateway/Pi 取消 ToolCall，临时 SQLite trigger 仅拒绝 approval → stale。
- `run_manager::tests::approvals::measurement_an_approval_expiry_record_failure_stops_its_own_run_without_dispatch`：真实期限到达，trigger 仅拒绝 approval → expired。

窗口首步为 `cargo test -p durio-desktop --bin durio-desktop <FQN> -- --list --exact`；正式入口为 `pnpm check:evidence run PLAN.json NEW_DIRECTORY`，argv 使用同 FQN、`--exact --color never --test-threads=1 --show-output`，RED phase red。保存编译 artifact 与实际源身份，不能仅依赖 mtime/共享 target。先核对 73 实际产物/package/feature 与逐源指纹，保留 dry-run 和所需 binary/hash，仅对确需的本地包作精准失效；未改外部依赖与已证明正常的 Platform 变体不清理。

真实 Manager → Gateway/Pi 1.4.0 → 本机内存测试 CA/localhost HTTPS fake；现轮专项 TLS 授权按 int `deliveries/p1-coordinator/synthetic-tls-authorization-20261107.md`。所有新数据、账户 home/Keychains、Workspace 均在临时根。测试 capture 完成后正常 Fx.shutdown 与生产 OwnedChild 字段 Drop，再核对独立无 PID/grant/leader/collection、零副作用、Run 终态、零在途 Attempt/Terminal/登记 fake。保留 raw ToolCall 状态；Running 不遮住业务断言。资源 proof 有效后 NotStarted 业务断言应失败，才是本树新有效 RED。任何 timeout/外层信号/额外清理/缺 proof 均 INVALID。

## 修复与后续独立失效方式

先使两项真实失败转 GREEN。复用同一不变量核对首次 request_approval 登记失败与有效授权读取失败；然后验证 ToolCall 结果自身写入失败、gap 自身写入失败仍保留原错误和禁止后续派发，不伪报审批落盘或重试副作用。必要时保留同一真实入口的正常过时/到期行为。

修复只围绕已知未派发的调用：先撤销 Run 派发资格并记录原 gap，再尽量保存 NotStarted；未知或写入不可靠不冒充已保存结果。质量按项目影响检查、CRAP <10、dryer >=0.8 消除、实际 mutator 与有限关键变异。a08/a09 必须重新取得 PASS baseline 才能测量；baseline/mutant/restore 保持同参数/输入/目标/环境并验证原始结果与资源 proof。旧 K/S/INVALID/FAIL 保留。

代码与证据完成后并入最新 int 到本子分支，正常提交 hook 负责必需 pnpm check，避免手动全量后重复 hook；仅本地提交。root 安排 fresh merger，实施者不关闭票。

## 已确认的独立失败注入（后续逐项 RED/GREEN）

| 失败源 | 临时库触发 | 保留事实与期望 |
| --- | --- | --- |
| 首次审批登记 | BEFORE INSERT ON approval 的 ABORT | 无审批行，ToolCall 已登记且未派发，先 gap 后尽量 NotStarted |
| 首次有效授权读取 | 临时库隐藏 workspace_rule 表，真实 effective SELECT 失败 | 未扩大授权、无审批与派发，保留实际读取错误并尽量 NotStarted |
| ToolCall 结果自身写入 | 审批结束故障叠加 BEFORE UPDATE OF state ON tool_call 的 ABORT | raw 结果保持未写入；不虚报 NotStarted/ended_at，不重试或解除 gate |
| gap 本身写入 | 审批故障叠加 BEFORE UPDATE OF trace_gap ON run 的 ABORT | raw gap 为空、界面仍有内存失效事实；能写入的 NotStarted 仍保留 |
| 结果与 gap 均失败 | 上述两项叠加 | raw ToolCall/approval 不伪改；visible gap 保留原审批错误与结果记录错误，禁止后续动作 |

首个 Rust 窗口按协调者最新安排仅做实际 cache/source 核对、两个 exact list 与两项新 RED/资源证明，随后立即交回给 74 的正常 hook；产品编辑在该窗口释放后的静态阶段进行，GREEN 与后续质量单独排期。

## 有限质量测量准备

最终7项 GREEN 后，记录实际 mutator `--scan --lines` 唯一新 site：`not_started_for_gap` 中 Run key 的 `0 -> 1`。a08/a09 两个旧错误出口现共用这一 helper；分别仍用 stale/expiry 的同 FQN 测量，不能因去重而宣称旧两项已经 K。

`actual-mutator-check.py` 是安装的实际 mutator CLI 的有限 test-command：复用该工具 `_copy_importer` 将私有 overlay 的证据输入实体化，保留工具已施加的一处变异；严格核对只有预定 token 改变，工作者 `CARGO_MANIFEST_DIR` 必须实际编译为其自身来源。仅精准失效跨工作者的 desktop 包；所有实际用例仍经原 evidence.mjs、同 parser/argv/inputs/environment，正常资源 proof 与 compiler-artifact 审计。工具的任意失败/timeout“killed”原标签不作为结论；只有独立 compare + 资源/raw/诊断有效才计 K。该准备尚未运行，不调用安装命令。

## 57 覆盖范围（待独占窗口）

先对已冻结普通7 GREEN的同一产品字节，复用72的host-only RUSTC_WORKSPACE_WRAPPER，新编译durio_desktop --test（普通依赖/73暖target复用，不复制target），只运行相同7个精确FQN。每例仍经固定Node的原evidence入口并有独立raw/resource审计；前后2156项runtime核对，正常Child策略、临时home/Keychains、0命令派发保持。新profile/binary/wrapper/source明确绑定，不沿用72旧profile或结论。

导出新profdata/LCOV后，crapper按当前文件和新LCOV计算，评估本票改变的5个生产函数 `approve_access`、`ask_user`、`await_decision`、`not_started_for_gap`、`record_tool_end`，另核对cfg(test)的 `test_account_home`/`owned_pid` 两个微接缝。原有未改方法不冒充已达标；若实际CRAP≥10，针对真实未覆盖行为决定补充控制或局部拆分，不把静态CC当CRAP。新增空间仅本地host变体/新profile与报告，不复制完整debug或安装工具链。

## 当前静态冻结节点

上述7exact host-only覆盖与本票5fn/2接缝CRAP均已通过，详见 `coverage-audit-20261107-1.json` 与 `checks/quality-scope-1.json`；无需为指标追加正常用例，已释放Rust。

下个窗口只按 `actual-mutator-sequence-2.json`：1个真实CLI生成helper位点，stale/expiry各自新PASS baseline、有效mutant、restored PASS，共6 exact。6份预期case计划、2份比较计划、199输入及当前tool-runtime2已冻结；原a08/a09位点已归并，只补对应归属不变量。

每次新Cargo前采用协调者4GiB门槛。按实际正常host元数据保存exe/dep-info/fingerprints后，仅失效对应test-host fingerprint hash，不再采用早期草案的cargo clean。实际CLI正常等待与观察层保留每scope自然process、controller实际退出/信号和完成标记；timeout contract2绑定安装源与公式，未证明排除其timeout、或缺任何资源/原始/完成证据均INVALID。尚未执行实际变异，不因计划完成宣称K。
