# 票 62 修正口径续跑日志

- 2026-11-06：从 0739be73 建独立树 codex/p1-fix-62-sweep，确认 Git 干净，读取适用约定、票 47/62、冻结续跑 2 与位点归属；本票保持 open。
- 复用本树 APFS 克隆的 target/debug；CARGO_TARGET_DIR 固定为本树绝对 target 路径，CARGO_INCREMENTAL=0，避免第二份冷编译。Rust 变异 max-workers=1、timeout-factor=60。
- 首先补 Review::accept 请求形状与 Review::diff 5 MiB 文本边界的正常宿主入口测试；原行为正确，测试先写，RED 仅对真实缺陷变异施加、原样归档。禁止原生宿主、默认区、真实模型、Keychain、签名和 TCC。
- 首次基线 boundary-baseline 因误加 `--lib`（durio-desktop 仅 bin target）为 COMPILE_ERROR，无测试运行、不算 RED；原始输出保留，修正 argv 后新建 boundary-baseline-2。
- 新增两项正常宿主入口回归的通过基线已保存；对 review.rs:184 `||→&&` 与 :613 `>→>=` 逐一施加真实变异，phase=red 均为 TEST_FAILED，canonical compare 均为 KILLED。源码按原字节恢复并 touch。没有生产实现变更，不把变异 RED 追认为历史 TDD。
- 已核对 review 冻结 20 个本票位点的原始输出哈希：18 个实际断言失败、2 个原存活；三份历史手工 K 样本回执保留复用。store/review 8 位点开始用安全监督器续跑。
- store/review 8 个工具 K 均核对为实际测试失败；首尾 65/187 手工 compare KILLED。batches:320 历史 K 本次手工 compare KILLED。run_manager:441 工具 K 实为 E0609 编译失败，手工 compare 同样 INVALID；不计有效杀死。
- 30 个本票位点最终为 29 有效 K（18 历史复用、11 本次）、1 INVALID、0 存活；所有生产变异源码已按字节恢复并 touch，记录 restored-product-sha256.json。接下来代码提交的 hook 同时验证恢复后完整当前源码。
- 最终正常代码 hook 首次 FAIL：desktop 702通过/1失败/16忽略；唯一 Gateway 收束诊断为 OnTerminate+Unconfirmed(PermissionDenied)，期望 OnTerminate+AfterKill。新 Review 测试均通过。完整输出保留；不归因偶发、不重跑含无限 TERM-忽略夹具的 hook。
- 首失败后只读盘点967个PPID1/648可见cwd，无本树 cwd/可执行匹配，未发信号。读源码发现59严格观测语义与Gateway消费者确认遗漏的关联，已交协调者；没有改Gateway。
- 协调者要求暂时交回槽位：保留已暂存测试、原始文件/证据/热target，等待59独立修复整合后唤回补正常hook与提交。当前HEAD 0739be73e6ad2529ddca60a852e1d3b84aa316ff，index tree 17cef937764487c31f7bb30ddce6bb9ba290aea9；未产生新提交，票62仍open。
