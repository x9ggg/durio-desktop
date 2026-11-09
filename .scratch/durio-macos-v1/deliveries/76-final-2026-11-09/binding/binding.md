# 76 最终候选样本：绑定（E0，2026-11-09 11:25Z 冻结，执行中不改）

方案：INT `9c8d8c95` 的 `deliveries/76-p1-stage-acceptance/plan/README.md` 与 `p1-native-final-2026-11-09/P76-PLAN.md`（追记 1–4）。原始记录见 `capture/`（`capture-binding.sh` 在 INT 只读运行，HEAD 9c8d8c95、clean）。

| 编号 | 值 | 来源 |
| --- | --- | --- |
| B1 | 候选 INT `9c8d8c95c0e5fd236c0c636b98ba9f97920a6e36`（tree `96ff0951…`，clean）；产品字节与 `7c6fdd20` 相同 | `capture/repo.txt`；协调者日志 152；r3-final README |
| B2 | A：`/Users/nineofour/Durio-artifacts/2026-11-09/final-9c8d8c95/signed/a/durio.app`；B：同目录 `b/durio.app`（K2/T1 用） | r3-final |
| B3 | A 主可执行 `durio-desktop` 签后 sha256 `715ef6ff132fa01f8e90e2e6157a9edf972702668dd7a6823cc8e2ce748bd3cf`；全清单 sha256 `0ccd2f46c75714e5f0f09cf42435ccaee1f47fcf5bb299886565f1120fbeb746` | `capture/bundle.txt`、`bundle-manifest.txt` |
| B4 | A CDHash `5dfe72ac668e2930a04a50747f1a13c768926c37`，B CDHash `5656207c71ac1d9a5c340483c95670225c1df6ee`；Authority `Apple Development: tzp960806@outlook.com (5KXW2QU399)`（SHA-1 97D3EFB6…）；identifier `app.durio.desktop.dev`；Team `4WSZ5T33CY`；DR 锚定 Apple generic＋leaf CN；`verify --deep --strict` 0。与 A′（k2ad，`bec636f2…`）同身份、同 Team | `capture/codesign.txt`；每次启动前复核见 `real-run/log.md` |
| B5 | 随包 Node v26.13.0；Codex 0.166.0；Gateway adapter 0.1.0；Pi SDK `@earendil-works/pi-coding-agent` 1.4.0 | r3-final B3 |
| B6 | 控制侧 Pi SDK → 本机中继 → OpenDesign（OpenAI Responses），Base URL `https://amr-link.open-design.ai/v1` | 用户；R2 设置页（设置修订 1） |
| B7 | model ID `deepseek-v4.1-flash`；设置修订 1 | 同上 |
| B8 | 登录钥匙串 service `app.durio.desktop.dev.model-service`，account `opendesign-p1`（由 A′ 创建，Team 4WSZ5T33CY；Keychain 验收路径，不用 env 文件） | R7/R2 交付 §7 |
| B9 | node `/opt/homebrew/bin/node`→Cellar 26.8.2；npm（npm-cli.js）；pnpm corepack shim（未运行）。数据区已有上轮登记，以产品界面工具链核对为准 | `capture/toolchain.txt` |
| B10 | 执行后记录 | — |
| B11 | `/Users/nineofour/Durio-artifacts/2026-11-09/76-ws-final`：11:23Z 新建（事先确认不存在），空，`git: none`；不在 iCloud、不在 TCC 受保护目录 | `capture/workspace.txt` |
| B12 | 默认数据区 `~/Library/Application Support/app.durio.desktop.dev/`（R7 新建的 v40 区，含上轮 76 记录）；执行前完整副本 `/Users/nineofour/Durio-artifacts/2026-11-09/76-final-data-before`（114 个文件逐文件 SHA 一致，socket 不复制，已去写权限）；执行前计数 Run 1／ModelRequest 31／Attempt 31／ToolCall 42（`counts-before.txt`）。只追加，不清空、不恢复 | `capture/data-area.txt`、`data-before.sha256`、`backup.sha256` |
| B13 | `pnpm check`：复用 r3-final 在 9c8d8c95 上的普通 hook（Rust 1122/0/26，desktop 423，gateway 48，scripts 142）。本轮未新跑 | r3-final §1 |
| B14 | 外部浏览器：Google Chrome（claude-in-chrome 驱动），版本在 S8 记录 | — |
| B15 | 见下 | 协调者日志 85–155 |
| B16 | 截至 INT 9c8d8c95：open 为 50、51、62、63、64、67、68、74、75、76（及父 47）；其余 48–73 closed。**E0 前置「74、75 及全部子票关闭」不满足** → 依赖子票关闭的行保持「未验证」，按方案继续 | `issues/*.md` State 行 |

## B15 授权原文（用户在聊天中给出，经协调者转述）

- R1：「授权 R1」；参数「按建议值」（截止 2026-11-09 23:59 Asia/Shanghai，只允许产品策略内自动重试：暂态 ≤2 次/逻辑调用、总 deadline 20 分钟，不手动重发，Run 失败后不另建空目录重生成）；其后用户撤销次数上限，原话「请求无上限限制，attempt也是」（日志 140），截止与重试边界不变。B6/B7 由用户给出。
- R2：「授权 R2」（已完成）。R7：「授权 R7」「继续 R7」，「归档分叉，用全新数据区（推荐）」（已完成）。
- R3：「授权 R3，开始签名」「先用 Apple Development 试一轮」「改用 Apple Development（推荐）」（已完成，最终 A/B 见 r3-final）。
- K2、T1：「授权 K2 和 T1」。R6、R8、R9：「授权 R6、R8、R9」。R5：「授权 R5」（用户亲手，本执行者不做）。
- R4：默认不做（Workspace 在非保护位置）。

## 样本

`sample-input.txt` sha256 `6851c40e684828518f6b774fa8d4cc2c647b934bb88bc92fd3ad9ef1a3a23616`（97 字符），与方案 §1.3 原文及上轮冻结文件逐字一致，已去写权限。

## B15 追记（执行中，只追加）

- 11:30:37Z 第 1 轮（Run `01a1c00f-ffc8-77ff-9190-39bc4e213da8`）第 16 次 ModelRequest 遇上游 HTTP 520，Run failed/model，按产品策略不重试（relay 只在连接未建立时重试）。记为首个失败，保留原样。
- 用户裁定（经协调者转述）：「允许在同一 Task 续作（推荐）」。条件：发一句续作作为第 2 轮；不重发失败请求、不另起空目录；续作请求照常计数；第 2 轮若再遇上游 5xx 不再续作，对应步骤记「未验证（上游故障）」后继续。
