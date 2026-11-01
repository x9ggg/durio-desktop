# 随包 Node／Codex 二进制的签名公证、Tauri 逐二进制 entitlements 与 updater 产物在 Gatekeeper 下的行为

研究日期：**2026-10-31**（抓取与检查时间 UTC 2026-10-31 约 15:30–17:45，Asia/Shanghai 已跨到 11-01 凌晨）。状态：只读研究报告，回答研究票 [31](../../.scratch/durio-macos-v1/issues/31-signing-and-bundled-binaries-research.md)，用来支撑部署票 [21 的已决方案](../../.scratch/durio-macos-v1/issues/21-macos-deployment.md#answer)。**本报告不选型，也不改决议**；凡涉及决议的内容，只列「得到支撑／需修正／待验证」，交由相应决策处理。

做过的事：读取固定 tag／commit 的源码与 Apple、Tauri 第一方文档；下载 Node 与 Codex 的官方 macOS arm64 发行产物，**只做静态检查**：比对校验和，并用 `codesign -d`、`spctl --assess`、`pkgutil --check-signature`、`stapler validate`、`otool -L` 读取签名、公证与链接信息。没做的事：没有运行任何下载的二进制；没有安装、构建、签名或公证；没有访问证书、Keychain 或凭证；没有修改 `docs/research/` 以外的文件；没有提交或推送。源码克隆与下载产物都放在会话临时目录 `/private/tmp/claude-501/-Users-nineofour-Durio-desktop/e91d0333-f809-4e3b-aeed-57b09f0437c4/scratchpad/`（`src/`、`web/`、`dl/`），不属于仓库资产。

证据标记：
- **官方说明**：Apple、Tauri、Node、OpenAI 的第一方文档原文。
- **源码事实**：固定版本源码中读到的实现。这只是实现细节，不是稳定契约。
- **实物观察**：对官方发行产物做静态检查的输出，限于本机 macOS 27.2（26B123）和观察时刻。`spctl` 的在线公证查询结果可能随 Apple 服务端变化。
- **推论**：由以上证据推出的结论，未经实验。
- **待验证**：没有找到第一方原文，或必须做受控实验才能确认。

未使用 Grok CLI，也没有用二手资料作为依据。会话中的 `grok-go` MCP 也处于连接失败状态。

---

## 版本锚点

| 对象 | 固定基线 | 获取方式 |
| --- | --- | --- |
| Node.js | tag `v26.13.0`（首个 26.x LTS，代号 Lithium，2026-10-28 发布；nodejs.org `dist/index.json` 的 `lts` 字段为 `"Lithium"`），tag 对象 `daaa22ae…`，commit `18b32a3b1552e199a01f1a8d9fd64aa756d3b75b` | sparse 克隆，取 `tools/osx-*`、`Makefile` |
| Node 发行产物 | `node-v26.13.0-darwin-arm64.tar.gz`，SHA-256 `d38bd5e5a2ddce6bbb5ce45e46e208337da4d51fffe611e567fd32073d6439f6`；`node-v26.13.0.pkg`，SHA-256 `445b202997c959dddbd54ad8c82956371b495b03c73d56044a6f82dfb3249c46`（两者都与官方 `SHASUMS256.txt` 一致） | `https://nodejs.org/dist/v26.13.0/` |
| Tauri（CLI／bundler／macos-sign） | commit `993038c49185307dfc895ab7657d77ca0d5ed7c7`（2026-10-21）。同一 commit 上的 tag：`tauri-cli-v2.12.4`、`@tauri-apps/cli-v2.12.4`、`tauri-bundler-v2.10.4`、`tauri-macos-sign-v2.4.3`、`tauri-v2.12.5`。tauri-cli 2.12.x 线目前最新为 2.12.4 | sparse 克隆，取 `crates/tauri-bundler`、`crates/tauri-macos-sign`、`crates/tauri-cli/src`、`crates/tauri-utils/src/config.rs` |
| tauri-plugin-updater | tag `updater-v2.14.1`，commit `128190689dbe59b59d344e01bf07b00862aa3791`（2026-10-27；crates.io `max_stable_version` = 2.14.1） | sparse 克隆 `tauri-apps/plugins-workspace`，取 `plugins/updater`、`plugins/process/src` |
| Tauri 文档 | `tauri-apps/tauri-docs` 分支 `v2`，commit `ec113a503f1c195e3ccfda705f3f5cfe608093bd` | raw 获取 `plugin/updater.mdx`、`distribute/Sign/macos.mdx`、`distribute/macos-application-bundle.mdx` |
| OpenAI Codex | tag `rust-v0.166.0`，tag 对象 `59338938…`，commit `6ff1e1ca3b30fc8b914720681fcf5fe62e95f856` | raw 获取 `LICENSE`、`NOTICE`；从 Release 页面 `expanded_assets` 读取产物列表与 digest |
| Codex 发行产物 | `codex-aarch64-apple-darwin.tar.gz`（SHA-256 `c48824462fc57681eafb0925d97b11b589010475613904f570b42fea53e240d5`，107 610 108 B）；`codex-package-aarch64-apple-darwin.tar.gz`（SHA-256 `55a440cb579f970abe7c79ab181e54b0ea4c419be99f333bbd868eebac9c21f0`，与 `codex-package_SHA256SUMS` 一致）；npm `@openai/codex@0.166.0-darwin-arm64` | GitHub Releases；registry.npmjs.org |
| Apple 文档 | developer.apple.com DocC JSON（滚动版本，抓取于 2026-10-31）；TN3137 修订记录最新为 2026-09-24；TN3127 最新为 2024-04-02；TN2206 为归档文档，最后修订 2016-08-09；Apple Developer News 2024-08-06；support.apple.com 102445 与 Platform Security Guide 页面（滚动版本） | 获取 `https://developer.apple.com/tutorials/data/documentation/<path>.json` 并渲染为文本。下文 Apple 行号均为**渲染文本行号**，不是网页行号 |
| 本机工具手册 | macOS 27.2 自带 `codesign(1)`、`spctl(8)`、`tccutil(1)` | `man` |

---

## 1. Node 官方 macOS 二进制的签名与 entitlements

| # | 事实 | 等级 | 来源 |
| --- | --- | --- | --- |
| 1.1 | `tools/osx-entitlements.plist` 声明六项，全部为 `true`：`com.apple.security.cs.allow-jit`、`cs.allow-unsigned-executable-memory`、`cs.disable-executable-page-protection`、`cs.allow-dyld-environment-variables`、`cs.disable-library-validation`、`com.apple.security.get-task-allow` | 源码事实 | [N-ent] L5–16 |
| 1.2 | `tools/osx-codesign.sh` 只签 `"$PKGDIR"/bin/node` 一个文件，参数为 `codesign --sign "$SIGN" --entitlements tools/osx-entitlements.plist --options runtime --timestamp`。注释写明 “All macOS executable binaries in the bundle must be codesigned with the hardened runtime enabled”（见 nodejs/node#31459） | 源码事实 | [N-cs] L11–21 |
| 1.3 | `make binary`（即 `.tar.gz` 发行包）在 darwin 上调用 `osx-codesign.sh`，**只签名不公证**。`make pkg` 先分别签 x64、arm64 再 `lipo` 成 universal，然后 `productsign`，再由 `osx-notarize.sh` 调用 `notarytool submit --wait`、`spctl --assess --type install` 并 `stapler staple` 到 `.pkg` | 源码事实 | [N-mk] L1238–1274、L1441–1463；[N-nt] L39–77 |
| 1.4 | 实测 `node-v26.13.0-darwin-arm64.tar.gz` 中的 `bin/node`：`Authority=Developer ID Application: Node.js Foundation (HX7739G8FX)`，`flags=0x10000(runtime)`，有 `Timestamp`，entitlements 与 1.1 完全一致（**含 `get-task-allow`**）；DR 为 `identifier node and anchor apple generic and … leaf[subject.OU] = HX7739G8FX` | 实物观察 | `codesign -dvvv`、`codesign -d --entitlements -`、`codesign -d -r-` |
| 1.5 | 同一个 `bin/node` 用 `spctl -a -t install` 评估得到 `rejected, source=Unnotarized Developer ID`；用 `-t exec` 评估得到 “the code is valid but does not seem to be an app”。也就是说，**tarball 里的裸二进制没有公证票据**（裸 Mach-O 本来也无法 staple，见 3.7） | 实物观察 | `spctl` |
| 1.6 | `node-v26.13.0.pkg` 显示 `Notarization: trusted by the Apple notary service`，`stapler validate` 通过；pkg 内 `usr/local/bin/node` 为 universal，**仍带 `get-task-allow` 与 `disable-library-validation`**，`spctl -t install` 结果为 `source=Notarized Developer ID` | 实物观察 | `pkgutil --check-signature`、`stapler validate`、`pkgutil --expand` 后检查 |
| 1.7 | 发行包中唯一的 Mach-O 是 `bin/node`（4745 个文件中只有这一个）。`otool -L` 只链接 CoreFoundation、Security、`libc++`、`libSystem`，ICU 与 OpenSSL 静态编入；`LC_BUILD_VERSION minos 13.5, sdk 15.5` | 实物观察 | `file`、`otool -L`、`otool -l` |
| 1.8 | Apple：`allow-jit` 允许用 `MAP_JIT` 创建可写可执行内存，“The Hardened Runtime disallows this by default”；缺少它时，依赖 JIT 的框架可能退回解释器、崩溃或行为异常 | 官方说明 | [A-jit] |
| 1.9 | Apple：`allow-unsigned-executable-memory` 允许不受 `MAP_JIT` 约束的 W+X 内存，用于 “rare cases”，并提示 “exposes your app to common vulnerabilities” | 官方说明 | [A-uem] |
| 1.10 | Apple：`disable-executable-page-protection` 是 “an extreme entitlement”，“effectively encompasses” allow-unsigned-executable-memory，用于原地修改自身可执行文件的不安全更新 | 官方说明 | [A-dep] |
| 1.11 | Apple：hardened runtime 默认启用 library validation，只允许加载 Apple 签名或**与主可执行文件同一 Team ID** 签名的库；`disable-library-validation` 用于加载其他第三方签名的插件，且 “Gatekeeper runs extra security checks on programs that have it disabled” | 官方说明 | [A-dlv] |
| 1.12 | Apple：`allow-dyld-environment-variables` 让 dyld 读取 `DYLD_*` 环境变量（可用于注入代码） | 官方说明 | [A-dyld] |
| 1.13 | Apple：entitlements 只加在可执行文件上，“Shared libraries, frameworks, and in-process plug-ins inherit the entitlements of their host executable”；Boolean 值为 false 的 entitlement 不应写入 | 官方说明 | [A-hr] 渲染 L6–8 |
| 1.14 | Apple：带 `get-task-allow` 的可执行文件公证会失败（“The executable requests the com.apple.security.get-task-allow entitlement.”）。**例外**：宿主同时带 Disable Library Validation 时可以带 `get-task-allow`，以便调试插件 | 官方说明 | [A-rcni] L61–69；[A-notar] L25 |
| 1.15 | Node 官方 pkg 带 `get-task-allow` 仍公证通过（1.6）。这与 1.14 的例外条款（同时带 `disable-library-validation`）一致 | 推论 | 1.6 ＋ 1.14 |

**对「用 durio 的 Developer ID 重签 Node 并启用 hardened runtime」的含义：**

- **推论**：重签会用 `--force` 替换 Node 基金会的签名与 entitlements，结果取决于 durio 自己提供的 entitlements 文件，与 Node 原有的六项无关。
- **推论**：ICU／OpenSSL 都静态编入单个 Mach-O（1.7），重签只重算该文件的签名，不涉及额外的 dylib。
- **推论**：V8 在 arm64 macOS 上需要 `MAP_JIT`，因此 `allow-jit` 是必需的最小项。Node 官方签名额外带的五项都有 Apple 明示的风险：`get-task-allow` 若不同时带 `disable-library-validation` 就会公证失败；`disable-library-validation` 会触发 Gatekeeper 的额外检查。**是否只带 `allow-jit` 就足以让 Node 26 正常运行（包括 WebAssembly、`--jitless` 以外的路径）**，没有找到 Node 的第一方文档说明，列为**待验证**：需要用 durio 的签名身份分别重签只带 `allow-jit`、带 `allow-jit`＋`allow-unsigned-executable-memory` 的 Node，跑 Gateway 与 Pi RPC 冒烟样例来确认。Codex 官方二进制的选择（`allow-jit`＋`allow-unsigned-executable-memory`，见 6.6）可以作为一个可比参照。
- **推论**：Gateway 若加载原生模块（`.node`，例如 node-pty），在 hardened runtime 下这些模块必须由 **durio 同一 Team ID** 签名，或者 Node 带 `disable-library-validation`（1.11）。由 durio 统一签名即可避免使用 `disable-library-validation`。
- **待验证**：开发构建（Tier A）使用的自签名证书**没有 Apple 签发的 Team ID**。library validation 的判定基于 “same Team ID”（1.11），所以在 Tier A 中，启用 hardened runtime 的自签名 Node 能否加载同一自签名证书签的 `.node`，Apple 文档没有说明。必须实测；若不能加载，Tier A 要么对 Node 关闭 hardened runtime，要么带 `disable-library-validation`。

## 2. Tauri bundler 的 macOS 签名流程（tauri-cli 2.12.4／tauri-bundler 2.10.4）

| # | 事实 | 等级 | 来源 |
| --- | --- | --- | --- |
| 2.1 | `bundle_project` 的处理顺序：创建 icns／Assets.car → 写 `Info.plist` → `copy_frameworks_to_bundle`（加入签名列表）→ `copy_resources`（**不加入签名列表**）→ `copy_binaries`，即 externalBin，复制到 `Contents/MacOS/` 并去掉 `-<target-triple>` 后缀，加入签名列表且 `is_an_executable: true` → `copy_binaries_to_bundle`（项目自身的其他 bin，同上）→ `copy_custom_files_to_bundle`，即 `bundle.macOS.files`，**不加入签名列表** | 源码事实 | [T-app] L75–113；[T-set] L1204–1230 |
| 2.2 | 签名时把 `.app` 本身追加到签名列表末尾（注释写明 “signing must be done inside out”），先执行 `xattr -crs <app>`，然后**按列表顺序逐个**调用 `codesign`。签名之后，若存在公证凭证（`APPLE_ID`＋`APPLE_PASSWORD`＋`APPLE_TEAM_ID`，或 `APPLE_API_KEY`＋`APPLE_API_ISSUER`＋key 路径），就对 `.app` 进行公证；`--skip-stapling` 时不 staple | 源码事实 | [T-app] L115–151；[T-sign] L96–160 |
| 2.3 | `sign()` 对**每个目标**使用同一个 entitlements：`settings.macos().entitlements`，只有一个 Path 或 Plist。hardened runtime 只在 `is_an_executable && hardened_runtime` 时加 `--options runtime`。所以 frameworks 与 dylib 也会收到 `--entitlements`，只是不带 runtime 标志 | 源码事实 | [T-sign] L46–74 |
| 2.4 | 实际执行的 `codesign` 参数为 `--force -s <identity> [--options runtime] [--keychain p] [--entitlements f] <path>`。**没有 `--timestamp`**，在 bundler 与 macos-sign 两个 crate 中都检索不到 timestamp 参数 | 源码事实 | [T-kc] L191–233 |
| 2.5 | 配置项 `bundle.macOS` 只有一个 `entitlements: Option<String>`（路径），外加 `hardenedRuntime`（默认 `true`）、`signingIdentity`、`frameworks`、`files`。**没有逐二进制 entitlements 的配置项**。启用 deep-link 插件的 desktop domains 时，CLI 会把 `com.apple.developer.associated-domains` 合并进这份全局 plist | 源码事实 | [T-cfg] L609–692；[T-rust] L1475–1520 |
| 2.6 | `externalBin` 的文档说明：按 `binary-name-<target-triple>` 查找文件 | 源码事实 | [T-cfg] L1681–1693 |
| 2.7 | `NESTED_CODE_FOLDER = [MacOS, Frameworks, Plugins, Helpers, XPCServices, Libraries]`。这只用于递归签名 `bundle.macOS.frameworks` 中 `.framework` 内部的嵌套代码（`.dylib` 与无扩展名的文件签名，`.framework`／`.xpc`／`.app` 递归），**不扫描** `Resources` 与 `files` 复制进来的内容 | 源码事实 | [T-app] L44–51、L381–528 |
| 2.8 | `beforeBundleCommand` 在 bundler 运行**之前**执行（CLI `bundle.rs` 先执行 hook 再构造 `Settings`），环境变量包括 `TAURI_ENV_PLATFORM`、`TAURI_ENV_ARCH`、`TAURI_ENV_TARGET_TRIPLE` 等 | 源码事实 | [T-cli-b] L199–230；[T-cfg] L3879–3886 |
| 2.9 | 每种 package type 之前，bundler 都会对主可执行文件做 `patch_binary`（写入 bundle type，供 updater 按 `{os}-{arch}-{bundle_type}` 匹配），然后才签名；`--no-binary-patching` 可以跳过。DMG 复用已构建的 `.app` | 源码事实 | [T-bundle] L131–188 |
| 2.10 | DMG 由 bundler 用同一个 `sign()` 签名（身份为 `-` 时跳过），**DMG 不送公证、不 staple**；`.app` 才会被公证 | 源码事实 | [T-dmg] L211–225；[T-app] L134–150 |
| 2.11 | `--no-sign` 时跳过全部 macOS 签名，**也跳过 updater 产物的 minisign 签名**（`sign_updaters` 提前返回）。CLI 另有 `tauri signer sign` 子命令可以单独签名 | 源码事实 | [T-cli-b] L237–269；[T-signer] L25–33 |
| 2.12 | Tauri 官方文档：bundle 结构中 `Contents/MacOS` 放主程序，`Resources` 放 `bundle.resources`；entitlements 通过 `bundle.macOS.entitlements` 指定**一个**文件；文档提供 `"signingIdentity": "-"` 的 ad-hoc 签名，并注明 ad-hoc “does not prevent MacOS from requiring users to whitelist the installation in their Privacy & Security settings” | 官方说明 | [T-doc-bundle] L30–50、L115–149；[T-doc-sign] L195–214 |
| 2.13 | Apple：签名要 “from the inside out”；“Don’t apply entitlements to library code … can prevent your code from running”；对非 bundle 的代码用 `-i <BundleID>` 设置签名标识符；Developer ID 签名要加 `--timestamp`；不要用 `--deep` 签名，因为它会把同一份 entitlements 套到所有嵌套代码上 | 官方说明 | [A-dist] L97、L106、L192–195、L214–217 |
| 2.14 | Apple：辅助工具应放在 `Contents/MacOS/` 或 `Contents/Helpers/`，dylib／framework 放在 `Contents/Frameworks/`；脚本类内容视为资源。Mach-O 是 “code content” | 官方说明 | [A-place] L14–15、L21–53 |

**逐二进制 entitlements 的可行方式（只做比较，不选型）：**

| 方式 | 依据 | 结论等级 |
| --- | --- | --- |
| A. 用配置项 | 不存在（2.5） | 源码事实：不可行 |
| B. 在 `beforeBundleCommand` 中预签 externalBin | bundler 随后用 `--force` 和全局 entitlements 重签所有 externalBin（2.1–2.4），预签结果会被覆盖 | 推论：对 externalBin 无效 |
| C. 不走 externalBin，用 `bundle.macOS.files` 把**已签名**的 Node（以及 Codex）放进 `Contents/MacOS/` 或 `Contents/Helpers/`，在 `beforeBundleCommand` 或之前的脚本中先用各自的 entitlements、`-o runtime`、`--timestamp`、`-i <id>` 签好 | `files` 复制的内容不进签名列表（2.1），外层 `.app` 签名只封存它；bundler 的公证流程不变 | 推论；**待验证**：外层 `codesign`（不带 `--deep`）会不会对 `Contents/MacOS` 下已签名的嵌套代码报错或要求重签；`codesign --verify --deep --strict` 与公证是否通过 |
| D. 构建后重签 | bundler 在同一步骤内完成签名、公证与 DMG（2.2、2.10），后处理会破坏已公证的封印。所以要关闭 bundler 公证（不提供 APPLE_* 凭证），重签目标二进制再重签 `.app`，然后自行 `notarytool`／`stapler`，并重新生成 DMG、`.app.tar.gz` 与 `.sig`（用 `tauri signer sign`） | 推论 |
| E. `--no-sign` 加全手工签名 | 跳过全部签名，包括 updater 的 `.sig`（2.11），之后按 Apple 的 inside-out 流程手工签名、公证，再用 `tauri signer sign` 签 updater 产物 | 推论 |

**补充推论：**
- 全局 entitlements 同时作用于宿主与 externalBin 中的监督器（2.3）。只要全局文件不含 JIT 例外，宿主与监督器就不带 JIT，这与决议「宿主与监督器不带」一致。问题只在于需要 JIT 的 Node 与 Codex 怎样拿到各自的 entitlements。
- bundler 不签 `Resources`（2.1、2.7）。放进 `Resources` 的 Mach-O，例如 Gateway bundle 内的 `.node` 原生模块，必须自行预签名；否则公证的 “all executables signed” 检查会失败（见 3.1）。

**待验证（Tauri）**：bundler 不传 `--timestamp`（2.4），而 `codesign(1)` 只说明 “If this option is not given at all, a system-specific default behavior is invoked. This may result in some but not all code signatures being timestamped”（[M-codesign] L418–431）。使用 Developer ID 证书时默认是否附带安全时间戳，第一方文档没有明确说明，需要在首个签名产物上用 `codesign -dvv` 检查 `Timestamp=` 字段。

## 3. Apple 公证要求与工具

| # | 事实 | 等级 | 来源 |
| --- | --- | --- | --- |
| 3.1 | 公证要求：所有分发的可执行文件都有有效签名；使用 Developer ID 证书（不能是 ad-hoc、Mac Distribution、Apple Development 或本地证书）；app 与命令行 target 启用 hardened runtime；带安全时间戳；不带值为 true 的 `get-task-allow`（插件宿主例外见 1.14）；链接 10.9 及以上的 SDK；entitlements 为 XML、ASCII 编码 | 官方说明 | [A-notar] L19–27 |
| 3.2 | 典型拒绝信息：`The signature of the binary is invalid.`、`The binary is not signed with a valid Developer ID certificate.`、`The signature does not include a secure timestamp.`、`The executable requests the com.apple.security.get-task-allow entitlement.`、`The binary uses an SDK older than the 10.9 SDK.`、`The executable does not have the hardened runtime enabled.`、`Embedded entitlements are invalid: syntax error near line 1`（bplist 格式的 entitlements） | 官方说明 | [A-rcni] L10–115 |
| 3.3 | 自检命令：`codesign -vvv --deep --strict`（“strict … match that required by notarization”）；`spctl -vvv --assess --type exec`；`codesign -dvv` 输出中出现 `Timestamp` 表示带安全时间戳，出现 `Signed Time` 表示没有；`codesign -d --entitlements :-` 检查 entitlements 格式 | 官方说明 | [A-rcni] L14–18、L34–38、L55–59、L104–110 |
| 3.4 | 安全时间戳只接受 `timestamp.apple.com`，签名时需要联网 | 官方说明 | [A-rcni] L46–54 |
| 3.5 | Apple 自 2023-11-01 起不再接受 `altool`，须用 `notarytool`。macOS 10.15 起，所有 2019-06-01 之后构建并以 Developer ID 分发的软件都须公证 | 官方说明 | [A-notar] L6、L17 |
| 3.6 | `xcrun notarytool submit <zip|dmg|pkg>`（可带 `--wait`）；`xcrun notarytool log <id> … developer_log.json`，并建议 “Always check the log file, even if notarization succeeds”。notary 服务为顶层文件及每个嵌套项生成 ticket；可以提交 UDIF DMG、签名的 flat pkg 或 ZIP | 官方说明 | [A-cnw] L37、L48–55、L86–88、L116 |
| 3.7 | `xcrun stapler staple` 可用于 app、bundle、DMG、flat pkg；ZIP 不能 staple，“Although tickets are created for standalone binaries, it’s not currently possible to staple tickets to them” | 官方说明 | [A-cnw] L121–125 |
| 3.8 | 限制与建议：每天不超过 75 次公证；不要把非可执行文件放在 `Contents/MacOS/` 这类要求签名的位置；避免高度压缩的 DMG | 官方说明 | [A-cnw] L151–161 |
| 3.9 | Tauri 的公证实现：用 `ditto` 把 `.app` 打成 zip，对 zip 签名，然后 `notarytool submit`（`--wait`，除非跳过 staple），之后 `stapler staple -v` | 源码事实 | [T-ms-lib] L149–270 |

**推论**：发行构建应当 staple 到 `.app`（bundler 已经这样做）。DMG 由 bundler 签名但不公证（2.10）。Apple 允许只公证容器内的内容（[A-cnw] L161 的模式），但用户从浏览器下载的带 quarantine 的 DMG 在挂载时会被 Gatekeeper 评估。DMG 本身是否需要单独公证并 staple，才能做到「默认 Gatekeeper 下零告警」，列为**待验证**，应纳入 Tier B 验收。

## 4. Gatekeeper（macOS 15 以上）、quarantine 与 `spctl`

| # | 事实 | 等级 | 来源 |
| --- | --- | --- | --- |
| 4.1 | “In macOS Sequoia, users will no longer be able to Control-click to override Gatekeeper when opening software that isn’t signed correctly or notarized. They’ll need to visit System Settings > Privacy & Security…”（Apple Developer News，2024-08-06） | 官方说明 | [A-news] |
| 4.2 | Apple 支持文档：对未公证或开发者未识别的 app，需要先尝试打开，再到「隐私与安全性」点 “Open Anyway”，再次确认后 app 被记为例外 | 官方说明 | [A-102445] |
| 4.3 | Apple Platform Security：Gatekeeper 对从 App Store 以外下载的 app、插件、安装包，验证其来自已识别开发者、经过公证且未被修改；首次打开前请求用户批准；“tracks the provenance of files written by downloaded software”；“all software in macOS is checked for known malicious content the first time it’s opened, regardless of how it arrived”；必要时 “opens apps from randomized, read-only locations” | 官方说明 | [A-psg-gk] |
| 4.4 | Tauri 文档：ad-hoc 签名不能避免用户在「隐私与安全性」中放行 | 官方说明 | [T-doc-sign] L203–206 |
| 4.5 | quarantine 来源：`LSFileQuarantineEnabled` 是 “A Boolean value indicating whether the files this app creates are quarantined by default”；Foundation 提供 `URLResourceKey.quarantinePropertiesKey`。Tauri bundler 生成的 `Info.plist` 中**没有** `LSFileQuarantineEnabled`（源码检索无结果） | 官方说明＋源码事实 | [A-lsfq]；[A-qpk]；[T-app] 全文检索 |
| 4.6 | `spctl --assess [-t execute|install|open]`：对文件做 system policy 评估，默认类型为 execute | 官方说明 | [M-spctl] L7、L23–28、L67–71 |
| 4.7 | 用 curl 下载的文件带 `com.apple.provenance` 扩展属性，**不带** `com.apple.quarantine` | 实物观察 | `xattr`（本机 macOS 27.2） |

**推论**：
- macOS 15 以后，未签名或 ad-hoc 签名的应用不能再用右键打开绕过，只能走「隐私与安全性 → 仍要打开」。所以 Tier A 自签名开发构建若通过浏览器下载分发给别人，同样会被拦截。决议中 Tier A 只用于本机开发与自用，不受影响。
- 「从浏览器下载 DMG 带 quarantine」来自浏览器写入的 quarantine 属性；用 curl 或脚本拉取的产物不带 quarantine（4.7），所以 Tier B 验收必须用浏览器下载（决议已这样写）。
- 带 quarantine、直接在 DMG 或下载目录中运行的应用可能被随机只读路径转移，即 App Translocation（4.3 “randomized, read-only locations”）。这会影响 updater 的原地替换（见 5.5），**待验证**。

## 5. Tauri updater（tauri-plugin-updater 2.14.1）

| # | 事实 | 等级 | 来源 |
| --- | --- | --- | --- |
| 5.1 | 签名不可关闭：文档写明 “Tauri's updater needs a signature to verify that the update is from a trusted source. This cannot be disabled.”。源码中 `Update::install` 先执行 `verify`（minisign：`PublicKey::verify(data, &signature, true)`）再安装；`download` 也会验证；`pubkey` 必须是公钥内容，不能是路径 | 官方说明＋源码事实 | [T-doc-upd] L84–89、L204；[U-rs] L896–941、L1893–1917 |
| 5.2 | `requireSignedVersion`（默认 false）：开启后要求 minisign trusted comment 中带签名版本，并与端点公布的 `version` 一致，用来防止「新版本号配旧产物」的降级攻击。`allowDowngrades` 默认 false。`dangerousInsecureTransportProtocol`、`dangerousAcceptInvalidCerts`、`dangerousAcceptInvalidHostnames` 只放宽传输层，不跳过签名 | 源码事实 | [U-cfg] L104–150 |
| 5.3 | `createUpdaterArtifacts: true` 时，macOS 产出 `myapp.app.tar.gz` 与 `myapp.app.tar.gz.sig`；`"v1Compatible"` 是迁移用值（v3 将移除）。构建时私钥通过环境变量 `TAURI_SIGNING_PRIVATE_KEY`（可选 `…_PASSWORD`）提供，`.env` 无效 | 官方说明 | [T-doc-upd] L106–127、L130–190、L203 |
| 5.4 | 静态 JSON：必填 `version`（SemVer，可带 `v`）、`platforms.<target>.url`、`platforms.<target>.signature`（`.sig` 文件的**内容**，不是路径），可选 `notes`、`pub_date`（RFC 3339）。target 键为 `OS-ARCH`，例如 `darwin-aarch64`。源码按 `{os}-{arch}-{bundle_type}`、`{os}-{arch}` 的顺序查找 | 官方说明＋源码事实 | [T-doc-upd] L258–300；[U-rs] L746–772 |
| 5.5 | macOS 安装流程：在内存中解压 `.tar.gz`（去掉顶层目录）到与 app 同卷的临时目录，并把其权限设为 0755；用 `renamex_np(RENAME_SWAP)` 原子交换新旧 bundle，文件系统不支持时退回两次 rename 并在失败时回滚；遇到 `PermissionDenied` 时，通过 AppleScript `do shell script … with administrator privileges` 执行同样的交换；最后 `touch` app 路径。临时目录必须与 app 在同一挂载点，否则返回 `TempDirNotOnSameMountPoint` | 源码事实 | [U-rs] L1477–1692 |
| 5.6 | 安装后不会自动重启：文档注释写明 “macOS / Linux: You need to relaunch the app”。官方示例用 `@tauri-apps/plugin-process` 的 `relaunch()` 或 Rust `app.restart()`，并说明 “restarting your app immediately after installing an update is not required” | 源码事实＋官方说明 | [U-rs] L917–932；[T-doc-upd] L351–378、L422、L569–570；[P-proc] L13–15 |
| 5.7 | quarantine：updater 用 `reqwest` 下载到内存，再用 `tar` crate 解压。插件源码中没有任何 `quarantine`／`xattr` 相关代码；bundler 的 `Info.plist` 也不设 `LSFileQuarantineEnabled`（4.5）。bundler 打包 `.app.tar.gz` 时，`tar::Builder::append_dir_all` 不跟随符号链接 | 源码事实 | [U-rs] 全文检索；[T-upd-b] L48–80、L244–251 |
| 5.8 | `.app.tar.gz` 由 bundler 在 `.app` 完成签名、公证与 staple 之后打包（`updater_bundle::bundle_project` 以已构建的 MacOsBundle 为输入）；`.sig` 由 CLI 的 `sign_updaters` 生成 | 源码事实 | [T-upd-b] L29–80；[T-cli-b] L230–290 |
| 5.9 | Apple：更新已签名代码时不要原地改写文件，应先写入新文件再 rename 替换，否则可能出现 `Code Signature Invalid` 崩溃 | 官方说明 | [A-update] L15–49 |

**推论**：
- 更新后的 bundle **不带 `com.apple.quarantine`**：没有任何代码写入它，宿主也不是默认 quarantine 的 app。所以经 updater 安装的新版本不会出现首次打开的 quarantine 确认。但 Apple 说明所有软件首次打开时都会做恶意内容检查（4.3），这支撑了决议中「发行构建无论是否经 updater 安装均须公证」。
- 交换整个 bundle 目录（5.5）符合 Apple 关于替换签名代码的建议（5.9）。
- **待验证**：(a) 在 macOS 27 上实际观察更新后 bundle 的 xattr 与首启行为；(b) 应用若在 App Translocation 状态下运行（未拖进 `/Applications`），`extract_path` 指向只读的随机路径，安装会如何失败；(c) `touch` 是否足以让 LaunchServices 刷新新 bundle 的 `Info.plist`。

## 6. Codex CLI 再分发（rust-v0.166.0）

| # | 事实 | 等级 | 来源 |
| --- | --- | --- | --- |
| 6.1 | 仓库 `LICENSE` 为 Apache License 2.0 全文（201 行）。`NOTICE` 写 “OpenAI Codex / Copyright 2025 OpenAI”，并声明包含源自 Ratatui 的 MIT 代码 | 官方说明（许可文本） | [C-lic]；[C-notice] |
| 6.2 | Release `rust-v0.166.0` 的 macOS arm64 相关产物：`codex-aarch64-apple-darwin.{tar.gz,zst,dmg}`（以及 `-bazel` 变体）、`codex-package-aarch64-apple-darwin.{tar.gz,tar.zst}`、`codex-provisioned-package-aarch64-apple-darwin.tar.gz`、`codex-app-server-…`、`codex-exec-server-…`、`codex-code-mode-host-…`、`codex-responses-api-proxy-…`、`codex-symbols-…`、`codex-npm-darwin-arm64-0.166.0.tgz`。**macOS 产物没有 `.sigstore`**，只有 Linux 产物带 | 实物观察 | [C-rel] |
| 6.3 | 校验和：`codex-package_SHA256SUMS` 覆盖 `codex-package-*`、`codex-app-server-package-*`、`codex-provisioned-package-*`，**不覆盖**裸 `codex-aarch64-apple-darwin.tar.gz`。后者只能用 Release 页面的 asset digest 校验，值为 `c4882446…40d5`，本次下载复算一致 | 实物观察 | [C-sums]；[C-rel] |
| 6.4 | `codex-package-aarch64-apple-darwin.tar.gz` 的布局：`codex-package.json`（`layoutVersion: 1`、`entrypoint: bin/codex`、`execServer: bin/codex-exec-server`、`resourcesDir: codex-resources`、`pathDir: codex-path`），以及 `bin/codex`、`bin/codex-exec-server`、`bin/codex-code-mode-host`、`codex-path/rg`、`codex-resources/voice/…`（GStreamer、GLib 等 dylib 与插件，许可目录含 `LGPL-2.1.txt`）。裸 tarball 只含一个 `codex-aarch64-apple-darwin` | 实物观察 | 解包列表 |
| 6.5 | npm：`@openai/codex@0.166.0` 的 `license` 为 `Apache-2.0`，`bin.codex = bin/codex.js`，`optionalDependencies` 用别名指向 `@openai/codex@0.166.0-darwin-arm64` 等平台包；平台包 `os: [darwin]`、`cpu: [arm64]`，内容为 `package/vendor/aarch64-apple-darwin/` 下与 6.4 相同的布局 | 实物观察 | [C-npm] |
| 6.6 | 官方二进制的签名：`codex`（两个 tarball 中相同）为 `Developer ID Application: OpenAI OpCo, LLC (2DC432GLL2)`，`flags=0x10000(runtime)`，有 Timestamp，entitlements 为 `allow-jit` 与 `allow-unsigned-executable-memory`；`codex-exec-server` 的 entitlements 为空；`codex-path/rg` 的签名标识符为 `com.openai.codex.rg`。以上四个 Mach-O 用 `spctl -t install` 评估均为 `accepted, source=Notarized Developer ID` | 实物观察 | `codesign -dvv`、`spctl` |

**推论**：
- Apache-2.0 允许再分发，条件是附带许可副本并保留 NOTICE（第 4 条 a、d）。用 durio 的身份重签属于对文件的修改，按第 4 条 b 应标明改动。若再分发 `codex-package`，还要一并处理 ripgrep 与 voice 组件（含 LGPL-2.1 动态库）的许可；只取裸 `codex` 二进制能避开这部分，但**裸二进制是否依赖 `codex-path/rg`、`codex-exec-server` 等同包组件才能完整工作，待验证**，需要读 `codex-rs` 的路径解析代码。
- 走 Tauri `externalBin` 时，Codex 会被 bundler 用 `--force` 和 durio 的全局 entitlements 重签（2.1–2.4），OpenAI 的签名与公证票据都不再保留。官方签名带 JIT 例外（6.6），所以 durio 重签时很可能也要给 Codex `allow-jit`（和 `allow-unsigned-executable-memory`），**这与决议中「仅 Node 带 JIT 例外」的表述不一致**。
- 若改用 2 节的方式 C（`bundle.macOS.files`），可以保留 OpenAI 原签名。**待验证**：notary 服务与 Gatekeeper 是否接受 `.app` 中嵌套另一个 Team ID 签名并公证过的可执行文件（Apple 文档只要求嵌套代码 “Developer ID” 签名，没有说必须同一 Team；library validation 只约束同一进程加载的库，对独立进程不适用）；以及宿主对 Codex 子进程做 peer／签名核验时以哪个 Team ID 为准。

## 7. 系统凭证库

| # | 事实 | 等级 | 来源 |
| --- | --- | --- | --- |
| 7.1 | macOS 有两种 keychain 实现：file-based 与 data protection。SecItem API **默认**访问 file-based keychain，设置 `kSecUseDataProtectionKeychain` 或 `kSecAttrSynchronizable` 为 true 时才访问 data protection keychain | 官方说明 | [A-tn3137] L12–18 |
| 7.2 | “The file-based keychain is on the road to deprecation. It’s not officially deprecated…”；Apple 建议新代码 “Default to targeting the data protection keychain” | 官方说明 | [A-tn3137] L19–26 |
| 7.3 | 访问控制：file-based keychain 用 ACL（`SecAccess`）；data protection keychain 用 keychain access groups，加可选的 `SecAccessControl`。access groups 来自代码签名 entitlements，“These entitlements must be authorized by a provisioning profile”，并需要 app-like bundle 来嵌入 profile；SecItem 访问 file-based keychain 时经过一层 shim，“has limitations … some limitations are just bugs” | 官方说明 | [A-tn3137] L35–53 |
| 7.4 | macOS 26.4 起，keychain 文件可能引用 `/var/db/SystemKeys` 中的 protected entropy 文件（影响备份，不影响 API 用法） | 官方说明 | [A-tn3137] L42–43、L67–85 |
| 7.5 | ACL：每个 entry 有 operations 与 trusted apps；调用方在 trusted apps 中则直接放行，否则提示用户 Deny／Allow／Always Allow，选 Always Allow 会把该 app 加入 trusted apps。“ACLs are not available in iOS or in macOS apps that use the iCloud keychain” | 官方说明 | [A-acl] |
| 7.6 | ACL 与 DR 的关系（归档 TN2206）：“The creating application is automatically trusted with its item … Free access to the keychain item by the creating application and tracked with its DR”；“Stability is determined through the designated requirement (DR) mechanism, and does not depend on the nature of the certificate authority used. The keychain system … Self-signed identities and homemade certificate authorities (CA) work by default for this case.” | 官方说明（归档，2016） | [A-tn2206] L82–96 |
| 7.7 | TN3127：keychain 在换分发渠道时可能出现意外授权提示；ad-hoc 签名的 DR “tied to that specific version of the code”；`codesign` 按签名身份生成默认 DR，同一身份签出的新版本仍满足旧 DR | 官方说明 | [A-tn3127] L6–9、L59–65、L124–129 |
| 7.8 | `keychain-access-groups` 是受限 entitlement，必须由 provisioning profile 授权；macOS 的 profile 放在 `MyApp.app/Contents/embedded.provisionprofile`；只用非受限 entitlement（hardened runtime 例外、App Sandbox）的 Mac app 不需要 profile；独立可执行文件无法嵌入 profile，必须包装成 app-like 结构 | 官方说明 | [A-tn3125] L167–185；[A-dist] L141–150 |
| 7.9 | data protection keychain 的默认 access group 是 app ID：在 macOS 上是 `com.apple.application-identifier`，即 Team ID 加 bundle ID | 官方说明 | [A-share] L8–26、L62 |
| 7.10 | Apple Developer Account「Supported capabilities (macOS)」表中，**Keychain sharing** 在 ADP、Developer ID、Apple Developer 三列都有勾选 | 官方说明 | [A-caps] |

**推论**：
- 决议选择登录钥匙串的 generic password 加稳定签名身份，这个方向**得到支撑**：ACL 由创建者的 DR 跟踪（7.6），Developer ID 默认 DR 跨版本稳定（7.7），自签名身份对 keychain 也有效（7.6，但这是 2016 年的归档文档）。代价是 Apple 把 file-based keychain 描述为「走向弃用」，且 SecItem shim 有已知缺陷（7.2、7.3），这一风险应记入决议。
- 决议中「data protection keychain 需 keychain-access-groups 类 entitlement 与 provisioning」的表述**基本得到支撑，需细化**。即使不显式声明 `keychain-access-groups`，默认 access group 也来自 `com.apple.application-identifier`（7.9），它同样需要 profile 授权（7.8）。Developer ID profile 支持 Keychain sharing（7.10），所以对 Developer ID app 来说这条路可行而非不可行，代价是 Tier B 要嵌入 Developer ID provisioning profile。Tier A 自签名证书没有 Team ID，**无法获得 profile**（推论），这是继续使用 file-based keychain 的一个实际理由。
- **待验证**：(a) 自签名证书「Durio Dev」的默认 DR 形态（预期为 `identifier "app.durio.desktop.dev" and certificate leaf = H"…"`），以及重建后 keychain 是否不再提示；(b) 用 `security` 或 SecItem 创建条目时，默认 ACL 是否只信任创建者本身，还是也信任宿主拉起的子进程（Gateway 读取凭证时的调用方是谁）。

## 8. TCC 与代码签名

| # | 事实 | 等级 | 来源 |
| --- | --- | --- | --- |
| 8.1 | “macOS solves this problem by recording your app’s DR in its database of apps authorized to access the microphone. Each time your app tries to access the microphone, macOS checks that this version of the app satisfies the original DR.” | 官方说明 | [A-tn3127] L63–64 |
| 8.2 | “Unsigned code has no DR. Ad hoc signed code … has a DR but it’s tied to that specific version of the code … If you tweak the code and run it again, macOS repeats that prompt.” | 官方说明 | [A-tn3127] L65 |
| 8.3 | “A code signature includes a designated requirement (DR) that macOS uses to identify the code. For example, macOS uses the DR to track access to privacy-protected resources like the microphone.” Mac App Store 版与 Developer ID 版的默认 DR 互不兼容，要共享授权需使用 mutually compatible DR | 官方说明 | [A-dist] L135–137；[A-tn3127] L96–122 |
| 8.4 | `tccutil reset SERVICE [bundle_id]`：隐私数据库可以按 bundle identifier 重置 | 官方说明（man） | [M-tccutil] |
| 8.5 | macOS 10.15 起，访问 Documents、Downloads、Desktop、iCloud Drive、网络卷需要用户同意 | 官方说明 | [A-psg-files] L225 |

**推论**：
- TCC 记录同时与 bundle identifier（8.4，作为管理键）和 DR（8.1，作为身份校验）相关。ad-hoc 签名在每次重建后授权失效（8.2），这**支撑**决议中「Tier A 用稳定自签名证书而非 ad-hoc」的理由。`.dev` 与发行版的 identifier 和 DR 都不同，因此各自持有一套 TCC 记录（8.3、8.4），与决议一致。
- **待验证**（没有找到第一方原文）：(a) TCC 数据库的确切键结构（client 字段加 `csreq` blob）只有二手资料；(b) 宿主拉起的 Node、监督器与 Codex 子进程访问受保护目录时，TCC 归属于哪个「responsible process」，是宿主 app 还是子进程自己的签名身份。这关系到票 22 的 TCC／拖放路径和子进程的 identifier（`-i`）选择，必须在 Tier A 实测。

---

## 对 durio 已决方案的推论

以下只核对票 21 的决议，不改写决议，也不替代原型票 29 与质量票 23 的验收。

### 得到支撑

| 决议 | 依据 |
| --- | --- |
| 发行构建使用 Developer ID、hardened runtime、公证与 staple | 3.1、3.5、3.7；Tauri bundler 原生支持签名、公证与 staple（2.2、3.9） |
| Tier A 用稳定自签名证书，不用 ad-hoc | 8.2、7.6、7.7；macOS 15 起不能右键绕过（4.1），只影响对外分发，不影响本机自用 |
| `.dev` identifier 与发行版并存，数据、Keychain、TCC 各自独立 | 8.3、8.4、7.6 |
| identifier 初版之后不再更改 | TCC 与 keychain 都绑定 identifier／DR（8.1、8.4、7.6） |
| Node 与 Codex 由 durio 重签 | Node tarball 二进制未公证（1.5），本来就必须放进 durio 的已公证 bundle；重签的技术路径明确（1.2、2.13） |
| Node 需要 JIT 例外，宿主与监督器不需要 | 1.8；Tauri 全局 entitlements 不含 JIT 时，宿主与监督器自然不带（2.3） |
| updater 使用 minisign、静态 `latest.json`、`.app.tar.gz` 与离线私钥 | 5.1、5.3、5.4；签名不可关闭 |
| 发行构建无论是否经 updater 安装都须公证 | updater 产物是已公证 `.app` 的打包（5.8）；Gatekeeper 首次打开检查与安装途径无关（4.3） |
| 安装只在用户确认重启时执行 | 插件不会自动重启（5.6），可以由宿主走协调停止后再 `restart()` |
| 登录钥匙串 generic password 加稳定签名身份 | 7.5–7.7；Tier A 无法获得 provisioning profile（7.8 推论） |
| 证据命令 `codesign --verify --deep --strict`、`spctl --assess --type execute`、`xcrun stapler validate`、`notarytool log` | 3.3、3.6、3.7 均为 Apple 推荐的检查命令 |

### 需要修正或细化（交由票 21 或其下游决定）

1. **「每个二进制有自己的 entitlements：Node 带 JIT 例外」需要补上 Codex。** OpenAI 官方签名的 `codex` 带 `allow-jit` 与 `allow-unsigned-executable-memory`（6.6）。若 durio 重签 Codex，需要给它相应的例外，或者保留 OpenAI 原签名（6 节推论）。
2. **「Tauri bundler 默认对全部二进制套同一份配置，定制方式由研究票 31 核对」：核对结果是没有配置项，`beforeBundleCommand` 预签对 externalBin 无效。** 可行路径只有 2 节表中的 C（`macOS.files` 放入预签名二进制）、D（构建后重签加手工公证）、E（`--no-sign` 加全手工签名）。其中 D 和 E 需要自行重做 DMG、`.app.tar.gz` 与 `.sig`。这会影响决议中「Node 运行时与 Codex CLI 以 `externalBin` 交付」的表述：若选 C，二者就不再走 `externalBin`。由实现前的决策选择。
3. **Gateway 的原生模块（`.node`）与随包 JS 的位置。** bundler 不签 `Resources`（2.1）。原生模块必须自行预签名，并用与 Node 相同的 Team ID，避免使用 `disable-library-validation`（1.11）；Apple 建议 dylib 放在 `Contents/Frameworks`（2.14）。决议中「原生模块预编译 arm64」需要补上签名与放置位置。
4. **file-based keychain 的弃用风险**应记入决议（7.2、7.3）。决议中关于 data protection keychain 的事实可以细化为：Developer ID 可行，但需要嵌入 Developer ID provisioning profile（7.8–7.10）。

### 仍待验证（进入原型票 29、质量票 23 或交接清单）

- Node 26 在 hardened runtime 下只带 `allow-jit` 时是否完全可用（1 节）。
- Tier A 自签名（无 Team ID）条件下 library validation 对 `.node` 的影响（1 节）。
- Developer ID 签名不带 `--timestamp` 时 Tauri 产物是否仍有安全时间戳（2 节）。
- 方式 C 下外层签名、`--deep --strict` 校验与公证是否通过；嵌套其他 Team 签名的 Codex 能否通过公证（2、6 节）。
- DMG 是否需要单独公证并 staple（3 节）。
- updater 更新后的 xattr、App Translocation 场景、LaunchServices 刷新（5 节）。
- 子进程的 TCC 归属（responsible process）；自签名证书的默认 DR 与 keychain ACL 行为（7、8 节）。
- 裸 `codex` 二进制对同包 `rg`、`codex-exec-server` 的依赖（6 节）。

## 参考项目对照（只作对照）

- **Codex CLI**（rust-v0.166.0）：官方 macOS 产物逐个以 Developer ID 签名，开启 hardened runtime 并公证。主程序带 `allow-jit` 与 `allow-unsigned-executable-memory`；附属的 `codex-exec-server` 不带任何例外；随包 `rg` 用 `com.openai.codex.rg` 作签名标识符（6.6）。这是「逐二进制最小 entitlements」和「对非 bundle 代码用 `-i` 设标识符」（2.13）的现成先例。
- **Node.js**：发行 pkg 公证，但裸二进制 tarball 只签名不公证；entitlements 取宽松的六项全集（1.1–1.6）。
- **Claude Code、OpenCode 桌面版**：本次没有核查其分发产物（时间优先给第一方事实），列入未知清单。

## 无法核实／未知清单

1. Node 26 在只带 `allow-jit` 时的完整可用性：Node 仓库中没有找到说明各 entitlement 必要性的文档。`osx-entitlements.plist` 的提交历史因 GitHub API 限流未能查阅。
2. 自签名证书（无 Team ID）下的 library validation 行为、默认 DR 形态、keychain ACL 与 TCC 的实际表现：都需要 Tier A 实测。
3. Developer ID 签名省略 `--timestamp` 时 `codesign` 的默认行为：`codesign(1)` 只写 “system-specific default”。
4. notary 服务是否接受 `.app` 内嵌套其他 Team ID 签名的可执行文件：Apple 文档没有直接说明。
5. Tauri DMG 不公证时，浏览器下载后的 Gatekeeper 表现。
6. updater 在 App Translocation 下的行为，以及更新后首启的系统表现。
7. TCC 数据库键结构与子进程的 responsible process 归属：没有第一方文档，只有二手资料，本报告未采用。
8. 裸 `codex` 二进制对同包组件的运行时依赖；`codex-package` 中 LGPL 组件的再分发义务细节。
9. Claude Code 与 OpenCode 桌面版的签名分发做法：未核查。
10. Apple 页面 `SecTrustedApplicationCreateFromPath`、`SecAccessCreate` 的 DocC JSON 返回 404，所以 ACL 与 DR 的关系只能引用归档 TN2206（2016）和 TN3127。
11. `com.apple.security.get-task-allow` 的独立 entitlement 页面 DocC JSON 返回 404，改以 notarization 两篇文档为准。
12. `spctl` 的公证判定依赖 Apple 在线服务，结果随时间可能变化（例如证书吊销）。

## 来源索引

Node（tag `v26.13.0`，commit `18b32a3b1552e199a01f1a8d9fd64aa756d3b75b`；`N=https://github.com/nodejs/node/blob/v26.13.0/`）：

| 键 | 位置 |
| --- | --- |
| [N-ent] | `N` + `tools/osx-entitlements.plist` |
| [N-cs] | `N` + `tools/osx-codesign.sh` |
| [N-nt] | `N` + `tools/osx-notarize.sh` |
| [N-mk] | `N` + `Makefile` |
| [N-dist] | https://nodejs.org/dist/v26.13.0/ （`SHASUMS256.txt`、`node-v26.13.0-darwin-arm64.tar.gz`、`node-v26.13.0.pkg`）；https://nodejs.org/dist/index.json |

Tauri（commit `993038c49185307dfc895ab7657d77ca0d5ed7c7`；`T=https://github.com/tauri-apps/tauri/blob/993038c49185307dfc895ab7657d77ca0d5ed7c7/crates/`）：

| 键 | 位置 |
| --- | --- |
| [T-app] | `T` + `tauri-bundler/src/bundle/macos/app.rs` |
| [T-sign] | `T` + `tauri-bundler/src/bundle/macos/sign.rs` |
| [T-dmg] | `T` + `tauri-bundler/src/bundle/macos/dmg/mod.rs` |
| [T-set] | `T` + `tauri-bundler/src/bundle/settings.rs` |
| [T-bundle] | `T` + `tauri-bundler/src/bundle.rs` |
| [T-upd-b] | `T` + `tauri-bundler/src/bundle/updater_bundle.rs` |
| [T-kc] | `T` + `tauri-macos-sign/src/keychain.rs` |
| [T-ms-lib] | `T` + `tauri-macos-sign/src/lib.rs` |
| [T-cfg] | `T` + `tauri-utils/src/config.rs` |
| [T-rust] | `T` + `tauri-cli/src/interface/rust.rs` |
| [T-cli-b] | `T` + `tauri-cli/src/bundle.rs` |
| [T-signer] | `T` + `tauri-cli/src/signer/mod.rs` |
| [T-doc-upd] | https://github.com/tauri-apps/tauri-docs/blob/ec113a503f1c195e3ccfda705f3f5cfe608093bd/src/content/docs/plugin/updater.mdx （对应 https://v2.tauri.app/plugin/updater/） |
| [T-doc-sign] | https://github.com/tauri-apps/tauri-docs/blob/ec113a503f1c195e3ccfda705f3f5cfe608093bd/src/content/docs/distribute/Sign/macos.mdx （对应 https://v2.tauri.app/distribute/sign/macos/） |
| [T-doc-bundle] | https://github.com/tauri-apps/tauri-docs/blob/ec113a503f1c195e3ccfda705f3f5cfe608093bd/src/content/docs/distribute/macos-application-bundle.mdx |

tauri-plugin-updater（tag `updater-v2.14.1`，commit `128190689dbe59b59d344e01bf07b00862aa3791`；`U=https://github.com/tauri-apps/plugins-workspace/blob/128190689dbe59b59d344e01bf07b00862aa3791/plugins/`）：

| 键 | 位置 |
| --- | --- |
| [U-rs] | `U` + `updater/src/updater.rs` |
| [U-cfg] | `U` + `updater/src/config.rs` |
| [P-proc] | `U` + `process/src/commands.rs` |

OpenAI Codex（tag `rust-v0.166.0`，commit `6ff1e1ca3b30fc8b914720681fcf5fe62e95f856`）：

| 键 | 位置 |
| --- | --- |
| [C-lic] | https://github.com/openai/codex/blob/rust-v0.166.0/LICENSE |
| [C-notice] | https://github.com/openai/codex/blob/rust-v0.166.0/NOTICE |
| [C-rel] | https://github.com/openai/codex/releases/tag/rust-v0.166.0 （产物列表与 digest 来自 `releases/expanded_assets/rust-v0.166.0`） |
| [C-sums] | https://github.com/openai/codex/releases/download/rust-v0.166.0/codex-package_SHA256SUMS |
| [C-npm] | https://registry.npmjs.org/@openai%2fcodex/0.166.0 ；https://registry.npmjs.org/@openai/codex/-/codex-0.166.0-darwin-arm64.tgz |

Apple（DocC 页面均为 `https://developer.apple.com/documentation/<path>`，抓取的是 `https://developer.apple.com/tutorials/data/documentation/<path>.json`）：

| 键 | 位置 |
| --- | --- |
| [A-jit] | `bundleresources/entitlements/com.apple.security.cs.allow-jit` |
| [A-uem] | `bundleresources/entitlements/com.apple.security.cs.allow-unsigned-executable-memory` |
| [A-dep] | `bundleresources/entitlements/com.apple.security.cs.disable-executable-page-protection` |
| [A-dlv] | `bundleresources/entitlements/com.apple.security.cs.disable-library-validation` |
| [A-dyld] | `bundleresources/entitlements/com.apple.security.cs.allow-dyld-environment-variables` |
| [A-hr] | `security/hardened-runtime` |
| [A-notar] | `security/notarizing-macos-software-before-distribution` |
| [A-rcni] | `security/resolving-common-notarization-issues` |
| [A-cnw] | `security/customizing-the-notarization-workflow` |
| [A-dist] | `xcode/creating-distribution-signed-code-for-the-mac` |
| [A-place] | `bundleresources/placing-content-in-a-bundle` |
| [A-nonstd] | `xcode/embedding-nonstandard-code-structures-in-a-bundle` |
| [A-update] | `security/updating-mac-software` |
| [A-tn3127] | `technotes/tn3127-inside-code-signing-requirements` |
| [A-tn3125] | `technotes/tn3125-inside-code-signing-provisioning-profiles` |
| [A-tn3137] | `technotes/tn3137-on-mac-keychains` |
| [A-acl] | `security/access-control-lists` |
| [A-share] | `security/sharing-access-to-keychain-items-among-a-collection-of-apps` |
| [A-dpk] | `security/ksecusedataprotectionkeychain` |
| [A-kag] | `bundleresources/entitlements/keychain-access-groups` |
| [A-lsfq] | `bundleresources/information-property-list/lsfilequarantineenabled` |
| [A-qpk] | `foundation/urlresourcekey/quarantinepropertieskey` |
| [A-tn2206] | https://developer.apple.com/library/archive/technotes/tn2206/_index.html （归档，最后修订 2016-08-09） |
| [A-caps] | https://developer.apple.com/help/account/reference/supported-capabilities-macos |
| [A-news] | https://developer.apple.com/news/?id=saqachfa （2024-08-06） |
| [A-102445] | https://support.apple.com/en-us/102445 |
| [A-psg-gk] | https://support.apple.com/guide/security/gatekeeper-and-runtime-protection-sec5599b66df/web |
| [A-psg-files] | https://support.apple.com/guide/security/controlling-app-access-to-files-secddd1d86a6/web |
| [M-codesign] | 本机 macOS 27.2 `codesign(1)` |
| [M-spctl] | 本机 macOS 27.2 `spctl(8)` |
| [M-tccutil] | 本机 macOS 27.2 `tccutil(1)` |
