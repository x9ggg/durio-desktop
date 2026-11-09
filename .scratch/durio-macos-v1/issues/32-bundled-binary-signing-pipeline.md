# 随包 Node／Codex 的逐二进制签名流水线如何落地，登录钥匙串方案是否维持？

ID: 32
Type: grilling
Status: resolved
Assignee: none
Blocked by: none
Parent: 01
GitHub: none
GitHub last known: not-created
Sync: pending（追加 2026-11-09 Codex 布局修订与裁定评论、签名身份变更评论；未同步远端）
Updated: 2026-11-09（签名身份变更评论追加）

地图：[durio macOS 初版：产品与架构规格决策地图](../map.md)。导入依据与状态含义见 [来源说明](../IMPORT.md)；同步动作见 [同步清单](../SYNC.md)。

前置：无（[随包 Node／Codex 二进制的签名公证要求、Tauri 逐二进制 entitlements 与 updater 产物在 Gatekeeper 下的行为有哪些第一方事实？](31-signing-and-bundled-binaries-research.md) 与 [macOS 初版的进程部署、安装更新与平台适配契约如何确定？](21-macos-deployment.md) 均已解决）。下游：实现交接；[各阶段的产品质量预算、支持矩阵与整体验收如何确定？](23-quality-and-acceptance.md) 的 Tier B 验收清单按本票结果细化（输入，不作前置）。

## Question

部署票决定「每个二进制有自己的 entitlements：Node 带 JIT 例外，宿主与监督器不带」「Node 运行时与 Codex CLI 以 `externalBin` 交付、由 durio 重签」「用登录钥匙串 generic password，不用 data protection keychain」，并把定制方式与凭证库事实交研究票核对。核对结果（报告 `docs/research/macos-signing-and-bundled-binaries.md` 第 2、6、7 节）：Tauri bundler 没有逐二进制 entitlements 配置项，所有 externalBin 被 `--force` 用同一份全局 entitlements 重签，`beforeBundleCommand` 预签无效；OpenAI 官方 `codex` 带 `allow-jit` 与 `allow-unsigned-executable-memory`；Gateway 的 `.node` 原生模块放 Resources 时 bundler 不签；Apple 把 file-based keychain 标为「走向弃用」，data protection keychain 对 Developer ID 可行但需嵌入 provisioning profile，自签名证书无 Team ID 拿不到 profile。需用户决定：

1. **逐二进制 entitlements 的交付路径**：(C) Node／Codex 不走 `externalBin`，在 bundler 之前按各自 entitlements、`-o runtime`、`--timestamp`、`-i <id>` 预签，经 `bundle.macOS.files` 放入 `Contents/MacOS/` 或 `Contents/Helpers/`，bundler 的公证、DMG 与 updater 产物流程不变（外层签名、`--deep --strict` 校验与公证能否通过待验证）；(D) 保持 `externalBin`，不给 bundler 公证凭证，构建后重签目标二进制与 `.app`，自行 `notarytool`／`stapler`，并重做 DMG、`.app.tar.gz` 与 `.sig`；(E) `--no-sign` 后按 Apple inside-out 流程全手工签名、公证，再用 `tauri signer sign` 签 updater 产物。
2. **Codex 的签名身份**：重签为 durio 身份并给 `allow-jit`＋`allow-unsigned-executable-memory`（部署票「仅 Node 带 JIT 例外」需改写），还是保留 OpenAI 原签名与公证票据（仅路径 C 可行；`.app` 内嵌套其他 Team ID 签名能否通过公证待验证；宿主 peer 校验以哪个 Team ID 为准）。
3. **原生模块与随包 JS 的位置与签名**：`.node` 是否统一放 `Contents/Frameworks/` 并由 durio 同一身份预签，Gateway JS bundle 留在 Resources，监督器仍走 `externalBin` 吃全局 entitlements；Tier A 自签名无 Team ID 时 library validation 能否加载 `.node`，不能时是否对 Node 关闭 hardened runtime。
4. **凭证库**：维持登录钥匙串（file-based）并把弃用风险记入决议，还是 Tier B 改用 data protection keychain（嵌入 Developer ID provisioning profile、声明 access group），Tier A 因无 Team ID 继续 file-based；两级若不同，凭证迁移与 `.dev` 并存如何处理。
5. **待验证项的归属**：研究票列出的待验证项（Node 只带 `allow-jit` 的可用性、Tier A library validation、`--timestamp` 默认行为、路径 C 的 `--deep --strict` 与公证、DMG 是否单独公证、更新后 xattr／App Translocation／LaunchServices 刷新、子进程 TCC 归属与自签名默认 DR、裸 `codex` 对同包 `rg`／`codex-exec-server` 的依赖）分别进入原型票 29、质量票 23 还是实现交接清单。

