# ordinary Turn 四点 pilot：准备就绪，未运行

固定产品候选 `65935cf00aea828eb946e307f59759d091f88335`。sweep 从干净的 `856b102d0dbd544155836f79c16b32c9f602805e` 正常 FF 到该候选；两版本间旧 `mutator-sweep-1` 归档无字节变化。本段只准备／应用隔离测量副本并做静态检查：Rust 编译、类型检查、测试、baseline 和 mutant 均为 0；产品工作区未改。保持当前 HEAD，不先提交，等待协调者读实际 diff／命令／边界后另给单次 baseline 窗口。

实际 worker：

`/Users/nineofour/.codex/worktrees/durio-p1-mutator-sweep/Durio-desktop/target/mutation-workers/ordinary-turn-65935`

实际 diff 为 `fixture.diff`，SHA256：`60c3414dd376c72658b71e279fdd93b1864937dbaa0ab78cffb92bec9d4cb67f`。仅四个文件：

- `run_manager/tests.rs`：在首次 authorize／probe 前改用合成账户 home；移除 Fx::drop 额外的 kill_fakes／kill_unended_terminals 清理调用；挂入单一测量 helper。
- `run_manager/tests/turns.rs`：仍调用真实 RunManager 受理接口，先冻结所有 Result 与有限普通响应，在正常收尾后断言。
- 新 `run_manager/tests/measurement_no_tools.rs`：caught body panic 先保留；完整 Fx shutdown 后读取事实，最后恢复同一 panic 或交还结果。
- `supervisor.rs`：只追加 cfg(test) 的 home 参数 setter；所有已有函数体原字节不变。

`run_manager.rs` 全文不改；Gateway 与 test_support（含 FakeUpstream）整文件不改；Supervisor launch、spawn、握手、stop、kill_on_drop 与 Child 策略原字节不变。`static-checks.json`／`source-manifest.json` 保存所有原文件／worker SHA 和原函数核对。

## 四个位点与真实路径

| ID | 票 | 当前行／变异 | 指定断言 |
| --- | --- | --- | --- |
| o01 | 60 | run_manager.rs:796 `\|\| -> &&` | empty idempotency key is refused |
| o02 | 60 | run_manager.rs:796 `> -> >=` | maximum key creates a new run |
| o03 | 56 | run_manager.rs:821 `true -> false` | same submission replays the original run |
| o04 | 56 | run_manager.rs:936 `false -> true` | maximum key creates a new run |

`source-map.json` 由 mutator 原生发现器对 65935 的真实函数、token 和字节范围重新定位，记录每个当前函数／文件 SHA 及旧来源。`accept_new` 相比 1122 的 service_id 字段变化保存在 `accept_new.source-drift.diff`；未套用旧整函数 hash。四个单点 diff 只存档在 `mutants/`，尚未应用。原 fixture13 最小 diff 与其计划原件保留，本段原 diff／新 diff 的 git apply --check 均通过。

测试仍是 `run_manager::tests::turns::the_same_key_replays_only_the_same_turn_with_the_same_attachments`。输入只为 `hi`，只在新的临时 Workspace 写 `a.md=A`／`b.md=B`；没有 durio-fake 场景触发词。空键、超长键、最大合法长度键、同提交重放、改附件冲突全部经真实 Manager→Gateway→Pi SDK 1.4.0→假上游处理。所有返回 Accepted 的唯一 Run ID 都收集并经原 Fx::finished 等待，正常响应应为 Completed／SYNTHETIC_MODEL_REPLY；这些事实和幂等结论都在收尾后才断言。

## 收尾与可观察边界

helper 只把临时数据目录及一份只读 Store Arc 保留到 Fx::shutdown 消费 Fx 之后；不延长 Gateway、Manager、Supervisor 或 Child 的寿命。shutdown 后从真实核心库核对所有 Run 已终态、Attempt 不再 InFlight、每个 Run 的 ToolCall 集合为空、Workspace Terminal 集合及未结束 terminal leaders 为空，再只读检查 test-fakes 登记 PID 没有活进程。登记为空会如实输出为空，不能外推成对所有系统进程的证明。

