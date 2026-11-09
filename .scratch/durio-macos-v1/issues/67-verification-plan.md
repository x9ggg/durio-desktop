# 67：生成并执行 Verification Plan

ID: 67
Type: task
Status: ready-for-agent
State: closed
Resolution: completed（2026-11-09 76 最终重跑原生步骤 1–8 全部通过后再次本地关闭）
Assignee: none
Blocked by: 61
Implementation commits: 42e60dae（实现）、3ad220b9（CRAP／变异整改）、76b1eefc（核对退回后：计划来源脱敏）；记录与证据另以 docs 提交
Parent: 47
Stage: P1
GitHub: none
GitHub last known: not-created
Sync: pending（追加 2026-11-09 最终候选关闭记录，以及 WebKit 文本检查改写「改用的命令」后的重开、76 最终重跑原生核验后的再次关闭；保留原关闭、重开、修复与复审历史；未同步远端；追加 2026-11-10 候选 048ea270 两轴复审处置）
Updated: 2026-11-10（追加候选 048ea270 两轴复审处置；保持 closed）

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

## Delivery record（2026-11-04，本地提交、未推送；待协调者整合核对）

实施者：Claude Code implementer 子 agent，worktree `/Users/nineofour/.codex/worktrees/durio-p1-t67/Durio-desktop`，分支 `codex/p1-67-verification-plan`，基线 `37ea5944`。测试与原生观察只用临时数据区、合成 Workspace、合成凭证与假上游；未调用真实模型，未读写 Keychain／凭证，未改 TCC、证书或签名；未推送、未写 GitHub；父票 47 未改。交付材料与接口摘要（含给票 68 的数据形状）：[deliveries/67-verification-plan](../deliveries/67-verification-plan/README.md)。

### 实现要点

- 计划：每个 Turn 受理前，宿主从该 Task 各 Turn 的输入、Workspace 根说明文件（`AGENTS.md`，没有时 `CLAUDE.md`）、`README.md`、`package.json` 脚本与锁文件、`tsconfig.json` 只读发现（不运行任何项目脚本）；内容有变才成新版本。条目记来源（路径、行、磁盘版本、摘录）与必需／补充／排除及理由。项目文本只能加来源或把补充提为必需，不能降级、删除或扩权；说明文件或 README 提到却不存在的检查脚本记为排除（来源分歧，不执行）；没有测试入口或包管理器不确定时条目没有命令、保持未验证。用户调整（必需性、改用的命令、理由）成为新版本，基于已被取代的版本时拒绝，之后的发现沿用调整。摘要随项目事实交给模型，不增加审批。
- 执行：检查经 Pi 的同一 bash 工具、同一授权／Seatbelt／写入保护／派发点执行；命令与 Task 当前计划中未排除条目的命令相同（只归一空白）时，宿主在交出前记被测输入清单、未保存缓冲与构造的环境，ToolCall 结束后按执行事实与输出分类并记为该 ToolCall 的证据。证据记不下来不影响命令本身。
- 分类：断言失败／规则违反、基础设施失败（未执行、找不到命令、信号、结局未知、环境标记）、缺输出、零测试、必需项 skip、通过（报告计数或仅退出码）；结论只有在没有失败且检查期间被测输入未变时才是通过；需求条目在本切片始终未验证（exit 0 不证明需求覆盖）。报告解析 TAP、node --test、vitest、jest 文本汇总。
- 选择：按最近一个 Run 的 Change Batch 改动；只改文档或没有改动时不选入命令检查，写入者未收束等影响未定时全部选入。
- 问题面板：各条目最近一次证据中能定位到 Workspace 文件:行的条目，显示来源命令、被测版本与当前／已变／已删／有未保存缓冲；只有当前条目计入徽标；点击经编辑器导航（带被测版本）。
- 迁移 1 条（`-- 票 67：`，当前第 26 条）：`verification_plan`、`verification_check`。控制协议未变（v7）；新增协议模块 `durio_protocol::verification`（类型清单见交付 README）。

### 验收逐项

