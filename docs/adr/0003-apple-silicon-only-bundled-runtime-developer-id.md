---
status: accepted
date: 2026-10-31
---

# 仅 Apple silicon、随包固定版本运行时与 Provider 二进制、Developer ID 外部分发

durio 的 macOS 初版只构建、签名与验收 arm64，构建下限 macOS 27.0 且支持矩阵只列实测的 27.x；TypeScript Gateway 以随包的固定版本 Node 官方二进制加打包后的 JS 交付，执行监督器与固定版本 Codex CLI 作为独立签名的随包二进制交付，不依赖用户安装的运行时或 codex；以 Developer ID 签名、hardened runtime 与公证做外部分发（DMG 安装、Tauri updater 更新），开发期用稳定自签名证书与独立 identifier 的开发构建。这样做是因为 Apple 已宣布 macOS 26 为最后支持 Intel 的版本、本项目没有 Intel 验收硬件且 Node x64 仅 Tier 2；adapter 准入按版本锚定，只有随包才能保证运行的就是准入过的版本；GUI 应用不继承 shell PATH，用户运行时的版本漂移无法准入；应用不启用 App Sandbox（ADR 0002），Mac App Store 本就不可行。代价是 Intel 用户与未升级到 27 的用户被排除、包体增大、每次发行要重新钉住 Node 与 Codex 并重走准入，以及发行验收依赖 Apple Developer Program 账号。详细契约见决策票 [macOS 初版的进程部署、安装更新与平台适配契约如何确定？](../../.scratch/durio-macos-v1/issues/21-macos-deployment.md#answer)（GitHub：nineofoursyrup/durio-desktop#21）。

## Considered Options

- **Intel 或 universal 构建**：需要 Intel 机器或 runner 验收，Node 26 x64 仅 Tier 2，Apple 已结束 Intel 支持。未采用。ADR 0002 以「Intel 与 Apple silicon 都在范围」为选 Seatbelt 的理由之一，本决定收窄该前提；其余理由（真实 Workspace 直写、用户工具链、多 Run 并行、Seatbelt 为 Codex 与 Claude Code 的生产做法）仍成立，路线不重开。
- **构建下限 macOS 15 并用虚拟机实测 26／15**：用户选择只测 27，按「矩阵只列实测版本」收口为 27.0。未采用。
- **依赖用户安装的 Node、Node SEA／pkg 单文件、Bun**：PATH 不继承与版本漂移无法准入；SEA 仍在 active development 且只嵌单个 CommonJS 脚本；Bun 对 Pi SDK／LangGraph／node-pty 的兼容未证。未采用。
- **发现并使用系统已装的 codex**：版本漂移使逐版本准入失效。未采用，初版不提供该选项。
- **Mac App Store**：要求 App Sandbox，与 ADR 0002 冲突。未采用。

## Consequences

- 支持矩阵的架构与系统维度各只有一个取值；放宽任一维度都要先实测再改字段，并重跑自检与原型组。
- 每次发行钉住 Node 与 Codex 版本并重做 adapter 准入；随包 Node 只供 durio 自身进程，不作为项目工具链。
- 每个随包二进制有自己的 entitlements（Node 带 JIT 例外）；entitlements 与逐二进制签名定制的第一方事实由研究票 31 核对。核对结果（2026-11-01，`docs/research/macos-signing-and-bundled-binaries.md`）：Tauri bundler 无逐二进制 entitlements 配置项，Codex 重签同样需要 JIT 例外；交付路径由讨论票 32 决定，本决议其余部分不变。
- 开发构建与发行构建 identifier 不同，数据目录、Keychain 与 TCC 记录互不影响；identifier 定稿后不再更改。
- Developer ID 账号成为发行验收的前置；在此之前阶段预览版以开发构建自用。
- 2026-11-01（票 32）：随包 Node 与 Codex 改为预签名后经 `bundle.macOS.files` 放入 `Contents/Helpers/`，不走 `externalBin`，因为 Tauri bundler 没有逐二进制 entitlements 配置且会用 `--force` 覆盖预签，而构建后重签或全手工签名都要自建公证与 updater 产物流程；执行监督器仍为 `externalBin`。Codex 保留 OpenAI 的 Developer ID 签名与 JIT 例外、不重签，对端核验以 OpenAI 的 designated requirement 为准；Node 只带 `allow-jit`（必要时加 `allow-unsigned-executable-memory`）；`.node` 原生模块由 durio 预签放 `Contents/Frameworks/`。嵌套他队签名能否公证待 Tier B 预检，拒绝则回退为 durio 重签。
- 2026-11-01（票 32）：系统凭证库维持登录钥匙串 generic password，只由宿主访问；Apple 已把 file-based keychain 标为「走向弃用」，SecItem shim 有已知缺陷，这是接受的风险。data protection keychain 需嵌入 Developer ID provisioning profile、Tier A 自签名不可得，待 descendants client 的 profile 到位后再评估。
