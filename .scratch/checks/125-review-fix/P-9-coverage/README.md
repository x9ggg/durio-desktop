# P-9 补充用例

行为已在 P-9 提交里实现，这里只补自动化覆盖，因此没有 RED：

- 启动时调用 clear_staging（`host::tests::the_start_clears_export_staging_left_by_an_interrupted_export`）；
- 改名报 EXDEV 时转为复制。`publish` 改为把改名函数作为参数传进 `publish_with`，用例注入跨设备错误（`trace_export::tests::publishing_across_volumes_falls_back_to_copying_the_scanned_package`）。

第一次运行因漏导入而编译失败，那次记录没有保留。
