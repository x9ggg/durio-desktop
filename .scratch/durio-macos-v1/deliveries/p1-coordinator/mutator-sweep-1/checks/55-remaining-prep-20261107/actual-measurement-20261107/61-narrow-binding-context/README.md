# 55 两个 scope 对 61 buffer gate 待提交修复的适用性

结论：**按本次读取的七个待提交文件，两个 55 业务场景可继续使用原 `7511556b` 源绑定；不把它改名为未来 61 pin 的全源证明。** 在真实运行前，用最终 61 pin 对照本次七个文件及额外产品 diff；不匹配时需要重新做这项局部影响审阅或重绑。执行 gate 始终 false。

完整记录见 [impact.json](impact.json)，待提交 tracked 产品差异见 [pending-product.diff](pending-product.diff)。读取期间七个源文件保持同一 SHA；61 当时仍未提交，HEAD 为 `49ef6d51`。本文件写在自有 ignored 目录，保持测量分支 `1927b9d4` clean，不改变已 sealed 的 receipt HEAD／controller／计划。

## 两条真实调用路径

共同路径如下，没有依赖“没有 dirty buffer 所以大概不会触发”的推断：

1. [fake-model.mjs:398](/Users/nineofour/.codex/worktrees/durio-p1-55-remaining-measurement/Durio-desktop/scripts/fake-upstream/fake-model.mjs:398) 的 `argumentsOf` 构造 bash 参数；`functionCall` 对没有 `tool` 字段的两个场景固定选 `bash`。`outside-write`、`shell-ok` 都没有 `next`，结果后不会转成文件工具链。
2. [piRuns.ts:249](/Users/nineofour/.codex/worktrees/durio-p1-55-remaining-measurement/Durio-desktop/packages/gateway/src/piRuns.ts:249) 的 custom bash tool 使用 `hostShell`；[hostShell:131](/Users/nineofour/.codex/worktrees/durio-p1-55-remaining-measurement/Durio-desktop/packages/gateway/src/piRuns.ts:131) 只发 `toolExecRequested`，不把 shell 字符串里的 `cat`／`echo`／重定向解析成 FileOp。
3. [RunManager::tool_request:1662](/Users/nineofour/.codex/worktrees/durio-p1-55-remaining-measurement/Durio-desktop/apps/desktop/src-tauri/src/run_manager.rs:1662) 将它构造成 `file=None, service=None`。`begin_step` 对 file=None 直接返回；`exec_command` 同样返回原 shell 字符串。
4. [write_slot:1961](/Users/nineofour/.codex/worktrees/durio-p1-55-remaining-measurement/Durio-desktop/apps/desktop/src-tauri/src/run_manager.rs:1961) 在 `None if services::writes(request)` 分支只调用 `write_batch`。service=None 的 bash 满足 `writes=true`。只有 `Some(step)` 才进入 `file_write`，并且只有其中的 `FileOp::Write` 会调用 `buffer_gate`。

`a66` 的真实批准路径为：`outside-write → approve_access/ask_user → 一次性批准 → write_batch → ready_tool/authorize_tool → effective(key.0)`。单点只把该处改为 key.1；即使错误 grant 使声明资源被拒，也仍是 file=None 的同一个 shell ToolCall。原唯一写入、grant／Approval 来源和真实输出断言不改。

`a79` 的路径为：受理 `shell-ok` 后，在 relay `BeforeDecision` 移除本夹具已登记的合成 Node，再经真实 Pi bash 请求进入 `prepare_tool`；access 为空，随后 `write_slot(None) → write_batch → ready_tool/authorize_tool → execution_basis` 在派发前拒绝。单点仅翻转工具链诊断 filter，不会改变 request.file；仍核对真实 Node 路径／Missing 和零派发。

## 具体改动与可达性

当前真正的生产行为改动仅在 `RunManager::buffer_gate` 的 `before_overwrite` Err 出口：从 `refuse_for_gap` 改为现有 `not_started_for_gap`。两个 scope 根本不调用这个函数。`not_started_for_gap` 在 run_manager.rs 只改了前面的说明文字，函数代码原字节相同。

本次比较了 27 个相关方法的选定格式化源码区间：只有 `buffer_gate`、`SupervisorHub::start`、`SupervisorHub::launch_supervisor` 不同；`tool_request`、prepare/write/authorize/approval/effective/execution_basis、相关未派发记录方法均相同。另有 10 个真实上游／Gateway／protocol／Fx／工具链文件与 751 整文件同 SHA。方法区间采用普通源码和既有缩进边界核对，不称 Rust AST 或 typecheck。

不能说“所有修改都不可达”：61 同时给 SupervisorHub 增加了 `cfg(test)` 的独立 `TestProcesses` Vec 初始化与进程启动身份观察。selfcheck 会经过它，a66 的 Run supervisor 也会经过；a79 在缺失 Node 后不会启动命令 supervisor。该语句只读 `running_process(pid)` 并把 Result 存入独立 Vec，没有 `?`、return、dispatch／授权状态变更，也不持有 Child／Hub。它不改变这两个 55 断言的业务判断；新 gate 失败测试的 SQL 注入与 dirty draft 只在其自身 FQN 内执行，不在 55 fixture 中。

因此可以保留原 751 的窄测量对象，不能宣称 source-manifest 现在属于新 61 提交，也不能用本结论覆盖 F2 的门控记录失败、其新 cfg(test) 观察证据或整个 P1 验收。

## 最终 pin 的有限核对

拿到最终 61 产品 pin 后，只需要运行本目录的只读 `verify-final-pin.py FINAL_PIN NEW_REPORT.json`，确认七个已读文件与产品 diff 没有扩大。脚本只读 Git blobs，不接触 source/runtime/执行 gate 或 shared target；如果格式或其他产品源改变，它保守要求局部复审或重绑。

本轮没有重复 293 源／22k runtime 全清单，没有新 clone、Rust、fixture、进程跟踪或信号调用。一次本机 Python tree-sitter 比较进程 exit 138，未产生结论，保留于 sibling `61-buffer-gate-impact-20261107-1/first-analyzer-failure.json`；本次改用普通源码／diff 核对，不将该失败当作 K／S／RED。
