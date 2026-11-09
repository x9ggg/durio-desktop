# 76：完成 P1 固定样本与阶段验收

ID: 76
Type: task
Status: ready-for-agent
State: open
Assignee: none
Blocked by: 74, 75
Parent: 47
Stage: P1
GitHub: none
GitHub last known: not-created
Sync: pending（仅本地发布；追加 2026-11-09 R7／R2 与 Tier A 固定样本运行结果评论、「打开文件夹」面板观察更正、76 最终重跑结果评论；恢复后按真实映射同步正文、父子、阻塞关系及评论；追加 2026-11-09 用户裁定 R5 重试间隔维持票 15 现状；追加 2026-11-10 候选 60014fae 原生复核事实与两项观察；追加 2026-11-10 候选 048ea270 合并与签名事实）
Updated: 2026-11-10（候选 048ea270 合并、hook PASS、A／B 签名未启动；18 行仍未验证，保持 open）

父规格：[47：P1 创建并运行](47-p1-create-and-run.md)。沿用其已确认范围、领域契约、验证规则与授权边界；编号为本地编号。

**What to build:** 以具体构建完成空目录生成待办应用、安装、测试、构建、运行、实际操作、审阅恢复与请求查询，汇总既有 18 行门槛。

**Blocked by:** [74：交付可双击的 Tier A 开发构建](74-tier-a-development-build.md)、[75：展示有来源的费用与结果率](75-usage-cost-and-results.md)。

## Acceptance criteria

- [ ] 验收前绑定具体 Tier A 构建、Pi SDK／模型配置、项目工具链、非 Git 空 Workspace、样本要求、必要检查和当前有效授权；旧 P0 的真实调用授权不继承。
- [ ] 用户从双击应用开始，经真实 Pi 生成 React＋TypeScript 纯前端待办应用，完成依赖安装、测试、构建与开发服务器启动；没有新增后端服务。
- [ ] 在外部浏览器实际添加、完成、删除条目并刷新确认数据保留；durio 内文件／终端输出、逐文件或整批审阅接受／拒绝、检查点恢复及请求查询都可操作。
- [ ] 逐行汇总父规格映射的既有 18 行验收，复用仍适用证据，补齐必要的自动及原生手动检查；每项绑定实际候选与对象，不以原型或单张截图替代。
- [ ] 安装／工具缺失、模型／网络故障、开发服务器退出／端口占用、过时审批、崩溃／强杀重启等按各子票的真实入口证据核对；真实调用仅按本次授权和停止规则执行，故障用受控夹具验证。
- [ ] 结果仅用通过／失败／未验证／不适用并保留首个失败、已知效果和限制；任一必需门槛非通过就不宣布 P1 通过，不改 18 行定义迁就结果。
- [ ] 阶段结果追加至既有 P1 验收记录，发布候选与可回读证据；阶段验收、用户接受、票据关闭和远端发布分别处理，不自动关闭父票 47。

## Scope and verification

74、75 的传递前置覆盖全部其余子票；本票负责真实固定样本和 18 行整体验收，不重新实现已完成能力。

