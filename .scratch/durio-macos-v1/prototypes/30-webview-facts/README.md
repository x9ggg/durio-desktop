# 票 30 样例：Tauri WebView 平台事实验证（一次性）

回答 [票 30](../../issues/30-webview-platform-facts.md) 的五项事实：Monaco worker 在 `tauri://` 下的加载、xterm.js 渲染器与输入法／剪贴板、fs scope 持久化、TCC 拒绝表现、FSEvents 在网络卷／外接卷上的行为。**不是产品实现，也不是验收证据。**

## 状态（2026-11-01）

- 事实报告：`REPORT.md`（五项全部有实测记录，用户已完成 dialog／输入法／TCC 操作；唯一未验证的是 SMB 网络卷与物理外接盘，见第 7 节 D／E）。原始数据 `out/runs/*.jsonl`，汇总 `node scripts/summarize.mjs <jsonl>`。
- 构建：`pnpm build:web` 通过，`pnpm test` 7 个用例通过，`pnpm exec tauri build --debug` 产出 `.app`（ad-hoc）。票 30 已于 2026-11-01 本地解决。
- 需要 Rust 工具链（本机的 rustup 已于 2026-11-01 卸载，重跑前先装；`--no-modify-path` 安装则 `export PATH="$HOME/.cargo/bin:$PATH"`）。构建产物（`src-tauri/target`、`node_modules`、`dist`、`src-tauri/gen`、生成的 Monaco worker 包）与样例的应用数据目录已于 2026-11-01 删除；重跑先 `pnpm install && pnpm build:web && pnpm exec tauri build --debug`。

## 运行方式

1. `pnpm install`（需要 pnpm 允许 esbuild 构建脚本，已写在 `pnpm-workspace.yaml`）。
2. 写 `out/plan.json`，例如：`{"run":"r1","monaco":{"strategy":"module"},"watch":[{"path":"/Volumes/EXFATTEST/w","recursive":true}],"scopeProbe":["/Users/me/scope-test"],"allowDirs":[],"persistedScope":true}`；`auto:false` 只开页面不自动探测。
3. `pnpm exec tauri build --debug`，用 `open src-tauri/target/debug/bundle/macos/DurioWebViewFacts.app` 启动（必须经 LaunchServices 启动，直接执行二进制会继承终端的 TCC 授权）。
4. 读 `out/report.jsonl`（每行一条：`item`／`probe`／`status`／`detail`／`error`）。
5. 第 4 项（TCC 拒绝）、输入法／复制粘贴判断、真实外接盘／NAS 需要人操作页面上的按钮。

## 文件

| 文件 | 作用 |
| --- | --- |
| `src/facts.js`、`src/facts.test.js` | 纯逻辑：errno／scope 错误分类、监听事件汇总（node --test） |
| `src/report.ts` | JSONL 上报、超时、CSP 违规与全局错误监听 |
| `src/workers.ts` | 9 种 worker 加载策略的 ping 探测；Monaco worker 工厂（module／classic／blob／data／importScripts） |
| `src/monacoProbe.ts` | 真实 Monaco＋TypeScript worker 端到端（诊断能否返回） |
| `src/xtermProbe.ts` | DOM／WebGL／Canvas 三个终端；IME composition、paste、onData、selection 监听 |
| `src/App.tsx` | 按 plan 自动跑第 1／2／3／5 项；第 3／4／5 项与判断按钮供人触发 |
| `scripts/drive.sh`、`scripts/run-seq.sh`、`scripts/burst.sh`、`scripts/csp-and-burst.sh` | 启动→等待自动项→制造文件事件→退出→归档汇总的驱动脚本；每轮只改 `out/plan-*.json` |
| `scripts/summarize.mjs` | 把一轮 jsonl 打印成表，监听事件按路径|模式折叠 |
| `scripts/build-workers.mjs` | 用 esbuild 把 Monaco 的 editor／ts worker 打成 ESM 与 IIFE 两种包到 `public/workers/` |
| `public/workers/ping*.js` | 最小 worker 夹具（经典／模块／静态 import） |
| `src-tauri/` | Rust 宿主：`report`／`plan`／`host_read_dir`（原始 errno）／`host_allow_dir`／`host_scope`／`host_info` 命令；CSP 无远程源；Info.plist 带五个 usage description；静态 fs scope 只含 TCC 目录与卷挂载点 |
| `LOG.md` | ub-mode 操作日志 |