| 验收条目                                                                                                       | 结论                                      | 证据                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                        |
| -------------------------------------------------------------------------------------------------------------- | ----------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| 1 从需求、说明文件、README、脚本与配置生成可查看、可调整、带来源与必需／补充关系的计划，不增加审批             | 已证明                                    | `verification::tests::the_plan_comes_from_the_requirement_scripts_instructions_readme_and_config_with_sources`、`without_a_usable_test_entry…`、`project_text_adds_sources_but_never_lowers_or_removes_a_check`、`a_user_adjustment_is_versioned_and_kept…`、`the_brief_lists_each_check…`、`an_adjustment_is_refused_without_a_plan…`；`store::verification::tests` 5＋1 项；`turn_context::tests::the_verification_plan_reaches_the_model…`；端到端 `a_planned_check_run_by_pi_is_evidence…`（计划到达假上游请求）；前端 `verificationView.test.ts` 7 项；原生 `native/` 67-n01／n02／n03 |
| 2 依据改动影响选择检查，经同一授权、隔离与文件保护路径执行，项目脚本或报告不能修改权限与验收规则               | 已证明（选择只按最近 Run 的改动，见缺口） | `checks_are_selected_by_the_impact_of_the_latest_changes`、`a_command_matches_the_plan_item_with_the_same_command_only`；端到端 4 项（真实 Pi、Gateway、执行监督器与 Seatbelt）；`a_check_that_rewrites_its_inputs_or_claims_success_changes_neither_the_plan_nor_the_conclusion`；原生 n01（真实 npm 在 Seatbelt 内，执行者 executionSupervisor）                                                                                                                                                                                                                                          |
| 3 每项证据绑定实际文件版本、命令、环境、输出与退出事实；未保存缓冲不冒充磁盘已验证                             | 已证明                                    | 端到端 `a_planned_check_run_by_pi_is_evidence_bound_to_its_tool_call_inputs_environment_and_exit`（清单中是磁盘版本，`unsaved` 列出草稿文件）、`a_check_that_rewrites_its_inputs…`（`changed_during`／`created_during`、结论未验证）；`store::verification::tests::a_check_is_read_back…`、`checks_on_commands_that_never_started_or_ended_unknown_keep_that_fact`；`the_input_manifest_follows_the_listing_rules…`                                                                                                                                                                         |
| 4 区分断言失败、基础设施失败、缺输出、预期零测试与必需 skip，exit 0 不自动证明需求；问题面板展示来源与过期状态 | 已证明                                    | `outcomes_separate_…`（20 种输出）、`tap_without_summary_comments…`、`only_a_clean_pass_on_stable_inputs_concludes_passed`、`problems_are_located_in_workspace_files…`；端到端 `a_missing_package_manager_is_an_infrastructure_failure…`、`an_adjusted_check_classifies_a_failing_report_and_the_problems_panel_tracks_its_files`（当前／未保存／已变／已删）；前端 `outcomes keep…`、`problems name their command…`；原生 n04／n05                                                                                                                                                         |
| 5 用固定样本的清单／脚本发现检查入口，并用受控失败验证分类；不能执行或材料不足时明确未验证                     | 已证明                                    | 固定样本（todo 清单、README、AGENTS、tsconfig）与受控脚本（失败 TAP、改写输入、缺 pnpm、合成 npm 仅退出码）；`without_a_usable_test_entry…`；需求条目与无命令条目在视图中均为未验证                                                                                                                                                                                                                                                                                                                                                                                                         |

RED／green：`checks/red-units`→`green-units`、`red-store`→`green-store`、`red-host`→`green-host`、`red-ui`→`green-ui`，最终代码重跑 `green-final-host`（24 项）、`green-final-ui`（7 项）。

### 检查与质量

- pre-commit：`pre-commit-1.txt` 无效（hook 环境没有 cargo，exit 127）；`pre-commit-2.txt` 失败——计划摘要成为受理前必须落盘的项目事实后，两个 trace-gap 用例的夹具 `keep_prompt` 只预存了用户消息，Blob 库不可写时受理被拒；夹具改为一并预存计划摘要后 `pre-commit-3.txt` 通过（提交 `42e60dae`）；`pre-commit-4.txt` 通过（提交 `3ad220b9`）。
- crapper：`crapper-rust-3.txt`、`crapper-ts-3.txt` 中本票新增／改动的函数均 < 10（组件已纳入，`VerificationPanel` 由 30 降到 2）。仍 ≥ 10 的 `on_run_event`、`setup`、`forward_status`（main.rs）、`UiEvent::into_event`、`GatewayPanel`（App.tsx）是本票未改动的既有函数。
- dryer：`dryer-2.txt` 无候选（第一轮两处测试写文件已合用 `test_support::put_file`）。
- mutator：Rust `mutator-rust-1.txt` 107／107 KILLED（verification 各文件与 store/verification.rs 全部位置），`mutator-rust-2.txt` turn_context 改动行 2／2；`run_manager.rs` 新增的 `prepare_turn`／`check_started`／`check_finished`／`execution_of` 没有 mutator 可变异的位置，由端到端用例覆盖。TS `mutator-ts-1`→`-3` 最终 27／27（两处等价变异改写为显式条件）。

