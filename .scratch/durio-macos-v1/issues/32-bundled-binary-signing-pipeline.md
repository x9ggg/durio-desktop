# 随包 Node／Codex 的逐二进制签名流水线如何落地，登录钥匙串方案是否维持？

ID: 32
Type: grilling
Status: resolved
Assignee: none
Blocked by: none
Parent: 01
GitHub: none
GitHub last known: not-created
Sync: pending
Updated: 2026-11-01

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

2026-11-01（Asia/Shanghai），用户回复「都是」确认 Q1–Q7 全部推荐项。本票确定随包 Node／Codex 的签名交付路径、Codex 签名身份、Node entitlements 最小集、原生模块位置、凭证库选择与待验证项归属。不构建、不签名、不公证、不访问证书或凭证；GitHub 暂不可用，本文先在本地记录，未提交、未推送。

### 结论

- **交付路径 C（Q1）。** 随包 Node 与 Codex 不走 `externalBin`。构建脚本在 bundler 之前对 Node 用其自身 entitlements、`-o runtime`、`--timestamp`、`-i <id>` 预签（Codex 不重签），再经 `bundle.macOS.files` 放入 `Contents/Helpers/`（Node 为 `Contents/Helpers/node`，Codex 为 `Contents/Helpers/codex/` 下的平台包布局）。bundler 不签 files 复制的内容，外层 `.app` 签名按 Apple inside-out 模型封存嵌套代码，公证、staple、DMG、`.app.tar.gz` 与 `.sig` 流程全部不变。执行监督器维持 `externalBin`，与宿主共用不含 JIT 的全局 entitlements。D（构建后重签＋手工公证）与 E（`--no-sign` 全手工）因须自建公证与 updater 产物流程而排除。E′ 获批后若监督器须嵌入 provisioning profile，改为 `Contents/Helpers/` 下的 app-like helper 同样经 files 交付，届时在本票追加。
- **Codex 保留 OpenAI 原签名（Q2）。** 不重签、不改 entitlements（`allow-jit`＋`allow-unsigned-executable-memory` 为 OpenAI 原有）。随包内容取 npm 平台包 `@openai/codex@<ver>-darwin-arm64` 的 `vendor/aarch64-apple-darwin/` 布局（原型 33 实跑配置），去掉含 LGPL 库的 `codex-resources/voice`，附 Apache-2.0 LICENSE、NOTICE 与 ripgrep 许可。模型中继与控制通道对 Codex 的对端核验用 OpenAI 的 designated requirement（Developer ID，Team 2DC432GLL2）加「可执行文件位于 durio bundle 内登记路径」的条件，Tier A 与 Tier B 一致。回退：Tier B 预检若发现公证拒绝嵌套他队签名，改为 durio 身份重签并给同样两项例外，按 Apache-2.0 第 4(b) 条在随包 NOTICE 标注改动。部署票「仅 Node 带 JIT 例外」改写为「随包 Node 带 JIT 例外，Codex 保留原签名自带例外」。
- **Node entitlements 最小集（Q3）。** Tier B 先只带 `com.apple.security.cs.allow-jit`；Gateway 与 Pi RPC 冒烟不过再加 `allow-unsigned-executable-memory`（Codex 先例）；永不带 `get-task-allow`、`disable-executable-page-protection`、`allow-dyld-environment-variables`；`disable-library-validation` 只作 Tier A 后备（Q4）。签名标识符按 identifier 派生：发行 `app.durio.desktop.node`、开发 `app.durio.desktop.dev.node`，`.node` 模块同理加模块名。
- **原生模块与 Gateway JS（Q4）。** `.node` 原生模块由 durio 身份预签（不带 entitlements，Tier B 与 Node 同 Team ID），经 files 放 `Contents/Frameworks/`；Gateway 的 JS bundle 留在 Resources，启动时按 bundle 布局解析原生模块路径，不用 `disable-library-validation`。Tier A 自签名无 Team ID：先实测 library validation；不能加载则 Tier A 的 Node 额外带 `disable-library-validation`；仍不能则 Tier A 的 Node 关闭 hardened runtime。差异只允许在 Tier A，写入验收记录。
- **凭证库（Q5）。** 两级都维持登录钥匙串 generic password，service 名由 identifier 派生；file-based keychain「走向弃用」与 SecItem shim 缺陷记入部署票评论与 ADR 0003。只有宿主进程访问 keychain：Gateway、监督器与 Provider 永不直接读，凭证经模型中继与控制通道注入（路线票已定），因此 ACL 只需信任宿主的 DR，研究票「默认 ACL 是否信任子进程」一项不再需要验证。E′ 获批带来 Developer ID provisioning profile 后，再评估 Tier B 迁到 data protection keychain（地图雾区）。
- **待验证项归属（Q6）。**
  - P1 Tier A（L2／L4，门槛）：Node 只带 `allow-jit` 时 Gateway 与 Pi RPC 冒烟可用；Tier A 下 `.node` 的 library validation；「Durio Dev」默认 DR 形态与重建后 keychain／TCC 不重弹；子进程（Node、监督器、Codex）访问受保护目录时的 TCC 归属。
  - Tier B 预检（拿到 Developer ID 证书后立即做一次，观察项，不等 P4）并进 P4 门槛：`codesign -dvv` 的 `Timestamp=`；路径 C 下 `codesign --verify --deep --strict` 与公证通过；嵌套 OpenAI 签名的 Codex 能否随 durio 公证；DMG 是否需单独公证与 staple；updater 后的 xattr、App Translocation 下的失败方式、LaunchServices 刷新。
  - 实现交接：Codex 随包组件能否裁掉 `codex-exec-server` 与 `codex-code-mode-host`（按准入入口实测）；许可文件齐备；Node 冒烟样例。