成功时打印 `measurement_fixture_complete`，明确 after_fx_shutdown、终态、空 Tool／Terminal、登记观测和 extra_pid_cleanup=false。审计失败单独打印 `measurement_fixture_invalid`。若 body panic，先正常 shutdown／审计，再 resume 同一个 payload；即使审计也失败，也不会换掉原 body panic。Fx::finished 的等待超时、startup／基础设施失败、缺少 proof 或任何 invalid 标记均不得认行为 K。

普通 Turn 本身没有工具、终端或项目命令；真实 Fx 构造仍保留既有启动操作：Supervisor self_check 会执行有限 canary cat／写入、阴性 cat／ls 及 loopback 对照，合成工具链发现会执行自建 Node／npm 版本脚本。没有绕开或替换这些真实行为。额外裸 PID／进程组／数据库枚举清理仅移除 Fx Drop 的两条调用；生产正常拥有 Child 时的停止／drop 信号保持，不能把 extra_pid_cleanup=false 写成“系统未发任何信号”。

## home、依赖与外层监督

SupervisorHub::start 保留原 getpwuid_r 账户 home 字符串查询；在第一次 self_check／authorize 前将其 home 字段换为本次临时 AppDataArea 下自建的 measurement-account-home，并创建空 Library/Keychains。Workbench ProtectedDirs 使用同一合成 home；后续 canonicalize、阴性 ls 与凭证禁区都指向自建对象，不 canonicalize／list 真实账户 home 或 Keychains。Gateway 原 HOME 仍位于该临时数据区；注册工具链的 home／Homebrew 布局也都是自建对象，不使用真实登录 shell。

Rust tempfile 的 TMPDIR 固定为 worker 下 `.measurement-ordinary/tmp/`，使本次后代 cwd 能精确归属；不改产品 HOME／spawn 策略。worker 借用既有固定 sidecar Node 和 Pi 依赖，Gateway 主源码及 workspace protocol 都来自 worker。`runtime-manifest.json` 保存借用路径、版本和 hash；command.py 在实际命令前后核对 Node／SDK package manifest／锁文件 hash。

command.py 复用已用于十点测量的逐 PID 监督逻辑，仅准入上述一个完整测试名。正常先让产品 shutdown；异常只对本次捕获的后代、正 PID、未变 start 和 cwd 且位于 worker／共享 target 的进程逐 PID TERM，绝不组信号或 KILL，未知或 TERM 不退出保留现场为 INVALID。当前该新配置只有 AST／源码审计，没有运行证明。

## 实际 baseline 命令与停止点

`baseline-command.json` 保存完整 argv、worker cwd 和 environment.json；其入口为固定 Node 调用 worker 中原项目 `scripts/agent-checks/evidence.mjs run baseline.plan.json runs/baseline`。实际被测命令为：

```text
python .measurement-ordinary/command.py cargo test -p durio-desktop --bin durio-desktop run_manager::tests::turns::the_same_key_replays_only_the_same_turn_with_the_same_attachments -- --exact --color never --test-threads=1 --show-output
```

完整绝对路径见 JSON。`--show-output` 让 PASS 也保存捕获的 fixture proof，仍保留默认按测试捕获，不用 --nocapture。baseline／mutant 计划只有 phase 不同；同 fixture、scope、argv、inputs、环境与 HEAD，先正常 baseline PASS 且 proof／监督器证明有效才可能调度单点。compare 还要求同一失败目标中出现预先指定的断言；`comparison-policy.json` 保存这些条件。现阶段所有运行授权仍为 false，连单次 baseline 也未启动。

实际启动前仍须协调者读上述 diff／命令／边界、给新窗口，并回读 HEAD／SHA／runtime hash、共享 target 无其他使用、空间 ≥5 GiB。单次 baseline 估计 1–3 分钟，取决于 65935 的重编译与首次监督器启动；wrapper 上限 900 s，超时仍 INVALID。四点和恢复需要后续明确窗口，不从一个 baseline 自动外推授权。

其余 42 条 Fx 只按旧冻结清单分组：上下文／Turn 读取 3、事件故障 2、授权／审批／执行依据 13、工具接收／输出归属 8、文件步骤／门控／交还 16；另 1 条 home probe 单列。`readonly-remaining-groups.json` 明确保留旧行号、未宣称对这些点逐 token 重映射或已证明其安全。它们没有运行授权。已完成十点、59／64、四个旧 compile INVALID 与 m11 均未重跑；旧 raw、coverage、target 均未删除。