### 偏差、缺口与继续条件

- 测试先行：各切片先写测试与只有签名的桩，RED 均为断言失败。`red-host` 中两个 `verify-held` 用例先在调整计划处失败（桩），实现后又暴露夹具在请求到达假上游前就放行（`release` 返回 0），改为等待放行；这是测试夹具缺陷，不是被测行为。质量整改中提取的 `submitAdjust` 与新增的服务入口、TAP 测试点、未启动／结局未知证据用例是在已有行为上补测，没有单独的 RED。
- 选择只依据最近一个 Run 的 Change Batch 改动；同一 Task 较早 Run 的证据是否仍适用、整体完成判断由票 68 承接。命令匹配是计划命令的逐字比较（归一空白），Agent 用等价但不同写法的命令不记为证据。
- 报告解析不含 JUnit XML 与 vitest／jest JSON 报告文件（只解析标准输出的文本汇总），其他框架只有退出码作依据并标明。
- 「手动重新运行 Lint／类型检查」入口（票 22 问题面板）没有做：本票执行只经 Agent 的 bash 工具，宿主侧独立执行入口需另定。
- 证据中的问题消息取自已脱敏的输出（与 ToolCall 输出同一脱敏器），没有专门用例。
- 原生观察为 ad-hoc debug 构建，未覆盖未保存缓冲、检查期间输入变化、各失败分类的显示与问题条目点击定位（自动测试覆盖）。无待授权事项。

### 更正与补充（2026-11-04，协调者核对退回一项之后；上文原句保留）

- 退回项：上文缺口「证据中的问题消息取自已脱敏的输出……没有专门用例」。补用例后结论：**检查输出一侧原已脱敏**（证据结果与问题、问题面板、保存的输出、模型请求正文都不含宿主秘密），端到端用例 `run_manager::tests::verification::a_host_secret_in_check_output_reaches_no_evidence_panel_or_model` 在实现前即通过，不是 RED，原因是 `check_finished` 交给分类与问题提取的输出与 ToolCall 输出同一脱敏器；用例让脚本在运行时拼出 Provider 凭证（Workspace 文件本身含秘密时基线不完整、命令不执行，见 `red-redaction` 的无效首跑）。**发现一处缺陷**：`package.json` 脚本值原样进入计划来源摘录（核心库与 Verification 面板）。有效 RED `checks/red-redaction-3`（单元用例 `project_text_adds_sources_but_never_lowers_or_removes_a_check` 把秘密放进脚本值后失败）；修复 `76b1eefc`：解析 `package.json` 时对键与字符串值统一脱敏，摘录、命令与摘要只取脱敏后的文本；green `checks/green-redaction-2`，提交 hook `checks/pre-commit-6.txt` 通过。`checks/red-redaction`、`red-redaction-2` 分别为无效首跑（命令因基线不完整未执行）与把上游 Authorization 头算作模型可见内容的用例缺陷，保留原样。
- 仍有的边界：项目清单含秘密时，交给模型的整份项目事实（含计划摘要）按票 60 的规则不发送；脚本名本身是秘密时命令变成占位、不可执行。

### 修正口径变异复核与修复（2026-11-05，重开修复 2；上文原句保留）

分支 `codex/p1-fix-67-mutants-2`，基线 `72ec8c84`；提交 `0a795dc7` 只改 `verification/tests.rs`，产品代码未动，没有迁移或协议改动。证据与逐项表：[deliveries/67-verification-plan/checks/mutator-67-corrected/summary.md](../deliveries/67-verification-plan/checks/mutator-67-corrected/summary.md)。

