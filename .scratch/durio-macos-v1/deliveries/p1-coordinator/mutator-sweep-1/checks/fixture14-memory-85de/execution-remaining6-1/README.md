# 余 6 个纯内存位点执行回执

本段只执行 accepted 正常 baseline、m05–m09 五个单点、busy 正常 baseline、m10 单点，以及 accepted／busy 两个 scope 的最终恢复检查。执行 HEAD 全程为 `ea4327c8947257fa1a65a7563f3c5740a38ca902`；产品候选为 `85defb3ad6492353170bc7bbddfbba4379a80fb9`。

`preflight.json` 核对所有源／fixture／wrapper SHA、共享 target 无其他使用及可用空间 ≥5 GiB；每次运行前均保留空间门槛。各点实际 diff SHA 与原准备 diff 一致，finally 原字节恢复并 touch；每次恢复 SHA 单独保存。

m07 按协调者本段 m05–m09 的 accepted scope 授权使用新 accepted baseline，预先指定原 fixture 已有的 `a second step cannot overtake the current one` 断言。`execution-site-selection.json` 保存该选择；旧 m07 refused 映射和 compare 计划保持原件，没有改 fixture 或产品，也没有用不同 argv 的 baseline 比较。

六个 mutant 全部真实 TEST_FAILED，compare 均为 KILLED；指定诊断来自各自唯一失败测试。每个 scope 的 baseline／mutant／恢复 argv、inputs、精确测试与环境相同。各自 `.review.json`、`.compare.json` 及 `../runs/` 的原始 receipt／stdout／stderr／report 保留。

accepted、busy 正常 baseline 均 PASS，最终两 scope 恢复均 PASS；最后结束 `2026-11-06T09:58:11.688Z`。所有运行均为 command_complete，signals_sent=0，无 timeout、signal、输入漂移或额外清理。全部源树产品与 worker fixture SHA 恢复匹配，随后已正式释放 Rust 窗口，不再运行测试。

全 10 点汇总见 `../RESULT.md` 和 `../memory10-results.json`。`source-applicability.json` 固定记录所检查的集成 tip 与 source59；其三处目标函数和十个 token 均相同，只作对应源码适用性说明，不宣称在 source59 上另跑 Rust。m11 与四个旧 compile INVALID 保留；普通 Turn pilot 和其他集成范围未执行。
