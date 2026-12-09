# 规格 178 交付与双轨验收报告：桌面前端内层组件、交互密度与设计稿全量精修对齐（2026-12-09）

本报告汇总[父规格 178：桌面前端内层组件、交互密度与设计稿全量精修对齐](../../issues/178-desktop-ui-inner-components-and-design-alignment.md)及全部 8 张实现子票（[179](../../issues/179-radius-isolation-composite-primitives-and-markdown.md)–[186](../../issues/186-cross-view-polish-webkit-visual-audit-and-cmux-acceptance.md)）在主线 `main` 与 Wave 5 候选分支 `lm/186-polish-webkit-cmux-acceptance` 上的集成结果、逐票独立盲审与洁净验证汇总，以及**严格分栏的双轨视觉与交互验收结论**（轨道 A：Playwright WebKit 桩证据；轨道 B：cmux 原生 macOS `durio.app` 实机宿主验收）。

> **总览结论**
>
> - **工程实现与累计冻结边界（`#179`–`#186`）**：**PASS**。Wave 1–4 全部 7 票（`#179`–`#185`）均经独立盲审（`0 blocking`）与洁净验证后通过 Merge Gate 合入 `main`（`df7643374`）；Wave 5 `#186` 产品精修与轨道 A 夹具提交 `7580757b9`（`7580757b91cf13db17097eb3736b9babe8b659a5`）运行完整 `scripts/agent-checks/heavy.sh pnpm check` exit `0`（总计 **3,058 通过 / 0 失败 / 27 ignored**，较基线净增且零删减既有测试）。累计冻结边界 `git diff 531fddd38...HEAD -- crates/ packages/ apps/desktop/src-tauri/ apps/desktop/package.json apps/desktop/index.html apps/desktop/src/tokens.css` 完全为空（`SCHEMA_VERSION = 62`、`PROTOCOL_VERSION = 19` 零变动）。
> - **轨道 A — Playwright WebKit 桩证据（`#186` Track A）**：**PASS（5/5 断言组全绿，0 产品缺陷）**。使用本机真实 Playwright WebKit（`webkit-2359`）加载真实 Vite 构建产物与合成 Tauri IPC 桥，覆盖 `900×640`、`1100×760`、`1280×820`、`1279↔1280` 往返及 `淡黄 · Custard` / `夜 · Husk` 双主题，实测 0 `pageerror` / 0 console error / 0 console warning / 0 未处理 IPC；回执存于 `.scratch/checks/186/webkit-acceptance/receipt.json`，16 张截图、`measurements.json`、`console-and-errors.log` 与 `sha256.txt` 归档于 `~/Durio-artifacts/ui-design-178/webkit/`（`shasum -a 256 -c sha256.txt` **18/18 OK**）。
> - **轨道 B — cmux 原生 macOS `durio.app` 实机验收（`#186` Track B）**：**PASS（S0–S5 全项通过，含干净退出）**。在确切产品候选 `7580757b9` 上经 `scripts/agent-checks/heavy.sh` 构建并 ad-hoc deep-seal 真实 `durio.app`（`597.79 MiB`，`codesign --verify --deep --strict --verbose=4` exit `0`，**明确注明：非 Tier A Apple Development 签名**），在隔离短路径 `HOME=/tmp/d178/home`（84 字节 `supervisor.sock`）下以 `open -n --env HOME=...` 启动并由 `cmux-cua` 实机驱动完成 S0–S5 全链路走查与 25 张高清截图取证；通过 `⌘Q` → `QuitPanel` `.du-dialog` 干净退出（0 残留进程、0 残留 socket、`exit.marker` 0 字节、SQLite `user_version = 62` / `quick_check = ok`）；全部产物与 `sha256.txt` 归档于 `~/Durio-artifacts/ui-design-178/native/`（`shasum -a 256 -c sha256.txt` **38/38 OK**）。本轮 Fix R1 仅追加 3 处非阻断代码微调（`FloatingRunBar` tag 颜色、`ProjectSidebar` effect 纯化、`GitBranchPicker` 重复 alert 守卫）与 1 处未用类型导入清理（`CloneDialog.tsx`），均经 Track A WebKit 复验与全量 `pnpm check` 覆盖。

---

## 1. 全量波次交付链与累计边界审计

