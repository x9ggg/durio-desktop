# P1 50–76 关票审计（只读，2026-11-09）

审计者：fresh 关票审计子 agent（只读；没有改仓库、没有提交、没有构建或运行测试）。
对象：INT `/Users/nineofour/.codex/worktrees/durio-p1-remaining/Durio-desktop`，`codex/p1-remaining`，HEAD `78ce373dc9bddc3c789fa1fdec0e172d06a61e04`，tree `865f0958…`。所有票据和档案都用 `git show 78ce373d:<path>` 读取。
规则依据：总提示第七节（`/private/tmp/claude-501/-Users-nineofour-Durio-desktop/b0898c20-72f0-4492-8e64-28ae35328e11/scratchpad/opus-continue-prompt.md`）、`docs/agents/issue-tracker.md`。
原生核验另一线尚无结果，本文**不假设它通过**。历史 PASS 不当作当前通过；`/private/tmp` 下 11-08 重启前的原件一律不作证据；69 最终原件按已确认缺失处理。

---

## 结论摘要

- **不建议重开任何已关闭票**（50/52/54/55/56/58/60/72/73）。本轮改动没有构成使其验收不再成立的事实。但 50、53（关闭期原生）、73 的原生证据身份已过时，由本轮 normal-1 顺带复核；若 normal-1 在对应步骤失败，应按事实重开（见 §2）。
- **A（自身证据齐备，可本地关闭）**：57、59、64、65、66、67、68、70、71、75。
  - 按 `Blocked by` 的既有关闭门槛（先例见 §4），**现在就能关闭的只有 57 → 59 → 64 → 65 → 66（按此顺序）**。
  - 67、68 要等 61、63（B）关闭；70、71、75 要等 69（C）关闭。
  - 65 附带一个条件：协调者须明确接受「gateway-loss 偶发失败根因未定」作为残余风险。
- **B（只差本轮原生核验）**：51、53、61、62、63。
  - 62 需要的「接受／混合来源显示」走查**不在当前 RUNBOOK 中**，需要补入，否则转为待定。
  - 53、62 关闭前还要补记 72438546 的 C-1 已知限制，并归档该轮复审原文（§6）。
- **C（需真实环境或人工）**：69、74。
- 47 的 18 行中，**未满足**的是第 1、3、6、7、10、17 行；其余 12 行有自动证据，但还要由 76 绑定到最终 Tier A 候选后登记。

---

## 1. 证据基准

### 1.1 当前候选的普通门槛（唯一适用于 78ce373d 产品字节的全量检查）

- `git diff d530c3b2 78ce373d -- . ':!.scratch'` 为空，产品 tree 相同（d530c3b2 tree `b4ba93e8…`）。
- 普通 hook：`.scratch/checks/review-fix-b55db383/hook-1.log`（d530c3b2 提交时触发）。结果 PASS：Rust 1122／0／26 ignored，前端 421、Gateway 48、夹具 136。
  - 日志缺提交行，靠三点绑定，见 `.scratch/durio-macos-v1/integrations/review-fix-b55db383-2026-11-09/README.md` §验证。
  - 本审计把它作为「行为用例在当前字节上通过」的唯一全量依据。各票更早绑定的 GREEN，凡是之后同一文件又改过的，下文都标「身份过时，由当前 hook 覆盖」。

### 1.2 独立复审覆盖链（产品路径全段无缝）

| 区段 | 复审 | 结论 | 原文位置 |
| --- | --- | --- | --- |
| `7dfd0a07..ccf3f654`（80 路径） | review-fixed-20261107 | 剩余缺口 51/63、62、66、74；59/64/65 终端生命周期（aca3edff）与 67/68（3febaaad）无新发现 | INT `deliveries/p1-coordinator/review-fixed-20261107/`（spec.md、standards.md、spec-evidence.md:26） |
| `ccf3f654..1baa4951`（77 路径） | review-final-20261108 | 4+4 项缺陷，均为 51/53/61、69/70、62、74；明确核对「57/61 最终派发、63 整组交接、66 本次 Keep、74-A 资源、75 M40」无新发现；Standards 覆盖 69/70/71 | INT `deliveries/p1-coordinator/review-final-20261108/` |
| `1baa4951..a9928e98`（52 路径） | review-a9928e98 | 旧四组缺陷已解决；P3：D1/D2/S1–S4、C-1/C-2/C-3/A-1 | INT `deliveries/p1-coordinator/review-a9928e98-20261109/`；Documents `review-a9928e98/` |
| `a9928e98..8b14d6d6`（15 路径） | review-8b14d6d6 | 上轮项全部解决；新增 P2 C-1′、P3 B-1 | INT `deliveries/p1-coordinator/review-8b14d6d6-20261109/` |
| `b55db383..72438546`（3 路径） | review-72438546 | C-1′、B-1 已解决；剩 P3 C-1（时钟回拨），协调者裁定为已知限制（COORDINATOR-LOG 第 51 步） | **只在** Documents `review-72438546/`（SPEC.md sha256 `486c73fd…`、STANDARDS.md `f8cfa314…`），INT 尚未归档 |