- 结论：修正口径复核留下的 12 个真存活逐项核对产品行为，**没有产品缺陷**。11 个是行为正确、测试未看到，补断言后低负载手工施加全部 KILLED（`check:evidence compare`，每个都只有一个用例失败）；`outcome.rs` 242 `1 -> 0` 是等价变异（vitest／jest 汇总行整段匹配比第 1 组多出的前后缀里，`SEGMENT` 不可能起止或跨界），不写测试。
- 补的断言（都在已有用例里）：126（无标记）与 127（`env: node` 无标记）判为基础设施失败，detail 引用首个非空行（82、175）；node spec 汇总 `tests 0` 判零用例（196）；没有 `# tests` 行的 TAP 汇总总数为三者之和（209）；问题至多 500 条（274）；README 提到已有脚本只加来源、不提为必需，理由仍是默认文字（plan 203、278）；没有字面 `"scripts"` 行时来源行从首行找（383）；排除理由引用完整命令（483）；没有命令的条目不选入（588）；恰好 5 项改动不写「等 5 项」，6 项写「等 6 项」（609）。各变异的失败用例与断言原文见 summary 的逐项表。
- 补测后 mutator（共享 `CARGO_TARGET_DIR`、`--timeout-factor 60`、`--max-workers 1`，`--lines` 同 sweep `b1-67`）：`outcome.rs` 47 个位置 46 KILLED、1 SURVIVED（242，等价）；`plan.rs` 37／37 KILLED；超时 0。按 `pick.py` 抽样的 6 个 KILLED 手工复核全部成立（`manual-2/`）。`verification.rs` 的 9 个位置沿用 `795aa5e6` 的 9／9，未重做。
- 检查：提交 hook `pnpm check` PASS（`pre-commit-1.txt`）；crapper（llvm-cov）两文件产品函数最高 9.0；改动的测试函数 `outcomes_separate_…` 显示 90.0 是测试函数被记 0% 覆盖的工具口径，圈复杂度改前改后都是 9（`crapper-rust-2-test-cc.txt`）；dryer（阈值 0.8）无候选。`dryer-1.txt` 为无效首跑（zsh 未分词，未分析文件），保留。
- 观察（未处理，交协调者判断）：`first_line` 取整段输出首个非空行，经 `npm run`／`pnpm run` 时多为包管理器横幅，126／127 与标记分支的 detail 不是真正的诊断行；分类不受影响，规格未规定 detail 取哪一行。

## Closeout record（2026-11-04，本地关闭）

- 整合：本票分支自集成分支 `37ea5944` 起，期间集成分支无新提交，协调者直接 `--ff-only` 快进至 `b42c11ba`；迁移第 26 条（`verification_plan`、`verification_check`），控制协议仍 v7，新协议模块 `verification.rs`。最终代码提交 `76b1eefc` 的 pre-commit `pnpm check` PASS（`checks/pre-commit-6.txt`），其后只有记录提交。
- 协调者核对：验收 ①–⑤ 有单元、存储、宿主端到端（真实 Pi＋假上游）、界面测试与原生观察（真实 npm 在 Seatbelt 内执行计划检查、问题面板来源与过期状态，`native/` n01–n05）。协调者退回一项：验证输出的秘密保护无专门用例（父规格「责任 8」）——补用例后检查输出一侧本已脱敏（用例未 RED，原因已记），并查出 `package.json` 脚本值未脱敏进入计划摘录的缺陷，`76b1eefc` 修复（RED `checks/red-redaction-3` → GREEN `green-redaction-2`）。
- 范围判断：问题面板「手动重新运行 Lint／类型检查」入口不在父规格 47 第 100 行与票 22 的 P1 清单内，记录为后续项，不作本票缺口。
- 交接：[票 68](68-verification-and-bounded-repair.md) 的数据形状见交付 README「给票 68 的数据形状」（`inputs_blob` 磁盘版本清单、`verification::manifest(root)` 比较、`result.changed_during`、计划版本／条目 key／必需性、环境与需求来源）；本票按改动影响选择检查只看最近一个 Run 的 Change Batch，Run 之间用户保存的改动不在批次内——68 的证据失效判断须以清单比对为准兜住这部分。
- 保留：`pre-commit-1` 无 cargo 无效、`pre-commit-2` 夹具缺计划摘要首次失败、`verify-held` 夹具在 RED 后暴露的放行时机缺陷、`red-redaction` 基线不完整无效首跑与 `red-redaction-2` 用例缺陷等记录。限制：不解析 JUnit／JSON 报告、证据只认与计划命令逐字相同（归一空白）、项目清单含秘密时整份项目事实不发给模型（票 60 规则）。原生观察为 ad-hoc debug 构建，不代表 Tier A。
- 本次关闭不改父票 47，不代表 P1 阶段或 18 行验收通过；未推送、未写 GitHub。