| 项目 | 钉死值 |
| --- | --- |
| 规格规划基线 | `531fddd38` |
| Wave 1–4 主线集成 SHA | `df7643374066e9f9289406686a37e549dcea7097`（已含 `#179`–`#185` 全部 7 票） |
| Wave 5 产品精修候选 SHA | `7580757b91cf13db17097eb3736b9babe8b659a5`（分支 `lm/186-polish-webkit-cmux-acceptance`） |
| 核心库／协议版本 | `SCHEMA_VERSION = 62`，`PROTOCOL_VERSION = 19`（零变更） |

### 1.1 Wave 1–5 逐票交付与验证台账

| 波次 | 票号 | GitHub Issue / PR | 主线落地 SHA / 候选 SHA | 盲审与洁净验证结果 | 交付核心内容 |
| --- | --- | --- | --- | --- | --- |
| Wave 1 | `#179` | `#2` / PR `#10` | `cd2969978` | 双 PASS（0 blocking） | `@theme inline` 4 档语义圆角隔离、Durio 复合原语库与离线受控 `RichText` |
| Wave 2 | `#180` | `#3` / PR `#11` | `bd9ec6af4` | 双 PASS（0 blocking） | TitleBar 5 动作收敛、左侧单行树 + `.du-pop` 菜单与「归档项目」正名、扁平通栏横幅 |
| Wave 3 | `#183` | `#6` / PR `#12` | `967ee7797` | R2 双 PASS（3,011 passed，CRAP ≤ 10.0，0 重复） | 7 分组设置页去套娃与 `SettingRow` 化、独立项目／历史页与全局弹窗对齐 |
| Wave 3 | `#182` | `#5` / PR `#14` | `c68927a26` | R2 双 PASS（3,021 passed，CRAP ≤ 8.0，0 重复） | 文件树 `.du-pop` 菜单收纳 8 按钮墙、编辑器顶栏合并／`ConflictView`、单行终端抽屉 |
| Wave 3 | `#181` | `#4` / PR `#13` | `1e8d44982` | R3 双 PASS（3,025 passed，CRAP ≤ 8.0，0 重复） | 对话流 `RichText` 与三级 `ToolGroup`/`TurnFold`、单行 `FloatingRunBar` 上浮队列、单底栏圆形 `.du-send`/`.du-send-stop` |
| Wave 4 | `#184` | `#7` / PR `#16` | `00c506504` | R2 双 PASS（3,047 passed，20/20 改动纯函数 CRAP ≤ 9.0，0 重复） | 右侧栏 4 Tab（改动 `.du-change`+`.du-cp`+Git、验证 `.du-vr`、过程 `.du-steps`、用量 `.du-stats`+`.du-ctx`） |
| Wave 4 | `#185` | `#8` / PR `#15` | `df7643374` | R5 双 PASS（3,057 passed，CRAP ≤ 9.0，0 重复） | 独立追踪页 `StatTileGroup` + `.du-dt` `DataTable` + `440px` 三分段 `.du-rd` `RequestDetail` |
| Wave 5 | `#186` | `#9` / PR `#17` | `7580757b9`（产品候选） | `pnpm check` exit `0`（3,058 passed，改动纯函数 CRAP ≤ 4.1，0 重复）+ 双轨全绿 | 全仓精修清扫、Wave 1 图标白名单清空、23 条命令跨页复核、Playwright WebKit 轨道 A + cmux 原生轨道 B 验收 |

### 1.2 累计受禁边界审计（`531fddd38...HEAD`）

以下冻结路径自规划基线 `531fddd38` 至当前候选 `HEAD` 全部保持 **0 字节 diff**：

- `crates/`：空（0 改动）
- `packages/`（含 `packages/protocol/` 与 `packages/gateway/`）：空（0 改动）
- `apps/desktop/src-tauri/`：空（0 改动）
- `apps/desktop/package.json`：空（0 改动，零新增 runtime 依赖）
- `apps/desktop/index.html`：空（0 改动）
- `apps/desktop/src/tokens.css`：空（0 改动）
- `CODING_STANDARDS.md`、`scripts/agent-checks/`、`.github/`：空（0 改动）

### 1.3 Wave 5 全仓精修与静态清扫摘要（`7580757b9`）