- 72438546 → 78ce373d 只改 `.scratch/`。
- 上述复审原件中，review-fixed 与 review-final 的 `/private/tmp` 源已丢失；INT 内的按字节副本连同 SHA 仍在，可以作为证据。

### 1.3 本轮（fa714c1b → 78ce373d）产品改动面

39 个文件。功能面：
- `editor.rs`、`project_files.rs` 的 Save／Save As／文件树操作改为 `begin_publication`，记录真实路径；
- `write_lease.rs`、`run_manager.rs`：`open_batch` 先等待基线扫描；
- `review.rs`、`store/review.rs`、`restore.rs`、`restoreView.ts`：Agent 写入范围、OutsideAgentReach、MixedSource、USER_WRITE_WINDOW；
- `model_service.rs`、`model_settings.rs`、`relay.rs`、`redact.rs`：Endpoint、受理残留；
- `diagnostics.rs`、`host.rs`、`instance.rs`：日志保留；
- `file_tools.rs`：StepOp、recorded_target；
- `run_manager/tests/services.rs`：只改进失败诊断。

---

## 2. 已关闭票：本轮修复是否使其不再成立

判定标准（第七节）：只有「发现回归使已关闭子票不再成立」时才重开。前置票被重开本身不构成重开理由。

| 票 | 本轮触及的面 | 事实判断 | 证据身份 | 建议 |
| --- | --- | --- | --- | --- |
| 50 编辑保存 | `Editor::save` 进入 `begin_publication`，可能短暂等待重叠基线扫描；意图记录改为 `request.target` | 保存核对、冲突、写入失败保留缓冲的语义未变（a9928e98 Spec 回归表 51:25–29；Standards「不锁死用户保存」`write_lease.rs:132–142` 只等重叠扫描）。当前 hook 中 editor 用例通过 | 第 5 项「真实 WebView 中 Monaco 可编辑」的原生证据早于 `editorView.ts`／`monacoBinding.ts`／`EditorPanel.tsx` 在 ccf3f654 之后的改动，**身份过时** | 不重开。normal-1 第 2、5 步（Monaco 键入 M1／M2）顺带复核；失败则重开 50 |
| 52 文件树与搜索 | `perform` 进入 `begin_publication`；`inside` 抽成 `real_dir`（行为相同） | 门控、禁区、普通分量校验未变 | 52 的 mutator 位点所在函数已重构，位点行号过时；行为由当前 hook 覆盖 | 不重开 |
| 54 工具链 | 未触及 | — | 适用 | 不重开 |
| 55 Seatbelt 命令 | `open_batch` 先 `wait_for_baseline_scan`（带 `until_halted`），之后才登记批次 | 第 4 项「执行前确认写入基线」加强，未削弱；隔离自检降级与 74 一致。前置 53 open 不构成回归 | 适用（当前 hook） | 不重开 |
| 56 重放 | 未触及 | — | 适用 | 不重开 |
| 58 暂停继续 | 新等待点用 `Parked` 与 `until_halted`；暂停不并入 halted，与 57 交接约定一致 | 无回归事实。前置 57 open | 适用 | 不重开 |
| 60 上下文快照 | `redact.rs` 收窄在途输入登记范围（69） | 不涉及快照冻结 | 适用 | 不重开 |
| 72 崩溃核对 | 结果未记下的 file_save／file_operation 不做启动收尾，按 `USER_WRITE_WINDOW` 以登记时刻划窗；gateway-loss 用例偶发失败 | 未结束记录保持未决，符合 72 第 2 项「缺段保持未决」。偶发失败发生在 `dev_server start` 准备阶段，Gateway 尚未 kill，诊断明确「不能作为 59／65 证据」（`integrations/review-fix-a9928e98-2026-11-09/gateway-loss-flake/DIAGNOSIS.md`）。前置 66、71 open | 72 原生（debug 构建）不变 | 不重开；偶发风险记在 65 |
| 73 关窗退出 | `maintain_retention` 在 `launch_claimed` 首行同步执行（S-4／O6：阻塞 IO）；Save 进 publication 租约 | 退出协调语义未变 | q2 原生只绑定 `51298c75`，**身份过时**（host.rs 在 74 Host 切片后大改，已由 review-final 覆盖） | 不重开。normal-1 第 6、8 步（⌘W 隐藏、⌘Q 退出审阅「不保存」）顺带复核；失败则重开 73 |

