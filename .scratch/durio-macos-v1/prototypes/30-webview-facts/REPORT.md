# 票 30 事实报告：Tauri WebView 平台事实验证

记录日期：2026-11-01（Asia/Shanghai）。本报告只记录在本机实测到的事实与未决项，不是产品实现，也不是验收证据。逐条格式：做法 → 观察 → 结论 → 未决。原始数据在 `out/runs/*.jsonl`（每行一条观察），汇总命令 `node scripts/summarize.mjs out/runs/<run>.jsonl`。

## 0. 固定条件与方法

**机器与工具链**：macOS 27.2（26B123）arm64；Xcode 27.1；Node 26.8.2；pnpm 12.16.1；Rust 1.99.1（本次以 rustup minimal 用户级安装）。

**样例版本（以 lockfile 为准）**：tauri 2.12.5、tauri-build 2.7.4、tauri-runtime-wry 2.12.3、wry 0.57.1、tao 0.37.2；`@tauri-apps/cli` 2.12.4、`@tauri-apps/api` 2.12.4；tauri-plugin-fs 2.7.1（crate 与 JS 同版本；`watch` 是**非默认 cargo feature**，不开就报 `Command watch not found`）；tauri-plugin-dialog 2.8.4；tauri-plugin-persisted-scope 2.4.2（只有 Rust crate，没有 npm 包）；notify 8.2.1、notify-debouncer-full 0.6.0；monaco-editor 0.57.0；`@xterm/xterm` 6.0.0、`@xterm/addon-webgl` 0.19.0、`@xterm/addon-canvas` 0.7.0（peer 声明 `^5.0.0`）；vite 7.3.7、react 19.3.1、esbuild 0.28.2。

**WebView**：WebKit 605.1.15，`tauri::webview_version()` = 22625.2.8.11.9；UA 冻结为 `Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/605.1.15 (KHTML, like Gecko)`；页面 origin `tauri://localhost`，`__TAURI_INTERNALS__` 存在。

**构建与启动**：`tauri build --debug` 产出 `.app`（41.7 MiB）。`codesign -dvv`：Signature=adhoc，flags `adhoc,linker-signed`，Sealed Resources=none，Info.plist=not bound——bundler 没有对 bundle 签名，只有链接器给主可执行文件打的 ad-hoc 签名。Info.plist 含 Desktop／Documents／Downloads／可移动卷／网络卷五个 usage description 与 `LSMinimumSystemVersion 27.0`。每轮都经 `open -n` 由 LaunchServices 启动（直接执行二进制会继承终端的 TCC 授权）。未用 `tauri dev` 记录任何事实。

**CSP（按部署票：无远程源）**：`default-src 'self'; script-src 'self'; style-src 'self' 'unsafe-inline'; img-src 'self' data: blob:; font-src 'self' data:; worker-src 'self' blob: data:; child-src 'self' blob: data:; connect-src 'self' ipc: http://ipc.localhost; object-src 'none'`。严格变体只把 `worker-src`／`child-src` 改为 `'self'`。页面 DOM 里没有 CSP meta 标签，策略由 `tauri://` 响应施加（违规事件照常触发）。

**静态 fs scope**（capability）：只放行 `$DESKTOP`／`$DOCUMENT`／`$DOWNLOAD`／`/Volumes`／`/tmp`／`/private/tmp`／`$APPDATA` 及其子路径；`$HOME` 下其它目录必须靠 dialog 或宿主侧 allow 才可读，这样才能观察 persisted-scope。

**观察方式**：所有观察由页面经 Rust 命令 `report` 追加到 `out/report.jsonl`，启动时按 `out/plan.json` 决定自动探测；TCC 探测只由页面按钮触发，自动运行不会被系统弹窗阻塞。原始 errno 由宿主侧 `std::fs::read_dir` 直接返回，插件侧错误另记一条。

