# 随包 Node／Codex 二进制的签名公证要求、Tauri 逐二进制 entitlements 与 updater 产物在 Gatekeeper 下的行为有哪些第一方事实？

ID: 31
Type: research
Status: resolved
Assignee: none
Blocked by: none
Parent: 01
GitHub: none
GitHub last known: not-created
Sync: pending
Updated: 2026-11-01

地图：[durio macOS 初版：产品与架构规格决策地图](../map.md)。导入依据与状态含义见 [来源说明](../IMPORT.md)；同步动作见 [同步清单](../SYNC.md)。

前置：无（[macOS 初版的进程部署、安装更新与平台适配契约如何确定？](21-macos-deployment.md) 已解决）。下游：实现交接与 [各阶段的产品质量预算、支持矩阵与整体验收如何确定？](23-quality-and-acceptance.md) 的发行验收。

## Question

以第一方资料（Apple 开发者文档、Node 仓库固定 tag、Tauri 仓库与官方文档固定版本、openai/codex 仓库固定 tag）核查部署票已决方案所依赖、尚无事实支撑的八项，分别标注官方说明／源码事实／推论／待验证，记录版本锚点与观察日期：

1. **Node 官方 macOS 二进制的签名与 entitlements**：当前 LTS 线（26.x）固定 tag 的 `tools/osx-entitlements.plist` 与签名脚本；用自己的 Developer ID 重新签名并启用 hardened runtime 时，是否需要 `com.apple.security.cs.allow-jit`、`allow-unsigned-executable-memory`、`disable-library-validation` 等例外；重新签名对 Node 内置 ICU／OpenSSL 的影响。
2. **Tauri bundler 的 macOS 签名流程**（固定 tauri-cli 2.12.x）：externalBin 与 Resources 中二进制的签名顺序；entitlements 配置是否只能全局；逐二进制 entitlements 的可行方式（配置项、hook、构建后处理）；对嵌入 helper／frameworks 的处理。
3. **Apple 公证要求与工具**：hardened runtime、secure timestamp、禁止 get-task-allow、所有可执行文件签名、`notarytool submit／log`、`stapler staple／validate`；常见拒绝原因。
4. **Gatekeeper 在 macOS 15 以上的变化**：取消右键打开绕过后对未签名／ad-hoc 签名应用的处理；quarantine 属性的来源与 `spctl` 评估。
5. **Tauri updater**（固定插件版本）：macOS 产物 `.app.tar.gz` 的替换方式、签名验证（minisign）、`createUpdaterArtifacts`、静态 JSON 格式、更新后的 bundle 是否带 quarantine、重启流程。
6. **Codex CLI 再分发**：固定 tag rust-v0.166.0 的 LICENSE、GitHub Releases 的 macOS arm64 产物与校验和、npm 包内二进制布局、官方二进制是否已签名／公证。
7. **系统凭证库**：登录钥匙串 generic password 的 ACL 与 designated requirement 的关系；data protection keychain（`kSecUseDataProtectionKeychain`、keychain-access-groups）对 Developer ID 应用的 entitlement 与 provisioning 要求。
8. **TCC 与代码签名**：TCC 记录以何种身份键入（bundle identifier、designated requirement）；ad-hoc 签名重建后授权是否失效。

参考项目（Claude Code、Codex、OpenCode 桌面版）的分发做法可作对照，不替代 Apple／Tauri／Node 第一方文档。报告写入主工作树 `docs/research/macos-signing-and-bundled-binaries.md`（未提交／未推送），本票记录 context pointer 与未核实清单。不安装、不构建、不签名、不公证、不访问证书或凭证、不选型、不替代 HITL 决策。

相关上下文：

