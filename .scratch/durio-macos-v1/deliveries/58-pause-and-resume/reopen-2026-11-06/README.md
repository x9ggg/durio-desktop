# 票 58：重开后的存活与超时复核

基线 `d134ef5a42848a6039c53e3ab2b55379db1b14b9`，分支 `codex/p1-fix-58-sweep`。旧批次冻结于 `70c82114`：`deliveries/p1-coordinator/mutator-sweep-1/summary/resume-1/58.md` 与 `checks/b3-58/`。原交付的全杀表述及旧 Closeout 均保留作历史，不能作为新候选全部 KILLED 的结论。

本轮使用临时 AppDataArea／Workspace、合成凭证、假上游与固定 Pi SDK；没有打开原生产品或默认开发数据区，也没有真实模型、Keychain、签名、TCC 或宿主工具安装操作。行动及原因见 [LOG](LOG.md)。

本轮逐项复核旧 6 个存活与 4 个超时位点：**9 个有效 KILLED、1 个 SURVIVED**。存活项只改变回执冲突错误携带的行数，保留为诊断差异，不报全部杀死；逐位点摘要见 [manual-final-summary.json](checks/manual-final-summary.json)。

## 改动与边界

- 真实 `pause_run` 入口拒绝空键和 129 字节键，拒绝不产生暂停／控制记录；128 字节键可受理、重试仍指向原暂停。
- 扩展已有“暂停期间批准”用例：继续后明确等到监督器握手，再请求第二次暂停。此时实际工作已离开之前的边界，必须显示正在暂停；监督器闸门打开后才到达下一边界。
- 在真实 Run／ToolCall 上，对 `until_resumed` 的同一个 Future 单次 `poll`：无暂停立即 Ready，暂停后 Pending，明确继续后 Ready。它覆盖宿主内部等待契约；真实工具副作用及审批契约仍由已有端到端用例验证。
- 仅在 `cfg(test)` 增加 `pause_watcher_for_test`：返回原 `watch_pause` Future，不替换其逻辑。用真实暂停记录及真实继续请求核对 watcher 在边界记下或暂停已经结束时立即终止，避免仅凭时间推断任务退出。生产构建无此接缝；其余生产代码未改。

本轮是补测，产品原有行为已经满足这些条件，因此没有伪造新的产品 RED。原始 RED、TDD 偏差、超时和无效运行全部保留；手工变异失败记为 `phase: mutant`，不是追认 RED。

## 可复核证据

`plans/green-focused.json` 与 `plans/mutant-focused.json` 的命令、测试范围及输入完全相同；5 个预期用例，单线程，外层 180 s 截止。先保存未变异基线，再逐个施加冻结批次对应的变异，逐次保存 stdout／stderr／源哈希／差异，恢复原字节并更新 mtime，最后 `check:evidence compare`。脚本为 [manual-mutants.py](manual-mutants.py)。

聚焦基线：[green-focused-1](checks/green-focused-1/receipt.json)，5/5 PASS；恢复全部源码后 [green-restored](checks/green-restored/receipt.json) 5/5 PASS。每个位点的最终结论在下表及 `checks/*report.json`；不可将外部工具 KILLED 标签、编译失败或外层超时计为通过。

| 旧位置                     | 变异           | 证据目录／诊断                                                                                                  |
| -------------------------- | -------------- | --------------------------------------------------------------------------------------------------------------- |
| `pause.rs:43`              | `false → true` | `checks/parked-drop-stays-true`：第二次暂停时握手在途，错误显示 Paused；`still pausing while work is in flight` |
| `pause.rs:82`              | `\|\| → &&`    | `checks/invalid-key-and`：空键被受理，`an invalid pause key is rejected before acceptance`                      |
| `pause.rs:82`              | `> → >=`       | `checks/maximum-key-refused`：128 字节键错误返回“暂停请求缺少有效的幂等键”                                      |
| `pause.rs:209`             | 删除 `!`       | `checks/live-is-ended`、`live-is-ended-2.report.json`：真实运行中 Run 被拒绝暂停，“Run 已结束，不能暂停”        |
| `pause.rs:218`             | `&& → \|\|`    | **KILLED**，`checks/pause-holds-or`：无暂停却 Pending，`a live unpaused step does not wait for a resume`        |
| `pause.rs:225`             | 删除 `!`       | **KILLED**，`checks/wait-inverted`：无暂停却 Pending，同上单次 poll 断言                                        |
| `pause.rs:225`             | `0 → 1`        | **KILLED**，`checks/wait-uses-call-id`：暂停后却 Ready，`a paused step waits for its run, not its tool-call id` |
| `pause.rs:285`（当前 295） | `true → false` | **KILLED**，`checks/ended-watcher-waits`：暂停已结束，watcher 却 Pending                                        |
| `pause.rs:293`（当前 303） | `true → false` | **KILLED**，`checks/settled-watcher-waits`：边界已记下，watcher 却 Pending                                      |
| `store/pauses.rs:52`       | `0 → 1`        | **SURVIVED**，`checks/receipt-conflict-error-count`：5/5 PASS，未把诊断数字当产品契约                           |