**已知局限**：exFAT／APFS 都是 `hdiutil` 镜像卷，不是物理外接盘；没有 SMB 挂载（回环 SMB 服务两次被本会话的 auto mode 分类器拒绝启动，用户未另行挂载）；TCC「不允许」点击、输入法、复制粘贴与真实「打开」面板需要用户参与（面板跨进程托管，辅助功能自动化够不到）；全部在同一台机器、同一天完成，未在干净机器复现。

## 1. Monaco module worker 在 `tauri://` 下的加载

**做法**：`public/workers/ping.js` 是无 import 的最小 worker（用「`importScripts()` 不抛即 classic」判断实际类型）；`ping-import.js` 带静态 `import`。Monaco 的 `editor.worker.js`／`ts.worker.js` 用 esbuild 各打成 ESM 与 IIFE 包放在 `public/workers/`，以纯 URL 字符串加载（不经 Vite 的 worker 改写）。端到端：按策略设置 `MonacoEnvironment.getWorker`，建 TypeScript 模型（含两处类型错误），等 `monaco.typescript.getTypeScriptWorker()` 返回 client 并取 `getSemanticDiagnostics`，再等模型 markers。每种策略单独启动一次应用（r1m–r7）。

**观察**（宽松 CSP，`worker-src 'self' blob: data:`）：

| 加载方式 | ping 往返 | 实际类型 | Monaco＋TS worker 端到端 |
| --- | --- | --- | --- |
| `new Worker('/workers/x.js')`（classic，同源 URL） | 2–3 ms | classic | 2 条诊断，worker 首次应答 553 ms |
| `new Worker(url, {type:'module'})` | 2 ms | module（`importScripts()` 抛 TypeError） | 2 条诊断，544 ms |
| module＋静态 `import './ping-lib.js'` | 3 ms | module，子模块已加载 | — |
| module，绝对 URL `tauri://localhost/...` | 1–2 ms | module | — |
| blob URL，classic | 4 ms | classic | 2 条诊断，337 ms |
| blob URL，module | 2 ms | module | 2 条诊断，344 ms |
| blob 内 `importScripts('tauri://localhost/...')`（Monaco 常见代理写法） | 3 ms | classic | 2 条诊断，544 ms |
| data URL，classic | 2 ms | classic | 2 条诊断，414 ms |
| data URL，module | 2 ms | module | 2 条诊断，416 ms |

Monaco 两个 worker 包（ESM 611 KB／IIFE 642 KB；TS ESM 12.9 MB／IIFE 13.4 MB）直接按 URL 加载 1.5 秒内无 `error` 事件。

严格 CSP（`worker-src 'self'`，r13／r14）：URL 型 classic／module（含静态 import）与 Monaco module 端到端照常；blob／data 五种全部失败——页面收到 `securitypolicyviolation`（blockedURI `blob` 或 `data`，effectiveDirective `worker-src`），worker 只触发**空消息**的 `error` 事件；Monaco 走 blob 策略时**不抛错**，`getTypeScriptWorker()` 的 client 20 秒超时（静默挂起）。

**结论**：
- `type: 'module'` 的 worker 在 Tauri 2.12 的 `tauri://localhost` 自定义协议下可用，静态 import 的模块图也能解析；Monaco 0.57 的 TypeScript worker 以 module 方式按 URL 加载即可工作。不需要为 UI 开 loopback HTTP，也不需要 blob／data 替代方案。
- 若保持 `worker-src 'self'`，blob／data worker 一律被拦，且 Monaco 的失败形态是挂起而非异常；若产品日后要用 blob／data 方式（如第三方库内部的代理 worker），CSP 必须显式加 `blob:`／`data:`。
- Monaco 0.57 的 API 位置：`monaco.languages.typescript` 已标 deprecated，用顶层 `monaco.typescript`；TS 模式是懒加载，首个 TS 模型出现后 `onLanguage` 才注册，过早调用 `getTypeScriptWorker()` 得到 `TypeScript not registered!`（本样例以重试处理）。

