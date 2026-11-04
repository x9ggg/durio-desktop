# 68：判断完成、复用证据与有限修复

ID: 68
Type: task
Status: ready-for-agent
State: open
Assignee: Claude Code 本地会话（2026-11-04 起由 P1 剩余票协调者派发 implementer 子 agent；分支 codex/p1-68-verification-and-bounded-repair，自集成分支 codex/p1-remaining 认领提交起）
Blocked by: 63, 67
Parent: 47
Stage: P1
GitHub: none
GitHub last known: not-created
Sync: pending（仅本地发布；恢复后按真实映射同步正文、父子及阻塞关系）
Updated: 2026-11-04（认领实施）

父规格：[47：P1 创建并运行](47-p1-create-and-run.md)。沿用其已确认范围、领域契约、验证规则与授权边界；编号为本地编号。

**What to build:** 区分需求未覆盖、零测试、skip 和基础设施失败；输入变化使证据失效，自动修复遵守有效限额和停点。

**Blocked by:** [63：按检查点拒绝与恢复改动](63-checkpoint-restore.md)、[67：生成并执行 Verification Plan](67-verification-plan.md)。

## Acceptance criteria

- [ ] 每次完成判断按当前必需条件重新核对，需求未覆盖、必需检查未验证／失败／skip 时不能显示完整通过；Run 结束、VerifyReport 与改动接受分别显示。
- [ ] 文件、方法、依赖、配置、环境或需求相关变化使相应证据失效；仍适用的确定性结果可以复用，恢复生成的新版本也重新判断。
- [ ] 自动分析／修复只在既有授权和有限、可见、可调整的有效策略内推进；次数、期限或其他既定限额不因重试／新请求重置。
- [ ] 达到限额、无有据进展、未知副作用、需要扩权或改变目标时停止相关步骤并说明下一步，不反复运行同一无效检查。
- [ ] 用户可以明确带缺口结束自己的任务，报告保留缺口；该决定不能豁免 durio 的 P1 阶段门槛。
- [ ] 验证有效证据复用、相关输入变化、恢复后失效、假通过和修复停点；沿用责任票默认值，不新增性能表或测试数量配额。

## Scope and verification

只补 Task 完成判断与任务内修复，不建设 Evals 或自动目标扩张。

验证沿用[父规格的 Testing Decisions](47-p1-create-and-run.md#testing-decisions)与[18 行验收映射](47-p1-create-and-run.md#18-行验收映射)；本票通过只证明本切片，不自动宣告整个 P1 通过。领域依据：[票 12](12-verification.md)、[票 9](09-file-git-recovery.md)、[票 20](20-workbench-prototype.md)。以现行决议为准，原型与旧记录不覆盖父规格的收口顺序。

## Comments

- 2026-11-03：用户确认 29 张纵向切片后，本票作为 47 的子票在本地发布；标题、范围与直接依赖沿用已确认方案。未认领、未实施、未提交、未推送或写 GitHub，父票 47 保持不变。
- 2026-11-04：票 63 交接（协调者登记）：恢复记录在 `checkpoint_restore`／`restore_item`，恢复写入经 `WriteCoordinator`，来源 `ChangeSource::Restored`、`BatchReview.restores`；恢复前的接受即使内容相同也不再生效。本票须让恢复生成的新版本使相应 Verification 证据重新判断（票 63 第 4 项的 Verification 部分由本票承接）。
- 2026-11-04：票 61 交接（协调者登记）：Pi 编码循环的工具为 read／write／edit／ls／grep／find／bash，均经宿主边界（`gate.tools` → `prepare_tool` → `run_tool` → `answer_tool`），逐步记录在 `tool_step`；验证命令应经同一 bash 工具与 ExecutionGrant／Seatbelt／审批路径执行，结果与 ToolCall 关联；Gateway 不访问文件系统、不执行项目程序。
- 2026-11-04：票 67 交接（协调者登记）：每份证据存检查开始时的 `inputs_blob`（路径 → 磁盘版本清单），以 `verification::manifest(root)` 取当前清单逐文件比较判断失效；`result.changed_during` 非空表示检查期间输入变化、覆盖版本不确定；证据另关联计划版本、条目 key、检查时必需性、环境描述与需求来源（见 `deliveries/67-verification-plan/README.md`「给票 68 的数据形状」）。67 按改动影响选择只看最近一个 Run 的 Change Batch，Run 之间用户保存的改动不在批次内——本票失效判断须以清单比对兜住。
- 2026-11-04：前置 63、67 已关闭，认领实施；本票分支 `codex/p1-68-verification-and-bounded-repair`。未推送、未写 GitHub。
