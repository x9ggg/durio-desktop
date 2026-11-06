# 51 owner 修复的质量范围

当前实际全前端覆盖率为 [14-final-frontend-coverage](checks/14-final-frontend-coverage/receipt.json) 的 353/353 PASS，LCOV 与摘要已复制到 `checks/14-final-frontend.lcov.info`／`14-final-frontend-coverage-summary.json`。没有使用旧覆盖率冒称新源已测。

实际 [crapper](checks/14-final-crapper.txt) 对完整 `editorView.ts` 使用这份覆盖率，最高 `carry` 9.6；本轮改动函数最高 `resolveHostGate` 9.3，其余均 <10。[dryer](checks/14-final-dryer.txt) 在 0.8 阈值对产品控制器与新 Node fixture 无候选。Rust 没有新生产函数；只新增跨层回归及测试支撑，工具实测新测试 CC 2、Node 调用 helper CC 1、两种请求的 match dispatch CC 3；没有采集 Rust 插桩覆盖率，不声称测得 Rust CRAP。

有限实际 [mutator 最终](checks/14-final-mutator-auto.txt) 针对受影响的 owner／选择条件共 15 点，全部 KILLED。它不是全文件 375 候选都已执行或整个 P1 变异充分性的声明。首轮 [14 KILLED／1 SURVIVED](checks/12-mutator-auto-1.txt) 保留；其 `saveAll` 返回 true 存活暴露同一次选择里第二 buffer 被关闭重开后的门控遗漏。新行为测试原产品即 PASS，补测后原位点被杀，未制造产品缺陷 RED。

[手工第一轮](checks/manual-owner-1/summary.json) 在普通独立源码副本记录先行 PASS、16 个单点真实失败、同一失败用例诊断 compare KILLED，最终恢复 PASS；产品源码从未被该运行改写。后续将 SaveAs 的采用检查提炼到 `saveAsChange` 并补新编辑保护，因此不把第一轮整文件 SHA 冒称当前：15 个仍适用点按函数精确文本 SHA 复用（[audit](checks/final-source-audit.json)）；旧 SaveAs 点不复用，而由 [当前两点](checks/manual-save-as-1/summary.json) 对选择失效与新编辑保护另取先行 PASS／有效 KILLED／恢复 PASS。当前适用手工结论为 17 点；每份报告保留 `killedBy`，只以同目标断言失败为据，不把外部工具标签当证明。

所有编译／启动／计划错误、最初无效另存夹具、SURVIVED 及修正后新记录均保留。没有 Rust 覆盖率大构建、完整 target 复制或历史证据清理。