**未决**：未测 `tauri dev`（Vite dev server，`http://localhost:1420`）下的行为（部署票已规定 dev 结果不作验收）；未测 Windows／Linux；未测 Monaco 的 json／css／html worker（同一加载路径，预计一致）；未测发行版 hardened runtime 下是否有差异。

## 2. xterm.js 在 WKWebView 中的渲染与输入

**做法**：同一页面开三个 `Terminal({rows:6, cols:60})`，分别为默认 DOM 渲染、`WebglAddon`、`CanvasAddon`，各写入 `hello-xxx 中文 ✓` 后读回第一行，并数容器内 `<canvas>`；`WebglAddon.onContextLoss` 监听 1 秒。输入法／粘贴／复制在 textarea 上挂 `compositionstart`／`compositionend`／`paste`，`term.onData`、`onSelectionChange`、`document` 的 `copy` 事件，用户操作时自动记录。

**观察**：
- WebGL：`webgl2` 与 `webgl` 上下文都能创建，`RENDERER` = Apple GPU，devicePixelRatio 2。
- DOM 渲染：第一行读回 `hello-dom 中文 ✓`，容器无 canvas，6 行 `div`，textarea 存在。
- WebGL 渲染：第一行读回正确，容器 3 个 canvas，texture atlas 已建，1 秒内无 context loss。
- Canvas 渲染（addon 0.7.0 面向 xterm 5，装在 xterm 6 上）：第一行读回正确，容器 4 个 canvas，texture atlas 已建，没有抛错。
- 剪贴板 API：`navigator.clipboard` 存在，`readText`／`writeText` 为函数；`document.queryCommandSupported('copy')` 为 true。实际权限表现（无用户手势时是否拒绝）未自动测。

**结论**：三种渲染器在 WKWebView 中都能工作；WebGL 可作为默认渲染器，DOM 作后备。Canvas addon 虽能跑，但其 peer 声明仍是 xterm 5，不应作为依赖选择。中文输入法与 ⌘C／⌘V 在 WKWebView 的 xterm 里正常（composition 结果与粘贴内容都按原样进入 `onData`），显示与否取决于后端回显，与 WebView 无关。

**观察（r17-hitl，用户操作）**：
- 输入法：在 WebGL 与 DOM 终端里用中文输入法输入，textarea 收到 `compositionstart`→`compositionend`（data 为整句中文），随后 `onData` 收到同一串中文（码点正确，如「阿萨德空间」「吃的撒参加可能打开几率」）——IME 合成结果正确进入 xterm 的数据通道（即 PTY 会收到的内容）。
- 复制：选中 DOM 终端文字后 ⌘C，`onSelectionChange` 给出 `hello-dom 中文 ✓`，`document` 收到 `copy` 事件；随后在 WebGL 终端 ⌘V，`paste` 事件与 `onData` 都收到 `hello-dom 中文 ✓`——复制→粘贴链路完整。
- 用户的首次目视判断：输入法「异常」、复制「正常」、粘贴「正常」，备注「中文输入法打字完终端不显示，复制正常，粘贴不到终端上去」。原因是样例终端后面没有 shell、也没做本地回显，键入与粘贴都不会显示（英文字母同样不显示）；数据层面两者都已到达。
- 加本地回显重建后（r19）：中文 composition「阿斯达上次」与粘贴「hello-dom 中文 ✓」都显示在终端里，用户判断输入法「正常」、粘贴「正常」。

## 3. fs scope 持久化（persisted-scope）

**做法**：`~/durio-scope-test-30` 不在静态 scope 内。r8：先 `readDir`（预期拒绝）→ 宿主侧 `app.fs_scope().allow_directory(path, true)`（与 dialog 插件选中目录后走的是同一条 `tauri::fs::Scope` 路径）→ 再 `readDir`；r9：重启后直接 `readDir`；r10／r11：不注册 persisted-scope 插件重复上述两步；r12：重新注册插件后直接 `readDir`。每次启动都记录 `allowed_patterns`／`forbidden_patterns` 与状态文件。

