# 74：交付可双击的 Tier A 开发构建

ID: 74
Type: task
Status: ready-for-agent
State: closed
Resolution: completed（2026-11-10 候选 048ea270 签名 A 上 Tier A 诊断导出、隔离降级与 Go to Folder 复核后，六项验收均有证据，本地关闭）
Assignee: none
Blocked by: 73
Parent: 47
Stage: P1
GitHub: none
GitHub last known: not-created
Sync: pending（追加 2026-11-09 Codex 入包布局修订及复审修复评论、签名身份变更及 K2／T1 结果评论、R7／R2 与 76 Tier A 运行结果评论、「打开文件夹」面板观察更正、最终 R3 与 76 最终重跑结果评论；未同步远端；追加 2026-11-10 候选 60014fae 空数据区首次使用原生核验；追加 2026-11-10 Closeout record：候选 048ea270 原生复核后本地关闭，Go to Folder 观察与 Escape 更正；追加 2026-11-10 候选 048ea270 两轴复审处置）
Updated: 2026-11-10（追加候选 048ea270 两轴复审处置；保持 closed）

父规格：[47：P1 创建并运行](47-p1-create-and-run.md)。沿用其已确认范围、领域契约、验证规则与授权边界；编号为本地编号。

**What to build:** 打包运行时及界面资产，完成启动诊断、二次启动聚焦；验证稳定签名重建后的 Keychain／TCC 行为。

**Blocked by:** [73：关窗继续与协调退出](73-window-and-quit.md)（已再次技术关闭，Host 切片前置恢复）。

## Acceptance criteria

- [ ] 产出 macOS arm64／27.x 的 Tier A 开发构建，以稳定 Durio Dev 自签名和既定 .dev identifier 双击启动，使用独立开发数据区。
- [ ] 随包包含固定且校验来源的控制侧运行时、Gateway、独立监督器及 Monaco／xterm.js／字体等必要资产，资源路径不依赖开发源码目录；随包 Node 不替代项目工具链。
- [ ] 落实既定五步启动、数据区独占、二次启动聚焦、启动诊断与隔离自检降级；离线可浏览已有历史，无遥测。
- [ ] 实际构建能完成首次模型设置、工具链登记、目录打开与工作台使用；关窗继续和退出协调沿用真实生命周期，不靠开发终端维持产品活动。
- [ ] 在稳定签名重建前后实际验证 Keychain／TCC 不反复弹授权，签名、entitlements 与资源布局符合既定接缝；相关证书／凭证操作遵守当次授权。
- [ ] 记录构建、SDK／运行时、签名身份和验证对象；不把 tauri dev 或普通浏览器结果当作本票打包验收。

## Scope and verification

只交付 Tier A；不加入 Developer ID、公证、DMG、updater、Intel 或其他 Provider 准入。