- 部署决议：[macOS 初版的进程部署、安装更新与平台适配契约如何确定？](21-macos-deployment.md#answer)
- 宿主研究：[Tauri 2 的 macOS 宿主、权限隔离与分发有哪些真实约束？](06-desktop-host.md)（报告在隔离工作树 `research/desktop-host`，未提交／未推送）
- 隔离路线：[macOS 初版采用哪条执行隔离路线及支持矩阵？](25-isolation-route.md#answer)
- 模型服务（系统凭证库）：[模型服务配置、路由和能力差异如何对用户保持一致？](15-model-services.md#answer)

## Answer

研究日期：2026-10-31（抓取与检查跨至 Asia/Shanghai 2026-11-01 凌晨）。报告：[macOS 签名、公证与随包二进制参考](../../../docs/research/macos-signing-and-bundled-binaries.md)。以下为事实层面的核心结论，证据等级（官方说明／源码事实／实物观察／推论／待验证）、来源与行号见报告。

1. **Node 签名与 entitlements：** v26.13.0 的 `tools/osx-entitlements.plist` 声明六项（`allow-jit`、`allow-unsigned-executable-memory`、`disable-executable-page-protection`、`allow-dyld-environment-variables`、`disable-library-validation`、`get-task-allow`）；`osx-codesign.sh` 只签 `bin/node`，参数 `--options runtime --timestamp`。tarball 中的二进制已签名但未公证（`spctl` 判 Unnotarized Developer ID），pkg 公证通过且仍带 `get-task-allow`，符合 Apple「同时带 disable-library-validation 时可带 get-task-allow」的例外。ICU／OpenSSL 静态编入，发行包只有这一个 Mach-O，重签只涉及它。Apple 说明 `MAP_JIT` 必须用 `allow-jit`，其余五项均标有风险。
2. **Tauri bundler（tauri-cli 2.12.4／tauri-bundler 2.10.4）：** 签名顺序 frameworks → externalBin → 其他 bin → `.app`；`Resources` 与 `bundle.macOS.files` 不进签名列表。所有目标共用一份 `bundle.macOS.entitlements`，`codesign --force`，不带 `--timestamp`；没有逐二进制 entitlements 配置项；`beforeBundleCommand` 预签的 externalBin 会被 `--force` 覆盖。DMG 签名但不公证；`--no-sign` 时 updater 的 `.sig` 也不生成。
3. **Apple 公证：** 要求 Developer ID、hardened runtime、安全时间戳（只认 `timestamp.apple.com`）、不带 `get-task-allow`、所有可执行文件签名、entitlements 为 XML；`altool` 已停用，用 `notarytool submit／log` 与 `stapler staple／validate`；裸二进制与 ZIP 不能 staple；常见拒绝信息原文见报告 3.2；每日 75 次公证上限。
4. **Gatekeeper（macOS 15 以上）：** 不能再右键打开绕过，只能「隐私与安全性 → 仍要打开」；quarantine 由浏览器等下载程序写入，curl 下载只带 `com.apple.provenance`；Tauri 生成的 Info.plist 无 `LSFileQuarantineEnabled`；`spctl --assess` 默认按 execute 评估。
5. **Updater（tauri-plugin-updater 2.14.1）：** minisign 验证不可关闭；macOS 安装为内存解压到同卷临时目录后以 `renamex_np(RENAME_SWAP)` 原子交换整个 bundle，无权限时走 AppleScript 管理员提权；安装后不自动重启，需应用调 `restart()`／`relaunch()`；源码无任何写 quarantine 的代码；`requireSignedVersion` 可防降级，默认关闭；静态 JSON 的 `signature` 字段是 `.sig` 内容而非路径。
6. **Codex（rust-v0.166.0）：** Apache-2.0 加 NOTICE（含 Ratatui 的 MIT 代码）；macOS arm64 有裸 tarball（仅 Release 页 digest，不在 `codex-package_SHA256SUMS`）与 `codex-package`（在 SUMS 中，含 `rg`、`codex-exec-server` 与带 LGPL 库的 voice 组件）；npm 平台包 `@openai/codex@0.166.0-darwin-arm64` 的二进制在 `vendor/aarch64-apple-darwin/`；官方二进制由 OpenAI 的 Developer ID 签名、公证并开启 hardened runtime，`codex` 带 `allow-jit` 与 `allow-unsigned-executable-memory`，`codex-exec-server` 无例外。
7. **系统凭证库：** file-based keychain 的 ACL 由创建者 DR 跟踪，自签名身份有效（TN2206，2016 年归档）；TN3137 称 file-based keychain「走向弃用」并建议默认 data protection keychain；data protection keychain 的 access group（含默认的 application-identifier）须由 provisioning profile 授权，Developer ID profile 支持 Keychain sharing，自签名证书无 Team ID 无法获得 profile。
8. **TCC：** TN3127 写明 macOS 把 app 的 DR 记进授权库，ad-hoc 签名的 DR 只对应那一个版本、重建后重弹；`tccutil reset` 按 bundle id 重置；TCC 键结构与子进程授权归属只有二手资料，未采用。

### 对部署决议的核对

- **得到支撑**：Developer ID＋hardened runtime＋公证＋staple；Tier A 用稳定自签名而非 ad-hoc；`.dev` 与发行版并存；identifier 不再改；Node 重签并带 JIT、宿主与监督器不带；minisign 静态 JSON；经 updater 安装的版本也须公证；用户确认后再重启；登录钥匙串方向；验收证据命令。
- **需修正或细化**（不改本票与部署票，交 [随包 Node／Codex 的逐二进制签名流水线如何落地，登录钥匙串方案是否维持？](32-bundled-binary-signing-pipeline.md)）：① 带 JIT 例外的不止 Node，Codex 重签时也要，除非保留 OpenAI 原签名；② 逐二进制 entitlements 没有配置项，可行路径只有 `bundle.macOS.files` 放预签二进制（Node／Codex 不再走 externalBin）、构建后重签加手工公证、`--no-sign` 全手工签名，后两者需自行重做 DMG、`.app.tar.gz` 与 `.sig`；③ Gateway 的 `.node` 原生模块放 Resources 时 bundler 不签，须用同一 Team ID 预签并按 Apple 建议放 `Contents/Frameworks`；④ file-based keychain 的弃用风险应记入决议，data protection keychain 对 Developer ID 可行但需嵌入 profile。
- **待验证**（候选归入原型票 29、质量票 23 或交接清单，归属由票 32 决定）：Node 只带 `allow-jit` 是否完整可用；Tier A 自签名无 Team ID 时 library validation 能否加载 `.node`；bundler 不传 `--timestamp` 时 Developer ID 签名是否仍有时间戳；`macOS.files` 方式能否通过 `--deep --strict` 与公证、嵌套其他 Team 签名的 Codex 能否公证；DMG 是否需单独公证；更新后 xattr、App Translocation 下的更新行为与 LaunchServices 刷新；子进程 TCC 归属、自签名默认 DR 与 keychain ACL 实际表现；裸 `codex` 是否依赖同包 `rg`／`codex-exec-server`。

### 研究资产与状态

- 报告：`docs/research/macos-signing-and-bundled-binaries.md`（344 行，含来源索引）。
- Context pointer：工作树 `/Users/nineofour/Durio-desktop`，branch `main`，**未提交／未推送**，未建 `research/*` 分支；源码 sparse 克隆与下载产物在会话临时目录（`scratchpad/` 下 `src/`、`web/`、`dl/`），不是仓库资产。
- 版本锚点：Node v26.13.0（commit `18b32a3b`）；tauri-cli 2.12.4／tauri-bundler 2.10.4／tauri-macos-sign 2.4.3（commit `993038c4`）；tauri-plugin-updater 2.14.1（commit `12819068`）；tauri-docs v2（commit `ec113a50`）；Codex rust-v0.166.0（commit `6ff1e1ca`）；本机 macOS 27.2（26B123）。
- 过程边界：未安装、未构建、未签名、未公证、未访问证书或凭证、未运行下载的二进制；只做校验和比对与 `codesign -d`、`spctl --assess`、`pkgutil`、`stapler validate`、`otool` 静态检查。
- Grok CLI：未使用，无实际模型或推理强度可记录；会话中的 `grok-go` MCP 连接失败（ECONNREFUSED）。
- 无法核实清单（报告末尾共 12 条）：上述待验证项；Node entitlements 文件的提交历史（GitHub API 限流）；Claude Code 与 OpenCode 桌面版的分发做法未查；Apple `SecTrustedApplicationCreateFromPath`、`SecAccessCreate`、`get-task-allow` 独立页面 404；`spctl` 公证判定依赖 Apple 在线服务。

## Comments

- 2026-10-31：由部署票结案时创建并由后台研究子代理认领；`GitHub: none`，远端创建待同步。

- 2026-11-01：后台研究子代理被用户终止，未写出报告，`docs/research/` 下无对应文件，没有任何结论可登记。认领解除，本票回到前沿待显式选择。

- 2026-11-01：更正前一条：子代理实际已完成（任务状态 completed），报告于 2026-11-01 01:45 落盘 `docs/research/macos-signing-and-bundled-binaries.md`，「被终止、未产出」是报告落盘前的观察。本会话核对报告与回报一致后登记为本地解决；核对出的四项修正交新建讨论票 [随包 Node／Codex 的逐二进制签名流水线如何落地，登录钥匙串方案是否维持？](32-bundled-binary-signing-pipeline.md)，待验证项以评论形式登记到原型票 29 与质量票 23。远端操作：创建远端票后发布 Answer 为结论评论并关闭。
- 2026-11-01：收口（[票 40](40-scope-and-acceptance-consolidation.md#answer) Q5）：Developer ID／公证／updater／Gatekeeper 相关事实归档，初版只用 Tier A；报告保留供将来对外分发时取用。
