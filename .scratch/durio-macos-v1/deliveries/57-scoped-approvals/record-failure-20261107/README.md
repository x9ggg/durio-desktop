# 57 审批结束记录失败留下虚假运行状态

两项未变异baseline通过真实Manager→Gateway/Pi→本机合成HTTPS服务触发：Provider取消、审批到期分别到达临时库的approval状态更新。仅该更新被真实SQLite trigger拒绝；Run记录对应gap并停止，命令从未派发，却在正常Fx shutdown后的最终CoreStore中留下ToolCall Running、ended_at=None。当前 `runView.ts::toolStatus` 将其显示为“执行中”。

[stale原件](original/stale-record-failure/receipt.json)及[expiry原件](original/expiry-record-failure/receipt.json)均为实际phase green的TEST_FAILED；同一目标的NotStarted业务断言失败，资源proof完整、零派发、无在途Attempt/Terminal/残留登记fake，外层无信号/超时/额外清理。不将其改写成未实际执行的RED计划，也不拿失败baseline跑a08/a09变异。所有原始字节及来源SHA见[source-binding](source-binding.json)。

生产Rust/protocol/Gateway/fake与当前集成9f024e未变；当前差异仅51 owner六个前端/测试文件，不参与本审批入口。冻结fixture真实来源和全部三项新K/两项失败原件仍在独立sweep树，归档候选d1e56df9251d424dd0cb1ce68976332e17f01f1d尚未整合；本目录只保存两项重开依据的逐字节副本。

源码直接原因：`await_decision` 的decision或end_approval错误直接 `refuse_for_gap`，没有走已知从未派发的 `not_started` 持久化路径。fresh修复需保留先阻止新派发、真实gap和无法写入审批结局的原事实；对相关首次登记/读写错误按实际可达范围核对。记录ToolCall结果自身再失败时也不得伪报记录成功或已清理，不通过忽略错误/改fixture期待来消除失败。

本次没有权限扩大或实际命令越权执行。57按用户要求重新打开，原关闭与证据保留；依赖工作可继续独立部分，但相关技术交付在修复整合核对前不再视为完整。临时TLS测试证书已经获得本轮专项授权，不含系统信任/应用签名/真实Provider/默认数据区操作。
