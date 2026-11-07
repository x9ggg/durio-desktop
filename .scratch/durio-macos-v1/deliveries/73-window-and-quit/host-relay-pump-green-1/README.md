# Relay pump Join 候选

179 个输入的有效 RED 原件见 checks/relay-pump-red-1。实际清洁 Host 报告先于扣点 Join 返回，marker_kept=false、pending=None。释放同一真实任务后 Join Ok，Gateway/Hub 已按正常路径收束，再命中业务断言。

Relay 在同一登记锁内启动并保存真实 pump Handle。下一次登记会收集已经完成的 Join，保留错误。既有 memo 所拥有的 Host shutdown worker 移交已登记 Handle，在锁外等待，并在判断是否清 marker 前归入真实失败。cfg probe 只观察真实 registry 和同一 Join poll，业务测试原字节保持。

精确验证同例、无 probe 的普通 Relay 响应、原 caller 取消所有权和干净 marker 三项直接控制。普通响应沿现有真实 Relay 和合成上游，避免启用旧 RunManager Fx 的补救信号。覆盖范围为已登记 pump，accept/exchange 派生、其他 Join 与 final/force 留在后续。