**观察**：
- 启动时静态 capability 里的 `fs:scope` 条目**不出现在** `fs_scope().allowed_patterns()`（为空集）；插件自动把状态文件自身加入 `forbidden_patterns`。
- r8：拒绝文案为 `forbidden path: /Users/nineofour/durio-scope-test-30, maybe it is not allowed on the scope for `allow-read-dir` permission in your capability file`；allow 后 `readDir` 成功（1 项）。随即出现 `~/Library/Application Support/com.durio.webviewfacts.throwaway/.persisted-scope`（209 字节，二进制序列化，内容含 `<dir>/**`、`<dir>` 与被禁止的状态文件路径）。
- r9（插件开、重启）：启动时 `allowed_patterns` 已含 `<dir>/**`，`readDir` 直接成功。
- r10（插件关）：重启后拒绝；运行期 allow 仍可用。r11（插件关、再重启）：拒绝。
- r12（插件重新开）：从旧文件恢复，`readDir` 成功。

**结论**：persisted-scope 2.4.2 能把运行期授予的目录 scope 跨重启保留，不用它时授权只在当前进程有效。状态文件在应用数据目录、与 bundle identifier 绑定（开发／发行两个 identifier 会各存一份，和部署票「独立数据目录」一致）。

**dialog 插件源码核对（tauri-plugin-dialog 2.8.4 `src/commands.rs`）**：选中目录后调用 `window.try_fs_scope().allow_directory(&path, options.recursive)`（即本报告宿主侧调用的同一 `tauri::fs::Scope` 方法，persisted-scope 监听的正是它），并同时对 asset 协议 scope 调用 `allow_directory`；选文件则 `allow_file`。JS `open({ directory: true, recursive })` 的 `recursive` 决定是否放行整个子树，默认不递归。

**真实面板**：本会话用辅助功能自动化点开了样例的「选择目录」按钮，系统「打开」面板确实弹出（标题为样例传入的中文标题），但该面板由系统跨进程服务托管，辅助功能树里只有菜单栏、合成键鼠事件也到不了面板，三种办法都无法代为选目录，这一步留给用户（见第 7 节 A）。

**真实面板（r17 用户操作 → r18 重启核对）**：用户在系统「打开」面板选中 `~/durio-scope-dialog-30`，`readDir` 立即成功，`allowed_patterns` 出现该目录，`.persisted-scope` 由 209 字节增至 303 字节；以同一构建重启后（r18），启动时 `allowed_patterns` 含 `/Users/nineofour/durio-scope-dialog-30/*`，无需再授权即可 `readDir`（localStorage 记住的路径与 plan 指定路径两条探测都成功）。注意 JS `open({directory:true})` 未传 `recursive` 时模式是 `dir/*`（非递归），而宿主侧 `allow_directory(path, true)` 存成 `dir/**`。

**未决**：状态文件损坏／不可写时的行为；recursive=false 的 `dir/*` 模式对子目录读取的实际拒绝文案（本次只读了顶层）。

## 4. TCC 受保护目录被拒后的表现（待用户操作）

**做法**：页面按钮「读取 ~/Desktop／~/Documents／~/Downloads」各做两次读取：宿主侧 `std::fs::read_dir`（记录 `raw_os_error`）与插件 `readDir`（记录错误串）。流程：点按钮 → 系统弹窗 → 用户点「不允许」→ 看记录 → 再点同一按钮看是否再弹 → 终端执行 `tccutil reset SystemPolicyDesktopFolder com.durio.webviewfacts.throwaway` → 再点按钮看是否重新弹窗。可选：「任意路径」输入 `/Volumes/<外接盘>` 或网络卷路径看可移动卷／网络卷权限。