- **静态扫描（`apps/desktop/src/**/*.tsx` & `*.css`）**：零「从列表里移除」（项目归档位）、零 `"对 Pi 说一句话"` 硬编码、零设置页双层套娃卡片、零未实现 P3 占位项、零 `.tsx` 非 Token 硬编码色值；已将 `HistorySearchPanel.tsx` 筛选芯片 `FILTER_CHIP_CLASS` 从 `rounded-full` 收敛至 `rounded-lg`（`8px` 控件圆角），并清理 `settings/settings.css` `.du-srow-c` 冗余声明。
- **`ui/ui.test.ts` 白名单收口**：彻底移除 `WAVE_1_PLANNED_ICONS`（49/49 图标已全部在生产 UI 消费）；移出已消费的 9 个 Wave 1 复合原语导出，将 `#179` `compositePrimitives.test.ts` 锁定导出的 5 个库契约符号显式更名为 `COMPOSITE_LIBRARY_RESERVED_EXPORTS`，零删减既有测试。
- **Wave 1–4 累计非阻断打磨全部闭环**：`ProjectSidebar.tsx` 重命名 `isDocumentFocusLost()` 与外部 `busy` 关菜单回焦；`styles.css` 提升 `.du-tag-outline.du-tag-err` / `.du-tag-active` 修复 `ProjectPage.tsx` 级联覆写；统一 `TONE_TO_NOTICE` 至 `src/ui/statusDotModel.ts` 消除 4 处重复；移除 `SettingsSection.tsx` 未用 `cardClassName`；`GitBranchPicker.tsx` 增加 `!open &&` 消除重复 live region；`ReviewPanel.tsx` / `VerificationPanel.tsx` 工作目录 `Tag` 补 `du-rp-tag-wrap`；`traceViewModel.test.ts` 消除 Biome `noTemplateCurlyInString` warning。

---

## 2. 轨道 A — Playwright WebKit 桩证据（PASS — 5/5 断言组全绿，0 缺陷）

> **证据性质声明**：本节全部数据来自本机真实 **Playwright WebKit（`~/Library/Caches/ms-playwright/webkit-2359/pw_run.sh`）** 加载真实 Vite 构建的 `App.tsx` + `styles.css` + `tokens.css` + `GeistMono-Variable.woff2` 与合成宿主桩（`.scratch/checks/186-webkit-harness/mockHost.js`），严禁且未使用 Chromium。本轨道严格验证 WKWebView 排版引擎下的像素圆角、高密度布局、浮层边界、Markdown/XSS 安全、独立页与无障碍契约，**不等同于真实 macOS Tauri 宿主实机运行结果**（后者在第 3 节严格分栏登记）。

### 2.1 证据回执与仓库外产物校验

| 项目 | 路径 / 校验值 |
| --- | --- |
| 被测产品 SHA | `7580757b91cf13db17097eb3736b9babe8b659a5` |
| 独立夹具源码 | `.scratch/checks/186-webkit-harness/`（`audit.test.mjs`、`mockHost.js`、`entry.jsx`、`bootstrap.js`；原样保留 `169-webkit-harness/`） |
| 仓库内 `check:evidence` 回执 | `.scratch/checks/186/webkit-acceptance/receipt.json`（`verdict: "PASS"`，5/5 全绿） |
| 仓库外归档目录 | `~/Durio-artifacts/ui-design-178/webkit/`（16 张双主题多视口 PNG、`measurements.json`、`console-and-errors.log`、`sha256.txt`） |
| `shasum -a 256 -c sha256.txt` | **18/18 OK**（`sha256.txt` 自身 SHA-256：`0dce7e55909fc691921c3ffdf7f0bcaf50bc1ecbacfb0c7f734c91e76972304e`） |

### 2.2 轨道 A 四大强制断言组量化实测汇总

