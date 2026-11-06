# 53 baseline.rs：阶段快照2

候选1d17fb81，执行HEAD9f9551317f76a5b96f3dc8b5694d232bce97dfb8；57-test基线PASS。范围为baseline/write_lease、审阅/恢复、store::batches与对应7个RunManager真实入口。完成11/17，分类{'TEST_FAILED': 10, 'SURVIVED': 1, 'RUNNING': 1}。

| 位置 | 变异 | 结论 | 函数 |
| --- | --- | --- | --- |
| `baseline.rs:179` | `> -> >=` | SURVIVED | `file` |

179的>→>=与票09明确“单文件>50MB才不纳入”相反，恰好50,000,000字节边界未被现有57测试捕获，已交协调者。其他新增存活先记录，不重复施加已分派位置。

本批测试范围与旧全量desktop命令不同；保留精确scope，不将本记录冒充所有消费者或P1验收。原始diff/输出路径见JSON。
