# 捕获工作停止及动态实际刷新

三项真实RED在checks/full-stop-{run-tool,held,cancel-epoch}-red-1，同174字节与worker eb7bcc…58620e，均正常资源清理后在捕获Run缺stop事实失败；无expiry91/编译/资源/timeout故障。只改Host及私有quit::Targets：每个work target随捕获资源保留parent Run ID；同Lifecycle受理锁先取快照并释放Store，再停止当时active Run，原Terminal/Job按原instance停止。Provider取消/命令停止/relay关端点沿已有stop_run，不伪造已发送Attempt结束，不新时限。等待仅按原身份读真实Run终态、Tool实际结局/collection与Attempt实际终态/响应记录，缺行/未知/Pending保持未决；cancel后旧continuation不重新枚举或停止新对象。owner memo原字节保留。

3同例GREEN及直接受影响原控制：review Run/Tool与Attempt不stop；Job确认实际stop/wait但不stop已完成来源Run；Terminal旧/新epoch取消隔离；Unknown与72-A已释放历史投影不退化。只做首候选artifact list，不机械复跑旧12Admission/owner日志全套。无full/native/commit或final/allJoin完整性推论。