| 断言组 | 覆盖矩阵 | 结论 | 量化实测摘要（`measurements.json`） |
| --- | --- | --- | --- |
| 组 1：圆角与控件几何精确度 | `900×640`、`1100×760`、`1280×820`、`1279↔1280` × `淡黄 · Custard` & `夜 · Husk` | **PASS** | `.du-field-box` / `.du-select select` / `.du-btn` 计算圆角严格为 `'8px'`；`.du-sset-card` / `.du-cc` / `.du-vr` / `.du-dt-wrap` 严格为 `'12px'`；`.du-composer` 严格为 `'18px'`；`.du-send` / `.du-send-stop` 尺寸 `32×32px` 且圆角 `'999px'`；整窗横滚 `0px` |
| 组 2：高密度降噪与浮层边界 | 顶栏、侧栏项目行、文件树、QuickOpen、终端左栏 | **PASS** | `TitleBar` 右侧动作按钮精确 `5` 个；活动项目行仅主行 + `⋯`（无 4 按钮墙），`.du-pop` 含「归档项目」且 100% 落于视口内；`.du-side-foot` 溢出 `0`、`v0.1.0` 无裁切；`FilesPanel` 在 `900×640` 真展开 `.du-shell-filetree`，`.du-files-h` 顶栏按钮实测 `6` 个（`filesToolbarButtons = 6`，无 8 按钮墙），点击文件行 `.du-tree-more` 展开 `.du-pop`（含重命名/删除/添加到上下文，实测 `204×275px`，`left=421.6, top=222, right=625.6, bottom=497`）与 `600×466px` `.du-qo` 均完整落于 `900×640` 视口内且横滚 `0px`；`TerminalPanel` `.du-term-s` 行高 `32px`、`overflowX: 0` |
| 组 3：对话流 `RichText` / XSS / `ToolGroup` / `RunBar` / `Composer` | 富文本、恶意载荷、折叠豁免、队列弹层、停止/发送切换 | **PASS** | `.du-richtext` 渲染段落、列表、`.du-code`、`.du-codeblock` 一键复制；注入 `<img src=x onerror="window.__xss=1"><script>window.__xss=2</script>` 后 `window.__xss === undefined` 且 DOM 中 `img`/`script` 为 `0`；`ToolGroup`/`TurnFold` 默认折叠常规完成步并自动展开失败步；`FloatingRunBar` 主条高 `40px <= 42px` 且 `.du-runbar-pop` 上浮不越界；活跃空输入呈 `.du-send-stop`、键入字符切换 `.du-send` |
| 组 4：独立页、右侧 4 Tab、23 条命令与无障碍 | `SettingsView`、`TraceView`、右侧 4 Tab、23 条命令抽检、80 次 `Tab` | **PASS** | `SettingsView` 7 分组 `0` 双层套娃卡片；`TraceView` 渲染 `.du-dt` + `440px` `.du-rd` 三分段，`durio:focus-tool-call` 自动切入「上下文与工具」并落焦（`900×640` 窄口 `.du-dt` 与 `.du-rd` 均可见不塌陷）；右侧 4 Tab 元素齐全；Track A WebKit 验证 `QuickOpen >` 暴露全部 23 条 `WORKBENCH_COMMAND_IDS` 并实测跨页落焦与 `Esc` 回焦抽检，全部 `23×5` 路由矩阵由 `apps/desktop/src/rightPanel/commandPipeline.test.ts` 覆盖；0 无标签图标按钮、隐藏面板 `display: none` 且 80 次 `Tab` 0 焦点泄漏；**0 `pageerror` / 0 console error / 0 console warning / 0 未处理 IPC** |

---

## 3. 轨道 B — cmux 原生 macOS `durio.app` 实机宿主验收（PASS — S0–S5 全项通过）

> **严格分栏与签名属性声明**：本节全部证据来自真实 macOS arm64 `durio.app` 在隔离短路径 `HOME=/tmp/d178/home` 下通过 `/usr/bin/open -n --env HOME=...` 启动并由 `cmux-cua` 实机驱动的结果，与第 2 节 Playwright WebKit 桩证据严格分离。被测 `.app` 构建验收于产品提交 `7580757b9`，使用 **ad-hoc deep-seal debug 签名**（`codesign --force --deep --sign -`，`codesign --verify --deep --strict --verbose=4` exit `0`），**并非 Tier A Apple Development 签名构建**。本轮 Fix R1 仅追加 3 处非阻断代码微调（`FloatingRunBar` tag 颜色、`ProjectSidebar` effect 纯化、`GitBranchPicker` 重复 alert 守卫）与 1 处未用类型导入清理（`CloneDialog.tsx`），均经 Track A WebKit 复验与全量 `pnpm check` 覆盖。

### 3.1 被测原生构建与外部证据校验清单

