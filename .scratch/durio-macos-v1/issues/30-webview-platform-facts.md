# Tauri WebView 平台事实验证：Monaco worker、持久 scope、TCC 拒绝与 FSEvents 网络卷在 Tauri 2 下的实际表现是什么？

ID: 30
Type: task
Status: resolved
Assignee: none
Blocked by: none
Parent: 01
GitHub: none
GitHub last known: not-created
Sync: pending
Updated: 2026-11-01

地图：[durio macOS 初版：产品与架构规格决策地图](../map.md)。导入依据与状态含义见 [来源说明](../IMPORT.md)；同步动作见 [同步清单](../SYNC.md)。

前置：无（[macOS 初版的进程部署、安装更新与平台适配契约如何确定？](21-macos-deployment.md) 已解决）。下游：[项目打开、切换与基础编辑工作台应提供怎样的完整体验？](22-project-workbench.md) 的未核实项、[各阶段的产品质量预算、支持矩阵与整体验收如何确定？](23-quality-and-acceptance.md) 的验收矩阵与实现交接。

## Question

用一个最小、可丢弃的 Tauri 2 样例（React＋Monaco＋xterm.js，按部署票的随包资产与 CSP 规则），在本机 macOS 27.x arm64 上记录以下事实，供部署契约的待决选择与工作台实现使用。本票是事实验证任务，不是产品实现，也不是验收。

1. **Monaco module worker**：`type: 'module'` 的 worker 在 Tauri 自定义协议 `tauri://` 下能否加载；若不能，`getWorker` 以 blob／data URL 或经典 worker 的可行性，以及各方案对 CSP 的要求。
2. **xterm.js 渲染**：在 WKWebView 中 WebGL／canvas／DOM 渲染器各自是否可用，输入法与复制粘贴是否正常。
3. **fs scope 持久化**：`@tauri-apps/plugin-persisted-scope` 能否跨重启保留 dialog 授予的 scope；不用它时重启后的实际行为。
4. **TCC 拒绝表现**：非 App Sandbox 应用在用户拒绝 Desktop／Documents／Downloads 访问后的错误码、是否再次弹窗、`tccutil reset` 后的行为。
5. **FSEvents 与卷类型**：对网络卷（SMB）与外接卷（exFAT）的监听是否可用、是否丢事件；Tauri fs `watch({ recursive: true })` 在这些卷上的行为。

**待决项**：第 1 项决定 UI 资产服务策略（保持自定义协议，或改用 Monaco 的替代 worker 加载方式；不为 UI 开 loopback HTTP）；第 3 项决定是否引入 persisted-scope；第 4、5 项决定工作台「权限不足」与「目录不可用／监听不可用」的文案和支持矩阵表述。

**固定条件与产物**：本机 macOS 27.2 arm64；Tauri CLI、各插件、Monaco、xterm.js 的版本如实记录。样例放 `.scratch/durio-macos-v1/prototypes/30-webview-facts/`，报告按条记录做法、观察、结论与未决，样例代码不进产品，资产链接自本票。写代码遵守 `ub-mode`。不签名公证、不读取凭证、不更改系统安全配置、不安装 system extension；提交／推送须另行授权。

相关上下文：