`live-is-ended` 的首次比较因预写诊断错误为 INVALID：该变异在真实工具进入等待之前就把活 Run 当作已结束，等待用例无法走到预写的 poll 断言。真实 `pause_run` 用例已直接失败，RunSummary 仍为 Running、结果却是 Refused。保留首次比较，用 `-2.compare.json` 按同一失败目标的实际诊断重比，不重跑或将等待超时当作杀死。

前四行同样为有效 KILLED；旧 4 个 900 s 超时本轮均由上述明确断言复核，没有新增外层超时或编译失败。`live-is-ended` 中其他用例的夹具等待失败不作为 KILLED 依据。

## 存活诊断的适用范围

`store/pauses.rs:52` 的变异只把 `StatementChangedRows(0)` 改为 `StatementChangedRows(1)`；两者均从同一个回执冲突分支提前返回 Err，事务回滚，未创建另一暂停／控制记录、未覆盖旧回执。已有 `a_run_has_at_most_one_open_pause_and_its_end_closes_it` 在本轮基线和该变异中通过，证明拒绝冲突及回滚不变量保持。

当前唯一生产调用是 `try_pause → begin_pause`。`try_pause` 持有核心库 MutexGuard，先经 `earlier_pause → receipted` 拒绝同键异内容或返回原暂停，随后才调用 `begin_pause`；同一 guard 期间不存在本宿主另一调用插入同键的窗口。调用点与分支原文见 [store-conflict-scope.txt](checks/store-conflict-scope.txt)。`begin_pause` 仍作为 CoreStore 方法暴露错误，错误附带的数字和显示字符串确实不同，因此不声称对任意未来调用者等价；票 58 没有要求精确的 SQLite 行数诊断，不新增只为杀死数值变异的断言。保留 SURVIVED，交协调者判断这一契约边界，票保持 open。

## 验证与保留项

- 恢复检查：[source-restoration.json](checks/source-restoration.json) 核对：移除新加的 `cfg(test)` 接缝后，`pause.rs` 与基线逐字相同，`store/pauses.rs` 逐字未改；全部变异已恢复并更新 mtime。既有生产函数没有行为／结构改动。
- `crapper-current-complexity.txt`：本轮执行 `crapper --no-coverage`，生产函数 CC 最高 9，测试接缝 1；此输出的 CRAP 为 N/A，**不是**新的覆盖率或 CRAP 实测。原交付 `../checks/crapper-rust-2.txt` 保留，本轮仅补测试，对未改生产实现复用既有度量，不为此另开 llvm-cov 构建目录；不把旧数值冒充新候选全文件复测。
- `dryer-current.txt`：阈值 0.8，针对 `pause.rs` 与本票测试，无重复候选。
- `mutator-current-scan.txt`：执行 `mutator --scan --no-coverage`，保留当前位点映射；未重跑外部工具整批。原修正口径的完整工具批次保留在冻结 `70c82114` 的 `checks/b3-58`（共享 target、timeout-factor 60、max-workers 1）。本轮 10 个争议位点以同一计划手工对照判断；其他旧 KILLED 标签不因此冒称已独立复核。
- `orphans-before-hook.json`：本树 PPID=1 且 cwd 在本树内的孤儿为 0。完整 hook 后 `orphans-after-hook.json` 核验 1 个本树 `crates/platform` 下的孤儿 `sleep`，逐次回读 PID／PPID／启动时间／cwd 后，仅向正 PID 10337 发送 TERM，复查 0；未使用组信号、pkill 或 SIGKILL，未操作 `durio-probe.sh`。
- 代码提交 **`5159b4ec146e887dbe67306b213e8e0fedd4330b`**；暂存树 **`acbc7161315ab0a0885059bc1ac16dbaf1bfdb57`**。`pre-commit-code-1.txt` 为该提交 hook 的原始输出：`pnpm check` PASS，含协议一致性、格式、类型、clippy、前端 320、Gateway 48、脚本 106，desktop Rust 688 通过／15 忽略，其余 workspace 测试通过。`RUST_TEST_THREADS=8`，复用本票 target；未声称 CI 或原生验收运行。
- 证据与票据归档提交 `978ca1f3` 的文档 hook PASS。全量 diff check 仅在原始 cargo stdout 的尾空行与嵌套 `mutant.diff` 上报告 whitespace；为保持证据哈希保留原字节。排除这两类原始材料后的作者改动 diff check PASS。

本轮没有新增迁移、协议、共享产品接口或原生验收。未重新运行原生观察；原生／Tier A 限制仍沿用原交付。主题 README、SYNC、父票 47 均保持不变。