**已知前置事实**：本次 bundle 只有链接器 ad-hoc 签名、无稳定 designated requirement，部署票已指出这种情况下 Keychain／TCC 授权在每次重建后会重弹；本报告的 TCC 记录因此只对**当前这个构建**有效，重建即重置，这本身也是待验证的点之一。本机终端进程无法读取 TCC 数据库（无 Full Disk Access），拒绝记录只能从应用行为与系统设置里核对。

**观察（r17-hitl，用户操作，2026-11-01 02:06 本地时间）**：
- Desktop：首次宿主侧 `read_dir` 阻塞 6058 ms（系统弹窗期间），用户点「不允许」后返回 `kind=PermissionDenied`、`raw_os_error=1`、`Operation not permitted (os error 1)`；紧随其后的插件 `readDir` 3 ms 即失败，错误串 `failed to read directory at path: /Users/nineofour/Desktop with error: Operation not permitted (os error 1)`。5 秒内再点两次：宿主侧 1 ms、插件 3–5 ms 直接失败，**不再弹窗**。
- Documents：首次阻塞 1482 ms（弹窗→不允许）后 EPERM，再点 15 ms 直接失败；Downloads：首次 1262 ms，再点 2 ms。错误码与文案与 Desktop 完全一致。
- 空路径：宿主侧 `NotFound`／`os error 2`；插件侧 `forbidden path: ` （scope 先于文件系统检查）。
- 弹窗文案含 Info.plist 的 usage description（用户看到的是样例写的英文说明）。
- `tccutil reset SystemPolicyDesktopFolder com.durio.webviewfacts.throwaway` 返回 `Successfully reset … approval status`；随后以同一构建重启（r18）再点的结果见下一条。

**观察（r18，同一构建重启、仅重置 Desktop 之后，用户操作）**：
- Desktop：宿主侧调用再次阻塞 1300 ms——**系统重新弹窗**，用户再次点「不允许」后 EPERM（os error 1）；插件侧 17 ms 直接失败。
- Documents（未重置）：宿主侧 17 ms、插件侧 4 ms 直接 EPERM，**不弹窗**——拒绝记录在同一构建的应用重启后仍然有效。

**观察（r19，重新构建后，用户操作）**：重建只改了前端（终端回显），可执行文件 CDHash 由 `a6263db4a40d708bbf7fee3af0a19df26ac4289d` 变为 `fc0bbb7058c1a8312412d479b528fca25760beae`（Identifier 不变）。未做任何 reset，点「读取 ~/Documents」：宿主侧阻塞 1804 ms——**系统重新弹窗**，用户再次「不允许」后 EPERM。即 TCC 对 ad-hoc（linker-signed）构建按代码身份（CDHash）记账，每次重建都重新询问。

**结论**：
- 被拒的表现：`std::fs` 返回 `ErrorKind::PermissionDenied`、`raw_os_error = 1`（EPERM，`Operation not permitted (os error 1)`）；插件 `readDir` 错误串 `failed to read directory at path: <路径> with error: Operation not permitted (os error 1)`。产品的「权限不足」判定可以用 EPERM(1) 落在 TCC 受保护路径上这一条件。
- 弹窗次数：每个受保护目录、每个代码身份只弹一次；「不允许」之后同一构建内再访问直接失败，应用重启后仍直接失败，应用自己无法再次触发弹窗，只能引导用户去系统设置。
- `tccutil reset <service> <bundle id>` 后重新弹窗；重建（ad-hoc 构建 CDHash 变化）后无需 reset 也重新弹窗——印证部署票「开发签名用稳定的自签名证书、不用 ad-hoc」的决定。

**未决**：可移动卷／网络卷两类权限的弹窗时机；系统设置「文件与文件夹」里该项的显示。

## 5. FSEvents 与卷类型

