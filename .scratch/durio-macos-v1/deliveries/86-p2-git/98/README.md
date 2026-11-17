# 98：让 durio 解决合并冲突

实现分支 `ticket/98-agent-assisted-conflict-resolution`，起点 `f3e68cd4dee9dd14fb33ec23bdef331a93e06769`。产品提交 `ed1084fac30e50268ac98e79f2534e262f4ba6a0`（tree `54c6e0367aca7857e2be621a5eef6bcf3c36c407`）已通过正常 hook 的完整 `pnpm check`，见[完整检查绑定](full-check.json)。七条验收逐项绑定见 [acceptance-evidence.json](acceptance-evidence.json)。实现者已正式交回（2026-11-18）；本票保持 open，集成与技术关闭由 fresh merger 完成。

原始证据根：`/Users/nineofour/Durio-artifacts/p2-git-86/98/`。持久检查点为其中的 `IMPLEMENTER_CHECKPOINT.json`；每次检查的计划、原始 stdout／stderr、Git 身份、输入前后哈希与回执均保留。原件哈希见 [RAW-MANIFEST](RAW-MANIFEST.json)，行动与理由见 [ACTIONS](ACTIONS.md)（持久原件的镜像）。

## 实现与接口

- 合并冲突组的「让 durio 解决」只预填可编辑的普通 Turn，保留当前会话选择、用户已有文字与附件。用户仍须点击发送，附件可移除，草稿可清空；没有冲突、状态失败或显示的是旧 Workspace 时不提供入口。
- 新增 `AttachmentRequest::GitConflicts`。发送时宿主重新读取当前 Workspace 可见的冲突清单、冲突类型、二进制标记、分支／游离 HEAD 与进行中 Git 操作，复用已有上下文的版本、Blob 与核心库记录。二进制或已删除文件不必作为文本读取。
- 没有冲突、不是仓库、读取失败、含宿主已知秘密或超过单附件上限时拒绝整次发送。文件附件和生成附件共用 `require_read_size`；既有 Turn 合计上限继续适用，不截断冲突清单。秘密值同时按编码前原始分支／路径和编码后的附件核对，JSON 转义不能绕过检查。
- 四项约定只加入带该附件的 Turn 的系统指示，并随附件保存。`InstructionText` 使用明确的宿主来源 `durio:git-conflict-resolution`，不虚构 Workspace 文件；仓库事实只在用户附件中。后续普通 Turn 没有这条特殊系统约定。
- 授权、写入归属、未保存门控、改动批次和拒绝恢复均走现有普通 Run 路径。宿主没有自动暂存、继续、提交或中止操作；指示本身不强制真实模型遵守约定。

## 逐项自动验收