一致性提示：55（前置 53）、58（前置 57）、72（前置 66、71）的前置当前都是 open。按规则，前置被重开不触发后继重开，这里仍记下，便于协调者知情。

---

## 3. open 票逐票判定

缩写：
- **HOOK** = §1.1 的 d530c3b2 普通 hook；
- **RF** = review-fixed-20261107；
- **RFin** = review-final-20261108；
- **R1** = review-a9928e98；
- **R2** = review-8b14d6d6；
- **R3** = review-72438546。

各票「验收项」按票内 `## Acceptance criteria` 顺序编号。

### A 类

#### 57 越界审批与保存规则（Blocked by 56 closed，现可关）

| 项 | 证据 | 适用性 |
| --- | --- | --- |
| 1 范围内自动／越界展示／只对有效操作生效 | `deliveries/57-scoped-approvals/README.md` 用例表；原生 `57-n01` | 用例在 HOOK 中通过。原生为 11-04 debug 构建，审批卡片 UI 在其后未列入改动面；身份旧，但按原关闭口径适用 |
| 2 拒绝／取消／超时／变化／迟到不交出 | 同上；`record-failure-20261107/fix/README.md`（记录失败） | 适用（HOOK） |
| 3 临时授权／保存规则重验 | 同上，原生 `57-n02/n03` | 适用 |
| 4 文本不扩权／状态区分 | 同上，`57-n04` | 适用 |
| 5 只影响新命令／待重启 | 自动；「待重启」原生见 64 `screenshots/64-0x` | 适用 |
| 6 派发前交错 | `deliveries/57-61-review-dispatch-2026-11-07/RESULT.md`（b4b4dd72：5 RED／22 GREEN）；`integrations/57-final-dispatch-2026-11-07/README.md` | GREEN 绑定 b4b4dd72；之后 `run_manager.rs` 新增 `wait_for_baseline_scan`，**身份过时，由 HOOK 覆盖** |

- 复审：RFin 明确核对「57/61 最终派发」无发现；R1 覆盖 run_manager 改动，无 57 相关发现。
- 判定 **A**。

#### 59 撤销与停止进程树（Blocked by 57 → 关 57 后可关）

| 项 | 证据 | 适用性 |
| --- | --- | --- |
| 1–5 | `deliveries/59-revoke-and-stop-tree/`（repair、remaining、writer-ready、fixture-readiness、gateway-exit-fix 各轮 RESULT）；终端生命周期修复 `deliveries/64-interactive-terminal/review-7dfd-20261107/RESULT.md`（aca3edff：10 RED → 11 GREEN）；`integrations/64-review-lifecycle-2026-11-07/README.md` | aca3edff 在 ccf3f654 内，由 RF 覆盖且无发现（spec-evidence.md:26）。之后 66（1cfe57ac）改 `services.rs`，由 RFin 覆盖。aca3edff GREEN **身份过时，由 HOOK 覆盖** |

- 风险：gateway-loss 偶发失败（同 65），诊断认定不构成 59 证据。
- 判定 **A**。票头「待受影响独立复审」已由 RF 满足，关闭时应补写这一映射。

#### 64 交互终端（Blocked by 59）