- **落笔（Q7）。** 结论以评论回写部署票（Answer 正文不改）；ADR 0003 Consequences 追加交付路径与凭证库两段；`docs/acceptance/` 的 stages/p1、stages/p4、support-matrix ⑪ 补验收项并在 budgets 修订记录登记；GLOSSARY 不新增术语。本票结案，实现交接解锁。

### 下游责任

- [macOS 初版的进程部署、安装更新与平台适配契约如何确定？](21-macos-deployment.md)：评论登记路径 C、Codex 保留原签名、Node entitlements、`.node` 位置、凭证库维持与弃用风险。
- [各阶段的产品质量预算、支持矩阵与整体验收如何确定？](23-quality-and-acceptance.md)／主工作树 `docs/acceptance/`：P1 Tier A 四项、Tier B 预检与 P4 新行、矩阵 ⑪ 新行。
- [E′：`es_new_descendants_client` 能否在执行监督器子树内按 inode 关闭别名访问并满足构建负载？](36-descendants-client-prototype.md)：开发构建携带 ES entitlement 的 provisioning 方式按本票路径 C（helper 经 files 交付）准备。
- 实现交接清单（部署票已列：Apple Developer Program 账号与 Developer ID 证书、notarytool 凭证、updater 密钥对、「Durio Dev」自签名证书）新增：预签脚本、Codex 随包裁剪与许可文件、Node 冒烟样例、Tier B 预检。

本会话未构建、未签名、未公证、未访问证书或凭证、未运行 Codex 或 Node、未提交、未推送。本票关闭仅表示流水线决议已定，可实施性以 Tier A／Tier B 验收证据为准。

## Comments

- 2026-11-01：由研究票 31 结案时创建，承接其「需修正或细化」四项与待验证项归属；`GitHub: none`，远端创建待同步。