## Closeout record（2026-11-05，重开后再次本地关闭；2026-11-04 的原 Closeout 保留）

- **重开原因与处理**：
  - 关闭后发现，旧口径下的变异证据不成立。
  - 第一轮：`p1-fix-67-mutants`（`795aa5e6`）为 `verification.rs` 补测，9/9 KILLED。
  - 修正口径（共享 `CARGO_TARGET_DIR`、60 倍超时、单 worker）全轮复核：本票 109 个位点中 12 个真存活，原报告为 107/107。复核事实见 `72ec8c84` 追加的 Comment。
  - 第二轮：`p1-fix-67-mutants-2`（`0a795dc7` 只改 `verification/tests.rs`，`6b62f0e2` 为记录）。12 个都不是产品缺陷：11 个补断言后 KILLED，每个都写明失败的用例与断言；`outcome.rs` 242 `1 -> 0` 为等价变异。
  - 经合并 `6aeae9ef` 进入集成分支（`333a11f5`），合并后的 pre-commit `pnpm check` PASS（`checks/merge-1/`）。
- **协调者核对**：
  - 等价理由已核对：vitest／jest 整段匹配比第 1 组多出的只有 `Tests`／`Tests:` 前缀，以及 `(N)`／`N total` 后缀，都无法构成 `SEGMENT`（数字后接 failed／passed／skipped／todo）的匹配。
  - 补测后重跑：`outcome.rs` 46/47（剩下的就是 242），`plan.rs` 37/37，没有超时；`pick.py` 抽样的 6 个 KILLED 全部成立。
  - CRAP：产品函数最高 9.0。
  - 证据目录：`checks/mutator-67-corrected/`。
- **保留，交最终评审**：
  - 退出码 126／127 与含已知错误标记的分支，把输出中第一个非空行作为失败说明。经 `npm run`／`pnpm run` 运行时，这一行常是包管理器的横幅。规格没有规定取哪一行，本票未改。
  - 原报告的 107/107 与两轮证伪、修复记录都原样保留。
- 本次关闭不改父票 47，不代表 P1 阶段或 18 行验收通过；未推送、未写 GitHub。

## Comments

