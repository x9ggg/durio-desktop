# 73 质量检查

[最终函数级记录](metrics-native-1/quality-3/function-delta.json)使用真实安装的 Crapper、原始 [Host 143 用例覆盖](metrics-rust-2/coverage-3/coverage-result.json)、[q3 App 真实 LLVM 计数与源行映射](metrics-native-1/quality-1/profile-binding.json)，及 [gen-ts 生成结果核对](metrics-native-1/protocol-coverage-1/result.json)。主应用只对字节相同的产品行采纳实际 Native 计数，测试壳路径/凭证隔离行不算产品覆盖。Cocoa 真实 CloseRequested、Hide、Reopen、ExitRequested 与 Exit 的产品行均实际命中：[计数](metrics-native-1/observed-1/actual-callback-hits.json)。没有从手工观察推断覆盖率。

- 本次 Rust 范围共 740 个可对照函数，221 个新增或字节不同的函数均低于 CRAP 10，最高 9.1（accept_new）。原生分派由 CC10 拆到 6，真实覆盖 100%；AppKit gate install 5.0，finish 7.5，真实生成器 3.0（100%）。Crapper 原始全文件阈值命令仍 exit 2：24 项基线同函数字节的原有高值完整保留，不能称整个文件范围达标。
- [DRYER 原件](metrics-native-1/quality-3/dryer.stdout.txt)使用阈值 0.8。当前仅报告两个原有 main.rs 薄 Tauri 调用包装的结构相似（与基线函数字节相同）。本次重复测试扣点与观察装配已按既有状态收拢。未为指标改动无关产品。
- Node [真实 C8、Crapper、Dryer 和类型检查](metrics-ui-5/)在最后 committing 保护修复后使用固定 Node，109 个相关测试 PASS；实际 CLI 单点 delete ! 在真实 Binding 行为失败，原输入复验 PASS：[比较](metrics-ui-6/run-1/compare.json)。此前已固定的编辑器 revision/Workspace/草稿竞态检查在各自来源适用，未用整体粗略覆盖替代实际行为。
- Rust 实际 Mutator 在 Lifecycle 完成时把 force || problems.is_empty 改为 &&，真实已发送的 held 模型尝试业务测试自然失败；源差异仅该操作符，且正常资源证明在业务断言之前完成。[有效比较](metrics-rust-3/run-2/compare.json) 使用同一实际 Mutator 编译的 worker 与原基线 worker，baseline/restore PASS，mutant KILLED。首计划错加 --nocapture，实际诊断到 stderr，比较 [INVALID](metrics-rust-3/run-1/compare.json) 原样保留；修捕获未新增编译。有限变异结果不代表穷举所有变异点。

Gateway 插桩首计划误列两个被标注 ignored 的子入口，原 [INCOMPLETE](metrics-rust-2/coverage-1/gateway-results/receipt.json) 保留；实际测试进程自然 exit 0、45 PASS/2 ignored。其余范围从同一绑定继续，未重复 Gateway；进一步运行只覆盖以前未执行的 pause、restart 和真实进程收束。q3 包是未配置模型的独立 Native 测量，不与 q2 的活动 Run/Job 场景拼接，不作为 Tier A 或签名验收。