| 项 | 证据 | 适用性 |
| --- | --- | --- |
| 1–4 | `deliveries/64-interactive-terminal/`（review-1、isolated-session、review-7dfd-20261107） | 适用（HOOK）。RF 覆盖 aca3edff |
| 5 真实 WebView 中 xterm.js 可用 | 原生 `screenshots/64-01..64-09`（11-04 debug 构建） | `TerminalPanel.tsx`、`terminalView.ts` 自 7dfd0a07 起无改动（`git log 7dfd0a07..78ce373d` 为空）。宿主侧改动不影响 xterm 渲染，沿用 11-06 协调者「原范围继续适用」的判断。**身份旧但适用** |

- 判定 **A**。

#### 65 开发服务器（Blocked by 64）

| 项 | 证据 | 适用性 |
| --- | --- | --- |
| 1–5 | `deliveries/65-development-server/`（native `65-01..06`、native-2 `65-a01..a04`、mutator-65-corrected）；aca3edff 的 Stop 修复 | 适用（HOOK）；RF 覆盖 |

- **附带条件**：`when_the_gateway_is_lost_the_runs_server_is_taken_down_with_it` 在 INT 53 整合 check-1 中失败 1/3，之后 5/5 单跑、16/16 压测通过。根因未定，只改进了诊断输出（8b15659e）。该用例正是第 4 项「控制丢失后状态与实际结果一致」的入口。
- 判定 **A**，条件是协调者在关票时明文接受这一残余风险；否则改为「待决」。

#### 66 后台作业交接（Blocked by 65）

| 项 | 证据 | 适用性 |
| --- | --- | --- |
| 1–5 | `deliveries/66-background-job-handoff/`（native `66-01..05`、`66-11..13`）；`integrations/66-current-keep-approval-2026-11-08/README.md`（1cfe57ac：RED、16 GREEN、KILLED） | RFin 明确核对「66 本次 Keep 批准」无发现；之后只有测试诊断改动。适用 |

- 判定 **A**。

#### 67 Verification Plan（Blocked by 61 → 等 61）

| 项 | 证据 | 适用性 |
| --- | --- | --- |
| 1–5 | `deliveries/67-verification-plan/`；`deliveries/67-68-review-evidence-2026-11-07/RESULT.md`（3febaaad：7 RED／85 GREEN）；`integrations/67-68-review-evidence-2026-11-07/README.md` | 3febaaad 在 ccf3f654 内，RF 覆盖且无发现；之后 verification 代码不在改动面。适用（HOOK） |

- 判定 **A**（自身）；关闭顺序受 61 约束。

#### 68 完成判断与有限修复（Blocked by 63、67）

- 1–6：同 67，另有 `deliveries/68-verification-and-bounded-repair/ui-requirement-2026-11-06/`。适用。
- 判定 **A**（自身）；要等 63（B）和 67。

#### 70 模型发送策略（Blocked by 59、69 → 等 69）

| 项 | 证据 | 适用性 |
| --- | --- | --- |
| 1、3–6 | `deliveries/70-model-send-policy/`；review-7dfd 修复 `deliveries/70-model-send-policy/review-7dfd-20261107/RESULT.md`（5b54693f） | RFin 覆盖。适用（HOOK） |
| 2 凭证轮换／停用 | `deliveries/69-70-credential-purpose-2026-11-08/original/RESULT.md`（c1d5e72d：5 RED）；`deliveries/repair70-url-target-2026-11-09/README.md`（9c1996fa：RED 07／GREEN 08）；S1 类型化 `deliveries/review-fix-a9928e98-2026-11-09/README.md`（同一组测试重构前后对照） | 9c1996fa 的 GREEN 被 8b15659e 改过同文件，**身份过时**；8b15659e 的 S1 对照与 HOOK 是当前依据。R1 已解决原 P2，R2 回归表 69/70 无问题 |

- 未决裁定（非阻塞，需让用户可见）：v1 记录不升 v2，用户可推翻（`integrations/70-url-target-2026-11-09/README.md` 协调者决定 1）；query／fragment 判为超出本票。
- 判定 **A**（自身）；69 是 C，所以 70 实际要等 69 关闭。

#### 71 历史与 Trace（Blocked by 60、70）

- 1–5：`deliveries/71-history-and-trace/`（含 quality-fix）；5b54693f（M39）。RFin 的 Standards 覆盖 69/70/71，无 71 发现。
- relay.rs 之后在 c1d5e72d、9c1996fa、8b15659e 中又改过，**身份过时，由 HOOK 覆盖**。
- 判定 **A**（自身）；要等 70。

