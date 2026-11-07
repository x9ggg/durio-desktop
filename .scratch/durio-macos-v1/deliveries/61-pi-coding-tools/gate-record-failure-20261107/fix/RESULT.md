# 61 修复候选交接

代码提交：`01b4ce0d593543a70d7c121e54b92dca05ebcc98`，tree `92a759eddfe13f7aabc253112587230b770158af`；基线 INT `49ef6d51b8747cd5f474fe06a66cb97a6af64c74`。分支 `codex/p1-fix-61-gate-recording`，worktree `/Users/nineofour/.codex/worktrees/durio-p1-fix-61-gate-recording/Durio-desktop`。本地候选，等待 fresh merger；61 未自关，未写 INT／47／76，未推送或合主线/GitHub。

真实 Pi write 的缓冲门控必要记录失败，现在先通过共享 helper 停止该 Run，再尽量保存已知未派发 ToolCall 为 NotStarted。结果/gap 再次失败保留原始错误，不伪造结束或重放。唯一生产行为改动是 `files.rs::buffer_gate` 的错误出口；共享 helper 函数体不变，只泛化注释。永久回归改用真实 Manager/Gateway/Pi/host write；资源观察为 cfg(test) 只读，正常 owned Child shutdown 后再做业务断言。

- 两个新永久用例在改产品前均有效 RED，最小修复后 GREEN；正常 gate、原停止控制和57 caller控制一起形成5项focused GREEN。七次179输入与实际raw/source/二进制身份见 [causal-audit-1](causal-audit-1.json)。
- 两个新 host-only profile，三个本票关注函数 CRAP均1.0，dryer0.8无候选；见 [coverage-quality-audit-1](coverage-quality-audit-1.json)。未声明未改大型方法达标。
- 安装的真实mutator：57既有共享helper同一位点，本次gate为原stale/expiry之后的第3scope，site增量0，新baseline→有效worker101→普通restore→project KILLED。worker实际多发第2请求并Completed，B/R上游1且Failed；所有resource proof有效。103.9078s小于deadline下界3799s，未以工具通用killed标签计K。见 [actual-mutator-audit-2](actual-mutator-audit-2.json)。r29旧caller字节retired，不算原位点新K；double维持GREEN/覆盖。
- 唯一正常代码提交hook完整 `pnpm check` PASS：Node367/48/125；Rust931 PASS、0 FAIL、25默认ignored。292产品文件与runtime22,004文件/609links/3metadata前后稳定；source/index/HEAD/raw完整。见 [full audit](normal-code-full-audit-1.json)、[Node reporter补充](normal-node-summary-1.json)。

实际普通 RED host为e8085c31…9ed1，focused GREEN/baseline为a3ebe6e1…6702a1，COV为2f9f2e91…df8e2，mutant为7012dc7f…ac3689，restore/full为141ca965…c813cf。R与B不同binary，源码恢复与普通库来源已分别绑定，没有“相同二进制”声明。各gzip、dep-info、Cargo源/manifest、编译期marker和raw均保留。

首actual空间拒绝发生在Cargo/CLI前；第一CLI worker因证据入口未显式物化而无receipt，属于INVALID。入口短检查与独立v2修正均保留，不把旧失败改称K；上级原始重开RED/空间INCOMPLETE也未改写。完整过程见 [LOG.md](LOG.md)、[README.md](README.md)。

Rust已在 [00:31:55Z](rust-release-normal-hook-1.json)释放，后续只有文档/归档。保留未整合worktree、私有runtime与短TMP身份供核对，没有删除他人源/原件或共享默认缓存。未做native/真实Provider/真实Keychain/默认开发数据/系统信任/签名/TCC操作，不构成P1整体接受；61原20中r29 retired后当前剩19（17行为点＋2尚未实际编译的控制）；旧20目录与历史描述保留，55/home-probe等其余测量仍归协调者。
