# 72 最终独立 merger 核对

票树 `3492eec65a96938b1427e5ba2f2588b70020f075` 吸收集成 `498c764e583f77412498b5899bcb25b0d0b0bf39`。唯一冲突为 `issues/72-crash-reconciliation.md`，保留票树全部原文及集成新增的历史首 RED／未 FF 阻塞记录，再追加当前结论。README／SYNC 与集成源相同。

## 独立核对结果

- Standards（fresh merger 本地聚焦核对）：0 项阻塞发现。复用既有持久 writer 查询，改动仅 `review::batch_changes` 与 `Restore::selected`；没有额外状态、迁移、协议或解除策略。
- Spec（同一 fresh merger 本地聚焦核对）：0 项新产品缺陷。实际 `writes.acquire` 在 Pending 的连续三次 Host 重开中保持；历史 result 不能使 Review 展示、Diff、文件／整批接受通过。Restore 保留 StopPending／WriterActive 优先级，缺内存 lease 的真实入口安全 NotSettled，拒绝不写盘、不记恢复。真实已正常退出的自有进程组经 Host 核实后，三类 writer 可审阅、接受与恢复。
- 不复活旧授权的原生证据仍限双 data/cache 守卫的隔离 debug Tauri 壳；旧规则快照保留、当前删除和审批 stale 生效、明确发送生成同 Task 的新 Run。没有重跑 GUI 或扩大证据范围。
- 75=v33、72=v34；前 33 条与集成原文相同，72 SQL 与原产品 `133309bc` 相同。完整 hook 中真实 `CoreStore::open` 的合成 v33 fork 拒绝／回滚／快照用例通过。
- 53 基线实现及测试与 `6f4664c6` 原字节相同；62 输入校验与版本边界未改，review.rs 在 `219485b3` 后仅增加结果捕获／读取的持久 writer guard；未合入 63 独立测试准备。

## 检查复用与新检查

`source-evidence-audit.json` 证明本轮合并后 `.scratch/` 之外的跟踪内容与产品 `593148ee4e3ad4715edf36e6ed3f459da1c35937` 全部相同。最终 5 联测、58 契约的 242 份输入逐一匹配当前候选且运行期间稳定，复用对应 PASS 与完整正常 hook（desktop Rust 752 PASS／18 ignored，其余 workspace 零失败）；3 项诊断绑定 KILLED 的比较回执及原始产物哈希已核对，不重复变异。前两条局部 GREEN 早于后续 Restore／测试补充，保留为历史过程，不当作最终候选的精确输入证明。

已有 729 份本票交付文件全部保持原字节；87 份原始回执的 plan/stdout/stderr 哈希均匹配，包含 45 TEST_FAILED、1 RUNNER_ERROR 与1 COMPILE_ERROR，未覆盖首次失败。复核脚本首次只读断言错误地要求每条历史局部 GREEN 都匹配最终输入，发现上述预期漂移后改为只复用最终 5／58 契约与完整 hook；这不是产品检查失败。

本轮新增检查为受维护 Markdown 和正常提交 hook（合并只含文档／归档，hook 应选择 documents only），原始输出在同目录归档。合并与归档提交哈希、暂存树和 FF 结果见后续 `hook-result.json`／交接记录。

## 未决项与边界

72 State=open；A/B 仍待用户，未选择默认、未实现解除或自动超时释放；73 继续阻塞。原生误启动曾使真实默认开发数据区从 v7 迁移至旧票 72/v33 并生成快照，完整影响仍未知，未读取、枚举、修复真实目录；合成 fork 测试不解决该事故。此轮没有 GUI、真实模型／凭证、Keychain、签名、TCC、远端、推送或主线操作，没有回收工作树／target。

Standards：0 阻塞发现；Spec：0 新产品缺陷，72 A/B 用户决策与后续真实候选验收仍未完成。

- 新检查：`pnpm docs:check` PASS，6份受维护文档通过；`git diff --cached --check` 仅对从集成吸收的原始 stdout 报 EOF 空行／尾空格，原字节保留。排除交付原始材料后的受维护内容差异检查另行记录。

- 正常本地合并提交 `abbde65dfd7e1376950aab9edc420eb54adf559a`，两父3492eec6／498c764e；提交前暂存树与提交树一致，正常 hook PASS／documents only，原始输出 `pre-commit.txt`。产品与593148ee相同，没有虚假coauthor。接下来仅归档本段／原始hook和交接记录，再由integration执行FF-only。