- 部署决议：[macOS 初版的进程部署、安装更新与平台适配契约如何确定？](21-macos-deployment.md#answer)
- 工作台决议：[项目打开、切换与基础编辑工作台应提供怎样的完整体验？](22-project-workbench.md#answer)；参考研究 `docs/research/project-workbench-reference.md` 第三部分（主工作树，未提交／未推送）
- 宿主研究：[Tauri 2 的 macOS 宿主、权限隔离与分发有哪些真实约束？](06-desktop-host.md)
- [各阶段的产品质量预算、支持矩阵与整体验收如何确定？](23-quality-and-acceptance.md)

## Answer

尚未形成决议。

## Comments

- 2026-10-31：由部署票结案时创建；地图雾区「Monaco web worker 在 Tauri WebView 自定义协议下的加载…」条目毕业为本票。`GitHub: none`，远端创建待同步。
- 2026-11-01：本地会话认领（Assignee: nineofour），按 `task` 类型开始工作：建最小可丢弃 Tauri 2 样例于 `prototypes/30-webview-facts/`，先完成可自动观察的事实项，需要用户点击（TCC 拒绝、输入法、真实外接／网络卷）的项另列清单；进度与指针随后记录在本票 Comments。
- 2026-11-01：样例骨架已建在 `prototypes/30-webview-facts/`（未提交／未推送，`.scratch/` 整体未跟踪）：前端（React 19＋Monaco 0.57.0＋xterm 6.0.0，Vite 7.3.7）可构建，9 种 worker 加载策略、Monaco＋TS worker 端到端、DOM／WebGL／Canvas 三种渲染器、scope／TCC／watch 探测与 HITL 按钮已实现，结果写 `out/report.jsonl`、由 `out/plan.json` 驱动；Rust 宿主（tauri 2.12.x，plugin-fs 2.7.1／dialog／persisted-scope 2.4.2）首次编译报 3 处错误，修复结果见样例 `LOG.md` 末条。为此在用户级安装了 rustup（minimal，stable 1.99.1，未改 shell PATH；撤销：`~/.cargo/bin/rustup self uninstall`）。本机无 SMB／exFAT 卷：exFAT 拟用 `hdiutil` 镜像，SMB 拟用 `uvx impacket smbserver` 回环共享，真实外接盘／NAS、TCC「不允许」点击与输入法需用户参与。**尚未运行样例、尚未记录任何事实**；会话因用量上限中止，票保持 claimed。
- 2026-11-01：自动可观察部分已完成，事实报告见 `prototypes/30-webview-facts/REPORT.md`（主工作树，未提交／未推送；原始数据 `prototypes/30-webview-facts/out/runs/*.jsonl`）。要点：① Tauri 2.12.5 的 `tauri://localhost` 下 `type:'module'` worker（含静态 import）可用，Monaco 0.57 TS worker 以 module／classic／blob／data 七种方式端到端都返回诊断；`worker-src 'self'` 下 blob／data 全部被 CSP 拦截，Monaco 表现为静默挂起而非报错——结论：保持自定义协议、module worker、`worker-src 'self'`，不开 loopback HTTP。② xterm 6 的 DOM／WebGL（Apple GPU）／Canvas addon 三种渲染器都能渲染中文。③ persisted-scope 2.4.2 能把运行期授予的目录 scope 跨重启保留（状态文件在应用数据目录），不用它时授权只在当前进程有效；dialog 插件源码确认走同一 `allow_directory`。⑤ FSEvents 在启动盘 APFS、APFS 镜像、FSKit exFAT 镜像上递归监听可用，500／5000 文件突发无丢路径、无 rescan；exFAT 每个文件多一份 `._` AppleDouble 事件；改名无配对 id；fs 插件运行期监听错误只写日志、JS 收不到；`watch` 是非默认 cargo feature。待用户：真实「打开」面板（跨进程面板，自动化够不到）、输入法／复制粘贴判断、TCC「不允许」与 `tccutil reset`、SMB（回环服务被 auto mode 拒绝，或用真实共享）、可选物理 exFAT 盘；清单在报告第 7 节，样例实例 `r17-hitl` 已留在运行状态。本票保持 claimed；Answer 待清单完成后写入。
- 2026-11-01：用户完成 dialog／输入法／TCC 操作（r17–r19），重建后 TCC 重新弹窗与回显后的输入法判断补齐；本票本地解决，Answer 写入，SMB 网络卷与物理外接盘保留为未验证；地图索引与票 21／22／23 澄清评论、README／SYNC 已更新。远端待创建票并发布结论。