不选型前不改部署票 Answer；本票结论以评论形式回写部署票，并视需要补 ADR 0003 的后果段。不构建、不签名、不公证、不访问证书或凭证。

相关上下文：

- 研究结论：[随包 Node／Codex 二进制的签名公证要求、Tauri 逐二进制 entitlements 与 updater 产物在 Gatekeeper 下的行为有哪些第一方事实？](31-signing-and-bundled-binaries-research.md#answer)
- 部署决议：[macOS 初版的进程部署、安装更新与平台适配契约如何确定？](21-macos-deployment.md#answer)（「签名、公证与两级验收」「进程拓扑与运行时交付」）
- 隔离路线（可信组件与 peer 校验）：[macOS 初版采用哪条执行隔离路线及支持矩阵？](25-isolation-route.md#answer)；原型：[原生 Seatbelt 执行边界、受控出口与模型中继能否在 macOS 上落实已选安全契约？](29-isolation-boundary-prototype.md)
- 模型服务（凭证生命周期）：[模型服务配置、路由和能力差异如何对用户保持一致？](15-model-services.md#answer)

## Answer

2026-11-01（Asia/Shanghai），用户回复「都是」确认 Q1–Q7；同日收口（[票 40](40-scope-and-acceptance-consolidation.md#answer) Q5）后初版只有 Tier A 开发构建，与 Developer ID、公证、updater、Tier B 预检有关的部分移出初版。本文只保留现行交付规则；首版全文见 git 基线 `8f35b97`。

### 结论

- **交付路径。** 随包 Node 与 Codex 不走 `externalBin`：构建脚本在 bundler 之前预签名，再经 `bundle.macOS.files` 放入 `Contents/Helpers/`（Node 为 `Contents/Helpers/node`，Codex 为 `Contents/Helpers/codex/` 下 npm 平台包 `vendor/aarch64-apple-darwin/` 的布局，去掉含 LGPL 库的 `codex-resources/voice`，附 Apache-2.0 LICENSE、NOTICE 与 ripgrep 许可）。执行监督器维持 `externalBin`，与宿主共用不含 JIT 的 entitlements。
- **签名身份。** 全部 durio 自有二进制用「Durio Dev」自签名证书（票 21）；Codex 保留 OpenAI 原签名与 entitlements（`allow-jit`＋`allow-unsigned-executable-memory`），不重签。中继与控制通道的认证用每 Run 一次性 token，不做 designated requirement 核验（票 40 Q10）。
- **Node entitlements 最小集。** 只带 `com.apple.security.cs.allow-jit`；Gateway 与 Pi RPC 冒烟不过再加 `allow-unsigned-executable-memory`；永不带 `get-task-allow`、`disable-executable-page-protection`、`allow-dyld-environment-variables`。签名标识符 `app.durio.desktop.dev.node`。
- **原生模块与 Gateway JS。** `.node` 原生模块由 durio 身份预签（不带 entitlements），经 files 放 `Contents/Frameworks/`；Gateway 的 JS bundle 留在 Resources。自签名无 Team ID：先实测 library validation；不能加载则 Node 额外带 `disable-library-validation`；仍不能则 Node 关闭 hardened runtime；结果记入 P1 清单。
- **凭证库。** 登录钥匙串 generic password，service 名由 identifier 派生；只有宿主进程访问 keychain，Gateway、监督器与 Provider 永不直接读，凭证经模型中继与控制通道注入；file-based keychain「走向弃用」与 SecItem shim 缺陷为接受的风险。
- **待验证项（P1 Tier A，证据自动／手动）。** Node 只带 `allow-jit` 时 Gateway 与 Pi RPC 冒烟可用；`.node` 的 library validation；「Durio Dev」默认 DR 形态与重建后 keychain／TCC 不重弹；子进程（Node、监督器、Codex）访问受保护目录时的 TCC 归属。
- **归档（将来对外分发时取用）。** 路径 C 下 `codesign --verify --deep --strict` 与公证能否通过、嵌套 OpenAI 签名的 Codex 能否随 durio 公证、DMG 单独公证与 staple、updater 后 xattr／App Translocation／LaunchServices、`codesign -dvv` 的 `Timestamp=` 核对、每日 75 次公证额度、data protection keychain；研究票 31 报告保留。

### 下游责任

- [macOS 初版的进程部署、安装更新与平台适配契约如何确定？](21-macos-deployment.md)：「签名（只有 Tier A）」节按本文。
- `docs/acceptance/stages/p1.md`：部署 Tier A 行。
- 实现交接清单：预签脚本、Codex 随包裁剪与许可文件、Node 冒烟样例、「Durio Dev」证书创建。

本会话未构建、未签名、未公证、未访问证书或凭证。本票关闭仅表示交付规则已定，可实施性以 P1 Tier A 验收为准。

## Comments

- 2026-11-01：由研究票 31 结案时创建；同日 HITL（Q1–Q7，用户「都是」）解决：路径 C、Codex 保留原签名、Node 只带 `allow-jit`、`.node` 放 Frameworks、登录钥匙串维持、待验证项分入 P1 Tier A／Tier B 预检／实现交接。随后路线票第三次修订撤销 E′ 相关预留。完整问答见 git 基线 `8f35b97`。
- 2026-11-01：收口修订（[票 40](40-scope-and-acceptance-consolidation.md#answer) Q5、Q10）：Answer 改写为 Tier A 交付规则，Developer ID／公证／updater／Tier B 预检项归档，对端 DR 核验改为一次性 token。远端：创建票后发布 Answer 为 resolution comment 并关闭。
- 2026-11-09：Answer「交付路径」的 Codex 布局由票 74 修订（产品提交 `8b0db90c`，[整合记录](../integrations/repair74-codex-layout-2026-11-09/README.md)）：Mach-O 留在 `Contents/Helpers/codex/`，Codex 原签名不变；非代码文件（LICENSE、NOTICE、ripgrep 许可、`package.json`、`codex-package.json`）放在 `Contents/Resources/durio/codex/`；包根原位放相对符号链接指向 Resources 中的 `codex-package.json`。原因是 R3 外层签名失败：codesign 不接受 `Helpers` 中的非代码文件（[R3 记录](../deliveries/r3-signing-2026-11-09/README.md)）。已实测 Tauri 2.12.4 保留该符号链接。Answer 中「附 Apache-2.0 LICENSE、NOTICE 与 ripgrep 许可」于 `Contents/Helpers/codex/` 一类表述以本条为准，正文不改写。
- 2026-11-09：Codex 入包布局裁定（票 74 复审修复 `d347ecba`，[整合记录](../integrations/repair74-codex-layout-2026-11-09/README.md#第二次整合)）：Codex 的 Mach-O 留在 `Contents/Helpers/codex/`（保留 OpenAI 原签名）；非代码文件（`LICENSE`、`NOTICE`、`RIPGREP-LICENSE-MIT`、`package.json`、`vendor/aarch64-apple-darwin/codex-package.json`）放在 `Contents/Resources/durio/codex/`；包根原位放一个相对符号链接 `Helpers/codex/vendor/aarch64-apple-darwin/codex-package.json` → `../../../../Resources/durio/codex/vendor/aarch64-apple-darwin/codex-package.json`。Stage 只精确放行这一个链接，其他符号链接（前端、Gateway、Helpers 中任何别的路径）一律拒绝；`--verify` 按磁盘遍历 `Contents/Helpers`，除该链接外每个文件都必须是 arm64 Mach-O。本票第 43 行「交付路径」中「Codex 为 `Contents/Helpers/codex/` 下……附 Apache-2.0 LICENSE、NOTICE 与 ripgrep 许可」的原表述以本条为准，正文不改写。
- 2026-11-09：签名身份变更（[ADR 0003](../../../docs/adr/0003-apple-silicon-only-bundled-runtime-developer-id.md) 2026-11-09 修订；[R3 签名](../deliveries/r3-signing-2026-11-09/README.md) · [K2／T1（Durio Dev）](../deliveries/k2-t1-2026-11-09/RESULT.md) · [K2（Apple Development）](../deliveries/k2-appledev-2026-11-09/RESULT.md) · [T1（Apple Development）](../deliveries/t1-appledev-2026-11-09/RESULT.md) · [整合记录](../integrations/signing-identity-2026-11-09/README.md)）：durio 自有二进制（外层 `.app`、Node、supervisor、Pi `.node`）改用本机 Apple Development 身份（SHA-1 `97D3EFB6F2741CE2124928DD9DF16FD00071FA23`，Team ID `4WSZ5T33CY`，2027-08-10 到期）签名；Codex 仍保留 OpenAI 原签名，Node 仍只带 `allow-jit`，登录钥匙串维持。Durio Dev（无 Team ID）签名的 A／B：K2 FAIL（重建的 B 读取 A 建的合成条目时弹出 SecurityAgent 钥匙串提示；推断 partition list 对无 Team ID 签名按 cdhash 记录），T1 PASS，Node 冒烟 PASS。同一冻结件改用 Apple Development 签名的 A′／B′（cdhash 不同、DR 与 Team 相同）：K2 PASS（B′ 读取全程无钥匙串提示），T1 PASS（A′ 首次 TCC 提示由用户允许，B′ 不重弹）。Team ID 是唯一变量；partition list 未直接读取。 Answer「签名身份」「待验证项」及交接清单中的「Durio Dev」表述以本条为准，正文不改写；「Durio Dev 证书创建」不再需要。
