# 票 48 独立复审

固定范围：a2672fa7f0d2e72a0fd1a8977a4509509c2e7bd8 → 4baa82412797321b0add237dc810fd04f10f364b。产品代码候选 900f8f2b5c68379fb8d7a2acd92b7ad9fd0b6b9a。分支 codex/p1-48-upgrade-snapshot，开始与结束均干净，216 文件哈希无漂移，父票 47 不变。Standards／Spec 两路全新上下文独立只读评审；主审回读探针和归档，并检查三张 PNG。

## 当前发现

1. P1，STD-48-01 / SPEC48-01：data_area.rs:110–115 的 write_marker 先 set_len(0)，再写新值。已有异常标记在截断后、写入前若强杀或写入失败，重开把空标记识别为 Clean，startup.rs:109 跳过 quick_check。合成损坏库在该交错后得到 Ready { integrity: NotRun }；同库独立 quick_check 报 malformed。违反票 48 的异常标记与核对要求、票 19 Q13 及 ub-mode 崩溃幂等原则。闭合：标记切换不能抹去异常依据；覆盖切换窗口中止/失败后重开，损坏库必须拒绝。修复时同时保持锁文件的单实例排他性。
2. P2，STD-48-02 / SPEC48-02：startup.rs:54–56 把已完成 inspect/protect 后的 open_writable 失败折叠为 Unreadable。可读不可写旧库已经有核对通过的快照，但报告丢掉完整性、版本和快照依据，startupView.ts:68–69、107–110 展示核对/快照未进行。违反票 48“诊断说明实际完成到哪一步”。闭合：表示真实失败阶段并保留已完成事实；用只读旧库且 backups 可写验证宿主报告和 UI。
3. P3，主审 DOC-48-01：交付 README:32 的“场景与所见”将 /ws Workspace 与 hi→reply Run 归到 48-01 截图；实际 PNG 只到 Workspace 标题，没有展示这些值。将图注限定到可见的升级/快照/Gateway，其他事实引用实际回读或自动测试。非阻塞记录问题，无需重新实机运行。

## 探针与检查

- Spec 强杀探针只在临时 data_area.rs 副本 set_len(0) 后插入闸门；SIGKILL 后以未改候选源码重开。使用合成 schema v1；不是一次完整 UI/真实用户库实验。原始结果：/var/folders/2z/sxns83r94vl0_5wj2vtzwf800000gn/T/durio48-spec-ml929gs6/marker-loss-result.json。
- Spec 只读旧库结果：/var/folders/2z/sxns83r94vl0_5wj2vtzwf800000gn/T/durio48-spec-ml929gs6/readonly-old-result.json。
- Standards 独立临时中止/只读探针：/var/folders/2z/sxns83r94vl0_5wj2vtzwf800000gn/T/durio48-standards-wkfh23n9/probe-r2.stdout；UI 投影 readonly-view.json；注入与源码身份 metadata.json。首次探针自身 unwrap 错误保留，不冒充有效复现。
- 回读 20 份既有 receipt、60 个原始产物哈希均匹配；最终 pnpm check 回执为 PASS/exit 0，75 个输入与当前候选匹配，253 项通过。另一个 ignored 是由父用例显式启动的强杀子进程夹具，不是漏跑目标。
- Rust 12 项、TS 6 项 RED 与后续 GREEN 已归档；首次 hook 失败和被覆盖中间度量输出的缺失无法补证，不由复跑追认。
- 三张截图 hash 与索引一致；48-01 图注范围需修正。未重跑全量检查、未启动真实应用/模型、未读真实数据/凭证、未清理现存进程、未改仓库或索引。

## 结论

当前不建议接受票 48。两项产品缺陷应修复；已披露不构成豁免。完整恢复产品、清理策略及完整 P1 启动链不在本轮额外升级为阻塞项，不据此宣称后续阶段已完成。

Standards：2 项，最高 P1；Spec：2 项产品缺陷加主审 1 项 P3 记录问题，最高 P1。两轴的产品发现对应同样两项缺陷。票 48 保持开放，评审不等于用户验收。
