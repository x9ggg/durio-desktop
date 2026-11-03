# 票 60 原生观察：多 Turn、附件快照与重开后的来源回读（2026-11-04）

## 构建与环境

- 代码：分支 `codex/p1-60-turn-context-snapshots` 工作区，内容为 `6c597082` 加上随后以 `9e3b5ce7` 提交的 CRAP／变异整理的大部分；`9e3b5ce7` 与 `cc5a1b06` 中其余的产品改动只有附件合计的等价改写与 `accept_in` 拆分（行为不变），另有 `#[cfg(test)]` 附件上限与测试。
- 构建：`deliveries/50-edit-and-save/scripts/desktop-check.sh build`（前端 build＋`durio-supervisor`＋`durio-desktop --features tauri/custom-protocol`，页面经 `tauri://` 加载）。
  - `target/debug/durio-desktop` SHA-256 `8c1d6ec506cae22c84e8d9f603bc96db1f017aa2da154c61cd445dac31a1f887`
  - `target/debug/durio-supervisor` SHA-256 `341a91ac70276cd6893bad362c8aaa6634275c92350e5231de4826f657db6f8f`
- 隔离 HOME：会话 scratchpad 下 `n60/iso/home`；`desktop-check.sh seed` 经产品打开流程预置当前 Workspace `n60/ws60`（`01a1a2ad-7847-…`），内含 `AGENTS.md`（V1）、`CLAUDE.md`、`package.json`（`packageManager: pnpm@9.1.0`、scripts）、`pnpm-lock.yaml`、`notes.md`（V1）、`src/a.ts`。核心库 v19。
- 模型：`DURIO_MODEL_*` 开发接缝指向本机假上游 `scripts/fake-upstream/serve.mjs`（`127.0.0.1:50587`），合成凭证经环境变量传入。未调用真实模型，未读写 Keychain，未改 TCC、证书或签名。观察后数据区 `grep -rl` 合成凭证 0 命中，`run/` 为空，本 worktree 路径下无 PPID 为 1 的残留进程。
- 工具链：界面「发现工具链」只读发现本机 Homebrew node／npm 后「确认登记所选」（只写隔离数据区）。
- 驱动：cmux-cua 像素点击＋前台键入；GUI 锁取得并释放。

## 观察

| # | 步骤 | 观察 | 证据 |
| --- | --- | --- | --- |
| 1 | 文件树点 `notes.md`，工具栏「加入下一 Turn」 | 发送框出现附件 `notes.md ×`，任务行「新任务：发送后开始新的 Session／Task」 | `60-n01-file-added-to-next-turn.png` |
| 2 | 键入 `first turn about notes` 回车 | Run「已完成 · 第 1 轮」；附件清空；任务行变为「继续任务「first turn about notes」· 这次是第 2 轮」 | `60-n02-turn1-done-composer-continues.png` |
| 3 | 宿主侧把 `notes.md` 改为 V2、`AGENTS.md` 改为 V2；编辑器标签显示「已重新读取 notes.md（外部修改）」。打开 `src/a.ts`，在 Monaco 中点第 1 行行首、shift＋点第 3 行行尾 | 第 1–3 行选中（真实 Monaco 选区） | `60-n03-monaco-selection-lines-1-3.png` |
| 4 | 发送框「加入编辑器选区」 | 附件 `src/a.ts 第 1–3 行 ×` | `60-n04-selection-added-continue-task.png` |
| 5 | 键入 `second turn explain the selection` 回车 | 「已完成 · 第 2 轮」，任务行「这次是第 3 轮」 | `60-n05-turn2-same-task.png` |
| 6 | 假上游实际收到的请求（`/__fake/requests`） | 共 2 次请求（每轮一次，无摘要／压缩等额外请求）。请求 1：system 含 `AGENTS_RULE_V1`、pnpm 与 scripts 事实，不含 `CLAUDE.md`；用户消息带 `notes.md` V1 快照。请求 2：system 含 `AGENTS_RULE_V2`（下一 Run 重读）而不含 V1；历史依次为第 1 轮用户消息（仍是 `NOTES_V1`）、assistant 回复、第 2 轮用户消息（`src/a.ts` 第 1–3 行，版本 `5640256b`） | `upstream-requests-summary.txt` |
| 7 | 核心库只读回读（运行中） | 两个 Run 同一 Task、同一 Session、同一 AgentInstance，各自 Turn；session／task 各 1 行，turn 2 行；`turn_context` 每轮 6 项：AGENTS.md sent（两轮版本不同）、CLAUDE.md notLoaded（原因）、package.json／pnpm-lock.yaml read、projectFacts sent、附件 sent（第 2 轮带行 1–3）；`command_receipt` 2 行 | `core-db-readback-1.txt` |
| 8 | ⌘Q 后以同一 HOME 重启，选中第 1 轮 Run | Trace「Turn 上下文」列出 6 项来源、版本与状态（CLAUDE.md 未加载及原因、清单已读取但未交给模型） | `60-n06-after-restart-turn1-context.png` |
| 9 | 点 AGENTS.md 与 notes.md 的「查看交给模型的内容」 | 从 Blob 读回当时交出的内容：`SYNTHETIC_AGENTS_RULE_V1…`、`SYNTHETIC_NOTES_V1`——磁盘此时已是 V2，已发送的上下文未被改写 | `60-n07-after-restart-snapshots-read-back-v1.png` |

**未在原生界面构造的路径：** 附件读取失败、选区版本过期、门控决定绑定与说明文件缺口只由自动测试覆盖（`turn_context::tests`、`store::turns::tests`、`run_manager::tests::turns`），本次界面没有构造；未保存缓冲门控与 Turn 的绑定在界面中没有走到（发送时没有未保存缓冲）。

## 文件与 SHA-256

| 文件 | SHA-256 |
| --- | --- |
| `60-n01-file-added-to-next-turn.png` | `75c8cabce763a574f793ccd0fecd69321109b3640d5aad2f98ef8d0a07d73687` |
| `60-n02-turn1-done-composer-continues.png` | `b096ea10c01df93b5ee18e672f2fd887a2dc9b6a88fc3bab76661cf6f3f943e3` |
| `60-n03-monaco-selection-lines-1-3.png` | `bb5525c7f20d22d91ad04e13cc791ec28f5f8e9cabf9d6e7c15036a599d5515f` |
| `60-n04-selection-added-continue-task.png` | `f7e139db693c079684215744a9c7f8e9b55b3690f0b6347d3405e7184a78ae5a` |
| `60-n05-turn2-same-task.png` | `ff33ddedc4211422eddab16ada81e6856553f160cb28ae82d300e2ffc73b6f65` |
| `60-n06-after-restart-turn1-context.png` | `8f68aa21a75e5707e15a0b2c1ae34f3a3ddd83eb71b2fdc9b5e0e06c35be253c` |
| `60-n07-after-restart-snapshots-read-back-v1.png` | `036211269898b2f9ea769fe850ec9e9b935d1683619c9e344ef43cf9cfd2c838` |
| `core-db-readback-1.txt` | `d612ee0af37ea452fe0c4efc4d7d232115fbbcbbc1ce3f625bbddec5200ea009` |
| `upstream-requests-summary.txt` | `2e4f895cd4ee9b45de29ebd0cfe768b5ee50b8fee40dab691e71f908585fd9ba` |
| `app-launch1.log` | `50aacbba7db8cd8bf7cffe02102eca6a0b6879ca4e1626e7fe6f1ec3eaf600d8` |
| `app-launch2.log` | `0db52da777c338c82300021470cf50b79c4fe9fc26c2d89548156bcfe8b8160b` |