**做法**：插件 `watchImmediate`（notify `RecommendedWatcher` = FSEvents，`Config::default()`）与 `watch({delayMs:300})`（notify-debouncer-full）递归监听 `/private/tmp/dwf-local-watch`（启动盘 APFS）、`/Volumes/APFSTEST/watch`（APFS 镜像）、`/Volumes/EXFATTEST/watch`（exFAT 镜像，mount 显示 `exfat, local, fskit`，即 FSKit 用户态驱动）。脚本化操作：新建文件→追加→建子目录与文件→改名→删除→touch，再写 500 个文件（r1）与 5000 个文件（r15）突发。

**观察（r1，500 文件）**：
- 三处都收齐：distinctPaths 本地 505、APFS 镜像 505（=500 突发 + f1、sub、sub/f2、f1-renamed、burst），exFAT 1010——因为 exFAT 上每个文件、每个目录都多出一个 `._xxx` AppleDouble 伴随文件，事件以 `modify.data.content` 先于主文件的 `create` 出现。
- 事件形态（notify 8 的 EventKind 经插件序列化）：新建文件 = `create.file` + `modify.metadata.extended` + `modify.data.content`；追加 = 再来一组同样三条（FSEvents 的 ItemCreated 标志会重复带出）；改名 = 旧名与新名各一条 `modify.rename.any`，**没有配对 id**（`attrs` 恒为 `{}`，无 tracker、无 flag）；删除 = `remove.file` + 一条 `modify.rename.any`；touch = `modify.metadata.any`。exFAT 上的 metadata 事件多一条 `modify.metadata.any`。
- 500 文件突发无 rescan 标志、无丢路径。debounced(300ms) 把同一文件的多条合成一条（本地 509 条 vs immediate 1588 条）。
- 插件源码：watcher 运行期错误只 `log::error!`，源码注有 `TODO(v3): report the errors to the webview`——JS 侧收不到启动之后的任何监听错误，只有 `watch()` 调用本身（路径不存在、scope 拒绝）会返回错误。

**观察（r15，5000 文件，事件在页面内存缓冲、静默 5 秒后汇总）**：
- 启动盘 APFS：15891 条事件，distinctPaths 5005，burstFiles 5000，无 rescan；首末事件相距 13.1 秒。
- APFS 镜像：16136 条，distinctPaths 5005，burstFiles 5000，无 rescan。
- exFAT（FSKit）immediate：25041 条，distinctPaths 10010（5005 主路径 + 5005 个 `._` 伴随路径），burstFiles 5000，无 rescan；debounced(300ms)：10035 条，distinctPaths 同为 10010——去抖只合并同一路径的多条，不丢路径。
- 磁盘核对：三处 burst 目录各 5000 个文件，exFAT 另有 5000 个 `._N.txt`。
- 第一次 r15 曾出现 APFS 镜像只记到 22 条、exFAT 只记到 5709 个路径的假象：当时每个事件各走一次 IPC 并追加写文件，退出前队列没排空；改为内存缓冲后全部收齐。这是记录方式的瓶颈，但也提示：产品的监听层若对每个事件做同步 IPC 转发，突发下会积压。
- exFAT（FSKit）的另一个行为：删除主文件时其 `._` 伴随文件随之消失（`find -delete` 对伴随文件再 unlink 报不存在）。

**结论**：本地 APFS、APFS 镜像与 FSKit exFAT 镜像上递归监听都可用，500 与 5000 文件突发均无丢路径、无 rescan 标志；exFAT 必须过滤 `._*` AppleDouble 路径；改名无法配对，需按工作台票的「整目录重扫」兜底；监听层的运行期失败在当前插件版本不可见，产品「监听不可用」文案无法靠插件事件触发，只能靠初次 `watch()` 失败或自行探测。

**未决**：SMB 网络卷（未挂载；回环 SMB 服务两次被本会话的 auto mode 拒绝——先后以「暴露本地服务」「外部代码」为由——需用户自行启动或提供真实共享）；物理 USB exFAT 盘（镜像只验证了文件系统驱动，不含 USB 卸载／重插）；FSEvents 对远端（其它客户端）修改的可见性；更大突发或 fseventsd 缓冲溢出时 `MustScanSubDirs`／`KernelDropped` 是否经 notify 以 `flag: rescan` 透出（本次 5000 级未触发，未观察到任何 flag）。