- 2026-11-01：隔离路线票修订：若 E′（`es_new_descendants_client`）的 entitlement 获批（任务票 34），受限 entitlement 与 provisioning profile 的嵌入进入本票流水线；研究票 35 核对 Developer ID 下的 provisioning 要求后作为本票输入，不作前置。详见[macOS 初版采用哪条执行隔离路线及支持矩阵？](25-isolation-route.md#answer)。

- 2026-11-01：研究票 35 核对：受限 ES entitlement 必须由嵌入 bundle 的 provisioning profile 授权，Developer ID 下放在 `<app>.app/Contents/embedded.provisionprofile`，Tauri 可经 `bundle > macOS > files` 放入；Tier A 自签名拿不到 profile。未知：`Contents/MacOS/` 下的第二个可执行文件（执行监督器）能否沿用主 app 的 profile，还是须做 app-like helper bundle；公证是否检查 profile。这些在 E′ 获批后进入本票流水线讨论。详见[`es_new_descendants_client` 按 inode 授权文件访问、Developer ID 下受限 entitlement 的 provisioning，以及 deadline／缓存／崩溃语义有哪些第一方事实？](35-descendants-client-research.md#answer)。

- 2026-11-01：原型票 33 输入：模型中继与控制通道的对端核验将以 designated requirement 实现，随包 Node、执行监督器与 Gateway 须具备稳定签名身份（原型中 ad-hoc 签名的 Homebrew node 只能比路径与 CDHash，无稳定身份）；Codex 官方 Developer ID 签名（Team 2DC432GLL2）可直接作为对端要求。详见[执行卷上的原生 Seatbelt 边界、别名检测、受控出口与模型中继能否在 macOS 上落实已选安全契约？](33-execution-volume-boundary-prototype.md#answer)。

- 2026-11-01：质量票 23 已解决，本票交其裁定的数值与验收维度均已给出（见[各阶段的产品质量预算、支持矩阵与整体验收如何确定？](23-quality-and-acceptance.md#answer) 的「模块数值」「部署与隔离数值」「产品级预算」各节），并转录到主工作树 `docs/acceptance/budgets.md`；本票验收场景按引用进入 `docs/acceptance/stages/`。实现按该目录执行，修订经其修订记录。

- 2026-11-01：本地会话认领（Assignee: nineofour），按 `grilling` 类型处理。先核对部署票签名决议、研究票 31 报告与 ADR 0003，再按五个待答问题给出推荐与用户讨论；本次不构建、不签名、不公证、不访问证书或凭证。

- 2026-11-01：已核对研究报告第 1–8 节、部署票「进程拓扑与运行时交付」「签名、公证与两级验收」、ADR 0003 与原型 33 的 Codex 运行事实（npm 平台包 `vendor/aarch64-apple-darwin/bin/codex`，OpenAI Developer ID 签名，中继以 Team ID 核验放行）。首轮待答 Q1–Q7（推荐项待用户确认，尚无决议）：
  - Q1 交付路径：选 C，Node／Codex 不走 externalBin，预签后经 `bundle.macOS.files` 放 `Contents/Helpers/`，监督器维持 externalBin，bundler 公证与 updater 流程不变；D／E 排除（推荐：是）。
  - Q2 Codex 身份：保留 OpenAI 原签名与 entitlements，随包取 npm 平台包布局去掉 voice，对端核验用 OpenAI DR；公证拒绝嵌套他队签名时回退为 durio 重签＋JIT 两项（推荐：是）。
  - Q3 Node entitlements：先只带 `allow-jit`，冒烟不过加 `allow-unsigned-executable-memory`，永不带其余四项；`-i` 标识符按 identifier 派生（推荐：是）。
  - Q4 原生模块：`.node` 由 durio 预签放 `Contents/Frameworks/`，JS 留 Resources；Tier A library validation 实测不过则加 `disable-library-validation`，再不过关 hardened runtime，差异只在 Tier A（推荐：是）。
  - Q5 凭证库：两级都维持登录钥匙串，只有宿主访问，弃用风险记入；E′ profile 到位后再评估 data protection keychain（推荐：是）。
  - Q6 待验证归属：P1 Tier A 四项、Tier B 预检＋P4 五项、实现交接两项（推荐：是）。
  - Q7 落笔：回写部署票评论、ADR 0003 后果段、验收文档修订记录，不新增术语，本票结案（推荐：是）。

- 2026-11-01，resolution：用户回复「都是」确认 Q1–Q7。完整决议见 Answer；部署票 21、质量票 23、原型票 36 追加评论，ADR 0003 Consequences 追加两段，`docs/acceptance/`（stages/p1、stages/p4、support-matrix ⑪、budgets 修订记录）同步，地图索引与雾区、README、SYNC 更新。本地解决、清除认领；本地关闭不等于 GitHub 已关闭。
- 2026-11-01：隔离路线票第三次修订：用户放弃 E′，票 34／36 关闭出范围（[路线票](25-isolation-route.md#answer)）。Q5「E′ profile 到位后再评估 data protection keychain」失效，两级维持登录钥匙串；路径 C 不再为监督器准备含 ES capability 的 profile 嵌入。不重开本票，待同步澄清。
