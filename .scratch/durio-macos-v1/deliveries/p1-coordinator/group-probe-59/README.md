# 票 59 进程组收束的首次失败记录

在隔离目录从 `0280ecfd` 提取 `crates/platform`、`Cargo.lock`，以单包 Cargo workspace 运行一个定向用例。与产品提交的差异全部位于现有 `cfg(test)` 夹具，见 [probe-test.diff](probe-test.diff)。[实际检查计划](red-plan.json)运行了 [RED 回执](red-receipt/receipt.json)中的一个用例，断言收到 `Collected { forced: false }`，而模拟进程仍在。没有信号、真实进程状态查询或默认应用数据访问。使用的是隔离提取副本，其 Git 身份以本记录与 diff 为准。