## 6. 对票内待决项的输入

- **UI 资产服务策略（第 1 项）**：保持 `tauri://` 自定义协议即可；Monaco worker 以 module 方式按同源 URL 加载，CSP 保持 `worker-src 'self'`。不需要 loopback HTTP，不需要 blob／data 变通。
- **是否引入 persisted-scope（第 3 项）**：插件可用且行为符合预期；是否采用取决于工作台票对「已登记目录」的授权模型（若 Project 登记时由宿主自行 allow 并持久化在自己的库里，可不依赖该插件）。
- **「权限不足」「目录不可用／监听不可用」文案与支持矩阵（第 4、5 项）**：第 4 项待用户操作；第 5 项已知：exFAT 可监听但有 `._*` 噪音，改名不可配对，监听运行期错误不可见；SMB 未验证。

## 7. 需要用户完成的清单

A、B、C 三项用户已于 2026-11-01 完成（r17／r18／r19，结果已并入上文）；D、E 仍未做，是本报告仅有的未验证项。重开样例：`KEEP=1 ./scripts/drive.sh <run> out/plan-r17.json none`（重新构建才需要 `export PATH="$HOME/.cargo/bin:$PATH"`），结果写入 `out/report.jsonl`，看结果：`node scripts/summarize.mjs out/report.jsonl`。

A.（已完成）**第 3 项·真实 dialog**：点「选择目录（dialog）并 readDir」，在面板里选 `~/durio-scope-dialog-30`（里面有 hello.txt），报告应出现 `scope.readDir.after-dialog` ok 与 `scope.after-dialog` 的 allowed_patterns。然后 ⌘Q 退出，运行 `KEEP=1 ./scripts/drive.sh r18-hitl-restart out/plan-r18.json none`：自动项会记录 `scope.readDir.last-picked-after-restart`（ok 即 dialog 授予的 scope 跨重启保留）。
B.（已完成）**第 2 项·输入法与剪贴板**：在任一终端用中文输入法打几个字（报告出现 `xterm.<renderer>.ime.compositionend` 与 `onData`，三种渲染器都试一下更好）；选中终端里的文字按 ⌘C（`document.copy`／`selection`），再 ⌘V（`paste`）；最后点「输入法正常／异常」「复制正常／异常」「粘贴正常／异常」记录判断。
C.（已完成）**第 4 项·TCC**：点「读取 ~/Desktop」→ 系统弹窗 → 点「不允许」→ 看 `tcc.host-read-dir:Desktop`（`raw_os_error`）与 `tcc.plugin-read-dir:Desktop`（错误串）；再点一次看是否再弹；终端执行 `tccutil reset SystemPolicyDesktopFolder com.durio.webviewfacts.throwaway` 后再点一次看是否重新弹窗。Documents／Downloads 同理（服务名 `SystemPolicyDocumentsFolder`／`SystemPolicyDownloadsFolder`）。可选：「任意路径」填外接盘或网络卷路径，看可移动卷／网络卷权限的弹窗与错误。注意本构建只有 ad-hoc 签名，重新构建后 TCC 记录会重置。
D.（未做）**第 5 项·SMB**：二选一——允许本会话启动回环 SMB 服务（`uvx --from impacket smbserver.py -smb2support -port 4455 DWFSHARE /private/tmp/dwf-smb-backing` 再 `mount_smbfs`，此前被 auto mode 拒绝），或你自己挂载一个真实共享，在「要监听的目录」填挂载点下的目录，点「递归监听（immediate）」，从另一端（另一台机器或直接改服务器端目录）改文件，再点「汇总已收到的事件」。
E.（未做，可选）插一块真实 USB exFAT 盘，监听其目录并拔插，补物理外接卷的事实。

D／E 若日后补测，把结果追加到本报告第 5 项并在票 30 Comments 登记。