- 2026-11-03：用户确认 29 张纵向切片后，本票作为 47 的子票在本地发布；标题、范围与直接依赖沿用已确认方案。未认领、未实施、未提交、未推送或写 GitHub，父票 47 保持不变。
- 2026-11-04：票 61 交接（协调者登记）：Pi 编码循环的工具为 read／write／edit／ls／grep／find／bash，均经宿主边界（`gate.tools` → `prepare_tool` → `run_tool` → `answer_tool`），逐步记录在 `tool_step`；验证命令应经同一 bash 工具与 ExecutionGrant／Seatbelt／审批路径执行，结果与 ToolCall 关联；Gateway 不访问文件系统、不执行项目程序。
- 2026-11-04：前置 61 已关闭，认领实施；本票分支 `codex/p1-67-verification-plan`。未推送、未写 GitHub。
- 2026-11-04：实施交付（本地提交 `42e60dae`、`3ad220b9`，未推送、未写 GitHub）；记录见 Delivery record。State 保持 open，待协调者整合核对。
- 2026-11-04：协调者核对退回「检查输出脱敏无专门用例」；补端到端与单元用例，修复计划来源摘录未脱敏（`76b1eefc`），见 Delivery record 的更正与补充。
- 2026-11-04：协调者整合核对通过，本地 closed／completed，清除认领；见 Closeout record。
- 2026-11-05：**重开**（协调者）：票 68 的 mutator 在本票 `apps/desktop/src-tauri/src/verification.rs` 发现真存活变异——`draft`（Turn 序号 `i+1`）、`problems`、`latest`、`impact`，以及 `adjust` 首轮存活；前三处手工施加后全部测试仍通过。本票关闭时记录的 Rust mutator 107／107 KILLED 可能含高负载误报，关闭所依据的变异证据不再成立。原 Closeout record 与证据保留；修复（补用例杀死存活、等价者说明理由）并入后再核对关闭。
- 2026-11-05：重开修复合入（协调者）：`codex/p1-fix-67-mutants`（`eb48da53` 只改两个测试文件补 5 处行为断言）快进并入集成分支（`795aa5e6`），提交 hook `pnpm check` PASS。`verification.rs` 中本票函数 9 个变异位置：补用例前 6 个真存活、3 个真杀死，补用例后手工复核与修正口径的 mutator 均 9／9 KILLED，未发现产品缺陷（`deliveries/p1-fix-67-mutants/`）。**口径缺陷**：mutator 工作副本不链接 `target`、每个副本冷编译，时限仅约「基线 × 5」，超时一律记 KILLED——本票原记录的 107／107 正是此口径，不能作为杀死率证据。本票其余约 98 个位置（`plan`／`outcome`／`inputs`／`store/verification.rs`）尚未按修正口径（共享 `CARGO_TARGET_DIR`、`--timeout-factor 60`、`--max-workers 1`）复核，复核完成前本票保持 open。
- 2026-11-05：修正口径全轮复核（协调者派发，只测量；产出在 `durio-p1-mutator-sweep` worktree 的 `deliveries/p1-coordinator/mutator-sweep-1/`：`checks/b1-67/`，基线 `ff82a86a`，这些文件到 `f6fe8e5c` 未改；`checks/b6-67/`，基线 `f6fe8e5c`）。本票 109 个位点，97 KILLED、12 SURVIVED、超时 0；原报告 107/107 KILLED。`verification.rs` 的 9 个位点经 `795aa5e6` 补测后 9/9 KILLED。真存活经前任手工复核（`manual-b12-2`）确认。`verification/outcome.rs`：82 `|| -> &&`（退出码 126／127 不再判为基础设施失败）、175 `delete !`（首行诊断取空串）、196 `true -> false`（node／TAP 汇总计数被丢弃）、209 第 2 个 `+ -> -`（缺 `tests` 行时总数算错）、242 `1 -> 0`（vitest／jest 汇总段改从整段匹配取）、274 `>= -> >`（问题条数上限多 1）。`verification/plan.rs`：203 `false -> true`（README 提及被当成项目说明）、278 `&& -> ||`（非说明中的同名提及也使脚本成为必需）、383 `0 -> 1`（无 scripts 行时来源行号起点偏移）、483 `0 -> 1`（记录的命令只剩第 1 捕获组）、588 `false -> true`（无可执行命令的条目被选中）、609 `> -> >=`（恰好 5 项改动时多显示「等 5 项」）。抽查的 KILLED 全部成立。本票保持 open，待派修复 implementer。未推送、未写 GitHub。
- 2026-11-05：重开修复 2（`codex/p1-fix-67-mutants-2`，本地提交 `0a795dc7`，未推送、未写 GitHub）：修正口径的 12 个真存活核对后无产品缺陷，11 个补断言后 KILLED，1 个等价；补测后 `outcome.rs` 46／47（余下 1 个为等价）、`plan.rs` 37／37 KILLED。见 Delivery record「修正口径变异复核与修复」。State 保持 open，待协调者核对。
- 2026-11-05：协调者整合核对通过，再次本地 closed／completed，清除认领；见第二份 Closeout record。
- 2026-11-09：协调者重开（此前全部 Closeout record、接受记录与证据保留不改）。缺陷：Verification 必需条件行的「改用的命令」输入框（`VerificationPanel.tsx`）是普通 `<input>`，没有关闭 WebKit 文本检查。WKWebView 会按 macOS「智能引号和破折号」设置，在用户逐键键入时把 `--` 替换成破折号、把直引号替换成弯引号，记入 Verification Plan 并执行的命令会被改写。这与 76 Tier A 运行中命中[64](64-interactive-terminal.md)终端命令输入框的是同一根因。修复：`7c6fdd20`（分支 `codex/p1-repair64-smart-dash`，`1664d014` 已以 `--no-ff` 并入 INT，合并 `0ecbe7ad`），所有字面量输入改为展开共享的 `LITERAL`（`apps/desktop/src/literalInput.ts`：`autoCapitalize="off" autoCorrect="off" spellCheck={false}`），并新增扫描测试 `literalInput.test.ts`：`apps/desktop/src/*.tsx` 中每个非复选框的 `<input>`／`<textarea>` 都必须展开 `LITERAL` 或写明 `spellCheck={false}`，否则须列入自然语言白名单。RED `03-red`、GREEN `04-green`，手工变异 17/17 KILLED，提交 hook desktop 423、gateway 48、脚本 142、Rust 1122/0/26 通过（[交付说明](../deliveries/repair64-smart-dash-2026-11-09/README.md)、[整合记录](../integrations/repair64-smart-dash-2026-11-09/README.md)）。WebKit 的替换本身无法在单测中复现。继续条件：最终候选重新冻结、重签后完整重跑 76 时，完成交付说明中的原生核验步骤 7、8 并通过，再核对关闭。认领已清除。未推送、未写 GitHub。

