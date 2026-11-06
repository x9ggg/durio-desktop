# 方案修订记录

- 恢复任务只准备有限fixture与home解释，75 fullhook占用Rust窗口；本轮没有运行Rust／测试／mutant或应用任何产品diff。
- 初始静态提议把Child所有权的kill_on_drop与裸PID清理一并列gate，拟Node租约与测试析构改写。协调者明确澄清前者属于原授权正常生命周期、生产launch策略须保留，后者才是本轮gate；立即撤销该提议，未应用、未编译、未执行。旧draft原字节保留在fixture13-plan-90a9并标记禁止应用。
- 按澄清重新生成最小方案：Child策略保持原样；仅测量副本移除Fx两条额外裸PID清理；普通Turn先取事实、正常shutdown，随后核对空Tool／Terminal与无存活登记fake，再断言。首个pilot不扩大到审批、FIFO、暂停、终端或其他46点。
- 账户查询只读取UID501的pw_dir=/Users/nineofour，未访问返回路径；静态逐项区别账户字段、canonicalize元数据与ls目录访问。测试home参数改为自建临时对象，生产方法体不变。
- 两个主diff只通过只读Git apply-check和静态语法／原函数体检查，Rust类型及行为尚未验证。整理后本地提交、回读归档，交READY让出slot，等待root审阅和最终freeze／Rust窗口。
