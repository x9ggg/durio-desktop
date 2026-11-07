# 61 缓冲门控记录失败修复候选

代码候选 `01b4ce0d593543a70d7c121e54b92dca05ebcc98`，分支 `codex/p1-fix-61-gate-recording`；从 clean `99edfcf9` 建立独立稀疏 worktree，已同步纯归档 INT `49ef6d51`。修复、质量与正常代码 hook/full 已完成；待 fresh merger，61 保持开放，实施者不关闭。最终交接见 [RESULT.md](RESULT.md)。

真实 Pi write 的 `buffer_decision INSERT` 失败时，原错误出口只停止 Run，遗漏了已知未派发 ToolCall 的结束事实。现在只把该出口交给 57 的共享 `not_started_for_gap`：先阻止后续派发，再尽量保存 `NotStarted`。结果/gap 再次写入失败继续使用既有不可靠记录路径，不虚构落库、结束时间或重试。

## 已完成的因果证据

- [gate RED](checks/gate-red-1/review.json) → [GREEN](checks/gate-green-1/review.json)：真实 Manager → Gateway → Pi → host write；旧 ToolCall 为 Running，修复后为 NotStarted 且有结束时间，原始门控失败保留。
- [双写失败 RED](checks/double-red-1/review.json) → [GREEN](checks/double-green-1/review.json)：结果与 gap 也无法落库时，原始错误与实际结果记录失败仍可见，持久 ToolCall 保持未写入的 Running/无结束时间，不冒充已保存结果。
- [真实正常 gate](checks/choice-green-1/receipt.json)、[原停止控制](checks/stop-control-green-1/receipt.json)、[57 caller 控制](checks/approval-control-green-1/review.json) 均 PASS。其余既有 57 场景依照未改函数体与影响路径复用，不机械重跑。

[causal-audit-1.json](causal-audit-1.json) 保存七次实际结果、179 项输入稳定性、raw 与 artifact SHA。新两例在正常 Fx shutdown 和独立资源 proof 后才断言业务状态：禁用 extra_cleanup，实际 Gateway/Fake/Supervisor PID+start 已结束，零派发/文件副作用，上游一次，无在途 Attempt/Terminal；wrapper 自然完成且 signals0。正常/停止旧 fixture 仅按其原覆盖范围使用，不冒称新资源证据。

RED 实际 host 为 `e8085c31ec636b733745a0abc73049b4d5ced962d7c40b8cd3551c66eabb9ed1`，GREEN 为 `a3ebe6e1cc5b9cf2d99415520d65292b87414c1df1972ca69dce7cf59a6702a1`。Cargo JSON、dep-info、编译期 manifest 目录与实际二进制 gzip 均绑定本树来源。最初静态 red-1/red-2 未执行；协调者指出的 Failed variant 写法在首次编译前修正。原重开 RED 与空间 INCOMPLETE 原件不改写。

## 已完成的质量与正常提交

两个新 host-only profile 导出 LCOV `963602ea…1fb8e4`，buffer_gate、共享 not_started_for_gap 与只读 test_processes getter 的 CRAP 均为1.0，dryer0.8无候选；未改大型方法不在新达标声明内。[指标审计](coverage-quality-audit-1.json)绑定实际 worker `2f9f2e91…df8e2`，不复用旧 profile。

安装的真实 mutator 复测57既有共享 helper 的同一 `key.0 → key.1` 位点：57原stale/expiry为前两个scope，本次gate是第3scope，site增量为0。本次单scope完成新 baseline PASS、worker有效业务101、普通restore PASS及[独立KILLED比较](actual-mutator-cli-2/gate.comparison.json)。错Run后真实Pi继续发第2次请求并Completed；资源proof有效，CLI103.9078s低于deadline保守下界3799s。[实际审计](actual-mutator-audit-2.json)保留205/206输入、only-token/source/manifest/src/.d/marker/gzip与自然完成事实。double保留GREEN/覆盖，不要求相同位点K；旧r29单列retired，不记原位点新K。恢复binary为141ca965…c813cf，与baseline a3eb…不同，实际来源分别记录。

[唯一正常code hook/full](normal-code-full-audit-1.json)完整PASS：Rust931 PASS、0 FAIL、25默认ignored；[Node实际spec reporter](normal-node-summary-1.json)为desktop367、Gateway48、工具夹具125，均无fail/skip。普通commit保存source/index/HEAD前后及raw，292产品文件和22,004 runtime文件/609links/3metadata稳定；没有prefull或第二轮full。实际正常test binary为141ca965…c813cf，.d/fingerprints/gzip已冻结；[00:31:55Z release](rust-release-normal-hook-1.json)确认无Rust/目标句柄，随后只做归档/文档。

第一次actual空间guard拒绝在Cargo/CLI前保留为[INCOMPLETE](mutator-space-incomplete-1.json)；[第一CLI](actual-mutator-cli-1/invalid-cli.json)有有效baseline但worker证据入口未显式物化，Node静默未进入main，属于INVALID而非K。无参数[入口probe](checks/evidence-entry-probe-1/result.json)确认相同脚本字节经父目录symlink时exit0、物化后usage/exit1；修正后使用独立v2序列，旧原件不覆盖。

## 运行时与边界

私有 runtime 从 57 冻结源逐核 22,004 文件、609 链接与 metadata 后 APFS clone，只有自身 shim/元数据改绑，package code 不变；首次 error 预检拒绝及私有 offline/frozen/ignore-scripts 安装原件保留。Node 26.13.0；`PNPM_CONFIG_VERIFY_DEPS_BEFORE_RUN=error`。[来源绑定](private-runtime-1/binding.json)、[操作日志](LOG.md)、[计划](PLAN.md) 均保留。

仅使用合成临时数据与已授权 localhost HTTPS 测试信任。未运行真实 Provider、Keychain、native、默认开发数据、系统信任、签名或 TCC 操作；没有 P1 整体接受结论，未推送、未写主线/GitHub。
