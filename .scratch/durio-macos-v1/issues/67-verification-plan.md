# 67：生成并执行 Verification Plan

ID: 67
Type: task
Status: ready-for-agent
State: open
Assignee: Claude Code 本地会话（2026-11-04 起由 P1 剩余票协调者派发 implementer 子 agent；分支 codex/p1-67-verification-plan，自集成分支 codex/p1-remaining 认领提交起）
Blocked by: 61
Parent: 47
Stage: P1
GitHub: none
GitHub last known: not-created
Sync: pending（仅本地发布；恢复后按真实映射同步正文、父子及阻塞关系）
Updated: 2026-11-04（认领实施）

父规格：[47：P1 创建并运行](47-p1-create-and-run.md)。沿用其已确认范围、领域契约、验证规则与授权边界；编号为本地编号。

**What to build:** 从需求和项目材料发现检查方法，展示来源；执行结果绑定实际版本、环境、输出及退出事实。

**Blocked by:** [61：Pi 完成真实编码工具循环](61-pi-coding-tools.md)。

## Acceptance criteria

- [ ] 从当前需求、说明文件、README、项目脚本与配置生成可查看、可调整的 Verification Plan，显示方法来源及必需／补充关系；不为每个任务增加计划审批。
- [ ] 依据改动影响选择检查，经同一授权、隔离与文件保护路径执行，项目脚本或报告不能修改权限和验收规则。
- [ ] 每项证据绑定实际文件版本、命令、环境说明、输出和退出事实；未保存缓冲不冒充已在磁盘上被验证。
- [ ] 结果区分断言失败、基础设施失败、缺输出、预期零测试与必需 skip，exit 0 不自动证明需求覆盖；问题面板展示来源和过期状态。
- [ ] 用固定样本的清单／脚本发现检查入口，并用受控失败验证上述分类；不能执行或材料不足时明确未验证。

## Scope and verification

本票交付计划到实际检查报告；证据复用、整体完成与有限修复由 68 接续。

验证沿用[父规格的 Testing Decisions](47-p1-create-and-run.md#testing-decisions)与[18 行验收映射](47-p1-create-and-run.md#18-行验收映射)；本票通过只证明本切片，不自动宣告整个 P1 通过。领域依据：[票 12](12-verification.md)、[票 22](22-project-workbench.md)、[票 19](19-storage.md)。以现行决议为准，原型与旧记录不覆盖父规格的收口顺序。

## Comments

- 2026-11-03：用户确认 29 张纵向切片后，本票作为 47 的子票在本地发布；标题、范围与直接依赖沿用已确认方案。未认领、未实施、未提交、未推送或写 GitHub，父票 47 保持不变。
- 2026-11-04：票 61 交接（协调者登记）：Pi 编码循环的工具为 read／write／edit／ls／grep／find／bash，均经宿主边界（`gate.tools` → `prepare_tool` → `run_tool` → `answer_tool`），逐步记录在 `tool_step`；验证命令应经同一 bash 工具与 ExecutionGrant／Seatbelt／审批路径执行，结果与 ToolCall 关联；Gateway 不访问文件系统、不执行项目程序。
- 2026-11-04：前置 61 已关闭，认领实施；本票分支 `codex/p1-67-verification-plan`。未推送、未写 GitHub。
