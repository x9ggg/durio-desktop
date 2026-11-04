# 票 67 原生观察：Verification 面板、真实 npm 在 Seatbelt 内运行计划检查（2026-11-04）

## 构建与环境

- 代码：提交 `3ad220b9`。构建 `deliveries/50-edit-and-save/scripts/desktop-check.sh build`（页面经 `tauri://` 加载）；`target/debug/durio-desktop` SHA-256 `0bc7e28279d205b1cc4d4c730d20399cdea96de509f22c0536da232d0a5505ec`，`target/debug/durio-supervisor` `432e20758a86a4ead4800ce6a5eb2ed92d4fb1b284962e153a488da0ecb2a4f6`。ad-hoc debug 构建，不代表 Tier A（票 74）。
- 隔离 HOME：会话 scratchpad 下 `n67/iso/home`；`desktop-check.sh seed` 经产品打开流程预置 Workspace `n67/ws67`：`package.json`（`test: sh durio-check.sh`、`lint: sh durio-lint.sh`）、`package-lock.json`、`README.md`（提到 `npm test` 与不存在的 `npm run e2e`）、`AGENTS.md`（`Always run npm run lint after edits.`）、`durio-check.sh`（输出 1 个失败的 TAP 报告并带 `at src/a.js:2:3`，exit 1）、`src/a.js`。
- 模型：`DURIO_MODEL_*` 开发接缝指向本机假上游 `scripts/fake-upstream/serve.mjs`（`127.0.0.1:63128`，场景 `verify-npm` 提出 `npm run test`），合成凭证经环境变量传入。未调用真实模型，未读写 Keychain，未改 TCC、证书或签名。结束后数据区 `grep -rl` 合成凭证 0 命中，`run/` 为空；假上游经 TaskStop 结束，应用 ⌘Q 退出。
- 工具链：界面「发现工具链」只读发现本机 Homebrew node 26.8.2／npm 后勾选两项「确认登记所选」（只写隔离数据区）。
- 驱动：cmux-cua 像素点击与前台键入（这个 WebView 的 AX 树很大，只取截图）；GUI 锁 16:00 取得，观察结束后释放。

## 观察

| # | 步骤 | 观察 | 证据 |
| --- | --- | --- | --- |
| 1 | 发送 `Keep todo items after reload durio-fake:verify-npm` | 受理时宿主发现计划 v1；Pi 经 bash 提出 `npm run test`，真实 npm 由执行监督器在 Seatbelt 内运行项目脚本，ToolCall `exited 1`、执行者 `executionSupervisor`；宿主记下检查证据：`script:test`／必需、cwd 为 Workspace、被测输入 7 个文件、结果 `assertionFailed`（1 个用例失败，Tap，共 2）、结论 `failed`、问题 `src/a.js:2:3` | `core-db-after.txt`、`app-launch.log` |
| 2 | 查看 Verification 面板 | 标题「Task 01a1a5b0 · 计划 v1（受理 Turn 时由宿主发现）」；需求条目必需、没有命令、来源为 Turn 1 输入，显示「未验证 · 需要需求审阅或用户验收；exit 0 不证明需求覆盖」；测试条目 `npm run test` 来源 `package.json:4 @e8a2fab0` 与 `README.md:3 @271d954d`，证据「失败 · 断言失败或规则违反…」及退出码、计划版本、Run、ToolCall、被测输入；Lint 因 `AGENTS.md:1` 提为必需；README 提到而 package.json 没有的 e2e 记为排除（来源分歧，不执行）；选择栏如实显示「未选：最近一个 Run 没有改动」（该 Run 只运行了检查） | `67-n01-plan-and-evidence.png`、`67-n02-items-and-problems.png` |
| 3 | Lint 一项填改用的命令与理由，点「调整」 | 计划成为 v2（`adjusted`／`script:lint`／理由），条目显示「v2 用户调整：必需，命令 …（use the strict lint mode）」，没有审批步骤。macOS 文本替换把键入的 `--strict` 改成了 `—strict`，记下的命令即界面实际提交的文本 | `67-n03-adjusted.png`、`core-db-after.txt` |
| 4 | 问题面板 | 「问题 · 验证输出（1）」：`src/a.js:2:3 ［测试 · npm run test · 被测版本 fbfbcf15 · 当前］` | `67-n04-problem-current.png` |
| 5 | 在 Workspace 外部改写 `src/a.js` | 文件监听触发重读：徽标变为（0），条目标为「文件其后已变（过期）」 | `67-n05-problem-stale.png` |

**未在原生界面构造的路径：** 未保存缓冲（`unsaved`）、检查期间输入变化、零测试／必需 skip／缺输出／基础设施失败的显示、点击问题条目定位到编辑器、排除与降级的必需性下拉（原生 `<select>`）只由自动测试覆盖（`verificationView.test.ts`、`run_manager::tests::verification`、`verification::tests`）。

## 文件与 SHA-256

| 文件 | SHA-256 |
| --- | --- |
| `67-n01-plan-and-evidence.png` | `ecb4e638beb5ce9ef73caf4f02f7a052a4d6d1704ff125e4bc9c45e5a0ea5f9f` |
| `67-n02-items-and-problems.png` | `c111537fea5e4ad33515d66609eb5b9e2084ae8bcafb76293fe1e5cd6f76bf13` |
| `67-n03-adjusted.png` | `f31a42d559fcab0f92ad7d98519cd7cb1cc923f272d9826b519b4b141c79bb5d` |
| `67-n04-problem-current.png` | `58b952ded3883ee112cee2c348c6b3f35cd425bd3bffe58f56174b0936d35f51` |
| `67-n05-problem-stale.png` | `a051c71c6e93f06abc13fa51ecfde4e92c2d6f8682d13fdcb2bd67c7e013d31f` |
| `app-launch.log` | `50dbec35b52321357517833eaa8f3a9efc71b72ec3f3500284e3e5bc942a3d63` |
| `core-db-after.txt` | `3d0c65e452cd4fe4f7162caad560bc6f5f3686d4a5d0a6843f11a5748b9317b0` |