#### 75 用量费用与结果率（Blocked by 68、71）

- 1–5：`deliveries/75-usage-cost-and-results/pricing-order-fix/RESULT.md`；`integrations/75-pricing-order-2026-11-08/README.md`（1baa4951 hook：Rust 1073）。RFin 明确核对「75 M40 同毫秒计价顺序」无发现。
- 1baa4951 之后 relay、model_service 又改过，**hook 身份过时，由 HOOK 覆盖**。
- 判定 **A**（自身）；要等 68、71。

### B 类（只差本轮原生核验）

#### 51 缓冲与外部修改

- 1、2、5：`deliveries/51-buffer-and-external-changes/` 等多轮。适用（HOOK）。
- 3：编辑器交接 `integrations/51-editor-handoff-2026-11-07/`；`integrations/51-53-61-save-as-target-2026-11-08/`；beab473c `integrations/69-53-admission-2026-11-09/`。适用（HOOK）。
- 4 强退恢复：q2 原生只绑定 51298c75，**身份过时**；自动用例适用。
- 复审：R1、R2、R3 均报告 51 无回归。
- **差的原生项**：RUNBOOK normal-1 第 2–5 步，即 51／63 真实 Tauri/WebView 长 IPC：Monaco 脏标记 → Restore 门控 → 缓冲保留 → 磁盘基线 → 再编辑（`deliveries/p1-native-final-2026-11-09/RUNBOOK.md` §4.1、§5）。
- 残余（非阻塞）：票内注明「Tauri 回调与反向竞争中已打开异名分支未被覆盖命中」。真人 IME 未测，验收不要求。
- 判定 **B**。

#### 53 Change Batch 基线（Blocked by 48、49 closed）

- 1–4：beab473c 归档 59 项哈希；`deliveries/repair53-62-provenance-2026-11-09/`、`deliveries/review-fix-a9928e98-2026-11-09/`、`deliveries/review-fix-b55db383-2026-11-09/README.md`。适用（HOOK）。
- 5「用户可查看批次身份、基线版本和保护状态」：11-03 协调者认定原生 WebView 观察是必需证据。当时的原生早于多次 reviewView／restoreView 改动，**身份过时**。
- 复审：R3 结论无回归，只余 C-1（时钟回拨），已裁定为已知限制。
- **差的原生项**：票内继续条件「51／63 最终原生长 IPC」（normal-1 第 3–4 步的审阅／恢复显示）。
- **关闭前的记录缺口**：
  1. 72438546 C-1 时钟回拨限制尚未写入 53 票的已知限制；
  2. `deliveries/review-fix-b55db383-2026-11-09/README.md:59`「本次没有改变这一点」按 COORDINATOR-LOG 第 51 步须更正，至今未改；
  3. review-72438546 原文没有归档进 INT。
- 判定 **B**（附记录前置）。

#### 61 Pi 编码工具（Blocked by 58 closed、59 open、60 closed）

- 1–6：`deliveries/61-pi-coding-tools/`；`deliveries/57-61-review-dispatch-2026-11-07/RESULT.md`；save-as／基线修复；StepOp（8b15659e）。适用（HOOK）。
- 复审：RFin 覆盖 57/61；R1–R3 报告 61 无回归。
- 第 6 项的真实固定样本按票文交 76 汇总，不是 61 的缺口。
- **差的原生项**：票内继续条件「适用的 51／63 最终原生长 IPC」。
- 说明：61 自身验收项没有要求原生；如果协调者认定该条件只是交接说明，61 可转 A，但仍要等 59。
- 判定 **B**（按票面条件）。

#### 62 版本绑定审阅（Blocked by 51、55）