| 项目 | 钉死值 |
| --- | --- |
| 被测产品 SHA | `7580757b91cf13db17097eb3736b9babe8b659a5`（`SCHEMA_VERSION = 62`，`PROTOCOL_VERSION = 19`） |
| Bundle 路径与体积 | `/Users/nineofour/Durio-desktop/.claude/worktrees/slot-1/target/debug/bundle/macos/durio.app`（`597.79 MiB`） |
| `durio-desktop` SHA-256 | `6740e3c32281bc3a8d7ca9b476cf8a7008c385be42e3144b29280f8fa35536ad`（`112,284,416 B`） |
| `durio-supervisor` SHA-256 | `9a11302fee245f6ccd6c8289a2a7c5b680fe3c7b9479c7defa8158669410d83c`（`5,617,920 B`） |
| `gateway/dist/main.mjs` SHA-256 | `09f0249adb76e4393b709fdf3186fdb8edf908ccc259c96297ab1756520d8175`（`12,150,127 B`） |
| `Helpers/node` SHA-256 | `de3c6e171868fd2ad3e6fab731f050536f0c59909b10f4ca872be44674af0a36`（`146,471,056 B`） |
| 隔离数据区 | `/tmp/d178/home/Library/Application Support/app.durio.desktop.dev`（`supervisor.sock` 84 字节 `< SUN_LEN 104`；回环 `fake-upstream-178` 零外网） |
| 外部归档目录与清单校验 | `~/Durio-artifacts/ui-design-178/native/`（25 张高清 PNG、`BUILD.json`、`repos-before.sha256`、`logs/`、`tools/`、`sha256.txt`）；`shasum -a 256 -c sha256.txt` **38/38 OK**（`sha256.txt` SHA-256：`83313915c633ad2491aba8fde6999bb2f9317dfcfffb2665e95ab2e3a88c9c11`） |

### 3.2 S0–S5 实机走查逐项结论与高清截图索引

