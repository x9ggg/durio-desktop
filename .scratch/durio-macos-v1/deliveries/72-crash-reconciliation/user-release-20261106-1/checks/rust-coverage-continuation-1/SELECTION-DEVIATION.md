# 范围偏差：不可复用此 driver 进行定向补测

原计划只补工具存储实际模块和后续两个未运行 scope，不重跑已经通过的 84 项。实际 driver 采用 `store::tests::`，但事前只从全局 `--list` 用 Python startswith 推导目标，没有以同一个 Rust filter 实际 list 核对。libtest 的子串匹配同时命中了 `restore::tests::` 和 `blob_store::tests::`。

第一组实际 42 PASS/1 ignored，后两组各 1 PASS：预期 21 项均已命中，但重复执行 20 项已通过的 Restore，另多执行 3 项 BlobStore。这违反“不重跑84项”的范围约束。没有用后续测试重跑追认或掩盖；原 plan、scope、driver-at-run.py.snapshot、源码/hash、stdout/stderr、profile 和 receipt 原样保留。对外首次“21补测、合计105”的计数已明确更正。

实际总数为 128 次 PASS 执行、108 个唯一 PASS、6 个唯一 ignored helper。105 个预期唯一用例仍为有效结果；重复和额外用例明确列在 `../rust-coverage-merged-1/combined.json`，不将重复数当覆盖增长。原第一轮 outer RUNNER_ERROR 也不改写。

今后定向执行使用完整测试名及 `--exact`；执行前以相同完整名/flags 做实际 `--list`，执行后断言实际集合完全等于计划。多名逐名 exact，不用 Python startswith 模拟 libtest 的选择规则。新的 signal-audit-exact.py 按此约束编排，尚待独立授权窗口执行。
