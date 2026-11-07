# 51／73 受影响代码质量

- [Node 149 项](checks/node-green-4/receipt.json) 的 V8 LCOV 用于 [Crapper 前端原件](checks/quality-node-2/crapper.txt)。后续仅加强一条最终参数断言，已由精确变异基线验证；生产代码未变。25 个变化函数全部 <10，最高 `resolveHostGate` 9.797。[逐函数适用性](checks/quality-node-2/changed-functions.json)按 AST 所定位原文核对最终合流；原有未变动的高值不计入本改动结论。
- 实际 [LLVM 插桩](checks/rust-coverage-build-2/receipt.json) 仅重编 desktop 测试目标，107 项通过、5 个既有 ignored；[实际二进制／profile／LCOV 哈希](checks/rust-coverage-final/artifacts.sha256)。[Crapper Rust 原件](checks/quality-rust-final/crapper.txt)和[逐函数适用性](checks/quality-rust-final/changed-functions.json)确认 47 个变化函数全部 <10，最高 `before_overwrite` 9.0。整文件原始输出包含未变动 Tauri 高值；未冒称 Tauri App 回调在 Rust 测试中命中。
- [Dryer 0.8](checks/quality-dryer-final/dryer.txt) 仅列出两处原有薄查询包装。首次发现 `finish_quit`／`force_quit` 宿主重复包装已合并成单一最终宿主入口；两种 Tauri 动作仍分开。
- [Mutator Node owner 位点](checks/quality-mutator-node-1/probe-owner/result.json) 颠倒实际归属比较，精确跨 Workspace 用例捕获；[退出位点](checks/quality-mutator-node-1/quit-discards/result.json) 颠倒明确丢弃选择，真实退出控制器提交丢失授权清单，精确断言捕获。原生产字节已恢复。两项是实际 AST 变异与比较，不是全量变异结论。
- [Mutator Rust 修订位点](checks/rust-mutation-cas-result.json) 实际把 `discard_current_draft` 的不等变为相等，真实 Host 过时修订行为用例捕获。原字节恢复，变异执行文件和原件摘要冻结；同输出路径的基线执行文件后来由变异覆盖，未将后来的 SHA 归给基线。
- 另见[最终交出窗口](late-write-boundary-1/README.md)：正确平台链接后 59 项受影响 Rust 插桩通过、1 项既有 ignored；41 个运行时变化函数最高 CRAP 8.011，独立实际协议生成器 3.0，前端变更函数最高 6.0，Dryer 0.8 无候选。精确变异绑定真实通过和真实失败执行文件，捕获错误复用旧模型许可。最早链接到 q1 平台壳的覆盖／变异材料保留为历史，最终结论使用重新绑定的证据。
