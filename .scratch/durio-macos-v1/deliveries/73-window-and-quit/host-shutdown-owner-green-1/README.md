# shutdown等待取消：最小结果所有权修复

原owner RED在checks/owner-red-1：真实Gateway正常OnTerminate、日志EISDIR、等待者被取消后，重复返回空outcomes/problems并误清marker。receiver状态仅诊断。只改Host既有shutdown memo为Idle/Waiting(受管Join)/Complete(实际结果)，首次take与任务登记在任何等待前同步完成；调用者借用Join等待，取消只释放memo锁，真实任务/结果仍归Host。任务自己的Join失败返回明确problem且不能清marker。其余原finish顺序/日志/持久记录/marker规则原样移入受管任务。

173输入原字节已保存，只有host.rs变化。当前切片不实现完整stop/final/cancel；后续原子提交接缝仍须真实两序验证。owner GREEN与5项实际直接控制覆盖Gateway日志、Supervisor日志、正常marker清理、marker写失败、历史未决marker。无full/native/commit。