验证沿用[父规格的 Testing Decisions](47-p1-create-and-run.md#testing-decisions)与[18 行验收映射](47-p1-create-and-run.md#18-行验收映射)；本票通过只证明本切片，不自动宣告整个 P1 通过。领域依据：[票 2](02-scope-and-stages.md)、[票 40](40-scope-and-acceptance-consolidation.md)。以现行决议为准，原型与旧记录不覆盖父规格的收口顺序。

## Comments

- 2026-11-03：用户确认 29 张纵向切片后，本票作为 47 的子票在本地发布；标题、范围与直接依赖沿用已确认方案。未认领、未实施、未提交、未推送或写 GitHub，父票 47 保持不变。
- 2026-11-03：票 55 登记风险（协调者）：经产品路径的 corepack 首次下载 pnpm 与 `pnpm install` 未在 55 单独实测（npm 已实测）；本机 Homebrew pnpm 为 corepack shim。固定样本若使用 pnpm，阶段验收须经产品路径实测该段。
- 2026-11-04：方案起草 agent（分支 `codex/p1-76-plan`，基线 `7e7c46e2`）提交阶段验证方案草稿：[plan/README.md](../deliveries/76-p1-stage-acceptance/plan/README.md)，附空白[勾选表](../deliveries/76-p1-stage-acceptance/plan/checklist.md)与两份只读脚本草稿（绑定记录、证据哈希，未运行）。**尚待绑定**：Tier A 构建身份（提交、bundle、SHA-256、cdhash、「Durio Dev」）、随包 Node／Pi SDK 版本、OpenDesign Base URL／model ID／设置修订、Keychain 凭证引用名、项目工具链路径／版本（pnpm 不在绑定阶段运行）、非 Git 空 Workspace、开发数据区与备份、外部浏览器、子票 48–75 关闭状态。**未授权**（R1–R9 逐项待用户决定）：OpenDesign 真实调用（请求上限与截止待定）、真实凭证写入登录钥匙串（不同于 69 的合成 A／B）、签名身份只读核验、TCC 实测（默认不做，取 74 结果）、整机断网手动项、registry／corepack 下载、真实开发数据区写入、按 PID 强杀 Gateway、本机桌面与浏览器操作。待裁定 D1–D7 见方案第 8 节。未执行任何真实动作，未认领；State 保持 open，父票 47、README、SYNC 不改，未推送或写 GitHub。
- 2026-11-04：用户裁定方案（不授权执行 R1–R9，不代替票 69 A、B 的正式授权）：R1 不预设 100 次、执行时定上限并区分 ModelRequest／Attempt、重试与断网计入预算；D1 采用草稿任务原文、不指定包管理器、执行前冻结文本与哈希；D2 固定开发数据区、写入者收束后完整校验备份、保留现场；D3 优先同一 bundle，构建不同须核对证书指纹／DR／entitlements／相关进程后才复用，76 执行文件须对应冻结的 B1–B4；D4 澄清：76 必须由真实 Pi 从非 Git 空目录生成，票 23 的脚本冻结样本只用于复验观察，不是 76 的生成前置；D5 断网由用户亲手、不改其他网络配置、先落实停止再恢复、发送效果按证据；D6 粒度择一但审阅／接受／拒绝／回退／请求查询都要证据；D7 A、B 先于 R2，三者 service＋account 互不复用。方案已按此修订，见 `deliveries/76-p1-stage-acceptance/plan/README.md` §8.1。
- 2026-11-04：票 61 交接（协调者登记）：61 第 ⑥ 项的真实 P1 固定样本由本票汇总确认；61 的自动闭环为真实 Pi 1.4.0＋假上游。read 不再自动匹配 macOS 文件名变体（范围边界修复的代价），固定样本中若含此类文件名需注意。

- 2026-11-06：协调者交接。D2 规定的真实开发数据区发生过票 72 分支的 v33 迁移。R7 仍待授权；在授权和备份就绪前，不得用 Tier A 启动该区或以脚本打开其库。执行时应结合 74 的最终迁移及指纹核对已知分叉，保留真实区、快照与实际后续写入。固定任务与 18 行门槛沿用原文。 事件与隔离复现见[72 原生实验记录](../deliveries/p1-coordinator/72-native-incident/README.md)。
- 2026-11-06：独立准备修复（`codex/p1-fix-76-digest`，基线 `5f48b50fc7c59b00c722a27407930c65f76bc388`）仅修正 [plan/evidence-digest.sh](../deliveries/76-p1-stage-acceptance/plan/evidence-digest.sh)：以完整物理路径精确排除输出及本次临时文件，避免树外同名输入漏项；独占临时文件、失败清理、pipefail 和不覆盖发布保护原有输入及现有输出。真实脚本入口在合成临时目录中完成实际 RED→GREEN，最终 12 项通过，首个失败和中间轮原始输出保留，见[修复日志与复现入口](../deliveries/76-p1-stage-acceptance/digest-fix-2026-11-06/LOG.md)及[最终 receipt](../deliveries/76-p1-stage-acceptance/digest-fix-2026-11-06/checks/13-final-green/receipt.json)。Bash 不受现有 crapper／dryer／mutator 支持，不声称指标达标或自动变异全杀。未认领或启动整票，`State: open`、`Assignee: none`、`Blocked by: 74, 75` 保持；未执行 R1–R9／S1–S14、未访问真实证据或开发数据区，也未进行模型、Keychain、签名、TCC、GUI 或远端动作。Tier A 候选、当次授权、预算及用户接受／关闭仍待原条件满足。
- 2026-11-06：发布竞态后续修复（`codex/p1-fix-76-exact-publication`，代码 `9aa0048396b84c02b68b78046b47dafb4c34de36`）：从集成 `53d57777` 建立独立树，正常合并并保留旧 76 修复及原始失败产物。原 `mv -n` 在哈希期间遇到新目录／目录 symlink 会把临时清单移入其中并返回成功，迟到悬空 symlink 也会被替换；先核对原脚本字节并再次保存有效 RED，再改用 macOS 自带 `/bin/link` 原子创建精确输出路径。现有或并发出现的目标均拒绝且不改其内容，原独占临时文件、pipefail 与退出清理保持；输出父目录须支持硬链接，不支持时安全失败。原 12 项与新增 4 项真实脚本入口检查共 16/16 PASS，见[来源、修复与限制](../deliveries/76-p1-stage-acceptance/exact-publication-fix-2026-11-06/README.md)、[canonical receipt](../deliveries/76-p1-stage-acceptance/exact-publication-fix-2026-11-06/checks/03-canonical-green/receipt.json)及[行动日志](../deliveries/76-p1-stage-acceptance/exact-publication-fix-2026-11-06/LOG.md)。Bash 指标及自动变异仍无工具支持，不宣称达标；此次没有产品代码变更，没有执行 R1–R9／S1–S14、Rust、GUI、模型、Keychain、签名、TCC 或真实开发数据操作。76 保持 open／未认领，47／76 接受及关闭仍由用户决定；`Sync: pending`，未推送、未写 GitHub。

- 2026-11-06：精确发布修复已通过 fresh merger 正常合并 `48a598343a299de321ea6d99014de4a81655e9a4`，归档候选 `ee0bae94`。文档 hook 通过，120 个来源路径原字节保留，真实脚本入口的 16 项结果按相同源码复用。协调者核对脚本、hook 原件及输入清单哈希一致，见[整合记录](../deliveries/76-p1-stage-acceptance/exact-publication-fix-2026-11-06/checks/merge-20261106-01/README.md)。Tier A 与当次 R1–R9 授权继续等待，76 保持 open／未认领。
- 2026-11-09：R7／R2 结果（[R7／R2 交付](../deliveries/r7-r2-2026-11-09/README.md)）：A′（CDHash `bec636f2…`，Team `4WSZ5T33CY`）在 Finder 双击首启固定开发数据区时，票 72 的 v33 分叉升 v34 迁移被拒（`duplicate column name: process_started`），整个升级已回滚，核心库仍为 v33，启动被阻止在第 2 步，无数据损坏；迁移前快照 `backups/core-v33-01a1bfaf-a4c1-70d5-a128-447533b4dc84.db` 已生成，界面、host.log 与磁盘重算的 SHA-256 一致（`7a961f79…`）。这是 [21](21-macos-deployment.md):215「新构建首启迁移前快照」的正面证据；迁移进度界面未观察到（失败早于首次截图），「旧构建拒绝新 schema」不在本次范围。用户选择「归档分叉，用全新数据区（推荐）」：按产品流程退出后，原数据区改名为同级 `app.durio.desktop.dev.v33-fork-20261109`（改名前后 43 个文件 SHA 一致，不删除；另有只读完整备份 `~/Durio-artifacts/2026-11-09/r7-backup/`）。新数据区双击首启成功：直接建库 v40（无需快照），五步 ①–④ ✓、⑤ 工具链「–」（尚未登记），无系统提示。R2 已完成：用户本人在设置页输入并保存凭证，凭证引用 `opendesign-p1`，设置修订 1 显示「可用」，全程无 SecurityAgent 提示；0 次模型请求，凭证值未被读取。
- 2026-11-09：Tier A 固定样本运行（[76 运行 README](../deliveries/76-run-2026-11-09/README.md)、[绑定](../deliveries/76-run-2026-11-09/binding/binding.md)、[逐步日志](../deliveries/76-run-2026-11-09/real-run/log.md)；A′ CDHash `bec636f2…`，产品 `d347ecba`／INT `fa7a15fb`，默认 v40 数据区，凭证 `opendesign-p1`，Workspace `~/Durio-artifacts/2026-11-09/76-ws`）。S1–S14：S1–S5、S7–S11、S13 通过（S3 经打开请求进入，系统面板路径未验证）；S6 未验证（ToolCall 内 tsc、vitest 33 通过、build exit 0，但 VerifyReport「有必需条件未验证」，Run 被停时验证未完成）；S12 未验证（Trace 汇总与逐次 usage 已见，界面内请求原文／响应流未打开）；S14 未验证（模式法 0，按值计数待用户运行 `manual/s14-value-count.sh`）。计数：ModelRequest 31／Attempt 31，超出当时 ModelRequest 上限 30（越线 1：执行者在第 30 次后点停止，第 31 次已先发出；全部 200，无自动重试），Run 因停止操作记为 failed／aborted，之后 0 次模型请求。随后用户把上限改为「请求无上限限制，attempt也是」（截止时间与重试边界不变，协调者日志第 140 步）。18 行本轮仍全部为未验证（E0 前置 62、63、68、74、75 open；S6、S12、S14、R5 未验证；R1 越线）。R8 PASS：kill -9 Gateway 52205 后约 1 秒自动拉起 53469，⌘Q 后双击重开核对通过；降级态未观察到，跨模块 6 仍未验证。R5 未执行。新发现两项：「打开文件夹」系统面板 cmux 与用户都无法操作，原因待复现（亦记于 [74](74-tier-a-development-build.md)）；终端 WebView 输入框把 `--` 替换为破折号改写命令（记于 [64](64-interactive-terminal.md)，64 已重开，修复在 `codex/p1-repair64-smart-dash`）。下一步：64 修好后在最终候选上重新冻结、重签并完整重跑 76，R5、S6、S12 放到那一轮（协调者日志第 141 步）。本票保持 open，18 行定义不改，不关闭 47／76。
- 2026-11-09：更正（只追加，上文原记录不删）：上文「打开文件夹」系统面板「cmux 与用户本人都无法操作」一项撤回。用户在没有自动化干扰时复现，原话是面板「可以正常点」。当时点不动，是因为 cmux 全屏终端挡在前面，加上 agent 光标覆盖窗压在侧栏上，不是产品缺陷，不再待复现。S3 当时经打开请求进入、系统面板路径未验证的记录不变。本票保持 open。
- 2026-11-09：76 最终重跑（[76 最终重跑](../deliveries/76-final-2026-11-09/README.md)、[绑定](../deliveries/76-final-2026-11-09/binding/binding.md)、[逐步日志](../deliveries/76-final-2026-11-09/real-run/log.md)；最终签名 A CDHash `5dfe72ac…`，INT `9c8d8c95`，Team `4WSZ5T33CY`，默认 v40 数据区，Workspace `~/Durio-artifacts/2026-11-09/76-ws-final`）。S1–S14：S1–S5、S7–S13 通过（S3 经打开请求进入）；**S6 失败**：Run 自然完成，VerifyReport（计划 v2）「有必需条件未验证，未完成」，test／build「尚未检查」，原因是 Agent 实际命令与计划命令不一致；S14 通过：模式法 0，用户本人约 13:57Z 运行 `manual/s14-value-count.coordinator.sh` 按值计数，默认数据区、Caches、76-ws／76-ws-final、76-data-before／76-final-data-before、76-final 与 76-run 证据目录 8 处全部 0（钥匙串授权选「允许」，SecurityAgent 13:57:25–27Z；[输出](../deliveries/76-final-2026-11-09/manual/s14-value-count.coordinator.txt)，凭证值未被读取或记录）。K2、T1、64 原生步骤 1–8、R8、R5 均 PASS。计数：本轮 ModelRequest 28／Attempt 30（主样本 27/27：第 1 轮 16，第 2 轮 11；R5 1/3）；首个失败是第 1 轮第 16 次请求遇上游 HTTP 520（产品按设计不重试，用户允许同一 Task 续作）。18 行仍全部**未验证**：E0 前置（62、63、68、74、75 open）不满足且 S6 失败。待用户决定：(1) S6 Agent 实际命令与计划命令不一致导致必需条件未验证，是否需要产品改动；(2) 等宽字体把 ` --` 渲染得粘连（字节原样）；(3) `manual/r5/offline-try1-noaction/` 173 MB 截图（无操作的第 1 次尝试，325 个文件，已入 Git）是否保留；(4) R5 观察：3 次 Attempt 集中在约 5.4 s 内（退避约 0.9 s、4.5 s），短暂断网可能来不及恢复；卡片错误原文是 relay 的原始 JSON（`{"message":…,"type":"durio_relay"}`），没有面向用户的断网提示。50、51、64、67 已据本轮原生步骤再次本地关闭。[整合记录](../integrations/76-final-2026-11-09/README.md)。本票与 47 不关闭，未推送、未写 GitHub。

- 2026-11-09（四分支合并与新候选）：上条待决 (4) R5 的两项：重试间隔由用户在对话中裁定**维持票 15 现状**（AskUserQuestion「维持现状（推荐）」，协调者转述），`RetryPolicy::DEFAULT` 不改，裁定已追加到[票 15](15-model-services.md) Comments；卡片显示 relay 原始 JSON 已修（`RunSummary.last_attempt_unreachable`，断网时显示「无法连接模型服务…请检查网络后重新发送」，复审 review-25e2bb45 无硬缺陷）。待决 (1) S6 命令不一致与 (2) 等宽字体 ` --` 粘连也已修复。四条分支（62 标签补证 `53df1c61`、mono-dash `08bfc9fb`、R5 `25e2bb45`、S6 `4116eb9e`）已合入 INT `60014fae`，合并后完整 `pnpm check` PASS（Rust 1128／0／26，desktop 425、gateway 48、scripts 142）；新 A／B 已构建并以 Apple Development（Team `4WSZ5T33CY`）签名，外层 CDHash A `bace8705…`、B `cf443a4b…`，**均未启动**。62、63 已本地关闭；68（待新 A 上 S6 原生复验）、74、75 仍 open。原生复核顺序：74 首次使用 → S6 → mono-dash → R5。本票与 47 不关闭。[R5 断网修复](../deliveries/r5-offline-2026-11-09/README.md) · [合并与签名记录](../deliveries/final-60014fae-2026-11-09/README.md)。未推送、未写 GitHub。

- 2026-11-10（候选 60014fae 原生复核，只记事实）：签名 A CDHash `bace8705…`，空数据区（旧区改名 `*.v40-76final-20261110`），[原生复核](../deliveries/native-60014fae-2026-11-10/README.md)（`70fbbd07`，仅 `.scratch/`，已快进进入 INT）。74 首次使用通过（Go to Folder 与 Tier A 诊断导出／隔离降级未复核）；SecurityAgent 0 命中；**S6 原生通过**：第 2 轮 Pi 逐字运行 `npm run test`／`npm run build`，VerifyReport 计划 v2 test、build 均「通过」，只余 requirement；mono-dash 五个表面通过；**R5 通过**：间隔 1.220 s、4.707 s，failed／model，卡片为确切纯文本、无 JSON，Trace 显示原文 dns error，恢复后无续发。计数 MR 20／Attempt 22。76-final 记录的 S1–S14 其余各行结果不变（对象仍为候选 9c8d8c95 签名 A `5dfe72ac…`）。68、75 已据此本地关闭；74 仍 open。两项观察：(a) 测试命令调整为计划 v3 后，计划「测试」行仍显示绿色「通过 · 计划 v2」，而总结论正确显示「证据已失效」，容易误读，是否修改由用户决定；(b) 核心库 `run.status_detail` 仍存 relay JSON（`durio-relay API error (502): {"message":…,"type":"durio_relay"}`），卡片不显示。18 行仍为未验证（E0 前置 74 open）。本票与 47 不关闭，未推送、未写 GitHub。

- 2026-11-10（候选 048ea270 合并与签名，只记事实）：上条观察 (a) 已修复。修复的是计划行与判断同源（`codex/p1-fix-plan-row-stale` `cf2e079c`，快进进入 INT），排除项显示「未判断」。62 的卡片布局修复（`codex/p1-fix-review-card-layout` `a63c45e8`，`--no-ff`）也一并合入，INT 现为 `048ea270`（tree `69d5ffa9`）。相对 60014fae，产品改动只有 `verificationView.ts`／`.test.ts` 与 `ReviewPanel.tsx`。合并后完整 `pnpm check` PASS：Rust 1128／0／26，desktop 426、gateway 48、scripts 142。新 A、B 都从 `048ea270` 构建，以 Apple Development `97D3EFB6…`（Team `4WSZ5T33CY`）签名，外层 CDHash A 为 `e98400f4…`，B 为 `77fd8675…`。deep strict 两者都是 exit 0，外层 DR 与 60014fae 相同，两者**均未启动**。观察 (b)（`run.status_detail` 存 relay JSON）未改。18 行仍未验证（E0 前置 74 open）。本票与 47 不关闭。[合并与签名记录](../deliveries/final-048ea270-2026-11-10/README.md)。未推送、未写 GitHub。
