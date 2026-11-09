# 76 Tier A 固定样本：绑定（E0，2026-11-09 09:54Z 冻结，执行中不改）

方案：INT `fa7a15fb` 的 `deliveries/76-p1-stage-acceptance/plan/README.md` 与 `p1-native-final-2026-11-09/P76-PLAN.md`。原始记录见 `capture/`（capture-binding.sh 在 INT 只读运行）。

| 编号 | 值 | 来源 |
| --- | --- | --- |
| B1 | 候选 INT `fa7a15fb2afd37440cff05fa01c1e40c523dbc60`（clean）；产品代码 `d347ecbae70087906297091a855185b4bebc378e`：`git diff d347ecba fa7a15fb -- . ':!.scratch' ':!docs'` 只有 GLOSSARY.md 措辞 | `capture/repo.txt`，协调者日志 97/100/124 |
| B2 | `/Users/nineofour/Durio-artifacts/2026-11-09/k2ad/a/durio.app`（A′） | 追记 3 |
| B3 | 主可执行 `durio-desktop` sha256 `ea1d5470a7e03db4185ffb9b299bd6094cdd664ff863a769c92e86e7764a395d`；全清单 sha256 `997eb976b5c83bbe438c960cc1fceec85d30f1e139c7813910e0d8d657f86e30` | `capture/bundle.txt`、`bundle-manifest.txt` |
| B4 | CDHash `bec636f2375a8b3fa6b0d369831b0a233a799ffa`；Authority `Apple Development: tzp960806@outlook.com (5KXW2QU399)`；identifier `app.durio.desktop.dev`；Team `4WSZ5T33CY`；DR 锚定 Apple generic＋leaf CN；`verify --deep --strict` 0 | `capture/codesign.txt`、`dr-entitlements.txt` |
| B5 | 随包 Node v26.13.0；Codex 0.166.0；Gateway adapter 0.1.0；Pi SDK `@earendil-works/pi-coding-agent` 1.4.0 | `capture/runtime-sources.json`、`gateway-build.json` |
| B6 | 控制侧 Pi SDK → 本机中继 → OpenDesign（OpenAI Responses），Base URL `https://amr-link.open-design.ai/v1` | 用户（追记 3）；R2 设置页 |
| B7 | model ID `deepseek-v4.1-flash`；设置修订 1 | 同上 |
| B8 | 登录钥匙串 service `app.durio.desktop.dev.model-service`，account `opendesign-p1`（Keychain 验收路径，不用 env 文件） | R7/R2 交付 §7 |
| B9 | node `/opt/homebrew/bin/node`→Cellar node 26.8.2（v26.8.2）；npm 11.19.1（npm-cli.js）；pnpm `/opt/homebrew/bin/pnpm`→corepack `dist/pnpm.js`（corepack shim，未运行）；corepack 同目录。登记以产品界面为准，见 S2 | `capture/toolchain*.txt` |
| B10 | 执行后记录 | — |
| B11 | `/Users/nineofour/Durio-artifacts/2026-11-09/76-ws`：17:54 新建，空，`git: none`；不在 iCloud（~/Durio-artifacts 不属于桌面与文稿）、不在 TCC 受保护目录 | `capture/workspace.txt` |
| B12 | `~/Library/Application Support/app.durio.desktop.dev/`：v40 新区（R7），user_version 40；执行前完整副本 `/Users/nineofour/Durio-artifacts/2026-11-09/76-data-before`（只读，SHA 逐文件一致，socket 不复制） | `capture/data-before.sha256`、`data-area.txt` |
| B13 | `pnpm check`：复用产品 `d347ecba` 的 hook 记录（Rust 1122/0/26，desktop 421，gateway 48，scripts 142；74 布局修复交回与 merger e13d6f6b）。本轮未新跑 | 协调者日志 97、100 |
| B14 | 外部浏览器：Google Chrome（经 claude-in-chrome 扩展驱动），版本在 S8 记录 | — |
| B15 | 见下 | 协调者日志 85–90、114–130；P76-PLAN 追记 2/3 |
| B16 | 截至 INT fa7a15fb：open 为 62、63、68、74、75、76（及父 47）；其余 48–73 closed。**E0 前置「74、75 及全部子票关闭」不满足** → 依赖子票关闭的行保持「未验证」，按方案继续 | `issues/*.md` State 行 |

## B15 授权原文（用户在聊天中给出，经协调者转述）

- R1：「授权 R1」；参数「按建议值」：ModelRequest ≤30、实际发送 Attempt ≤40（产品自动重试与断网计入），截止 2026-11-09 23:59 Asia/Shanghai，只允许产品策略内自动重试（暂态 ≤2 次/逻辑调用，总 deadline 20 分钟），不手动重发，Run 失败后不另建空目录重生成；未给费用上限。B6/B7 由用户给出。
- R2：「授权 R2」（已完成，R7/R2 交付）。R7：「授权 R7」「继续 R7」，用户选择「归档分叉，用全新数据区（推荐）」（已完成）。
- R3：「授权 R3，开始签名」，后「先用 Apple Development 试一轮」「改用 Apple Development（推荐）」（已完成）。
- R6、R8、R9：「授权 R6、R8、R9」。R5：「授权 R5」（用户亲手，本执行者不做）。
- R4：默认不做（Workspace 在非保护位置）。

## 样本

`sample-input.txt` sha256 `6851c40e684828518f6b774fa8d4cc2c647b934bb88bc92fd3ad9ef1a3a23616`，与方案 §1.3 原文逐字比对一致，已去写权限。

## B15 追记（执行后，只追加）

- R1 实际：ModelRequest 31 / Attempt 31。**上限 30，实际 31，越线 1**：第 31 次请求在点击「停止」前约 8 秒受理、2 秒前完成（10:14:16Z 发出，停止点击 10:14:24Z）。停止后 Run=failed/aborted 由该操作造成，不是产品缺陷。此后 0 次模型请求（协调者转达用户约束：不得再发 ModelRequest）。
- Workspace 经「打开请求」（`open -a`，单实例转交）进入，非系统面板选择（协调者指示）。
