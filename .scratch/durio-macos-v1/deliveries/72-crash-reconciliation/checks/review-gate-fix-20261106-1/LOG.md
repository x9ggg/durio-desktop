# 72 历史结果与未决 writer 的读取门禁补修

- 接手 HEAD `5ef5c92b9802b97982c8fe62f16dc4f696ced638`；index 空，唯一代码差异是既有 98 行真实 RED，原 final-merge-20261106-1 未跟踪证据完整保留。
- 已读 AGENTS、issue-tracker/domain/research/testing、主题当前状态、72 与 62/63 契约、ADR 0001 及 ub-mode/tdd。仅本票分支写入，不操作默认应用数据区/GUI/真实模型/Keychain/签名/TCC/远端。
- 首 RED 沿用 final-merge-20261106-1/prior-result-review-red：真实 Host::start、实际写锁和 Review::batches/accept；TEST_FAILED（Accepted, 1接受行, 1文件）。不把旧完整 hook 当作新风险已覆盖。
- 根因是 batch_changes 只凭 result 存在推断已收束；计划复用现有 batch_has_unsettled_writers。Restore 已有 StopPending/WriterActive 拒绝顺序保留，selected 对共享读取 None 安全拒绝 NotSettled，拒绝前不写盘不留记录。
- fresh 首跑 RED 为 prior-result-red/TEST_FAILED，命中同一真实缺陷；在 batch_changes 结果存在后复用 batch_has_unsettled_writers，未决时不产生可审阅改动，历史 result 元数据保留。
- shared guard 的首 GREEN 已通过。扩展 ToolCall/Run终端/Job 的 Exited+Pending 历史结果联测，覆盖文件与整批接受、Diff、真实恢复拒绝及零副作用。
- restore-prepare-red 首轮有效 TEST_FAILED：新 WriteCoordinator 下真实 Restore::restore 在 selected.expect panic（不启动Host/GUI）。将该 expect 改为 None→NotSettled；原 StopPending/WriterActive 优先级与实际占用不变，供票63后续合并核对。
- restore-prepare-green PASS。补入真正空组正例：自有 /usr/bin/true 正常退出并 wait，Host 恢复核实 ToolCall/Run终端/Job 收束；旧结果身份/时间不变，随后真实展示、Diff、整批接受与恢复可用。此正例是实现后补的边界验证，不冒充首RED。
- prior-contracts-green 5/5 PASS。mutator 对新增 guard/let-else 扫描 0 个可自动变异点；将用独立常规文件副本的定向手工变异补足。为避免历史未插桩热缓存冒充当前覆盖，仅清本树可再生workspace构建，保留依赖缓存后取 LLVM 覆盖。
- contracts-coverage PASS：58通过/3既有helper ignored，包含 Review、Restore、重启与真实受限Pi批次入口；新产品/测试源码前后hash稳定。覆盖报告归档 coverage-lcov.info；crapper 触及函数 batch_changes=6.0（100%）、selected=5.0（95%），本轮触及函数均<10；dryer 0.8 无重复。指标单独写本轮 metrics 根，没有覆盖旧 .metrics。
- 定向常规文件副本变异：移除读取guard、取反guard、还原Restore panic三个点均由同一参数范围/环境/基线和归属诊断证据比较 KILLED；无超时/信号/强停。恢复副本后5/5 PASS，实际产品源码hash未变。
- 收尾差异核对：既有633份72交付文件逐字节不变（含事故、无效/首次失败、final-merge首RED）；Gateway/store recovery/迁移/协议/README/SYNC均与接手HEAD原字节一致，新迁移0，75=v33与72=v34不动。
- 正常产品提交593148ee4e3ad4715edf36e6ed3f459da1c35937，完整pnpm check PASS：desktop Rust752通过/18 ignored，其余workspace零失败。pre-commit-1原始输出与hook-result核对暂存树/提交树、源码hash一致，无虚假coauthor。
- hook后仅补本票RESULT/issue72与证据归档，产品源码不变；既有633份记录再次逐字节不变，PPID1+完整本树路径审计空，无信号。确认本轮副本源码已恢复、工具已自然结束，删除仅本轮自建的可再生6MB常规文件副本与临时metrics根，raw diff/receipts/LCOV/edn已保留。
- 最后受维护票72文档格式与检查PASS；handoff-state记录产品SHA/源码hash/63共享变更/未决项。后续记录提交正常hook只检查文档，原始输出保存在本树target/t72-review-records-hook.txt；由新merger最终核对FF，72仍open，73前置不解除。
