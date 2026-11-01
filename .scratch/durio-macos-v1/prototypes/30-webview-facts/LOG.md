# 操作日志（ub-mode · 票 30 WebView 平台事实验证）

按 ub-mode「Keep a Log」记录每一步动作与原因。时间均为 2026-11-01（Asia/Shanghai），本机 macOS 27.2 (26B123) arm64。

1. 读取 `docs/agents/issue-tracker.md`、地图、票 30、README／SYNC——wayfinder 为 work-through 模式；票类型 `task`，可自动观察的项由会话独立完成，需用户点击的项列清单。
2. 认领票 30（Status: claimed，Assignee: nineofour）——wayfinder 要求工作前先认领。
3. 读取部署票 21 的随包资产／CSP 规则（资产全部随包、运行时 CSP 无远程源、Info.plist 带 Desktop／Documents／Downloads／可移动卷／网络卷 usage description、`tauri dev` 结果不能冒充 TCC 验收）、宿主研究票 06、工作台票 22 的未核实项与参考报告第三部分——样例按这些规则搭，报告按这些未核实项逐条回答。
4. 环境核对：macOS 27.2 arm64，Node 26.8.2，pnpm 12.16.1，Xcode 27.1；**无 Rust 工具链**；无 SMB／exFAT 卷挂载；npm registry 可达，crates.io／sh.rustup.rs 可达但 TLS 握手偶发失败（curl exit 35），下载需重试。
5. 用户级安装 rustup（`--profile minimal --default-toolchain stable --no-modify-path`，只写 `~/.cargo`、`~/.rustup`，不改 shell 配置）——Tauri 宿主必须用 Rust 编译；撤销方式 `~/.cargo/bin/rustup self uninstall`。第一次因 TLS 失败，脚本改为带重试。
6. 决定观察方式：样例内所有事实通过 Rust 命令 `report` 追加到 `out/report.jsonl`，启动时读 `out/plan.json` 决定自动探测项——避免靠截图读结果；TCC 探测只由按钮触发，自动运行不会被系统弹窗阻塞。
7. 写样例骨架（package.json、worker 夹具、esbuild 构建 Monaco worker 的脚本、Vite／TS 配置）——worker 用纯 URL 字符串加载、不走 Vite 的 worker 改写，记录的事实只关于 WKWebView 与 `tauri://`。
8. 先写 `src/facts.test.js`（errno 分类、监听事件汇总）看它因模块缺失失败，再写 `src/facts.js`——TDD；6 个用例通过（`node --test`）。
9. 写探测模块：`report.ts`、`workers.ts`（9 种 worker 策略 ping 与 Monaco worker 工厂）、`monacoProbe.ts`（真实 Monaco＋TS worker 端到端诊断）、`xtermProbe.ts`（DOM／WebGL／Canvas 终端与 IME／粘贴／复制监听）、`App.tsx`（按 plan 自动跑 1／2／3／5 项，3／4／5 项另有按钮）——所有观察写入 `out/report.jsonl`。
10. 前端构建两处修正：Monaco 0.57 的 exports map 不暴露 package.json（改由主入口推导根目录）；`monaco.languages.typescript` 在 0.57 已标 deprecated，改用顶层 `monaco.typescript.getTypeScriptWorker()`。`pnpm build:web` 通过：worker 包 editor ESM 611KB／IIFE 642KB，ts ESM 12.9MB／IIFE 13.4MB；页面只有 `<script type="module" crossorigin>`，无内联脚本。
11. Rust 宿主预热编译（依赖已全部编好）报 3 个错误：`main()` 里本地变量 `plan` 遮蔽同名命令函数（E0618），以及 `tauri::fs::Scope` 的 `allowed()`／`forbidden()` 方法名（E0599）。
12. 会话用量上限到达：改名本地变量、按 tauri 源码核对 scope 方法后再编译一次，结果自动追加为第 13 条；尚未运行样例，**没有记录任何平台事实**。票 30 保持 claimed，进度已写入票内 Comments、主题 README 与 SYNC。
13. 修正后 `cargo build` 成功，产出 `src-tauri/target/debug/durio-webview-facts`（未打包为 .app、未运行）。
14. 用量恢复后继续。`pnpm exec tauri build --debug` 打包成功：`src-tauri/target/debug/bundle/macos/DurioWebViewFacts.app`（41.7 MiB）。`codesign -dvv`：Signature=adhoc，flags=`adhoc,linker-signed`，Sealed Resources=none，Info.plist=not bound——bundler 未对 bundle 签名，只有链接器给可执行文件打的 ad-hoc 签名；Info.plist 已含五个 usage description 与 `LSMinimumSystemVersion 27.0`。
15. 夹具：`hdiutil` 建 128 MB exFAT 镜像挂到 `/Volumes/EXFATTEST`（mount 显示 `exfat, local, fskit`，即 FSKit 用户态 exFAT）与 APFS 镜像 `/Volumes/APFSTEST` 作对照；本地 `/private/tmp/dwf-local-watch`；`$HOME/durio-scope-test-30` 放在静态 scope 之外用于 persisted-scope 观察。镜像不是物理外接盘，报告中如实标注。
16. 写 `scripts/drive.sh`（经 `open -n` 由 LaunchServices 启动、轮询 `auto.done`、按 `$WATCH_DIRS` 制造增／改／建子目录／改名／删除／touch 事件再写 500 文件突发、`osascript` 退出、归档到 `out/runs/<run>.jsonl`）与 `scripts/summarize.mjs`（复用 `facts.js` 折叠监听事件）——Build the Lever：每一轮只改 plan。监听记录改为按「路径|模式」分键（同一路径同时挂 immediate 与 debounced）。
17. 回环 SMB（`uvx --from impacket smbserver.py -port 4455` 绑定本机后再 `mount_smbfs`）被 auto mode 分类器以「暴露本地服务」拒绝；不绕过，SMB 项改为需用户决定：由用户允许该命令，或提供真实 NAS／文件共享挂载点后用页面按钮监听。
18. 第一轮（r1-module）结果：9 种 worker 策略全部 ping 成功，Monaco 真实 TS worker（module）返回 2 条诊断；xterm DOM／WebGL／Canvas 均渲染出中文；静态 scope 外目录被 `forbidden path` 拒绝；但 `watch` 全部报 `Command watch not found`——tauri-plugin-fs 2.7.1 的 `watch` 是非默认 cargo feature（`[features] watch = ["notify","notify-debouncer-full"]`），样例未开启。环境：WebKit 605.1.15、WebView 22625.2.8.11.9、tauri 2.12.5、origin `tauri://localhost`。
19. 修两处样例缺陷后重跑 r1：Cargo.toml 为 plugin-fs 开 `watch` feature；ping worker 原用 `typeof importScripts === 'function'` 判定类型是错的（模块 worker 里该函数也存在，只是调用会抛 TypeError），改为「调用 `importScripts()` 不抛即 classic」。静态 import 成功本身已证明模块 worker 可用，此修正只影响 `kind` 字段。重跑前清空三个监听目录。
20. r1 重跑：9 种策略 ping 全部成功且类型判定正确；四个递归监听启动成功；脚本化操作与 500 文件突发在本地 APFS、APFS 镜像、exFAT（FSKit）镜像上都没有丢路径（distinctPaths 均 505，exFAT 为 1010，因为每个文件多一份 `._` AppleDouble 伴随文件事件）、`attrs` 恒为 `{}`、无 rescan 标志；改名以 `modify.rename.any` 分别出现在旧名与新名、无配对 id；debounced(300ms) 把同一文件的多条事件合成一条。Monaco 端到端这次失败：`TypeScript not registered!`——探测在 TS 模式（`tsMode.js` 懒加载、`onLanguage` 触发 `setupTypeScript`）注册前就调 `getTypeScriptWorker()`，首轮只是恰好赶上；属于探测竞态，不是平台事实。
21. 修 Monaco 探测为「遇 not registered 则 100ms 重试，总超时 20s」，重建后按序跑 r1m（module）→ r2–r7（其余 6 种策略）→ r8–r12（persisted-scope：宿主侧 allow → 重启读 → 关插件 allow → 关插件重启读 → 再开插件读）。r1 后 app data 目录尚不存在：persisted-scope 只在发生 scope 变更时才写文件。
22. r1m–r7：7 种策略（module／classic／blob-module／blob-classic／blob-importScripts／data-classic／data-module）的 Monaco＋TS worker 端到端全部返回 2 条诊断，worker 首次应答 337–554ms；修后的探测不再出现 not registered。
23. r8–r12（persisted-scope）：r8 静态 scope 外目录先被拒，`fs_scope().allow_directory(path, true)` 后 readDir 成功，app data 目录随即出现 `.persisted-scope`（209 字节，二进制序列化，内容含 `<dir>/**`、`<dir>` 与被禁止的状态文件自身路径）；r9 重启后无需再授权即可读（启动时 `allowed_patterns` 已含 `<dir>/**`）；r10 不注册插件：重启后被拒，运行期 allow 仍可用；r11 不注册插件再重启：被拒——不用插件时授权不跨重启；r12 重新注册插件：从旧文件恢复，可读。
24. 后台链：`--config out/csp-strict.json`（`worker-src`／`child-src` 仅 `'self'`）构建 → r13（module 策略，看 blob／data ping 的 CSP 拒绝）→ r14（blob-classic 策略端到端，预期失败）→ 恢复正常 CSP 构建 → r15 清空监听目录后 5000 文件突发（本地／exFAT 含 debounced／APFS），看是否丢路径或出现 rescan。页面 env 新增记录 CSP meta 内容。
25. r13（严格 CSP：`worker-src`／`child-src` 仅 `'self'`）：URL 型 classic／module worker（含静态 import）与 Monaco module 端到端照常；blob／data 型 5 种全部失败，页面收到 `securitypolicyviolation`（blockedURI `blob`／`data`，effectiveDirective `worker-src`），worker 只触发空消息的 `error` 事件。r14（严格 CSP＋blob-classic 策略）：Monaco 不抛错，`getTypeScriptWorker` 的 client 20 秒超时——被 CSP 拦下的 worker 在 Monaco 里表现为静默挂起。页面里没有 CSP meta 标签（`csp: null`），策略由 `tauri://` 响应头施加。
26. r15（5000 文件突发）首次结果不可信：本地 15689 条事件、exFAT 14283 条都落了盘，APFS 镜像只有脚本化操作的 22 条，而磁盘上三处都有 5000 个文件——每个事件各走一次 IPC＋追加写，队列尚未排空应用就被退出，属于记录方式的瓶颈而非平台事实。另两条真事实：exFAT（FSKit）上 `find -delete` 删主文件时 `._` 伴随文件随之消失（后续 unlink 报不存在）；突发写在 exFAT 上每个文件都生成 `._` 伴随文件（磁盘 5000 个）。
27. 改记录方式：每路监听只实时写前 40 条事件，其余留在内存；plan `summaryAfterMs` 到时后、再静默 5 秒即写 `watch.summary:<路径|模式>`（含 distinctPaths、burstFiles、sidecars、首末事件时间）与 `watch.summary.done`，drive.sh 改为等到 `watch.summary.done` 再退出。`summarizeWatch` 先加测试再加 `burstFiles`／`sidecars` 字段（7 个用例通过）。重建后重跑 r15。
28. r15 重跑（缓冲式记录）：本地 15891 条／APFS 镜像 16136 条／exFAT immediate 25041 条、debounced 10035 条；三处 burstFiles 均 5000，distinctPaths 5005（exFAT 10010 含 5005 个 `._` 路径），无 rescan；磁盘核对一致。报告第 5 项补齐。
29. 真实 dialog 自动化（cmux-cua）：以 `auto:false` 启动实例 r16，像素点击页面按钮后系统「打开」面板确实弹出；但面板由跨进程服务托管——该 pid 的辅助功能树只有菜单栏，⌘⇧G、侧栏像素点击、Esc 均无效。按「2–3 次失败即停」原则放弃，交用户手动。
30. 核对 tauri-plugin-dialog 2.8.4 源码：选目录后 `window.try_fs_scope().allow_directory(&path, options.recursive)`，与宿主侧调用同一方法；`open()` 的 `recursive` 选项决定子树放行。报告第 3 项据此修订。
31. 结束 r16，启动交接实例 r17-hitl（自动项全部通过，终端与 Monaco 已挂载），留给用户完成第 7 节清单；plan-r18 用于重启后核对 dialog 授权。cmux 会话已结束。
32. 用户完成 r17 的 dialog／输入法／剪贴板／TCC 操作；归档为 `out/runs/r17-hitl.jsonl`。TCC：Desktop 首次阻塞 6058 ms（弹窗→不允许）后 EPERM，再点 1–5 ms 直接失败不再弹；Documents／Downloads 同理（1482／1262 ms）。IME／粘贴在数据层面都到了 `onData`，用户目视为「不显示」——样例终端没有回显，属样例缺陷，已加本地回显（未重建）。
33. `tccutil reset SystemPolicyDesktopFolder com.durio.webviewfacts.throwaway`（只重置样例自己的记录）后以同一构建启动 r18：dialog 授予的 `~/durio-scope-dialog-30` 重启后仍可读（模式 `dir/*`，因 `open()` 默认不递归）。等待用户再点 Desktop（预期重新弹窗）与 Documents（预期不弹）。
34. 回环 SMB 第二次尝试（`-ip 127.0.0.1`）被 auto mode 以「外部代码」拒绝；不再尝试，交用户。
35. r18（同一构建、仅重置 Desktop）：Desktop 再次弹窗（阻塞 1300 ms→不允许→EPERM），Documents 不弹直接 EPERM（17 ms）。归档 `out/runs/r18-hitl-restart.jsonl`。随后记录 cdhash、重建（含终端本地回显）、再记录 cdhash，拉起 r19 验证重建是否重新弹窗。
36. r19（重建后）：Documents 再次弹窗（阻塞 1804 ms→不允许→EPERM）——TCC 对 ad-hoc 构建按 CDHash 记账，重建即重弹；带回显后用户确认中文输入与粘贴正常。归档 `out/runs/r19-rebuilt.jsonl`，退出样例。
37. 收尾：报告补齐第 2／4 项结论与第 7 节状态；票 30 写 Answer 并本地解决（SMB 未验证在 Answer 注明）；地图索引、票 21／22／23 本地澄清评论、README／SYNC 更新；卸载两个镜像卷、删除 `$HOME` 下两个测试目录；保留 rustup、样例目录与应用数据目录由用户决定。
38. 按用户要求删除无用产物：`src-tauri/target`（2.6 GB）、`node_modules`（197 MB）、`dist`、`src-tauri/gen`、生成的 Monaco worker 包（26 MB）、`out/report.jsonl`（与 r19 归档重复）、应用数据目录。保留源码、脚本、`out/runs/` 原始数据、报告与日志；rustup 保留（Tauri 栈需要 Rust），撤销命令见 README。
39. 按用户要求 `rustup self uninstall`：`~/.cargo`（189 MB）与 `~/.rustup`（452 MB）已删除，shell 配置本就未改，PATH 上无 Rust。
