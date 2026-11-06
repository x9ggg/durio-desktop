# 57 replaced-rule：有效单点 KILLED，基线与恢复 PASS

实际于 2026-11-06 16:48–16:52 UTC 执行一个精确 scope 的 baseline、a03 和恢复。receipt 的真实 Git HEAD 均为 `721ae547d43d4a3b73355fa5969adfce592d52a5`；worker 仍为冻结的 306 份 9a56/M36 产品源码加单独 measurement helper/fixture。没有把 sweep 工作树 HEAD 冒称当前产品树，也没有改产品分支。

原始函数 `authorize_tool` 的 `|| -> &&` 变异绕过目录被替换的检查。基线与恢复均真实 NotStarted、grant/pid/leader/collection 为空、独立无副作用快照；变异实际派发一次有限 cat/echo，保存 Exited(0)、正 process leader 与 `Collected { forced: false }`，随后对应业务断言 “a changed resource is refused even when a saved rule covers its path” 自然失败，项目 compare 为 KILLED。并非编译、启动、等待超时或清理失败。

Fx 正常结束后，fixture 只读核对已登记 Supervisor PID 93635 为不存在；外层 command_complete 的 signals_sent=0。生产 OwnedChild 的正常停止机制保持，不声称系统零信号。所有 Run/Attempt 终态、无 Terminal、登记 fake 无 live 及原输入稳定证明均在同目标捕获内。三个 receipt、九份原始 artifact 和 compare SHA 已重新核对。

证据见 `runs/replaced-rule/` 与 `execution-remaining-root-1/`。`sequence-complete-and-release.json` 记录各起止与哈希、306+helper 源恢复、ps 无 Rust/target handle，并于 16:53:10 UTC 将窗口交给 73。当前无新增 SURVIVED/INVALID。旧 approved6、所有历史失败/无效/存活原件均未改写。

此前 33 Fx + home1 减去本点，剩 32 Fx + home1（57 四点、56 两点、61 二十四点、55 两点，另 home1）。57 余四个 scope 新增静态 driver；没有 runtime 授权文件，也没有实际执行。记录失败场景须先判断独立 baseline；即使资源证明有效的业务失败，也不能拿失败 baseline 计算变异杀死。

本证明针对真实 Manager→Gateway/Pi→合成本机模型/有限工具审批入口，不覆盖前端、原生退出、M36 重启恢复或真实模型/凭证，也不替代整票及 P1 阶段验收。
