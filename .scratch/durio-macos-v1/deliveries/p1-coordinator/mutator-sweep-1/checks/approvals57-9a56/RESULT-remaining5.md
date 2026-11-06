# 57 剩余五点：3个有效K，两项真实基线失败待修复

所有实际receipt Git身份固定 `721ae547d43d4a3b73355fa5969adfce592d52a5`；worker为完整9a56/M36源加冻结fixture。来源与当前集成9f024e的差异仅51 owner六个前端/测试文件，全部生产Rust、protocol、Gateway与fake字节未变，见 `current-applicability-9f024e.json`；不把sweep自己的产品工作树或旧全产品检查冒称当前集成。

| Scope | 原始结果 | 解释 |
| --- | --- | --- |
| replaced-rule / a03 | baseline PASS → KILLED → restore PASS | 去掉资源替换拒绝后实际派发一次，有限命令自然退出/Collected forced=false；对应业务断言失败。 |
| expired / a10 | baseline PASS → KILLED → restore PASS | 到期通知错指ToolCall而非Run，由同目标身份断言捕获；均零派发，真实Expired/NotStarted。 |
| provider-stopped / a11 | baseline PASS → KILLED → restore PASS | Provider取消后的通知错指ToolCall，由同目标身份断言捕获；均零派发，真实Stale/NotStarted。 |
| stale-record-failure / a08 | 未变异baseline TEST_FAILED | 真实Provider取消触发approval结束写入失败，Run记录gap并停止，但ToolCall持久状态仍Running、无结束时间。资源proof有效，零派发，没有给失败baseline运行mutant。 |
| expiry-record-failure / a09 | 未变异baseline TEST_FAILED | 真实到期触发approval结束写入失败，出现同样的最终Running事实；没有给失败baseline运行mutant。 |

后两项都是原产品的真实业务失败，不是变异K，不是编译/启动/超时失败。实际审批结束状态因合成DB trigger不可写，raw approval仍Pending及trace gap均忠实保留；不能伪造已持久化的审批结束。本次trigger只拒绝approval状态写入，并未对ToolCall结束写入注入故障；现代码的 `await_decision` 错误路径直接 `refuse_for_gap`，绕过 `not_started`；既已知从未派发，最终UI映射仍显示“执行中”是不实状态。需要fresh修复并对结果记录自身失败保持保守语义，不能将未决审批改成虚假成功。

所有新记录在 `runs/{scope}/`、`execution-*-root-1/`；`remaining-five-sequence-20261107.json`记录11个receipt、33份原始产物的核对及3 K/2业务baseline失败。所有输入前后稳定，默认捕获同目标诊断、实际资源完整、外层无信号/超时/额外回收；306+helper源已恢复。17:27:47 UTC核ps无Rust、target无handle后把窗口交给74，后续没有Rust。

本次当前余30 Fx+home1（57两点因基线缺陷暂不执行，56两、61二十四、55两及home1）。旧approved6、旧K/S/INVALID和所有原文件未覆盖；新失败不得被改写或追认为已经杀死。原TEST_FAILED计划phase仍为实际green baseline，不更名成先前从未执行的red计划。

TLS范围见 `synthetic-tls-authorization-20261107.json`：root发现既有本机HTTPS夹具生成临时CA/localhost证书后，向用户说明此前使用事实并暂停；用户明确允许本轮该合成机制后才继续a11及后两项baseline。授权不追认历史时点，不涉及系统Keychain/信任/应用签名/真实Provider。当前technical baseline结果按原始输入适用复用，没有因后来审批机械重跑或改原起止时间。