- 1–4：object identity `deliveries/62-version-bound-review/review-object-identity-20261108/RESULT.md`；rename pair `.../rename-pair-20261108/RESULT.md`；provenance 与 review-fix 两轮。适用（HOOK）。
- 第 3 项混合来源：R1 判定「已解决」（`review.rs:286–297, 341–388, 678–695`），R3 确认 GLOSSARY 与界面映射一致。
- 5「受限 shell 产生改动并演示审阅／接受……」：原生 `62-00..62-13`（11-03 ad-hoc debug）。之后 review.rs、reviewView.ts、protocol 多次改动（对象身份、两侧重命名、OutsideAgentReach 标签），**身份过时**。
- **差的原生项**：票内写明「最终原生核验」，但现有 RUNBOOK §4.1／§5 只覆盖 Restore 门控与恢复，**没有接受／「含你的修改」「归属不确定」「不在 Agent 写入范围」的显示走查**。
  - 需要把这一项补入 normal-1（种子批次即可，不涉及签名、Keychain 或 TCC），否则 62 无法按票面条件关闭。
  - 也可以由协调者明确裁定：沿用旧原生加当前自动用例，并写入票内。
- 关闭前记录缺口：同 53 的第 1、3 项。
- 判定 **B（RUNBOOK 缺项）**。

#### 63 检查点恢复（Blocked by 59、62）

- 1–5：`deliveries/63-checkpoint-restore/review-repair-20261107/RESULT.md`；`integrations/63-review-boundaries-2026-11-07/`；`integrations/51-editor-handoff-2026-11-07/`；本轮 restore.rs 的 OutsideAgentReach 保留项。适用（HOOK）。
- 复审：RFin 核对「63 整组交接」；R1 回归表 63:25–29 通过。
- **差的原生项**：normal-1 第 3–5 步（Restore 门控 → 「让 durio 先写，我的缓冲保留待合并」→ 基线回读 → 再编辑）。
- 记录缺口：63 票没有追加本轮 restore 改动（OutsideAgentReach／MixedSource 结局、`restore_item` JSON 新 tag）的整合说明。
- 判定 **B**。

### C 类（需真实环境、人工或授权）

#### 69 模型设置与 Keychain（Blocked by 48、49 closed）

| 项 | 证据 | 适用性 |
| --- | --- | --- |
| 1–4 | 合成用例（c1d5e72d、5bdf4c00、8b15659e Endpoint）；HOOK | 测试本身适用。**5bdf4c00 的 RED、最终 hook、覆盖、seed binding 原件已确认不可恢复**（`integrations/69-53-admission-2026-11-09/README.md` §69 最终检查原件），交接中的计数只是当时回报。当前只能以 HOOK 证明用例在当前字节上通过，无法回读该修复的有效 RED |
| 5 实际 Keychain 操作 | 真实 A `runs/A-20261104T115055Z/`、B 第三轮 `runs/B-20261104T162431Z/`（用户 11-05 接受） | c1d5e72d 改变了 Keychain 条目内容（同一项内存规范化 Base URL、Responses／Bearer 与秘密），A/B 是旧格式，**身份过时**。票内写明「本轮真实 Keychain／设置面板验收未执行」；P76-PLAN 写明「69 合成 Keychain 计划未执行」 |

- 复审：R1、R2 覆盖 69，无未决发现。
- 缺口：
  - 新条目格式下的真实登录钥匙串产品路径验证（P76-PLAN K1：唯一合成 service＋account，A 创建／读取 → B 读取 → 清理回验）；
  - 5bdf4c00 证据缺口要在新目录对当前候选补证（例如对现有回归用例做有效的逆向或变异对照），并保留缺口记录。
- 继续条件：用户授权 K1 并执行回读；协调者决定补证方式。签名重建前后的稳定性属 74。
- 判定 **C**。

#### 74 Tier A 开发构建（Blocked by 73 closed）

| 项 | 证据 | 适用性 |
| --- | --- | --- |
| 1 稳定 Durio Dev 自签名双击启动 | 无 | 需要 R3 签名授权和实际双击 |
| 2 随包运行时与资产 | `scripts/tier-a/stage.ts` 与测试；`deliveries/74-tier-a-development-build/`（implementation、review-fix-assets、host-and-assets、final-repairs）；HOOK | 自动适用；实际 bundle 待 normal-1／bundle-a |
| 3 五步启动、独占、二次聚焦、诊断、降级 | Host 用例（HOOK）；R1、R2 A-1／S3 已解决 | **待原生**：normal-1 第 1、6、7 步，blocked-1 全程 |
| 4 实际构建完成首次设置、工具链、目录与工作台 | 无 | 待 Tier A 实际包（76 S1 等） |
| 5 稳定签名重建前后 Keychain／TCC 不重弹 | 无 | 待 R3＋K2＋T1 授权 |
| 6 记录构建、SDK、签名身份 | P76-PLAN §3 方案 | 待执行 |

