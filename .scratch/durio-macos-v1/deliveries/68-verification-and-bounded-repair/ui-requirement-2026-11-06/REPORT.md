# 68：需求确认显示修复

本次只修计划条目的需求判断显示。起点为 `codex/p1-fix-68-requirement-view` 的 `2c413e4304068066192eb3e117cd327b1c0e883a`；限定本 worktree，无推送、主线合并或 GitHub 写入。

## 行为与实现

原 `itemRows` 对所有 requirement 固定显示未验证，即使同页 VerifyReport 已显示通过。现在从同一 `VerificationView.report.items` 按条目 key 取宿主当前判断，复用 `judgmentRow` 的结论、依据和失效理由。适用确认显示“通过”、用户确认说明与确认来源；相关变化后的未验证与每条失效理由同样保留。

需求确认以“用户确认”标识，命令检查沿用退出事实、ToolCall 与测试数量。没有报告或当前条目判断的旧数据继续显示待验收，不从命令通过、exit 0 或其他条目推断需求已确认。Verification 引擎、API、协议与迁移均未改动。

## 证据

| 项目 | 结论与指针 |
| --- | --- |
| 有效 RED | `checks/red-current-requirement/`：唯一命中测试因 `未验证 !== 通过` 失败，源码哈希稳定；非编译失败、超时或零命中 |
| 当前判断 | `requirement plan rows follow the current confirmation judgment and its invalidation reasons`：确认前、确认后、需求／文件变化失效；结论、依据与失效理由和同一报告一致 |
| 缺失与证据类型 | `requirement plan rows without a current judgment do not infer confirmation from a passing command`：缺报告、缺条目判断；真实退出码 0 的命令证据仍不冒充需求确认 |
| GREEN | `checks/green-current-requirement/`、还原后的 `checks/green-after-mutations/`：17 项视图测试通过；桌面 typecheck 通过 |
| 覆盖率 | `checks/c8-full-frontend.txt`：在 `apps/desktop` 以规定 c8 入口运行全部 326 项前端测试通过；原始覆盖率 `checks/full-frontend.lcov` |
| CRAP | `checks/crapper-ui.txt`：受改函数 `itemRows` CC 7／覆盖率 92.9%／CRAP 7.0；`requirementCell` CC 3／100%／3.0。未改的 `VerificationPanel.tsx` 一并纳入；所有测量函数 <10 |
| 重复 | `checks/dryer-ui-and-tests.txt`：源视图、组件和测试，阈值 0.8 无候选 |
| 自动变异 | `checks/mutator-ui.txt`：仅两个受改函数的 8 个自动位点，8 KILLED／0 SURVIVED；全文件扫描 64 位点不是本次运行范围 |
| 精确变异 | `scripts/verify-mutations.mjs`；`checks/manual-mutations.json` 记录替换内容、原／变异／还原哈希。四个 `compare-*.json` 均 KILLED，诊断来自目标用例：固定未验证、错 key、丢失失效理由、确认冒充 ToolCall |

完整正常提交 hook 已通过，产品提交为 `925aff739e0be7c5c66a0dacab295350d106b8ed`。`checks/code-hook-start.json` 记录启动输入；`checks/code-hook-binding.json` 将原始日志 `checks/pre-commit-code.txt` 的哈希、暂存树 `457668485e15dd3708aadf7530a696b1342800a7` 与相同的 commit tree 绑定。启动前重新核对 GREEN 的 6 项源码／协议／包声明／锁文件输入哈希，均未变。

本轮按协调者串行放行，以 `RUST_TEST_THREADS=4` 运行正常 `git commit` hook，保留完整 `pnpm check`、所有测试和内部并发。协议、格式、维护文档、类型检查、clippy、前端 326、Gateway 48、fixtures 106 项均通过；desktop Rust 759 passed／18 ignored，其他工作区套件全部通过。没有为本次修复修改 Rust 或夹具，也未跳过 hook。最终只追加记录和证据，复用该产品提交的确定性结果。

提交后按自身 worktree cwd 审计 PPID=1 进程：发现 `crates/platform/tests/session.rs:22` 的 `sleep 60`（PID 74359），再次核对时已自然退出，未发信号；原始审计与处理记录见 `checks/process-audit-after-hook.txt`、`checks/process-recovery.json`。最终只读审计见 `checks/process-audit-final.txt`。

首轮 RED 的计划环境文案误写旧版 Node 24.15.0，实际命令始终使用本树随包 Node v26.13.0；原始材料保留，后续计划使用正确版本。证据 runner 自身的版本为 v26.8.2，见 receipt；二者不混同。

## 范围与限制

- 本轮补足验收 ①、②、⑥ 中已证实的 UI 投影缺口；③–⑤ 的引擎与修复策略未改，原交付证据不被本轮重写。68 保持 open，完整关闭待前置最终恢复及独立 merger 核对。
- `VerificationPanel.tsx` 未改。此次是纯视图真实入口与合成输入证据，没有新增原生 GUI／WebView／Tier A 验收；组件的 0% 运行覆盖不能解释为原生验证通过。
- 未运行真实模型，未读写 Keychain、凭证、签名或 TCC，未使用默认宿主数据。无新增迁移或共享协议；与并行 71 的 `runView` 不重叠。
- 所有旧 RED、原生记录、变异报告与历史判断原样保留。本轮只在本子目录追加材料。
