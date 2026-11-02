# 票 44 最终独立复审归档

日期：2026-11-02。评审基线 `2b06373699f9fee22ae0971888cc43e7e8690c49`，固定候选 `27e4a3271d5ef06230189bcea97c3fd9bb5b6f28`，分支 `codex/p0-44-pi-reply-trace`。范围为 F1（SP-R1／ST-R1）、F2（SP-R2）、相关回归与编号勘误；本文件归档已完成的两路独立评审结论，不是新一轮评审。

两位 reviewer 均使用全新上下文和同一份冻结材料，未读取对方结论，未修改候选。候选清单包含 103 个文件，审阅及收尾前核对均无哈希差异；源码可从候选提交与[原始冻结清单](reviewed-candidate.json)恢复，清单中的绝对路径记录当时环境，不要求临时目录永久存在。

## Standards

Reviewer：`/root/ticket44_f1f2_standards`。结论：通过，当前硬缺陷 0、可选 smell 0。

- ST-R1（原 P2）闭合：`apps/desktop/src-tauri/src/model_service.rs:35` 在拒绝前建立现有脱敏器，错误原因经过统一替换；拒绝策略不变。`run_manager/tests.rs:516` 覆盖 readiness 序列化、start_run 错误、无 Run 登记及零请求，符合票 44 的 UI／Gateway 凭证边界。
- F2 未发现规范问题：`relay.rs:549、584` 集中收紧 HTTP 与正文入口判定，分类仍为纯函数；原响应记录继续由 `finish` 保存，不因分类失败删除正文。符合 ub-mode 的 Boundary Discipline、最小修复及票 11 的真实结果保留规则。
- 勘误闭合：票 44 明确 SP4＝SSE event、ST1＝配置元数据、ST2＝path/query 与 event；保留原错误映射说明、稳定编号和提交证据。
- 旧 TDD 偏差、变异工具误报及补测并非先红后绿均如实保留，不计作本轮新增缺陷，不追认历史合规。

## Spec

Reviewer：`/root/ticket44_f1f2_spec`。结论：通过，本轮实现缺陷 0、可选建议 0。

- F1 闭合：拒绝原因先经凭证脱敏；`readiness.blocked` 与 `start_run` 使用该错误。拒绝发生在中继创建、Run 登记和派发之前，模型 ID 未被改写。符合“仍然拒绝，返回 UI 的数据不含已解析凭证”。
- F2 闭合：先要求 HTTP 2xx，再要求非流式正文同时具备 `object=response`、数组 `output` 和终止 `status`。三个原反例及独立缺失结构的反例均有回归；响应正文仍持久保存，正常完成、失败、中断和 usage 路径未发现回归。符合“其他对象与非成功状态不记为完成，保留收到的正文与实际状态”。
- 编号勘误闭合：SP4、ST1、ST2 对应关系准确，保留稳定编号、原错误映射说明及历史证据。

## 验证与适用限制

两路均核对固定候选，并读取 F1／F2 原始 RED 与最终 `pnpm check` 输出（137 项通过）；Standards 还核对 crapper、dryer、mutator 输出。结论来自源码与证据核对，不以执行者自评代替评审。未重跑全量测试、未新增实机观察、未修改文件。

已跑产品检查的最终代码提交为 `9725ddf1`；`27e4a327` 只增加记录。原始输出按字节归档在 [checks](checks/)，来源及哈希见[归档回执](artifact-receipt.json)。`mutator.txt` 保留工具原始报告；其中 `&& → ||` 的最初“杀死”是已披露误报，不能单凭该输出证明测试有效。区分用例于 `9725ddf1` 补入，手工复核与补测过程见责任票 Review fixes round 2，误报历史不改写。

自动重定向及最小结构校验是本轮保留的明确限制；已有取舍和历史 TDD 偏差继续适用，不新增 P1 或票 45／46 门槛。该独立复审结论本身不替代用户验收；用户随后要求「进行收尾」的本地接受与关闭另记在责任票 Closeout record。
