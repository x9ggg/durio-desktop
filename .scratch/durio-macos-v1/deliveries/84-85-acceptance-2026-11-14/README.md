# 84／85 集中验收准备（2026-11-14）

票 85 已实现，票 84 已有实现完整保留。用户于 2026-11-14 接受集中验收并明确要求关闭两票、本地提交实现与证据、暂不推送；两票现为本地 `closed／completed`。见 [84 关闭记录](../../issues/84-relay-reason-by-stage-review-followups.md#closeout-record2026-11-14用户接受并本地关闭)、[85 关闭记录](../../issues/85-composer-narrow-buttons.md#closeout-record2026-11-14用户接受并本地关闭)。下文保留准备阶段的步骤、未提交状态与限制，不把历史状态当成当前状态。

**后续原生复核已完成（2026-11-14）：** 用户明确授权后，从本包候选构建并签名新的 A（CDHash `5dc67827fde5759064901d19ce05a4d10840542a`），1100×760 原生布局、任务复选及 Workspace 往返均通过，已正常退出且模型请求计数不变。完整证据见 [84／85 集中原生验收](../native-84-85-2026-11-14/README.md)。下文「未重签／未执行原生」均为准备阶段的历史记录；#84 短刷新窗口仍使用本包的确定性 WebKit 证据。

## 候选与改动

- 分支：`codex/84-relay-reason-by-stage`；起始 HEAD：`7eae4d735e27b43ec97cc4a038e15cd1d487f1a8`（含票 84）。最初 `git status --short` 为空，暂存／未暂存产品差异与任务相关未跟踪文件均为空；[初始状态](initial-status.txt)、[HEAD](initial-head.txt)、[初始产品差异](initial-product.diff)。
- 当前候选为该 HEAD 加 [candidate.patch](candidate.patch)，不是新提交。产品改动仅 `apps/desktop/src/RunsPanel.tsx:290`：两个操作按钮共用样式增加 `shrink-0 whitespace-nowrap`；续作说明沿用原来的 `break-all`，在剩余宽度换行。
- [candidate.json](candidate.json) 固定补丁及相关源码 SHA-256。票 84 的 6 个产品／测试文件与 HEAD 逐字相同。本轮新增夹具、检查回执、截图、票据记录均为任务所有内容。
- 夹具编译产物存于 `/Users/nineofour/Durio-artifacts/2026-11-14/84-85-webkit/`，[artifacts.json](artifacts.json) 保存哈希；仓库只保留夹具源文件、原始检查输出、测量和截图。

## 两票验收矩阵

| 票／项目                                                  | 当前结果      | 证据与适用范围                                                                                                                                                                                                                                                                                                             |
| --------------------------------------------------------- | ------------- | -------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| 84：仅 Model 失败采用中继原因，Adapter 保留 Provider 原因 | 自动化已通过  | 原始 [RED](../../../checks/fu-84-stage-red/receipt.json)／[GREEN](../../../checks/fu-84-stage-green/receipt.json)；本轮项目检查包含 `a_relay_reply_names_the_failure_only_when_the_model_stage_failed`。复用票 81 的真实入口回归。                                                                                         |
| 84：中继原因留存边界注释                                  | 已核对        | `relay.rs` 的字段注释保留未改；源文件哈希见 candidate.json。每个没有走到 Finished 且最后由中继答复的 Run 保留一条短原因，进程退出时释放。                                                                                                                                                                                  |
| 84：受理后、Run 列表刷新前的续作目标                      | WebKit 已通过 | [7/7 收据](../../../checks/fu-85-composer-green/receipt.json) 的最后一项操作真实 RunsPanel：显示「继续刚受理的任务」、「新任务」按钮可用；第二次发送的 `taskId` 为受理的 Task，重置后第三次发送为 null。[截图](../../../checks/fu-85-render-green/accepted-1100.png)。宿主与编辑器为合成边界，未调用真实 Provider。        |
| 84：环境地址带查询串或片段时拒绝                          | 自动化已通过  | 原始 [基线](../../../checks/fu-84-env-query-baseline/receipt.json)／[变异 KILLED](../../../checks/fu-84-env-query-compare.json)；本轮项目检查包含 `an_environment_address_with_a_query_or_fragment_is_reported_when_selected`。                                                                                            |
| 85：1100 宽、长续作说明不挤压按钮                         | WebKit 已通过 | [有效 RED](../../../checks/fu-85-composer-red-2/receipt.json) → [GREEN 7/7](../../../checks/fu-85-composer-green/receipt.json)。说明 4 行，两按钮各 1 行，页面与操作行横向溢出均为 0。[修复前](../../../checks/fu-85-render-red-2/continuing-1100.png)／[修复后](../../../checks/fu-85-render-green/continuing-1100.png)。 |
| 85：新任务状态与既有窄窗回归                              | WebKit 已通过 | 1100 新任务状态的完整几何测量前后相同，复位恢复初始布局；460／400 两状态按钮也保持单行、无横向滚动（原新任务按钮会拆成 2 行，现改善）。未改的审阅卡夹具 [24/24](../../../checks/fu-85-review-green/receipt.json) 覆盖 1100／560／460／400。                                                                                |

## 项目检查与复核

- `scripts/agent-checks/heavy.sh pnpm check`：exit 0，[日志](../../../checks/fu-85-pnpm-check.log)。Rust 1131 passed／0 failed／26 ignored；desktop 431、Gateway 48、scripts 145 全部通过。协议一致性、格式、TypeScript 与 clippy 均通过。忽略项沿用项目原有设置，不把它们计作通过。
- `pnpm --filter @durio/desktop build`：exit 0，[日志](../../../checks/fu-85-desktop-build.log)。Vite 报单个大 chunk 的提示；未为此扩展本票范围。
- `pnpm docs:check`：PASS，检查本轮修改的 README、SYNC 与两张票；[日志](../../../checks/fu-85-docs-check-final.log)。验收包另经显式 Prettier 检查，`git diff --check` 与验收链接核对通过。
- 度量仅针对改动函数：`NextTurnLine` CC 1；未采覆盖率，CRAP 为 N/A。dryer 0.8 前后报告相同；CSS 类字符串没有 mutator AST 站点。真实 RED → GREEN 证明本次布局改动，不把扫描 0 站点称为变异通过。
- 自查：产品改动只有一个共用样式决定；没有变动 Task 选择、发送、附件或 #84 的失败判定。检查暂存、未暂存和本轮未跟踪内容，未发现超出范围的产品变更。本轮不重新开启票 84 已完成的独立评审。
- 首次 composer RED 中，#84 的发送用例因夹具使用 HTTP 来源、缺少 `crypto.randomUUID` 超时。该运行保留；切到完全拦截的 HTTPS 来源后，在产品修改前取得第二份 RED，其中 #84 用例已通过、5 个布局用例按预期失败。仅第二份作为本轮完整 RED。

## 集中接受与原生复核入口

本轮两票的票面自动化／WebKit 证据已经备齐；本材料没有代替用户接受或关闭两票。WebKit 与 Tauri 的 WKWebView 使用同类引擎，但此夹具不是签名 A 的原生运行。

如集中验收同时包含签名 A 原生观察，按以下顺序在同一个新 A 上完成，避免两次构建：

1. 先核对 candidate.json 与工作区内容，沿用 [已验证的 A 构建流程](../final-a38eaf6b-2026-11-10/README.md) 和 74／76 的候选绑定。冻结本轮源码，记录 bundle 哈希、签名身份和 CDHash；既有 `a38eaf6b` 不含 84／85，不能作为本轮候选。
2. 将窗口设为 1100 宽，打开有长任务说明的 Workspace，选择该任务的 Run。截图和 AX 文本同时确认两个按钮各自单行、说明自行换行、发送区没有横向滚动。
3. 点击「新任务」，确认新任务说明、按钮状态和布局；再次选中长任务，确认恢复续作。切换 Workspace 再切回作为票 77 的轻量回归。
4. 460／400 的审阅卡和发送区可作补充观察；本票的固定宽度测量由上述 WebKit 证据承担。
5. #84 的列表刷新窗口已经由受控 WebKit 夹具确定性验证。正常原生运行未必能看见此短窗口，不把未捕获的画面判为失败，也不以旧包或未经控制的模型请求补证。

本轮未制作／签名／启动新 A，未使用真实模型、Keychain 或 TCC 操作。原生部分待绑定新 A 后记录；本次请求的集中验收准备不包含这些操作的完成声明。

## 复现 WebKit 检查

使用本机现有依赖，不需要下载或真实网络请求。输出目录须为新的仓库外目录，证据目录也须为新目录：

```sh
export PLAYWRIGHT_CORE=/Users/nineofour/.npm/_npx/31e32ef8478fbf80/node_modules/playwright-core/index.mjs
export WEBKIT_EXECUTABLE=/Users/nineofour/Library/Caches/ms-playwright/webkit-2359/pw_run.sh
export LAYOUT_OUT="$(mktemp -d /Users/nineofour/Durio-artifacts/84-85-webkit-XXXXXX)"
pnpm check:evidence run .scratch/checks/fu-85-plans/composer-green.json .scratch/checks/fu-85-composer-recheck
export LAYOUT_OUT="$(mktemp -d /Users/nineofour/Durio-artifacts/84-85-review-XXXXXX)"
pnpm check:evidence run .scratch/checks/fu-85-plans/review-green.json .scratch/checks/fu-85-review-recheck
```

工具版本与原始 inputs 哈希在各 receipt.json 中；WebKit 为本机 2359，playwright-core 来自外部缓存。若这些依赖或源码改变，应重新核对适用性。

## 本轮动作记录

1. 读取本地票 84／85、检查与环境约定；核对初始 clean 状态和 84 的提交，保留当前分支继续工作。
2. 复用审阅卡夹具的 Vite／WebKit 入口，新增真实 RunsPanel 夹具；修正安全来源后保存布局行为 RED。
3. 只改按钮样式，保存 7/7 GREEN 与截图；核对 1100 新任务几何不变，补齐 84 的受理窗口发送证据。
4. 重跑既有审阅卡夹具、前端构建与项目检查；运行适用度量工具，检查最终差异。
5. 更新两票、README 与 SYNC，准备同一候选的集中验收表；状态保持 open。