## 独立评审后续（2026-11-07，候选 7dfd0a07）

本票保持或重新设为 open；原验收、关闭记录及检查证据按历史保留。当前待修：Spec 9；Standards 5–7：工具链有效性、精确命令、Required skip 失效与输入边界。来源为[双轴原始评审与修复索引](../deliveries/p1-coordinator/review-7dfd-20261107/README.md)。本轮评审只读、未执行新测试；后续须真实复现、修复、相关检查和受影响复审后再判断关闭，不以既有 full PASS 覆盖这些失效条件。

## 评审修复验证（2026-11-07）

产品提交 `3febaaadfcb3d71f1766295cd732d5d9be2c9945` 修复 Spec 9、Standards 5–7。真实入口取得 7 项业务 RED 与 85 项组合 GREEN，实际平台库链接身份已核对，普通 `pnpm check` 通过。旧检查记录保留，当前结论按精确命令、可核实的工具与输入、当前必需性重算。保持 open，待最终整合及独立复审。[交付与证据](../deliveries/67-68-review-evidence-2026-11-07/RESULT.md)。

## 评审修复本地整合（2026-11-07）

产品 `3febaaad` 与来源 `f6508c1a` 已进入 `codex/p1-remaining`。执行与证据使用同次实际工具链核对，命令保留准确字节。Workspace 输入及本地忽略规则经已登记目录句柄有界读取，外部链接、特殊文件和无法核实的输入保留为缺口。 本票保持 open，待受影响独立复审。组合检查、历史证据边界及同步待办见[整合报告](../integrations/67-68-review-evidence-2026-11-07/README.md)。

## Closeout record（2026-11-09，最终候选本地关闭）

最终候选是 INT `78ce373d`（tree `865f0958`），产品字节与 `d530c3b2`（tree `b4ba93e8`）一致；之后 INT 只快进了 `.scratch/` 原生证据 `f6f6c36b`。当前字节上的全量依据有两份：`d530c3b2` 提交时的来源普通 hook（[日志](../../checks/review-fix-b55db383/hook-1.log)，Rust 1122／0／26 ignored，前端 421、Gateway 48、夹具 136，绑定见[整合记录](../integrations/review-fix-b55db383-2026-11-09/README.md)），以及原生核验在 `78ce373d` 本身上用独立 target 重跑的普通 hook `pnpm check`（[绑定](../../checks/native-final-run-20261109/03-ordinary-hook/hook-binding.json)，exit 0，Rust 共 1122 项 ok，其中 Desktop 990 passed／22 ignored）。下文「当前 hook」指这两份。逐票判定依据[关票审计](../deliveries/p1-coordinator/TICKET-AUDIT.md)与[协调者日志](../deliveries/p1-coordinator/COORDINATOR-LOG.md)。

| 验收项                                                             | 适用证据                                                                                                                                                                                |
| ------------------------------------------------------------------ | --------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| 1 从需求、说明、README、脚本与配置生成计划，带来源与必需／补充关系 | Delivery record「验收逐项」用例＋原生 n01–n05；当前 hook                                                                                                                                |
| 2 按改动影响选择检查，走同一授权、隔离与文件保护路径               | 同上；[评审修复](../deliveries/67-68-review-evidence-2026-11-07/RESULT.md) `3febaaad`（7 RED／85 GREEN，[整合](../integrations/67-68-review-evidence-2026-11-07/README.md)）；当前 hook |
| 3 证据绑定实际版本、命令、环境、输出与退出                         | 同上；`3febaaad` 的精确命令与同次工具链核对；当前 hook                                                                                                                                  |
| 4 区分各类失败与 skip；问题面板展示来源与过期                      | 同上；当前 hook                                                                                                                                                                         |
| 5 固定样本发现检查入口并用受控失败验证分类                         | 同上；当前 hook                                                                                                                                                                         |