- 另有 ub-mode 门槛：四个 Tauri 回调（setup、setup_window、claim_instance、export_diagnostics）的 unit CRAP 超过 10，需要 RUNBOOK §5 同次 LLVM 覆盖。这一项**待原生**。
- 复审：R1、R2、R3 对 74 无未决发现（A-1、S3 已解决，RollingLog::write CRAP 5.0）。
- 判定 **C**（含 B 部分）。继续条件：normal-1、blocked-1 与覆盖通过；用户授权并完成 R3／K2／T1；完成一次实际双击构建的首次使用流程。

---

## 4. 关闭顺序与前置约束

- **先例**：
  - 57 票注明「在 56 关闭前本票不得关闭」；
  - 75 在 11-06 因「68 仍开放，因此本票继续 open」，待前置关闭后才再关。
  - `docs/agents/issue-tracker.md:24` 也写明「只有所有前置文件均为 resolved 才解除阻塞」。
- 本审计按此把前置当作关闭门槛。如果协调者认为该规则只约束开工、不约束关闭，需要在 CURRENT 中写明并统一适用。

| 链 | 状态 |
| --- | --- |
| 57（前置 56 closed） | 可立即关闭 |
| 59 ← 57 | 关 57 后 |
| 64 ← 59；65 ← 64；66 ← 65 | 依次 |
| 61 ← 59（B） | 原生后，且 59 已关 |
| 67 ← 61 | 等 61 |
| 62 ← 51、55 | 等 51（B） |
| 63 ← 59、62 | 等 62 |
| 68 ← 63、67 | 等 63、67 |
| 70 ← 59、69（C） | 等 69（需 K1 授权） |
| 71 ← 70；75 ← 68、71 | 等 70、68 |
| 76 ← 74、75 | 不判关闭，交用户 |

---

## 5. 父票 47 的 18 行验收

- 状态取值：
  - **已有证据**：当前候选上有适用的自动证据（HOOK 加各子票用例），但还要 76 绑定最终 Tier A 候选，并写入 P1 验收记录；
  - **待原生**：本轮 RUNBOOK 的隔离壳 N；
  - **待真实环境**：Tier A 实包、真实 Pi／OpenDesign 或外部浏览器；
  - **待授权**：P76-PLAN §5 中 R／K／T 编号的用户当次授权。
- P1 验收记录尚未追加任何行，因此 18 行在 47 的正式口径下目前都是「未验证」。