验证沿用[父规格的 Testing Decisions](47-p1-create-and-run.md#testing-decisions)与[18 行验收映射](47-p1-create-and-run.md#18-行验收映射)；本票通过只证明本切片，不自动宣告整个 P1 通过。领域依据：[票 21](21-macos-deployment.md)、[票 25](25-isolation-route.md)、[票 22](22-project-workbench.md)、[票 15](15-model-services.md)。以现行决议为准，原型与旧记录不覆盖父规格的收口顺序。

## Comments

- 2026-11-03：用户确认 29 张纵向切片后，本票作为 47 的子票在本地发布；标题、范围与直接依赖沿用已确认方案。未认领、未实施、未提交、未推送或写 GitHub，父票 47 保持不变。
- 2026-11-03：票 54 交接（协调者登记）：五步启动诊断尚无「工具链核对」步骤，`StartupReport` 未改；工具链核对目前在工具链面板读取时进行。由本票的启动诊断决定如何呈现。

- 2026-11-06：协调者交接。默认开发区当前含 72 测试分支的 v33；该序号在集成分支属于 75。仅凭 user_version 不能证明 schema 相容。先在合成副本核对 72 最终迁移顺序及拒绝不兼容库的行为，保留构建依据。稳定签名包与真实数据区的启动、核验或恢复须分别绑定候选和对象取得当次授权。 事件与隔离复现见[72 原生实验记录](../deliveries/p1-coordinator/72-native-incident/README.md)。

- 2026-11-06：独立只读准备已归档，[准备报告](../deliveries/74-tier-a-development-build/preparation-20261106/README.md)与[源码快照](../deliveries/74-tier-a-development-build/preparation-20261106/source-snapshot.json)绑定 `a4e346d4`。整理随包运行时、资源定位、五步启动、单实例和诊断的现有接缝及缺口，保留特定旧72/v33分叉经真实 CoreStore 入口拒绝迁移的既有合成证据；不扩大为通用 schema 指纹门槛，不表示真实默认数据已核验或修复。未实施、编译、启动应用或执行签名／凭证／TCC动作；74保持open／未认领并等待73。
- 2026-11-09：Go to Folder 观察项（未定因，不阻塞技术实现）：导出诊断包时，在保存面板中按 ⌘⇧G 打开 Go to Folder，再用 Return 或 Escape 结束它，整个保存面板会一起关闭，`export_diagnostics` 返回 `Ok(None)`，界面无提示、不写文件；从 Go to Folder 的候选行双击进入目录则面板保留，之后可正常保存。根因未确认，可能在 rfd 的 sheet 方式（`set_parent(main)`）与嵌套 sheet 的交互，也可能是 macOS 27 面板服务的行为；未与非 sheet 面板或其他 App 对照。协调者裁定为观察项（COORDINATOR-LOG 第 64 步），要求在 Tier A 真实环境中复核。 证据：[原生观察记录](../deliveries/p1-native-final-run-2026-11-09/OBSERVED.md)「系统保存面板的自动化尝试」第 6、7、9、11、13 次与「补跑 normal-2」。
- 2026-11-09：Codex 入包布局修订（[整合记录](../integrations/repair74-codex-layout-2026-11-09/README.md) · [交付](../deliveries/repair74-codex-layout-2026-11-09/README.md)，产品提交 `8b0db90c`）：Mach-O 留在 `Contents/Helpers/codex/`（保留 OpenAI 原签名）；非代码文件（`LICENSE`、`NOTICE`、`RIPGREP-LICENSE-MIT`、`package.json`、`vendor/aarch64-apple-darwin/codex-package.json`）移到 `Contents/Resources/durio/codex/`；包根原位放相对符号链接 `Helpers/codex/vendor/aarch64-apple-darwin/codex-package.json` → `../../../../Resources/durio/codex/vendor/aarch64-apple-darwin/codex-package.json`（Codex 运行时靠它把 `codex-path/rg` 加入 PATH）。原因：R3 对 A 的外层签名失败（`code object is not signed at all`，subcomponent 为 `Helpers/codex/…/codex-package.json`），codesign 要求 `Helpers` 只放代码，见 [R3 记录](../deliveries/r3-signing-2026-11-09/README.md)。已实测 Tauri 2.12.4（`tauri build --no-sign`）保留 `bundle.macOS.files` 中的相对符号链接；adhoc 签名副本 `codesign --verify --deep --strict` 通过。本票及票 32 正文中「附许可文件于 Helpers/codex」一类表述以本条为准，正文不改写。R3 需在本修复整合后重新冻结 A 再继续签名。本票保持 open。
- 2026-11-09：Codex 布局复审修复（候选 `3ec4c3fb` 的 Standards／Spec 复审，产品提交 `d347ecba`，只改 `scripts/tier-a/` 3 个文件；[交付](../deliveries/repair74-codex-layout-2026-11-09/README.md#复审修复候选-3ec4c3fb-的-standardsspec-复审) · [整合记录](../integrations/repair74-codex-layout-2026-11-09/README.md#第二次整合)）：四项确定问题均已修复。S1／Spec b：`filesIn` 遇符号链接一律拒绝，只精确放行 Codex 清单链接，链接目标须与常量完全一致，manifest 中其他链接条目报 `unexpected link`；Spec a：`--verify` 按磁盘遍历 `Contents/Helpers`，除该链接外每个文件须通过 `assertArm64Executable`；S3：manifest 条目在边界解析为恰好 `{path, sha256}` 或 `{path, link}`；S2／Spec c：链接缺失或不符报带标签的 `missing asset`／`link target mismatch`。RED／GREEN 见 `checks/repair74-codex-layout/12-red`～`19-green`（`10-red` INVALID、`11-red` 被取代，均保留）；`scripts/tier-a/` 35 个用例通过；最终代码重新 staging 真实布局，`--verify` 通过、布局与前一轮一致；CRAP 最高 7.0、dryer 无候选、自动变异 22／22 与手工 N1–N10 全部 KILLED。INT 以 `--no-ff` 并入 `b5d98ea9`，非 `.scratch/` 与 `d347ecba` 逐字节一致，复用来源 hook（cargo 1122／0／26 ignored，desktop 421、gateway 48、scripts 142）。裁定已回写票 21、32 的 Comments。可选 smell S6、S7（测试中的 `startsWith('..')`）、S9、S10 未处理。R3 仍需在本修复上重新冻结 A 后重做。本票保持 open。
- 2026-11-09：签名身份变更与 K2／T1 结果（[R3 签名](../deliveries/r3-signing-2026-11-09/README.md) · [K2／T1（Durio Dev）](../deliveries/k2-t1-2026-11-09/RESULT.md) · [K2（Apple Development）](../deliveries/k2-appledev-2026-11-09/RESULT.md) · [T1（Apple Development）](../deliveries/t1-appledev-2026-11-09/RESULT.md) · [整合记录](../integrations/signing-identity-2026-11-09/README.md)）：用户选择「改用 Apple Development（推荐）」，[ADR 0003](../../../docs/adr/0003-apple-silicon-only-bundled-runtime-developer-id.md) 2026-11-09 修订，Tier A 改用本机 Apple Development 身份（SHA-1 `97D3EFB6F2741CE2124928DD9DF16FD00071FA23`，Team ID `4WSZ5T33CY`，2027-08-10 到期）；产品代码无 Durio Dev 引用，不需改代码。Durio Dev（无 Team ID）签名的 A／B：K2 FAIL（重建的 B 读取 A 建的合成条目时弹出 SecurityAgent 钥匙串提示；推断 partition list 对无 Team ID 签名按 cdhash 记录），T1 PASS，Node 冒烟 PASS。同一冻结件改用 Apple Development 签名的 A′／B′（cdhash 不同、DR 与 Team 相同）：K2 PASS（B′ 读取全程无钥匙串提示），T1 PASS（A′ 首次 TCC 提示由用户允许，B′ 不重弹）。Team ID 是唯一变量；partition list 未直接读取。 本票正文中「稳定 Durio Dev 自签名」一类表述以本条为准，正文不改写。逐项判断：验收 5「稳定签名重建前后 Keychain／TCC 不重弹」在 Apple Development 身份下已有 K2、T1 实测证据（A′／B′ 以隔离 HOME 经 `open -n --env HOME` 启动，不是双击，未进默认 `.dev` 数据区），签名与 entitlements 接缝见 R3；验收 1「双击启动、独立开发数据区」与验收 4「首次使用流程」仍需 R7 之后在 Tier A 上实跑。剩余缺口：(1) 双击 Tier A 首启及首次使用流程；(2) R7 固定开发数据区的迁移与快照观察；(3) Tier A 真实环境中 Go to Folder 观察项复核。本票保持 open。
- 2026-11-09：R7／R2 结果（[R7／R2 交付](../deliveries/r7-r2-2026-11-09/README.md)）：A′（CDHash `bec636f2…`，Team `4WSZ5T33CY`）在 Finder 双击首启固定开发数据区时，票 72 的 v33 分叉升 v34 迁移被拒（`duplicate column name: process_started`），整个升级已回滚，核心库仍为 v33，启动被阻止在第 2 步，无数据损坏；迁移前快照 `backups/core-v33-01a1bfaf-a4c1-70d5-a128-447533b4dc84.db` 已生成，界面、host.log 与磁盘重算的 SHA-256 一致（`7a961f79…`）。这是 [21](21-macos-deployment.md):215「新构建首启迁移前快照」的正面证据；迁移进度界面未观察到（失败早于首次截图），「旧构建拒绝新 schema」不在本次范围。用户选择「归档分叉，用全新数据区（推荐）」：按产品流程退出后，原数据区改名为同级 `app.durio.desktop.dev.v33-fork-20261109`（改名前后 43 个文件 SHA 一致，不删除；另有只读完整备份 `~/Durio-artifacts/2026-11-09/r7-backup/`）。新数据区双击首启成功：直接建库 v40（无需快照），五步 ①–④ ✓、⑤ 工具链「–」（尚未登记），无系统提示。R2 已完成：用户本人在设置页输入并保存凭证，凭证引用 `opendesign-p1`，设置修订 1 显示「可用」，全程无 SecurityAgent 提示；0 次模型请求，凭证值未被读取。
- 2026-11-09：76 Tier A 运行中与本票相关的事实（[76 运行](../deliveries/76-run-2026-11-09/README.md)，A′，产品 `d347ecba`）：S1 Finder 双击首启通过（重开 5/5 ✓，无系统提示）；S13 ⌘Q 协调退出与双击重开通过；R8 强杀 Gateway 后约 1 秒自动拉起、重开核对通过（降级态未观察到）。新发现：「打开文件夹」系统面板 cmux 与用户本人都无法操作（撤掉 cmux 光标覆盖窗后用户仍点不动），Workspace 最终经打开请求（`open -a`，单实例转交）进入，系统面板路径本轮未验证；原因待复现（协调者日志第 140 步），与上文 Go to Folder 观察项是否相关未确认。逐项判断：Tier A 双击首启已有 R7 证据（含新 v40 数据区首启）和 S1 证据，但都绑定在 A′／`d347ecba` 上；因票 64 重开修复，剩余缺口（验收 1、3、4 在最终候选上的复核，Go to Folder 观察项复核，「打开文件夹」面板问题复现）要等最终候选重新冻结、重签后完整重跑 76 再判定。本票保持 open。
- 2026-11-09：更正（只追加，上文原记录不删）：上文「打开文件夹」系统面板「cmux 与用户本人都无法操作」一项撤回。用户在没有自动化干扰时复现，原话是面板「可以正常点」。当时点不动，是因为 cmux 全屏终端挡在前面，加上 agent 光标覆盖窗压在侧栏上，不是产品缺陷，不再待复现。本票其余缺口与继续条件不变，保持 open。
- 2026-11-09：最终 R3 与 76 最终重跑（[R3 final](../deliveries/r3-final-2026-11-09/README.md) · [76 最终重跑](../deliveries/76-final-2026-11-09/README.md) · [K2](../deliveries/76-final-2026-11-09/k2/README.md) · [T1](../deliveries/76-final-2026-11-09/t1/README.md)）：R3 final 从最终候选 `9c8d8c95` 冻结 A、重建 B，以 Apple Development `97D3EFB6…`（Team `4WSZ5T33CY`）签名，A `5dfe72ac…`、B `5656207c…`，`codesign --verify --deep --strict` 均 exit 0，A／B 互相满足对方 DR，全程无提示（验收 6 的构建与签名身份记录）。K2 PASS（A 建合成条目、B 读取，SecurityAgent 0 命中）；T1 PASS（A、B 访问 `~/Documents/durio-t1-20261109` 均不弹 TCC）；真实凭证 `opendesign-p1` 由 A′ 创建，换成 A 后读取不重弹（验收 5）。S1 Finder 双击 A 首启五步全 ✓、无系统提示；S3 `open -a` 单实例转交；S9 工作台；S13 ⌘Q 协调退出与双击重开；R8 强杀 Gateway 后约 2 s 自动拉起。剩余缺口，保持 open：(1) 继续条件 3 的 Go to Folder 观察项在 Tier A 上未复核，76-final 证据中没有相关记录；(2) 验收 4 的「首次模型设置、工具链登记」在最终 A 上沿用 A′（产品 `d347ecba`）时建立的设置修订 1 与工具链登记，空数据区首次使用只在 A′ 上有证据（R7／R2），最终 A 未从空数据区走过；(3) 验收 3 的启动诊断导出与隔离自检降级只在隔离壳 N 上验证，Tier A 上未复核。是否接受 A′ 的首次使用证据（两者产品差异只有 `LITERAL` 输入属性）交协调者或用户判断。[整合记录](../integrations/76-final-2026-11-09/README.md)。未推送、未写 GitHub。

## Question（2026-11-06，Gateway首次启动次数）

票21的启动步骤④同时写“单次5s超时，最多3次”和“间隔1、2、4s”，总尝试次数与三段等待存在歧义。只需澄清首次应用启动的计数，不改变模型请求重试或运行中崩溃预算。

- 74-A（推荐）：首次失败后最多重试3次，间隔1、2、4s，共最多4次启动尝试。
- 74-B：总共最多3次启动尝试，只重试2次，间隔1、2s。

## Answer

用户于2026-11-06明确选择74-A：首次失败后最多重试3次，间隔1、2、4s，共最多4次启动尝试；每次仍以既定5s为握手上限。这只用于首次应用启动，不改变模型请求重试或运行中崩溃的独立预算。实施直接沿用本裁定，无需再次询问。

该策略尚待 Host 切片实施。此前只读准备的待裁定文字保留原始日期与源码绑定，本节为现行答案。

## 独立资源实施（2026-11-06）

沿用用户已授权先推进不受前置影响部分：fresh implement74_tier_a 在独立工作树准备固定运行时来源/许可/哈希、Gateway生产bundle、资源staging、字体与静态布局、对应Node行为回归及质量检查。先正常FF集成的纯归档/状态更新，不复制51/73未提交产品。当前不改73退出接线或Host/main生命周期，不启动原生应用、Rust大构建或真实签名/凭证/TCC动作；后续依73合入与协调者检查窗口继续。整票不标完成，父47/76不关闭。

## 独立资源实施记录（2026-11-07）

fresh implement74_tier_a 在独占分支 `codex/p1-74-tier-a` 实施固定官方 Node/Codex 的归档及入包文件摘要/许可、真正的 Gateway ESM bundle/Pi运行时资产、资源 staging、同源 worker CSP、Info.plist、最小 entitlements 与 Geist Mono/OFL 接线。[实施报告](../deliveries/74-tier-a-development-build/implementation-20261106/RESULT.md)及[日志](../deliveries/74-tier-a-development-build/implementation-20261106/LOG.md)保留首个 RED、失败/无效轮次、源码与原始检查。

Node 当前18项行为通过；真实 Mutator 按相关scope复核为62有效K、5在esbuild构建阶段终止的INVALID_BUILD，不计作可运行候选；原下载/安装/失败清理未覆盖点已通过本机HTTP、真实curl/tar和自有临时文件权限故障补足，当前无未覆盖变异点、存活或timeout。Crapper最大7.8，Dryer无>=0.8重复。未把这些结果扩成WebView/原生/签名验收。

本树已正常合入51及合成TLS授权记录至 `9f024e59`；监督器在协调者独占窗口内从本树真实重编，正在完成unsigned staging与正常提交hook。未启动.app、未签名、未读真实默认开发数据/cache或Keychain/TCC；73前置、五步启动/Host接线及最终具体候选专项授权仍保留，74不关闭。

- 2026-11-07：协调复核发现output父目录symlink alias可隐藏资源源树嵌套，有限RED→GREEN已修复；受影响stage8项/路径函数5个有效K通过，其余函数体SHA复用范围及300文件unsigned复验见implementation交付。normal hook仍等串行窗口，整票保持open。

- 2026-11-07：独立资源切片codecommit `4ff3d206` 经唯一正常提交hook完整 `pnpm check` exit0；前端353/Gateway48/fixtures125、Rust desktop791+21ignored/platform89+4ignored/protocol5/supervisor38均0失败。通用outer收据因成功commit推进HEAD保留SOURCE_CHANGED，289输入字节稳定与产品commit绑定另存normal-hook-binding；Rust窗口已释放。本票仍partial/open，Host接线等73。

## Host 切片接续（2026-11-07）

[73 已在集成分支本地关闭](73-window-and-quit.md)，可以从最新 INT 推进剩余 Host 五步启动、74-A 首次 Gateway 重试预算、单实例聚焦和诊断。资源切片 `4ff3d206` 已整合；74 仍 partial/open，Tier A 实际包和稳定签名重建、真实 Keychain／TCC 验收需绑定具体候选及当次授权。既有 18 行阶段验收沿用 [76](76-p1-stage-acceptance.md)。

## 独立评审后续（2026-11-07，候选 7dfd0a07）

本票保持或重新设为 open；原验收、关闭记录及检查证据按历史保留。当前待修：Standards 9–10：完整资源清单和安全临时下载。来源为[双轴原始评审与修复索引](../deliveries/p1-coordinator/review-7dfd-20261107/README.md)。本轮评审只读、未执行新测试；后续须真实复现、修复、相关检查和受影响复审后再判断关闭，不以既有 full PASS 覆盖这些失效条件。

## 资源评审修复交付（2026-11-07）

Standards 9–10 已在独立分支修复，产品提交 `16a6f9f7b8960ff6e5da0f59852d4c9b1e3bde90`。Tier A 校验要求固定布局的必需资源和真正的 Gateway ESM 入口，运行时 NOTICE 与 provenance 从独有临时目录以 rename 发布。五个新增回归均有有效 RED；资源 24 项及正常提交 hook 的完整 `pnpm check` 通过。已从 `fe807a39` [快进整合](../integrations/74-review-assets-2026-11-07/README.md)，待受影响复审。[交付结果](../deliveries/74-tier-a-development-build/review-fix-assets-20261107/RESULT.md)

本票继续 open。Host 五步启动、74-A 握手预算、单实例和诊断仍待实现及验证，实际 Tier A 候选和稳定签名重建后的 Keychain／TCC 仍待当次验收。

- 2026-11-07：73 的退出修复经第二轮独立双轴复审再次技术关闭，Host 切片前置恢复。同轮资源复审仍指出 HTML 入口引用缺失未拒绝、staged 运行时未复核固定来源两项；见[复审汇总](../deliveries/p1-coordinator/review-fixed-20261107/README.md)。后续按同票分段修复并完成 Host，仍不代表实际签名候选或 76 验收完成。

## 当前接续（2026-11-07）

从集成 `7a2c356f` 在独立稀疏工作树继续两项资源问题与 Host 实现。[接续入口](../deliveries/74-tier-a-development-build/host-and-assets-20261107/RESUME.md)记录已验证的前端切片、待运行的真实 Host 回归及应用候选准备。票据保持 open，签名及对真实 Keychain、TCC 或默认开发区的动作仍按具体候选与对象取得当次授权。

## Host 与资源校验本地交付（2026-11-08）

产品提交 `6196eec058d79688932c6bd025ef4dfe64aad870` 包含五步启动、74-A、单实例打开路径、诊断包及两项资源校验修复。组合票 66 产品后正常 `pnpm check` 通过。保留首轮失败、实际产物绑定及 51／63 无凭证原生测试壳构建条件。等待独立整合、受影响复审和实际 Tier A 候选。稳定签名重建、Keychain／TCC 与 76 按具体候选分别验收。详见[本地交付](../deliveries/74-tier-a-development-build/host-and-assets-20261107/RESULT.md)。

同日补齐无数据区独占权时的可见诊断和导出。最终组合产品 `bf9015da753424f5e53476bfb003e4c6621b5cde` 含票 62 固定来源，正常 `pnpm check` 通过。保留第一轮产物和失败记录。真实诊断窗口、系统保存面板和原生回调覆盖仍待最终隔离候选。详见[后续交付](../deliveries/74-tier-a-development-build/host-and-assets-20261107/blocked-startup-20261108/RESULT.md)。

## Host、资源校验及无锁启动诊断整合（2026-11-08，保持 open）

最终组合产品 `bf9015da753424f5e53476bfb003e4c6621b5cde` 已整合。数据区取得或转交失败时，未持锁的进程显示非持久诊断窗，允许经系统保存面板将当次故障元数据导出到数据区之外。原实例持锁路径继续提供脱敏日志导出。资源入口和 staged 固定运行时校验随同交付。[整合报告](../integrations/62-74-host-review-2026-11-08/README.md)

最终组合普通产品门槛通过，Rust 1072 通过、26 ignored，Desktop／Gateway／脚本分别 416／48／135 通过。四个 Tauri 入口的 unit CRAP 仍超过 10，待最终原生核验同次取得 LLVM 覆盖。待受影响独立复审、隔离壳原生核验，以及稳定签名重建和真实 Keychain／TCC 的具体候选与当次授权。[组合验证和覆盖范围](../deliveries/74-tier-a-development-build/host-and-assets-20261107/blocked-startup-20261108/RESULT.md)

## 隔离降级、入包来源及运行期日志保留整合（2026-11-08，保持 open）

产品 `4b4e0db9665178d3529c825ed0016d114ee3eaf7` 随 62 的组合产品 `af5b1966` 整合。监督器控制入口建立失败时，工作台与诊断仍注册，已有 Run 可查询、用户文件可保存，隔离门控拒绝新 Run 和 Terminal。Stage 校验核对实际 bundle source 映射；就绪宿主每小时清理 mtime 超过七天的诊断日志。

Stage 1 RED → 1 GREEN，Host 2 RED → 3 GREEN，含实际 Supervisor 自检正控。原首轮 Clippy、早期 Stage 输入变化和日志保留 RED 的 helper 缺失诊断留档。来源普通 hook Rust 1083 通过、26 ignored，Desktop／Gateway／脚本 418／48／136 通过。同次 `Host::start_in_account` CC 8、CRAP 8.0。四个 Tauri 回调的 unit 覆盖缺口仍需同一次最终原生 LLVM 采集；待受影响 Spec／Standards 独立复审和原生核验。[整合报告](../integrations/62-74-final-repairs-2026-11-08/README.md) · [交付原件](../deliveries/74-tier-a-development-build/final-repairs-20261108/RESULT.md)

## 日志按记录时间保留修复整合（2026-11-09，保持 open）

产品 `43b1621dcfde40bba19cd43259d0a9098935b6ae` 经合并提交 `1976336d1df96293c67fe8826318aea9bf981b4d` 与 69 修复后的 INT 合并并快进整合，无冲突。Host 入口（Ready 与持锁 Blocked）先清理一次再每小时周期清理，按每行记录时间保留七天，无锁失败不触碰旧持有者归档。合并结果普通 hook 与独立 `pnpm check` 证据均 PASS：Rust 1091／0／26 ignored，前端／Gateway／夹具 419／48／136。既有 `RollingLog::write` 同次覆盖 CC 11、CRAP 11.0，待处理。仍待受影响 Spec／Standards 独立复审及最终候选原生核验（正常启动、无锁失败诊断）。[整合记录](../integrations/74-log-retention-2026-11-09/README.md) · [交付原件](../deliveries/repair74-log-retention-2026-11-09/RESULT.md)

2026-11-09：a9928e98 最终复审缺陷修复整合。产品 `8b15659e` 与交付记录 `8b14d6d6` 从 INT `a9928e98` 快进进入 INT。非 `.scratch/` 字节与执行位与 `8b15659e` 一致，来源普通 hook PASS 按字节绑定复用：Rust 1117／0／26 ignored，前端／Gateway／夹具 421／48／136。本票相关项：持锁后早期失败也先清理过期日志（A-1）、清理遇错不中止（S3）、`RollingLog::write` 拆分后 CRAP 5.0。第 10 项只改进 services 测试的失败说明，gateway-loss 偶发失败根因仍未确认，诊断已归档。本票保持 open。[整合记录](../integrations/review-fix-a9928e98-2026-11-09/README.md) · [交付](../deliveries/review-fix-a9928e98-2026-11-09/README.md)

## 原生核验结果与继续条件（2026-11-09，保持 open）

在从最终候选 `78ce373d` 构建的未签名隔离测试壳 N 上（不是 Tier A 稳定签名，不构成 Keychain／TCC 证据），[原生观察记录](../deliveries/p1-native-final-run-2026-11-09/OBSERVED.md)：

- PASS：正常启动五步诊断（单实例、数据目录与迁移 v40、隔离自检、Gateway 协议 v11）；二次实例转交且主窗口重新可见；normal-2 正常诊断导出（`logsAvailable=true`，3507 B，无秘密）；blocked profile 无锁失败诊断与导出（`logsAvailable=false`，不含持锁者日志）；正常退出与 blocked 退出；残留回读。
- 四个 Tauri 回调的同次 LLVM 覆盖：`setup` 14/14，`setup_window` 19/19，`claim_instance` 11/12（未命中的 845 行是启动打开请求超限分支），`export_diagnostics` 28/28。ub-mode 的回调覆盖门槛据此满足。
- normal-1 的导出曾落到 `Ok(None)`（用户手动操作未被观察到），已由 normal-2 PASS 取代，原记录保留。
- Go to Folder 观察项（未定因，不阻塞技术实现）：导出诊断包时，在保存面板中按 ⌘⇧G 打开 Go to Folder，再用 Return 或 Escape 结束它，整个保存面板会一起关闭，`export_diagnostics` 返回 `Ok(None)`，界面无提示、不写文件；从 Go to Folder 的候选行双击进入目录则面板保留，之后可正常保存。根因未确认，可能在 rfd 的 sheet 方式（`set_parent(main)`）与嵌套 sheet 的交互，也可能是 macOS 27 面板服务的行为；未与非 sheet 面板或其他 App 对照。协调者裁定为观察项（COORDINATOR-LOG 第 64 步），要求在 Tier A 真实环境中复核。

| 验收项                                          | 状态                                                                                                            |
| ----------------------------------------------- | --------------------------------------------------------------------------------------------------------------- |
| 1 稳定 Durio Dev 自签名双击启动、独立开发数据区 | 未验证：需 R3 签名授权与实际双击                                                                                |
| 2 随包运行时与资产                              | 自动（`scripts/tier-a/stage.ts` 及测试，当前 hook）；N 与冻结的未签名 A 共享资源逐文件一致；实际 Tier A 包待 76 |
| 3 五步启动、独占、二次聚焦、诊断、降级          | 隔离壳 N 上 PASS（见上）；Tier A 上待复核                                                                       |
| 4 实际构建完成首次设置、工具链、目录与工作台    | 未验证：待 Tier A 实包（76 S1 等）                                                                              |
| 5 稳定签名重建前后 Keychain／TCC 不重弹         | 未验证：待 R3＋K2＋T1 授权                                                                                      |
| 6 记录构建、SDK、签名身份                       | 方案见 P76-PLAN §3，待执行                                                                                      |

继续条件：

1. 用户授权并完成 P76-PLAN §5 的 R3、K2、T1；
2. 完成一次实际双击 Tier A 构建的首次使用流程（验收 1、4），并在 Tier A 上复核验收 3；
3. 在 Tier A 真实环境中复核 Go to Folder 观察项：用 Return／Escape 结束 Go to Folder 是否仍关闭整个保存面板、导出是否静默返回 `Ok(None)`；必要时与非 sheet 面板或其他 App 对照，确认根因后再判断是否需要产品修复或提示。

## 候选 60014fae 空数据区首次使用原生核验（2026-11-10，保持 open）

签名 A `~/Durio-artifacts/2026-11-09/final-60014fae/signed/a/durio.app`（外层 CDHash `bace870560fe3297f4c7af41a8268de1f21759cd`，Apple Development，Team `4WSZ5T33CY`，`verify --deep --strict` 0），旧数据区与缓存改名归档为 `*.v40-76final-20261110` 后从空数据区启动。[原生复核](../deliveries/native-60014fae-2026-11-10/README.md)（`codex/p1-native-60014fae` `70fbbd07`，仅 `.scratch/`，已快进进入 INT）。SecurityAgent 监视全程 0 命中。

| 验收项                                          | 本次结果                                                     | 事实                                                                                                                                                                                                     |
| ----------------------------------------------- | ------------------------------------------------------------ | -------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| 1 稳定签名启动、.dev identifier、独立开发数据区 | 通过（本次以 `open` 启动；Finder 双击沿用 76-final S1、S13） | identifier `app.durio.desktop.dev`，新建数据区，「已建立新的核心库 · 新数据区，核心库 v40」                                                                                                              |
| 2 随包运行时与资产                              | 通过（观察）                                                 | 随包 Node v26.13.0、Gateway 协议 v11、pi-sdk 1.4.0／adapter 0.1.0；Monaco、xterm 正常；工具链页注明随包 Node 只供 durio 自身使用                                                                         |
| 3 五步启动、独占、二次聚焦、诊断、降级          | 部分通过                                                     | 五步：单实例、数据目录与迁移（新建 v40）、隔离自检、Gateway 1 次尝试均 ✓，工具链「–」（首次未登记）；二次实例经 `open -a` 转交 ✓。**诊断导出与隔离降级本轮未在 Tier A 复核**（此前只在隔离壳 N 上 PASS） |
| 4 首次模型设置、工具链登记、目录打开、工作台    | 通过                                                         | 设置修订 1，凭证框留空绑定已有 `opendesign-p1`「可用」；登记 Node 与 npm；`open -a` 打开空的非 Git `ws-60014fae`；工作台 Run／编辑器／终端可用；S4 首个 ModelRequest 即 200                              |
| 5 稳定签名重建后 Keychain／TCC 不重弹           | 通过（Keychain）；TCC 未触及                                 | 新 CDHash 读取既有钥匙串条目，保存与 19 次请求均无 SecurityAgent；Workspace 不在受保护目录                                                                                                               |
| 6 记录构建、SDK、签名身份                       | 通过                                                         | `binding/a-precheck.txt`；[合并与签名记录](../deliveries/final-60014fae-2026-11-09/README.md)                                                                                                            |

- 仍缺：(1) Go to Folder 观察项未在 Tier A 复核；(2) 验收 3 的诊断导出与隔离降级未在 Tier A 复核。用户尚未要求执行这两项。**保持 open**。
- 继续条件：在 Tier A 上复核 Go to Folder（Return／Escape 是否关闭整个保存面板并静默 `Ok(None)`）以及诊断导出、隔离降级。其余证据不重做。未推送、未合主线、未写 GitHub。

## Closeout record（2026-11-10，候选 048ea270 原生复核后本地关闭）

签名 A `~/Durio-artifacts/2026-11-10/final-048ea270/signed/a/durio.app`（外层 CDHash `e98400f41caa74d2f232ed9e37361e7e8f431b29`，Apple Development，Team `4WSZ5T33CY`，`verify --deep --strict` 0，外层 DR 与 60014fae 逐字相同），沿用 60014fae 轮 v40 数据区。[原生复核](../deliveries/native-048ea270-2026-11-10/README.md)（`codex/p1-native-048ea270` `ec42d0ea`，仅 `.scratch/`，已快进进入 INT）。INT 产品字节等于 `048ea270`，相对 60014fae 只改 `verificationView.ts`／`.test.ts` 与 `ReviewPanel.tsx`，不涉及本票的宿主、打包与签名接缝。SecurityAgent 0 命中；本轮 MR 3／Attempt 3，均 200。

| 验收项                                              | 结论 | 证据                                                                                                                                                                                                                                                                                                                                                                                                                                |
| --------------------------------------------------- | ---- | ----------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| 1 稳定签名双击启动、.dev identifier、独立开发数据区 | 通过 | 60014fae 首次使用轮：`app.durio.desktop.dev`、空数据区新建 v40；Finder 双击沿用 76-final S1、S13（同一 Apple Development 身份，签名身份按 ADR 0003 修订）                                                                                                                                                                                                                                                                           |
| 2 随包运行时与资产                                  | 通过 | 60014fae 首次使用轮：随包 Node v26.13.0、Gateway 协议 v11、pi-sdk 1.4.0／adapter 0.1.0，Monaco／xterm 正常，随包 Node 只供 durio 自身；自动部分为 `scripts/tier-a/stage.ts` 及测试（048ea270 stage --verify PASS）                                                                                                                                                                                                                  |
| 3 五步启动、独占、二次聚焦、诊断、降级              | 通过 | 本轮（Tier A）：五步诊断全 ✓（v40 无需迁移、单实例、隔离自检、Gateway 1 次、工具链）；独占与无锁失败诊断见 D2 blocked profile（「启动已阻止 · 单实例核对失败」，导出 501 B、`logsAvailable=false`）；二次聚焦见 D1 第二个同 HOME 实例经 activate.sock 转交（另有 60014fae 轮 `open -a` 转交）；诊断导出见 3b（8063 B、`logsAvailable=true`、扫描无凭证样式）；隔离降级见 D1（「降级模式」、终端被拒、编辑可存、发送区不开始新 Run） |
| 4 首次模型设置、工具链登记、目录打开、工作台        | 通过 | 60014fae 首次使用轮：设置修订 1 绑定 `opendesign-p1`「可用」，登记 Node／npm，`open -a` 打开 `ws-60014fae`，Run／编辑器／终端可用，首个 MR 即 200                                                                                                                                                                                                                                                                                   |
| 5 稳定签名重建前后 Keychain／TCC 不重弹             | 通过 | Keychain：60014fae 轮新 CDHash 读取既有条目、19 次请求无 SecurityAgent，本轮 048ea270 新 CDHash 同样「可用」无提示、SecurityAgent 0；TCC：60014fae 轮未触及，沿用同一身份的 76-final T1（A、B 访问 `~/Documents/durio-t1-20261109` 均不弹 TCC）                                                                                                                                                                                     |
| 6 记录构建、SDK、签名身份                           | 通过 | 60014fae 轮 `binding/a-precheck.txt` 与[合并与签名记录](../deliveries/final-60014fae-2026-11-09/README.md)；本轮 [binding/a-precheck.txt](../deliveries/native-048ea270-2026-11-10/binding/a-precheck.txt) 与[048ea270 合并与签名记录](../deliveries/final-048ea270-2026-11-10/README.md)                                                                                                                                           |

- 验收 3 的未覆盖部分（不改变结论，记录在此）：D1 隔离 HOME 是新数据区，「降级时已有 Run 可查询」没有原生演示；隔离 HOME 未配置模型服务（配置需写钥匙串，属禁止项），「新 Run 被隔离门控拒绝」只有发送区文案为证，没有实际发送。D1 退出后隔离数据区残留 `run/activate.sock`（下次启动先删除残留 socket，影响很小）。
- Go to Folder 观察项（继续条件 3，Tier A 复核结果；仍是观察项，不是验收行，未做产品修改）：在保存面板按 ⇧⌘G 键入路径后按 Return，整个保存面板关闭，不写文件、界面无提示（推断 `Ok(None)`，未插桩），与原观察一致；按 Escape（2/2）只关闭 Go to Folder，保存面板保留，Where 不变；双击候选行后再按 Return，真实导出成功（Tier A 正常与 blocked 各 1 次）。未与非 sheet 面板或其他 App 对照，根因仍未确认。是否需要提示或修复按 COORDINATOR-LOG 第 64 步的观察项裁定处理，交用户决定。
- 更正（只追加，上文原记录不删）：上文 2026-11-09 Comments 与「原生核验结果与继续条件」中「用 Return 或 Escape 结束它，整个保存面板会一起关闭」的 Escape 部分，在候选 048ea270 签名 A（macOS 27.3，Tier A）上不成立：Escape 只关闭 Go to Folder。Return 部分成立。
- 本次关闭不改父票 47，不代表 P1 阶段或 18 行验收通过；76 保持 open。未推送、未合 main、未写 GitHub。

## 候选 048ea270 两轴复审处置（2026-11-10，保持 closed）

- Spec 复审 #3：无法判龄的诊断行以文件 mtime 为上限，活动日志每写一次刷新 mtime，这类行到大小轮转前不过期；现有写入方都带时间，只影响残行，记为已接受偏差。Go to Folder Return 观察开票 [78](78-export-cancel-notice.md)；降级实例 `activate.sock` 残留开票 [80](80-degraded-activate-sock-cleanup.md)。[处置记录](../deliveries/p1-coordinator/review-048ea270-20261110/README.md)