- 复审映射：票头「待受影响独立复审」实际由 [review-fixed-20261107](../deliveries/p1-coordinator/review-fixed-20261107/README.md) 覆盖（范围含 `3febaaad`，`spec-evidence.md:28` 核对，无新发现）；之后 verification 代码不在改动面。
- 前置：61 已于本日先行关闭。

本次关闭是 50–75 授权内的技术交付，不代表 Tier A 或 P1 整体通过（47 的 18 行中第 1、3、6、7、10、17 行未满足）。原关闭、重开、首次失败、INVALID 与存活记录均保留。未推送、未合主线、未写 GitHub。

## Closeout record（2026-11-09，76 最终重跑原生核验后再次本地关闭）

重开原因是 WebKit 文本检查改写字面量输入，继续条件是在最终候选上重新冻结、重签并完整重跑 76 时通过原生步骤。该条件已满足：最终候选 INT `9c8d8c95`（产品字节与 `7c6fdd20` 一致）经 R3 final 冻结，并以 Apple Development（Team `4WSZ5T33CY`）签名为 A（CDHash `5dfe72ac…`）；在 A 上完整重跑 76 时，repair64 交付说明的原生步骤 1–8 全部通过。系统「智能引号和破折号」为默认开启，步骤 4 的对照证明替换当时确实生效，所以其余步骤有判别力。[64 原生核验](../deliveries/76-final-2026-11-09/repair64/README.md) · [76 最终重跑](../deliveries/76-final-2026-11-09/README.md) · [R3 final](../deliveries/r3-final-2026-11-09/README.md)

- 本票相关：步骤 8 在 Verification「测试」行「改用的命令」键入 `npm test -- --run "a b"`，填理由后「调整」，计划 v3（adjusted，item `script:test`）存储为原样 `npm test -- --run "a b"`，全文无 `—`、无弯引号（`step8-typed.png`、`step8-adjusted.png`、`step8-plan-v3.txt`）。另：同一重跑的 S6 中 VerifyReport 因 Agent 实际命令（`cd … && npm run test 2>&1 | tail -30; …`）与计划命令不一致而把 test／build 记为「尚未检查」、不冒充证据，符合本票验收 3、4；这个命令不一致是否需要产品改动交用户决定（见 76）。
- 当前字节上的 hook：R3 final 在 `9c8d8c95` 上用独立 `./target` 跑普通 hook `pnpm check`，exit 0（Rust 1122／0／26 ignored，desktop 423、gateway 48、scripts 142），见 [01-ordinary-hook](../deliveries/r3-final-2026-11-09/01-ordinary-hook/)。之后 INT 只快进了 `.scratch/` 证据（`82a69de1`、`9ebaf99f`），本次关票复用该结果，不重跑。
- 其余验收项沿用重开前最近一次 Closeout record 的逐项证据。重开后的产品改动只给字面量输入加上 `LITERAL` 属性和扫描测试，不涉及这些项。
- 显示观察（不阻塞，交用户决定）：产品的等宽字体把 ` --` 渲染得像粘连（空格看似消失），存储字节和输出字节都是原样，判断为字体连字问题，与智能替换无关。
- 本次关闭是 50–75 授权内的技术交付，不代表 P1 整体通过；47、76 不变。原关闭、重开、首次失败与证据保留。[整合记录](../integrations/76-final-2026-11-09/README.md)。未推送、未合主线、未写 GitHub。

## 候选 048ea270 两轴复审处置（2026-11-10，保持 closed）

- Spec 复审 #1：命令比较遇 `$(`、反引号、`${`、`$'`、`<<`、`#` 后其余部分逐字比较，比本票第 45 行「只归一空白」更保守，只会漏记证据，不产生假证据；记为已接受偏差。[处置记录](../deliveries/p1-coordinator/review-048ea270-20261110/README.md)
