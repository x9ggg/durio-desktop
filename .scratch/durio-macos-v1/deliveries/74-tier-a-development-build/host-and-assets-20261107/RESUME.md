# 74 启动实施的当前切片

2026-11-08 接续已形成[产品提交与检查记录](RESULT.md)。以下保留接管前的停点和原计划。

当前独立树为 `/Users/nineofour/.codex/worktrees/durio-p1-74-host-and-assets/Durio-desktop`，基线 `7a2c356f1ef1382a201eff5e4537f530e116573c`。协调者决定 Rust、全量 hook、实际 `.app` 和大资源检查的串行窗口。Node 轻量视图可单独验证。[日志](LOG.md)

## 已可运行的边界

- 资源 CLI 的真实业务 RED 共 3 条。当前代码从实际生成标签验证前端本地入口及相关资源，从经过逐文件验证的清单摘要核对仓库 pin。初版全资源通过，最新 fixture 的逐例回收和小幅 parser 分支整理待独占窗口复跑。首轮变异保留 20 条记录，5 条可按已匹配的业务原因复用，含 ENOSPC 的轮次单列。
- 前端五步报告已实际通过，包括降级但保留工作台、异常退出与快照细节、已登记工具失效和首次尚待登记的差异。新改诊断投影 11 处自动变异全部经证据 compare 判 KILLED。Rust 暂填三个可选字段为 `None`，为取得原生产行为 RED 保留。TS 生成器尚待运行。
- Rust RED 已加在现有入口的 `gateway.rs` 和 `host.rs` 测试内。应一次实际重新编译并绑定 `durio-desktop` 测试 binary、链接的 `durio-platform` 及 `DURIO_TEST_SUPERVISOR`。当前六条目标为 `first_start_can_connect_on_the_fourth_attempt_after_three_separate_delays`、`initial_failures_stop_after_four_attempts_without_a_runtime_crash_budget`、`the_gateway_waits_until_the_isolation_check_finishes_even_when_it_fails`、`startup_reports_a_missing_registered_tool_without_discarding_history`、`a_child_log_rolls_at_ten_megabytes_and_prunes_archives_older_than_a_week`、`child_logs_remove_authorization_fields_before_writing_to_disk`。

## 下一轮连接顺序

1. Gateway 在当前 supervise 任务内保留首次启动次数、固定退避及独立的首握手结果。每次尝试仍经过原控制 socket、精确版本握手和 child 组收束。首次失败的退避 1／2／4 秒不调用崩溃计数器。首个成功握手时即冻结初启结果，之后的断开仍用原预算。单次失败夹具保留显式单次策略。用真实产物路径选择 development 或 `.app/Contents/MacOS` 对应的 Helpers／Resources。包缺资源时给确切原因。
2. Host 拿到独占数据区先开库。成功后仅一次自检，等完成后用同一 Gateway supervise。首次握手结果（成功或最后失败）已定再核对 `Toolchain::view`，保留三个结果。现行 `RunManager` 与 Terminal 对隔离及工具链的实际运行门控继续拥有最终决定。需要保持已具备的历史／编辑及退出协调。
3. Tauri 主窗口创建移到成功取得独占权之后，避免第二个进程短暂创建窗口。持锁的主实例独占绑定私有 Unix socket，第二实例有界转发显式打开路径并等待主实例接收确认。主实例重用 73 的 show／focus 与 49 的 Workspace 实际核对入口。macOS `Reopen` 与 `Opened` 同样落在原主窗口。启动移出主线程并用状态显示正在进行的阶段。Host 或被阻止状态登记完成后再开放各面板及继续用户已请求的退出。
4. 在现有 JSONL 入口落实 10 MB 轮转、7 日保留、每进程至多 10 个日志文件、结构化字段脱敏和保留真实异常退出事实。用户系统面板选择目标，导出本机版本／矩阵、启动事实、登记工具和近 3 天日志。20 MB 包含 JSON 元数据和日志，遵守真实错误与截止。仅复用已经解析过的已知秘密，不为诊断读取钥匙串或发送模型请求。单实例与导出是新接缝，需覆盖真实行为及失败路径。
5. 按 [APP-BUNDLE](APP-BUNDLE.md) 产出 `--no-sign` 候选和绑定。保持候选未启动，避免默认区。协调者在精确包、路径、动作、上限和停止条件就绪后统一请求当次敏感授权。
