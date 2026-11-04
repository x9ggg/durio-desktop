# 票 68 原生观察：VerifyReport、证据失效、带缺口结束与修复预算（2026-11-04／05）

## 构建与环境

- 代码：提交 `2f4ebc90`。构建 `deliveries/50-edit-and-save/scripts/desktop-check.sh build`（页面经 `tauri://` 加载）；`target/debug/durio-desktop` SHA-256 `5f570f4a60a7309e066f1f37c08c4809fa00b7166d106be5c6d37affd8714d9c`，`target/debug/durio-supervisor` `13fe8cb302e28ee9d33929b3cf28eccc04dc471f9ebb3e600aaf87d09b6db800`。ad-hoc debug 构建，不代表 Tier A（票 74）。
- 隔离 HOME：会话 scratchpad 下 `n68/iso/home`；`desktop-check.sh seed` 经产品打开流程预置 Workspace `n68/ws68`：`package.json`（`test: sh durio-check.sh`）、`package-lock.json`、`src/a.js`、`durio-check.sh`（`src/a.js` 不含 FIXED 时输出 1 个失败的 TAP 报告并带 `at src/a.js:1:1`，exit 1）。核心库 v27（含本票迁移）。
- 模型：`DURIO_MODEL_*` 开发接缝指向本机假上游 `scripts/fake-upstream/serve.mjs`（场景 `verify-npm` 提出 `npm run test`），合成凭证经环境变量传入。未调用真实模型，未读写 Keychain，未改 TCC、证书或签名。结束后隔离 HOME 中 `grep -rl` 合成凭证 0 命中、`run/` 为空，`app-launch.log` 0 命中；应用 ⌘Q 退出，假上游按 PID 结束。
- 工具链：界面「发现工具链」只读发现本机 Homebrew node／npm，勾选两项「确认登记所选」（只写隔离数据区）。
- 驱动：cmux-cua 像素点击与前台键入，只取截图；GUI 锁 23:59 取得，00:07 释放。

## 观察

| # | 步骤 | 观察 | 证据 |
| --- | --- | --- | --- |
| 1 | 发送 `Keep todo items after reload durio-fake:verify-npm` | Run completed；Pi 经 bash 提出 `npm run test`，真实 npm 由执行监督器在 Seatbelt 内运行，ToolCall `exited 1`（`executionSupervisor`），证据 `script:test` 必需、`assertionFailed`、`failed`。VerifyReport 区与 Run 结束、改动审阅分开：标题「VerifyReport（计划 v1）：有必需条件失败，未完成」，「未通过的必需条件：requirement、script:test」，需求条目「未验证 待需求审阅或用户验收」，测试条目「失败 ToolCall … 的结果「断言失败…」：被测输入、方法与工具链未变，仍适用」，并显示「不会重跑：durio 没有运行这一检查：这一检查在相同的被测输入、方法与工具链上已经得出…。下一步：先修改相关输入，再复验」；修复「已用 0／3 轮 · 0／30 分钟 · 1／20 次 ModelRequest」；三个决定表单 | `68-n01-report-failed.png`、`core-db-after.txt` |
| 2 | 在 durio 之外改写 `src/a.js`（相当于两次 Run 之间的用户保存） | 文件监听触发重读：标题变为「有必需条件未验证，未完成」，测试条目「未验证 最近的证据（ToolCall …）已不适用于当前对象，需要重新检查」「证据已失效：相关输入已变：文件 src/a.js」，不再显示「不会重跑」；同一页计划条目仍为「未选：最近一个 Run 没有改动」（票 67 的选择只看 Change Batch，完成判断以清单兜住） | `68-n02-stale-after-save.png` |
| 3 | 在「带缺口结束任务」填理由并提交 | 记录「用户带缺口结束（计划 v1，当时结论：未验证；理由：…）。缺口：requirement、script:test。这不是 Verification 通过，也不豁免 durio 的阶段门槛。」，VerifyReport 标题不变。前台键入时第一个字符被聚焦点击吞掉，记下的理由是界面实际提交的 `hip the demo, tests later` | `68-n03-ended-with-gaps.png`、`core-db-after.txt` |
| 4 | 在「延长修复预算」填理由并提交 | 修复行变为「已用 0／6 轮 · 2／60 分钟 · 1／40 次 ModelRequest」，并列出「用户延长 +3 轮／+30 分钟／+20 次 ModelRequest：the fix is known now」 | `68-n04-extended.png`、`core-db-after.txt` |

**未在原生界面构造的路径：** 修复停点（相同输入复检与无进展复验被拦、跨 Turn 不重置）、恢复后失效、需求确认后的完整通过只由自动测试覆盖（端到端 `run_manager::tests::verification` 的 3 个票 68 用例使用真实 Pi、Gateway、执行监督器与 Seatbelt）。

## 文件与 SHA-256

| 文件 | SHA-256 |
| --- | --- |
| `68-n01-report-failed.png` | `a3e479ffd8fccb272b8cf8dccfea46907e28530c2161a06ea9632e5a62377111` |
| `68-n02-stale-after-save.png` | `d4a05a2072e336cf3ea80e8bec5077f9863d675d119bdf56381c2cb8dd69757b` |
| `68-n03-ended-with-gaps.png` | `d9b19bfc4675f9c5b015398167b5bfd13c3035a2d6a95cfff08a258017ff331f` |
| `68-n04-extended.png` | `4ba887f7659059deb5e19e1465439a759726663b47db45d0494b9f4d5716f5ae` |
| `app-launch.log` | `67d5a9d07cfaeb382d06cf7e91a30303e09e30f538adcab5faaf8a6a9a0df2fb` |
| `core-db-after.txt` | `1c3d121dd947c363806910072a82e6f786273d7e6af99349af96c918eba2d927` |