依据[票 98](../../../issues/98-agent-assisted-conflict-resolution.md)、[票 41 Q7](../../../issues/41-git-operations-surface.md#agent-辅助解决q7)与[父规格 86](../../../issues/86-p2-git-operations.md)。本票覆盖 P2 场景 12，不宣告 P2 Git 整行通过。

| 票 98 条目 | 自动证据 |
| --- | --- |
| 预填当前会话、可编辑或取消、附件清单与进行中操作 | `gitConflictResolutionView.test.ts` 的草稿／原文保留／附件移除用例；宿主主 E2E 核对同 Session／Task，并从公开上下文读回含文本、二进制、删除／修改及 merge 的快照；实际请求也包含这些事实。薄组件只接通该视图与原发送框。 |
| 实际模型指示含不暂存、不继续、不提交、不中止 | `conflict_resolution_is_an_ordinary_reviewable_run_and_rejection_restores_the_markers` 经真实 Gateway、Pi SDK、宿主中继和假上游，读取实际 system／developer 消息逐句断言；后续普通 Turn 无特殊约定。 |
| 普通授权、写入与未保存门控 | 主 E2E 在真实监督器内写工作文件成功，写另一个已存在的临时目录被拒；`conflict_resolution_uses_the_ordinary_unsaved_send_and_write_gates` 证明取消发送不受理、不发模型请求，disk-only 发送仍在真实 write 覆盖前等待用户决定，放行后才改磁盘。 |
| 待审阅批次，基线为带标记磁盘 | 主 E2E 经公开 Review 接口读到 Pending，Inline Diff 基线精确等于 merge 产生的带标记版本。 |
| 拒绝后恢复标记 | 同一 E2E 经公开 Restore 入口整批拒绝，磁盘逐字恢复；没有用伪造内部批次替代 Run 的真实写入。 |
| index／进行中操作交给用户 | 主 E2E 比较 index 与 MERGE_HEAD 原字节、HEAD 身份，Run 完成及拒绝恢复均未自动改动 Git；外部中止后已发送的附件快照仍不变。 |
| 无冲突无入口 | 纯视图覆盖空列表、非仓库、失败与旧 Workspace；发送时又由宿主重新核对，不把旧草稿视为当前冲突事实。 |

附加失败路径：`conflict_resolution_refuses_missing_stale_unreadable_or_sensitive_context_without_sending` 、`conflict_resolution_refuses_known_secret_values_even_when_json_escapes_them` 与真实 400 文件的超限清单；均在发送前拒绝。引号场景分别覆盖真实分支名与冲突路径，并保留编码前后两个方向的匹配；没有访问真实钥匙串。大小边界复用既有公开 `turn_context::prepare` 的单项／合计恰好到上限与多一个字节回归。

## 检查与度量

- 有效 RED：`red-view`、`red-view-draft`、`red-host`、`red-size`、`red-escaped-secret`。首个宿主 RED 是真实入口拒绝尚不支持的冲突附件；大小 RED 是超限真实清单被错误受理；第五份 RED 用真实 Run 和合成凭证库替身证明含引号的已知值因 JSON 转义被错误受理，普通文件阳性对照先证明该值已被宿主登记。编译失败、门控夹具前提错误与无 receipt 的变异没有计作 RED。
- `coverage-rust-escaped-secret`：27 passed／0 failed，含 13 个 Turn 端到端回归与 14 个既有上下文模块回归，输入与当前 Rust／测试字节完全一致；`coverage-ts-frozen`：26 passed／0 failed。TS 之后仅生成协议的三条注释改变，实际产品函数字节不变，`coverage-applicability.json` 有精确重建与哈希证明。
- 实际 crapper：18 个变更产品函数全部 CRAP <10，最高 6。纯 React 呈现函数保留实际 0% 原生覆盖值，没有冒充原生验收。
- 实际 dryer：宿主、前端和协议全扫描的 61 个候选均不与本票变更函数重叠，没有新增 >=0.8 重复。
- [最终变异](mutation-summary-final.json)：30 个当前唯一候选全部有效 KILLED（13 工具＋17 语义），0 存活、0 判为等价。原始计数 KILLED 42／INVALID 1／UNCOMPARED 2，另有 1 次无 receipt 的封装失败，均不计 K。秘密编码修正前的 28 个有效 K 原件完整保留；修正只涉及新模块，前端 12 项全部输入一致、父模块 6 项按 `reuse-escaped-secret.json` 的精确原代码／原用例与新 27 例回归复用，受影响新模块 12 项重新执行。所有失败／重复／无效原件保留，不用工具终端标签代替 compare。
- [正常完整检查](full-check.json)：`product-commit-2` exit 0；desktop 486、Gateway 48、fixtures 145 全通过，Rust 1195 passed／0 failed／26 既有 ignored；协议、格式、文档、类型与 Clippy 同时通过。378 项产品输入与提交逐字一致，暂存 tree 等于提交 tree。首次 hook（`product-commit-1`，exit 1）因本树 ignored `sidecars` 为指向主树的符号链接，被 `scripts/tier-a/stage.test.ts` 的越界检查正确拒绝；按固定字节物化运行时后正常重试，见 `runtime-materialization.json`，未改产品或降低检查。
- 逐项绑定审计（2026-11-18，只读原件、未重跑检查）：七条验收的每个用例都在 PASS 回执中为 passed，且在同一产品 HEAD 的完整 hook 日志中通过；GREEN 回执在提交前工作区运行，`coverage-rust-escaped-secret` 的 228 项输入与 HEAD 逐字一致，`coverage-ts-frozen` 只差生成协议的三条注释。没有缺证据的条目。生成脚本为原件目录的 `closeout-binding.py`。

## 自主裁定、合并与限制

冲突清单和操作信息采用一种可移除的专用附件请求，在发送时冻结，复用已有附件上限、幂等受理和 Blob／核心库记录，不新增执行模式、授权类型或 Git 写操作。清单范围沿用 95 的当前 Workspace 展示范围，操作类型仍属于整个 Repository；不推断范围外冲突已解决。

`NextTurn` 在工作台集中持有草稿文字和附件，既有文件树／选区入口继续共用；切换 Workspace 沿用只清附件的旧规则，保留原输入。93／94 对 `App`、`ReviewPanel`、`GitChangesPanel` 的面板挂接应在合并时与本票的预填回调同时保留。2026-11-18 对 INT `12b200af3` 的只读试合并（`git merge-tree`）在 `GitChangesPanel.tsx`、`ReviewPanel.tsx` 出现内容冲突，`App.tsx` 与生成协议自动合并。新增协议枚举须由 Rust 源重新生成 TS，不手写生成文件。

未运行原生 UI、真实 Provider／模型、真实凭证、默认应用数据区、TCC 或签名操作；未推送、未合 main、未写 GitHub，不修改 P2 场景或结果。真实模型是否遵守提示不在本票门槛内；技术关闭仍须并入后检查；产品接受交给用户。