| 场景 | 结论 | 实机核验结果 | 对应归档截图（`~/Durio-artifacts/ui-design-178/native/screenshots/`） |
| --- | --- | --- | --- |
| **S0 / S1** 顶栏、单行树与归档恢复 | **PASS** | 原生 `1280×820` 窗口健康启动（`Schema 62`、`Gateway protocol 19 connected`、`Seatbelt isolation passed`、`CLT present`）；红绿灯避让、顶栏精确 5 图标、左侧单行 `repo-alpha` 无 4 按钮墙、点击 `⋯` 弹出 `.du-pop` 含「打开项目页 / 置顶 / 重命名 / 归档项目」，可逆归档与从「已归档的项目与会话」恢复通过，紧凑 3 入口底栏无溢出 | `s0-launch-custard.png`, `s1-project-pop-menu.png`, `s1-archive-dialog.png`, `s1-archived-restore.png` |
| **S2** 双主题（Custard / Husk）与工具链 | **PASS** | 设置页零双层套娃卡片、标准 `SettingRow` 与 8px 控件圆角；`淡黄 · Custard` 与 `夜 · Husk` 切换同步 macOS 原生窗口、主工作台、Monaco 与 xterm 配色；工具链扫描发现并确认登记 `/opt/homebrew/bin/node` 与 `npm`；设置并发上限为 `1` 以验证队列弹层 | `s2-settings-custard.png`, `s2-settings-husk.png`, `s2-workbench-husk.png` |
| **S3** 对话流 `RichText`、`ToolGroup`、`RunBar` 上浮队列与圆形 `.du-send` | **PASS** | 合成 `durio-fake:rich-md-178` 渲染段落、无序列表、行内代码与 `ts` 三反引号代码块（一键 `复制 -> 已复制` 实测通过）；`durio-fake:files-project` 真实执行多工具链并折叠为 `ToolGroup`（`写入了 1 个文件，编辑了 1 个文件，读取了 1 个文件，调用了 3 次工具`）且生成 `Change Batch #1`；活跃 Run 空输入呈圆形 `.du-send-stop`，输入字符切换为金色圆形 `.du-send` 并支持实时「追加指示」；并发满 `1/1` 时排入 `queue-alpha-178`，点击单行 `FloatingRunBar` 展开 `.du-runbar-pop` 上浮队列并实测 `取消` 排队项与 `/__fake/release` 正常收尾 | `s3-richtext-husk.png`, `s3-richtext-toolgroup.png`, `s3-active-stop-vs-send.png`, `s3-runbar-pop-queue.png` |
| **S4** 右侧 4 Tab、文件树 `.du-pop`、Monaco、QuickOpen 与终端 | **PASS** | 右侧 4 Tab 实测切换：`改动` 呈现 `.du-change` + 底部 `.du-cp` 检查点时间轴 + Git 分支选择与 `.du-commit`、`验证` 呈现 `.du-vr`、`过程` 呈现运行控制与折叠卡片、`用量` 严格遵循「缺失 ≠ 0」口径；文件树无 8 按钮墙，点击 `⋯` 展开 `.du-pop`（新建/重命名/移动/删除/访达/复制路径/加至上下文）；Monaco 深色打开 `durio-marker.txt`（无冗余顶条、状态栏完整）；`600px` `.du-qo` 清晰居中且 `Esc` 关闭；终端左栏单行 `.du-term-s`（`exit 0`）且右栏 xterm 实渲染 `./scripts/stream-counter.sh 10 0.05` 全部 `TERM_178_LINE_001..010` + `TERM_178_DONE` | `s4-right-changes-cp.png`, `s4-right-verify.png`, `s4-right-process.png`, `s4-right-usage.png`, `s4-editor-terminal.png`, `s4-files-pop-menu.png`, `s4-editor-terminal-bgjob.png`, `s4-quickopen.png` |
| **S5** 独立追踪页、项目页、历史页与干净退出 | **PASS** | 独立追踪页渲染 4 联 `StatTileGroup`、`.du-dt` `DataTable`（4 条真实 Run）与 `440px` `.du-rd` 三分段（`请求与尝试` 含用量汇总与 `AttemptWaterfall` 瀑布、`上下文与工具 7` 含 Turn 上下文估算与 Change Batch 详情、`绑定与规则`），勾选 Run 展开 `内容清理` `#179` `<Dialog role="alertdialog">` 预览与取消；历史搜索页呈现 8px 筛选芯片与胶囊搜索框；项目页呈现 `TS / JS 生态`、语言占比标签与单一 `Verification` 跳转入口；`⌘Q` 触发 `QuitPanel` `.du-dialog` 确认退出后，实测 **0 残留 `durio-desktop`/`durio-supervisor` 进程、0 残留 `.sock`、`exit.marker` 0 字节、SQLite `user_version = 62` / `quick_check = ok`** | `s5-trace-dt-rd.png`, `s5-trace-context-tools.png`, `s5-trace-cleanup-dialog.png`, `s5-history-page.png`, `s5-project-page.png`, `s5-quit-dialog.png` |

---

## 4. 全量自动化门禁与验收对照

| 验收条件（父规格 `#178` / 子票 `#186`） | 状态 | 实证依据 |
| --- | --- | --- |
| 累计冻结边界 `git diff 531fddd38...HEAD`（后端/协议/Tauri/package.json/index.html/tokens.css）为空 | **PASS** | 0 行 diff，`SCHEMA_VERSION = 62`、`PROTOCOL_VERSION = 19` 零变动 |
| `scripts/agent-checks/heavy.sh pnpm check` exit `0` 且既有测试零删减 | **PASS** | 3,058 passed / 0 failed / 27 ignored（Desktop 1,070 + Gateway 77 + Fixtures 155 + Rust 1,756） |
| 轨道 A（Playwright WebKit 多视口 + 双主题量化视觉/几何/安全审计）全组 PASS | **PASS** | 5/5 PASS，`.scratch/checks/186/webkit-acceptance/receipt.json`，`~/Durio-artifacts/ui-design-178/webkit/sha256.txt` 18/18 OK |
| 轨道 B（cmux 原生 macOS `durio.app` S0–S5 实机视觉与交互验收）全项 PASS | **PASS** | S0–S5 全部通过、25 张实机高清截图、`~/Durio-artifacts/ui-design-178/native/sha256.txt` 38/38 OK、干净退出零残留 |
| 双轴独立盲审与洁净验证 | **待 PR `#17` 终审锁定** | 随后在 PR `#17` 精确候选 SHA 上执行独立盲审（0 Blocking）与洁净验证后经 Merge Gate 合入并关闭父规格 `#1` |