| # | 行 | 证据形式 | 当前状态 | 对应缺口 |
| --- | --- | --- | --- | --- |
| 1 | 跨模块 1：空目录到真实运行 | 自动＋手动 | **待真实环境＋待授权** | S1–S14；R1（Provider 预算与截止）、R6（registry／corepack）、R7（开发数据区，含 72／v33 分叉）、R9（桌面操作）；依赖 74 的 Tier A |
| 2 | 跨模块 2：批准／拒绝／取消／过时审批 | 自动 | 已有证据 | 57/58/59 用例（HOOK）；57、59 尚未关闭 |
| 3 | 跨模块 3：安装／工具／模型／网络故障 | 自动；断网手动 | **自动部分已有；断网手动待授权** | R5：用户亲手断网（D5）；pnpm 实测 R6（55 登记风险） |
| 4 | 跨模块 4：开发服务器退出／端口占用 | 自动 | 已有证据 | 64/65/66；gateway-loss 偶发失败根因未定（残余风险） |
| 5 | 跨模块 5：历史／Trace／未知 | 自动 | 已有证据 | 60/71/75 |
| 6 | 跨模块 6：Gateway 崩溃／强杀重启 | 自动＋手动 | **自动已有；手动待真实环境＋待授权** | 72 原生只在 debug 构建；R8（Tier A 精确 PID kill -9） |
| 7 | 责任 1：工作台 P1 | 自动；系统对话框与 TCC 手动 | **待原生＋待授权** | 原生：normal-1 长 IPC 与保存面板导出；TCC：T1（74 稳定签名 A/B，专用目录）；50 的 Monaco 原生身份过时，由 normal-1 复核 |
| 8 | 责任 2：任务控制 | 自动 | 已有证据 | 57/58/59/62/63/66/73 视图用例；P76 另列门控真实显示（normal-1），不是该行的必需形式 |
| 9 | 责任 3：非 Git 保护与回退 | 自动 | 已有证据（自动） | 53/62/63 用例与 R1–R3；三票自身仍待原生（B） |
| 10 | 责任 4：生命周期 P1 | 自动；退出手动 | **自动已有；退出手动待原生（N），Tier A 待真实环境** | normal-1 第 8 步 ⌘Q 退出审阅、blocked-1 退出；73 q2 原生身份过时；76 S13 |
| 11 | 责任 5：Trace 与用量 P1 | 自动 | 已有证据 | 70/71/75 |
| 12 | 责任 6：Verification P1 | 自动 | 已有证据 | 67/68（固定样本清单发现用例） |
| 13 | 责任 7：单路径模型服务 | 自动 | 已有证据（自动） | 69/70/75；P76 另列 K1／R2 属于 69、76 范围 |
| 14 | 责任 8：权限与安全 | 自动 | 已有证据 | 55/57/59/61；秘密不进项目进程 |
| 15 | 责任 9：Agent Gateway | 自动 | 已有证据 | 56/60/61 |
| 16 | 责任 10：持久化 P1 | 自动 | 已有证据 | 48/56/72/53/69/71；「凭证不持久明文」为合成证据 |
| 17 | 责任 11：部署 Tier A | 自动＋手动 | **待原生＋待真实环境＋待授权** | 原生：normal-1 正常启动、二次聚焦、正常导出，blocked-1 无锁导出，四回调覆盖；真实：双击、五步（S1），稳定签名重建后 Keychain／TCC 不重弹（R3、K2、T1），关窗继续（S13） |
| 18 | 责任 12：隔离 | 自动 | 已有证据 | 55 真实 sandbox-exec；74 降级；N 启动自检只作补充 |

**未满足的行**：1、3、6、7、10、17。其余 12 行的自动证据存在，但正式结论要等 76 绑定 Tier A 候选后才能登记。在此之前，不得宣布任何一行在 P1 记录中「通过」。

---

## 6. 关票前必须先补的记录（不改代码）

1. **53／62**：
   - 把 72438546 C-1（开批后时钟回拨，叠加一次结果未记录的半写保存，记录被排除）写入已知限制；
   - 更正 `deliveries/review-fix-b55db383-2026-11-09/README.md:59` 的「本次没有改变这一点」：结果未知的记录原本不受时钟影响，现在受影响；
   - 依据：COORDINATOR-LOG 第 51 步，以及 R3 Spec §四 (c)。
2. **复审原文归档**：把 Documents `review-72438546/` 两份原文按前两轮的做法归档进 INT `deliveries/p1-coordinator/review-72438546-20261109/`，附 SHA256SUMS。
3. **59/64/65/66/67/68**：票头仍写「待受影响独立复审」，实际已由 RF（59/64/65/67/68）和 RFin（66）覆盖。关闭记录要写明复审映射。57/71/75 同理，对应 RFin。
4. **63**：追加本轮 restore 改动（OutsideAgentReach、MixedSource、保留项 JSON tag）的整合说明。
5. **69**：在关闭或补证记录中保留 5bdf4c00 原件缺失这一事实，补证放新目录，不补写原输出。
6. **70**：把「v1 不升 v2（用户可推翻）」作为单独可见项提交给用户，不和其他批准捆绑。

## 7. 残余风险（非阻塞，供协调者在关票说明中保留）

- gateway-loss 偶发失败根因未定（65／59／72 面）。
- 已知限制：
  - shell 或外部程序在批次期间的写入不可区分；
  - 毫秒窗口与墙钟依赖（含 C-1）；
  - 旧保存记录按请求路径；
  - 别名在操作后被改指（D1 残余）；
  - 嵌套或别名 Workspace 之外不受互斥约束。
- 可选 smell 未处理：O1–O8、N1–N6、R3 S1–S6；建议 S-1～S-5 未处理。
- `maintain_retention` 在异步启动线程上同步扫描日志（S-4／O6），可能拖慢启动，没有观察数据。
- 本审计没有运行任何检查；所有「适用」判断都来自 Git 对象与已归档原文。
