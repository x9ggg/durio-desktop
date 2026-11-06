# 11 点测量准备 checkpoint

固定产品候选 `85defb3ad6492353170bc7bbddfbba4379a80fb9`。sweep 从干净的 `dd662c9541a33cbc38ebfccc6699b9ef68894c78` 正常 FF；旧 sweep 归档与候选中的归档原字节一致。本轮只创建隔离测量副本和计划，Rust 编译、测试、baseline、mutant、信号均为 0；运行窗口尚未授予。

入口为本目录的 `manifest.json`、`sites.json`、`source-manifest.json` 和 `plans/`。测量副本：

`/Users/nineofour/.codex/worktrees/durio-p1-mutator-sweep/Durio-desktop/target/mutation-workers/resume14-memory-85de`

`pure-memory.diff` 只在 `run_manager.rs` 与 `run_manager/files.rs` 末尾追加测试模块；所有原函数和原文件前缀保持原字节。相较已审阅的 fixture13 最小 diff，仅给既有断言增加可归属说明。SHA256：`96b4cacca61562c6545083c03bf48d00ba9a8e7ca0f788182f241c37466fcb34`。Blob 测试和产品 `truncated` 均未改动。未应用任何 mutant。

| ID | 票 | 固定候选文件与行 | 变异 | 精确测试 scope |
| --- | --- | --- | --- | --- |
| m01 | 56 | `run_manager.rs:151` | `== -> !=` | ranges |
| m02 | 61 | `run_manager/files.rs:54` | `false -> true` | refused |
| m03 | 61 | `run_manager/files.rs:56` | `\|\| -> &&` | refused |
| m04 | 61 | `run_manager/files.rs:56` | `!= -> ==` | refused |
| m05 | 61 | `run_manager/files.rs:56` | `+ -> -` | accepted |
| m06 | 61 | `run_manager/files.rs:56` | `1 -> 0` | accepted |
| m07 | 61 | `run_manager/files.rs:57` | `false -> true` | refused |
| m08 | 61 | `run_manager/files.rs:62` | `true -> false` | accepted |
| m09 | 61 | `run_manager/files.rs:63` | `true -> false` | accepted |
| m10 | 61 | `run_manager/files.rs:102` | `== -> !=` | busy |
| m11 | 60 | `turn_context.rs:281` | `1 -> 0` | blob |

所有映射由 mutator 原生 `sites_in_file` 重新定位；`sites.json` 保存 1122 来源行、85de 候选行、worker 字节范围、原／新 token、函数与文件 SHA、单点 diff SHA、测试全名和指定失败诊断。11 点的目标函数字节从 1122 到 85de，再到 fixture 副本均一致。`mutants/` 仅保存单点 diff。

运行窗口到达后的顺序：

1. 先回读产品、worker 与 `command.py` 的 SHA，并确认没有其他运行者占用本树共享 target、磁盘至少 5 GiB。固定 `environment.json` 中的非秘密环境；使用现有 `target/mutator-target`，不删除 target、coverage、旧 worker 或 raw。
2. 从 worker cwd 通过项目现有入口执行各 `plans/<scope>.green.json`，输出到本目录尚不存在的 `runs/baseline-<scope>/`。入口可用 sweep 固定 Node 调用 sweep 的 `scripts/agent-checks/evidence.mjs run PLAN OUT`；不需要在 worker 安装依赖。每个计划都用 `--exact` 命中一个完整测试名。
3. baseline 必须为 PASS，并且具有 `measurement14: command_complete` 输出、无 invalid/interrupted 事件和无信号。再按 `sites.json` 的原字节及范围只修改 worker 一个 token，运行对应 scope 的 mutant 计划到独立 `runs/<id>/`。每次 finally 原字节恢复并 touch；先核对恢复 SHA，再继续。`plans/<id>.compare.json` 已绑定该 scope 的 baseline、mutant、变更文件和预先指定的断言诊断。
4. `TEST_FAILED`、指定失败目标和指定断言同时成立，且监督器完成证明有效时，才可认 KILLED。编译失败、零命中、源码漂移、超时、信号、未结束后代或缺少监督器完成标记均为 INVALID；即使 compare 误因既有 panic 给出 K 也不接受。真实 SURVIVED 交协调者另派 fresh implementer，本执行者不改产品。
5. 最后用同一 fixture、环境与精确 scope 跑恢复检查；5 个 scope 均须有恢复 PASS。保留所有首次失败、旧 INVALID、旧 S 和新运行原字节，不覆盖输出目录。

`command.py` 已复制到 worker 的 `.measurement14/command.py`，计划将它纳入 inputs。它只接受上述五个测试全名；单次固定 900 s 上限，baseline/mutant 的 argv、scope、inputs、环境和上限相同。evidence 内部组计时器延至其最大合法值；外层包装器先达到上限，只在本次后代链、正 PID、start 和 cwd 均匹配时逐 PID TERM，无法核实或 TERM 不退出即保留现场并 INVALID。没有组信号或 KILL。该监督器本轮只经 Python AST 检查，尚无运行证明；不得在未核对源码与窗口的情况下启动。

10 个内存位点只访问内存状态和同步 UI 通知，无 Fx、Gateway、Supervisor、文件 I/O、项目进程或信号。Blob scope 复用原 tempdir／BlobStore／合成 Redactor 测试，不访问实际用户 home 文件。m11 的 `end -= 0` 可能永不退出，旧 900 s timeout 保留；本次只补测一次，仍超时则 INVALID，不追认 K。预留窗口约 20–45 分钟，主要取决于共享 target 的重编译和 m11 的 15 分钟上限；不是已测耗时。

普通 Turn pilot 仅保存 `ordinary-turn-pilot-prep.json` 与旧最小 diff 的成功 `git apply --check`。4 个位点重新定位；`accept_new` 相比旧候选新增 `ProviderBinding.service_id`，差异保存在 `pilot-accept_new-source-change.diff`，没有冒充整函数未变。原普通请求、真实 Manager→Gateway/Pi→fake upstream、owned Child 正常 shutdown 与空 Tool／Terminal／未退出 registered fake 的检查方案仍以 fixture13 最小 diff 为准。本轮未将它应用到 worker，也没有运行授权或基线。

首次准备在上述 pilot 整函数字节断言停止；`prepare-attempt-1.json` 保留实际异常和工具会话，`prepare-attempt-2.*` 为明确记录漂移后的静态完成。二者都不是 Rust 测试或变异结果。4 个旧 compile INVALID、其余 46 点集成范围及 supervisor probe 保持原状态；未重跑已修复的 59／64，未改产品或关票。
