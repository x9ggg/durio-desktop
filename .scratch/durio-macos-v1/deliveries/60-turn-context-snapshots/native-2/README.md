# 票 60 原生补证：合并构建上的复核与脏缓冲门控绑定（2026-11-04）

## 为什么补证

`native/` 的观察用的是 `9e3b5ce7` 之前的工作区构建。之后 `9e3b5ce7` 与 `cc5a1b06` 改了 15 个文件（含 `apps/desktop/src/turnContextView.ts`、`store/runs.rs`），与 58 的实质合并 `b07e85f3` 又修正了 `store/runs.rs` `SUMMARY_SELECT` 的列偏移，并在 RunsPanel 中合并了暂停控件、Turn 上下文卡与审批卡。因此本次在合并后的构建上重验这些观察。验收 ④ 的「门控决定随 Turn 提交并绑定」此前没有在原生界面走到，本次补上。本次只做原生证据，没有改产品代码。

## 构建与环境

- 代码：worktree `/Users/nineofour/.codex/worktrees/durio-p1-native-60/Durio-desktop`，分支 `codex/p1-native-60`，HEAD `7767e7fdbfe1d4bf841cfa22db9079091a98b532`（集成分支，已含 57、58、60 的合并），构建时工作区干净。
- 构建：`deliveries/50-edit-and-save/scripts/desktop-check.sh build`。包含前端 `tsc && vite build`、`durio-supervisor`，以及 `durio-desktop --features tauri/custom-protocol`（页面经 `tauri://` 加载），退出码 0。之后的 `seed` 会跑测试编译，跑完后复核两个二进制的哈希，均未变化。
  - `target/debug/durio-desktop` SHA-256 `8270d503dc8b10a772a6d196a7ecc034269d4e76a3736c34032e96663a41a4a6`
  - `target/debug/durio-supervisor` SHA-256 `978f5ca9b29a5294b982ede80d5541cbe341c07b14314cdfb28d34288de0d718`
- 隔离 HOME：会话 scratchpad 下的 `n60b/iso/home`，`desktop-check.sh seed` 经产品打开流程预置当前 Workspace `n60b/ws`（`01a1a2dd-e92c-7503-8afa-2b1015c5a2be`），核心库 v21。合成 Workspace 内容如下：
  - `AGENTS.md`：V1 `SYNTHETIC_AGENTS_RULE_V1…`
  - `CLAUDE.md`：`SYNTHETIC_CLAUDE_RULE…`
  - `package.json`：`packageManager: pnpm@9.1.0`、`scripts.test`
  - `pnpm-lock.yaml`
  - `notes.md`：`SYNTHETIC_NOTES_DISK_V1`
  - `extra.md`
  - `src/a.ts`
- 模型：`DURIO_MODEL_*` 开发接缝指向本机假上游 `scripts/fake-upstream/serve.mjs`，监听端口 0，实际分到 `127.0.0.1:64930`，PID 59406，结束时按 PID 停止。合成凭证经环境变量 `SYNTH_N60B_KEY` 传入。
- 本次没有调用真实模型，没有读写 Keychain，没有改 TCC、证书或签名。
- 工具链：在界面中「发现工具链」，只读发现本机 Homebrew node 与 pnpm 后「确认登记所选」，只写隔离数据区。第 3 轮的 shell 命令需要这一步。
- 驱动：cmux-cua，用前台像素点击与前台键入，AX 快照只取截图。GUI 锁已取得并释放。机器负载很高（load average 41→98，另有 agent 在跑 58 的负载诊断）。各步骤都没有出现计时问题。

## 观察

| # | 步骤 | 观察 | 证据 |
| --- | --- | --- | --- |
| 1 | 文件树点 `notes.md` 后点「加入下一 Turn」；在 Monaco 第 1 行末键入 ` BUFFER_EDIT_SAVE_GATE`，不保存 | 编辑器状态为「未保存 · 依据磁盘版本 017eefd6」。发送框显示附件 `notes.md ×`，任务行为「新任务」 | `n2-00-notes-attached-dirty-before-send.png` |
| 2 | 键入 `turn one save gate` 后点「发送」 | 出现门控对话框「这些文件有未保存的修改…」，列出 `notes.md`，提供取消、只用磁盘版发送、全部保存后发送三个选项。此时假上游请求为 0，`run` 为 0 行，`buffer_decision` 为 0 行 | `n2-01-save-gate-dialog.png` |
| 3 | 选「全部保存后发送」 | 文件先落盘（`59ee6043`，内容含 `BUFFER_EDIT_SAVE_GATE`），随后 Run「已完成 · 第 1 轮」，任务行变为「继续任务「turn one save gate」· 这次是第 2 轮」。`buffer_decision` 中 `save` 一行的 `turn_id` 等于第 1 轮的 Turn。快照 `notes.md` 为 `59ee6043`，即保存后的内容。请求 1 的用户消息带这份内容 | `n2-02-turn1-done-composer-continues.png`、`core-db-readback-1.txt`、`upstream-requests-summary.txt` |
| 4 | 再把 `notes.md` 加入下一 Turn，并在第 2 行键入 `UNSAVED_DISKONLY_EDIT`，不保存。展开 `src` 打开 `a.ts`，在 Monaco 中点第 1 行行首、shift＋点第 3 行行尾，然后点「加入编辑器选区」 | 第 1–3 行确为真实 Monaco 选区。附件为 `notes.md ×` 与 `src/a.ts 第 1–3 行 ×` | `n2-03-monaco-selection-and-dirty-notes.png` |
| 5 | 键入 `turn two disk only gate`，点发送后在门控中选「取消」 | 对话框关闭，输入与两个附件保留，界面没有新 Run，假上游请求仍为 1。`buffer_decision` 增加一行 `cancel`，`turn_id` 为空。turn 与 run 各 1 行，没有增加 | `n2-04-gate-before-cancel.png`、`n2-05-after-cancel-nothing-sent.png` |
| 6 | 再次发送，选「只用磁盘版发送」 | Run「已完成 · 第 2 轮」，任务行显示「这次是第 3 轮」。`buffer_decision` 中 `diskOnly` 一行的 `turn_id` 等于第 2 轮的 Turn。快照 `notes.md` 仍是磁盘版 `59ee6043`。`UNSAVED_DISKONLY_EDIT` 没有出现在任何请求中。选区快照为 `src/a.ts` 行 1–3（文件版本 `72ed6ef0`，Blob `762c16d8`） | `n2-05b-turn2-sent-composer-turn3.png`、`core-db-readback-1.txt`、`upstream-requests-summary.txt` |
| 7 | 失败路径：文件树点 `extra.md` 后点「加入下一 Turn」，宿主侧随后 `rm extra.md`。键入 `turn with a missing attachment` 发送，在门控中选「只用磁盘版发送」 | 发送框下方显示红字「附件 extra.md 不存在」，输入与附件保留，没有新 Run，界面不显示已发送。假上游请求仍为 2，该输入与 `SYNTHETIC_EXTRA_V1` 都没有出现在任何请求中。这次门控登记的 `diskOnly` 决定 `turn_id` 为空，没有绑定。`command_receipt` 中没有这次提交 | `n2-06-missing-attachment-refused.png`、`core-db-readback-1.txt`、`upstream-requests-summary.txt` |
| 8 | 宿主侧把 `AGENTS.md` 改为 V2。移除附件并改输入为 `turn three durio-fake:pause-gated`，发送时门控选「只用磁盘版发送」。Run 运行中，选中它并点「暂停」 | Run 列表依次为「正在暂停 · 第 3 轮 · turn three…」「已完成 · 第 2 轮 · turn two…」「已完成 · 第 1 轮 · turn one…」，暂停卡给出「继续」、「暂停已受理」与「暂停 · 已生效」。同时刻 `SUMMARY_SELECT` 同构查询的 `turn_seq` 为 1/2/3，`task_id` 与 `session_id` 三行相同，`turn_id` 各不相同，只有第 3 行 `open_pause` 有值（`paused_at` 为空），列与界面一致，没有错位 | `n2-07a-turn3-running-pause-button.png`、`n2-07-pausing-run-list-turn3.png`、`core-db-summary-while-pausing.txt` |
| 9 | 宿主侧创建 `durio-go`，在途命令写文件后自然结束 | 状态变为「已暂停 · 第 3 轮」，`paused_at` 已写入。同一 Trace 中，暂停卡（已暂停、继续、历史）与「Turn 上下文」卡同时出现：门控说明为「只用磁盘版发送，未保存的修改没有包含在内」；AGENTS.md 版本 `d8587dc3`（V2，本 Run 重读）；CLAUDE.md 未加载并给出原因 | `n2-08-paused-run-list.png`、`n2-09-paused-controls-and-turn-context-card.png` |
| 10 | 点「继续」 | 显示「已继续：核对通过，原 Run 继续推进」，Run「已完成 · 第 3 轮」，输出 `SYNTHETIC_PAUSE_RESUMED`。`run_pause.end_kind = resumed`，`run_control` 有 pause 与 resume 两行，均为 `applied` | `n2-10-resumed-completed.png`、`core-db-readback-2.txt` |
| 11 | 假上游实际请求 | 共 4 次请求：每个普通轮次 1 次，第 3 轮 2 次（提出工具调用、带回工具结果），没有摘要或压缩之类的额外请求。<br>请求 1、2 的 system 含 `AGENTS_RULE_V1`，请求 3、4 的 system 含 V2 而不含 V1；四次都不含 `CLAUDE_RULE`，都含 pnpm 与 scripts 事实。<br>请求 2 的历史依次为第 1 轮用户消息（`notes.md` `59ee6043`）、assistant 回复、第 2 轮用户消息（`notes.md` 磁盘版与 `src/a.ts` 行 1–3）。请求 3 依次带前两轮历史与第 3 轮输入 | `upstream-requests-summary.txt` |
| 12 | 第一次 ⌘Q 后，宿主侧把磁盘改成新版本：`notes.md` 为 `SYNTHETIC_NOTES_DISK_V3_AFTER_QUIT`，`src/a.ts` 整篇替换，`AGENTS.md` 为 V3。之后以同一 HOME 重启 | Run 列表按 第 3／2／1 轮 正确回读。`notes.md` 的未保存缓冲以「未保存的恢复内容」恢复 | `n2-13-after-restart-run-list-turn3-controls.png`、`app-launch2.log` |
| 13 | 重启后选第 1 轮，点 AGENTS.md 与 notes.md 的「查看交给模型的内容」 | 门控说明为「全部保存后发送」。读回 `SYNTHETIC_AGENTS_RULE_V1…` 与 `SYNTHETIC_NOTES_DISK_V1 BUFFER_EDIT_SAVE_GATE`，此时磁盘已是 V3，已发送的上下文没有被改写 | `n2-11-after-restart-turn1-save-gate-snapshot.png` |
| 14 | 重启后选第 2 轮，查看 notes.md 与 `src/a.ts 第 1–3 行` | 门控说明为「只用磁盘版发送，未保存的修改没有包含在内」。notes.md 读回磁盘版，不含 `UNSAVED_DISKONLY_EDIT`。选区读回 `export function add(a, b) { return a + b; }` 三行，此时磁盘 `a.ts` 已整篇替换 | `n2-12-after-restart-turn2-diskonly-snapshots.png` |
| 15 | 重启后选第 3 轮 | 暂停卡显示历史「暂停 · 已生效／继续 · 已生效」，Turn 上下文 AGENTS.md 为 `d8587dc3` | `n2-13-after-restart-run-list-turn3-controls.png` |
| 16 | 第二次退出后的只读回读与收尾 | 每个 `sent` 快照 Blob 都按 sha256 校验通过，内容即发送时的版本。5 条 `buffer_decision` 中，`save`、`diskOnly`、`diskOnly` 分别绑定第 1、2、3 轮，`cancel` 与失败那次的 `diskOnly` 未绑定。`session`、`task`、`agent_instance` 各 1 行，`turn` 3 行。重启后假上游没有新增请求。在数据区和 Workspace 中 grep 合成凭证，均为 0 命中。`run/` 为空，没有残留的 durio 进程，也没有本 worktree 下 PPID 为 1 的 `bin/node -e` 进程 | `core-db-readback-1.txt`、`core-db-readback-2.txt`、`cleanup-check.txt` |

## 结论

- 合并构建上，原有关键观察都重现了：同一 Task 连续 Turn 的身份延续，Trace「Turn 上下文」，文件树附件与真实 Monaco 选区快照，重开后读回发送时的版本，`AGENTS.md` 优先、`CLAUDE.md` 记为未加载，下一 Run 重读说明文件。
- RunsPanel 合并后，暂停控件与 Turn 上下文卡在同一 Trace 中同时正确呈现。Run 列表的轮次、输入、状态与暂停态，同 `SUMMARY_SELECT` 同构查询逐列一致（`task_id`、`session_id`、`turn_id`、`turn_seq`、未结束暂停）。列偏移修正在原生界面上成立。
- 验收 ④ 的门控路径已在原生界面走通，三种选择的结果如下：

  | 选择 | Turn 上下文保存的内容 | `buffer_decision.turn_id` | 界面 |
  | --- | --- | --- | --- |
  | 全部保存后发送 | 保存后的内容 | 绑定第 1 轮 | — |
  | 只用磁盘版发送 | 磁盘版，不含未保存修改 | 绑定第 2、3 轮 | Turn 上下文卡说明门控决定 |
  | 取消 | 不建 Turn，不发请求 | 为空 | 保留输入与附件 |

- 失败路径（附件在发送前被删除）：宿主拒绝受理，界面给出原因，不显示已发送；放行它的门控决定没有被绑定，也没有发出请求或写入回执。
- 没有发现产品缺陷。

## 未覆盖与旁注

- 本次没有在原生界面构造以下路径：门控中的「另存为…」（需要系统保存面板，只能人工操作）、选区版本过期、说明文件缺口，以及记门控决定时宿主失败（「没能记录这次选择」）。
- 「失败不显示已发送」本次只走了附件缺失这一种受理前失败；Run 受理后上游失败的界面没有走。
- 旁注（不影响结论）：选中没有暂停历史的已完成 Run 时，Trace 顶部会渲染一个没有内容的暂停卡底色块（见 `n2-11`、`n2-12` 顶部）。`RunControls` 外层容器总是渲染，内部的空元素各自隐藏。这是视觉问题，没有错误信息，留给协调者判断是否处理。
- 原始请求捕获 `requests.json` 留在 scratchpad，不入库，因为其中含合成凭证的 Authorization 头。交付物只放摘要。

## 文件与 SHA-256

| 文件 | SHA-256 |
| --- | --- |
| `app-launch1.log` | `ffedb190406a8fc03ff709aca05843b8f22bef3dbe097d9ba197daf14e70f86e` |
| `app-launch2.log` | `28a978bf5d9c2c1209a33db1550618ecadac5ca6d91d737982c77d264874f382` |
| `cleanup-check.txt` | `c0cdf75bb6f3646e997dbb02ebe5a0701c5161958cff03efa208cbdaaa5e7570` |
| `core-db-readback-1.txt` | `de7fbaf930827810a9be982ef8e626eeb07d3b0726945510901fa7ed20b42dca` |
| `core-db-readback-2.txt` | `29d7951b2fd427899a2240e8747677a4180bbe6689ea661eb66dd1fe649e1d21` |
| `core-db-summary-while-pausing.txt` | `9a53e53c2dd3f4954119992a0c18d3ef5ab17838de51d9e8a29279b15a7e21af` |
| `n2-00-notes-attached-dirty-before-send.png` | `73bbc9cd412faeb7d660b70bd04958b4c26b8ae9bfc79b639fec8c05cdbfc253` |
| `n2-01-save-gate-dialog.png` | `6c860d5899baa9ee37120e4d517888c4dee115037b1226080e33267b16b216aa` |
| `n2-02-turn1-done-composer-continues.png` | `89bb726d70acf52c50b5fc4dce4721bd68dce54cb74672ee00a37d9bdf4774c3` |
| `n2-03-monaco-selection-and-dirty-notes.png` | `2e762a6cc80a1339f7910ee041138074063bf312676aca133ac9cf18574d80ae` |
| `n2-04-gate-before-cancel.png` | `7efc9477e0ff1bf37d5aa7ce0e1c4afb8326952c1783d9882f2d8796198ad79b` |
| `n2-05-after-cancel-nothing-sent.png` | `10fe1b0586e6a97654182343777c8661fe9a452377755be5285fd5404f0a62bf` |
| `n2-05b-turn2-sent-composer-turn3.png` | `9c76d61ee861bf84a8e42ff031f1a3a1e7cf6389028b421b4d8c81bb8d9ae55b` |
| `n2-06-missing-attachment-refused.png` | `a6fc1883b0e930e6efa97f0bc4113c87e708aa89d21b701fcbae4d7fe7f7e1eb` |
| `n2-07-pausing-run-list-turn3.png` | `be2bb24dc00a0786ecd7b928458711de8dde07ad53de2d130acdb6b3b99334b7` |
| `n2-07a-turn3-running-pause-button.png` | `ec60c1f203225c9af572d9b8a1cf7e3a8eee72a2133a1c05452bb309588ec806` |
| `n2-08-paused-run-list.png` | `9741d072e3842ca3b57db31055b5ec8b03d56078cab5b4475c351e74226a5968` |
| `n2-09-paused-controls-and-turn-context-card.png` | `f09ec7766c90851f129a5c9348f51965f740da6f3d71ccc806edbda683b3dfc8` |
| `n2-10-resumed-completed.png` | `43d4f586063c7d82fa8e940368bbe2593caccebfdc228c513043a8bd7a034b9f` |
| `n2-11-after-restart-turn1-save-gate-snapshot.png` | `b25896fcc75d6e7938eead1c759a9c6d77bb57d147389cbbfb72801ebb0e679d` |
| `n2-12-after-restart-turn2-diskonly-snapshots.png` | `ad3162d55ce170103c10071096bf136d2a6677d581e68da3a77937b85778be72` |
| `n2-13-after-restart-run-list-turn3-controls.png` | `87e745a08549ed1c17a7de048eb8e81f301e3eea3076bf4380b82f47f8f552b1` |
| `upstream-requests-summary.txt` | `84dfce0cbee53fabaca1adabdf07ada74b4b247191a90340a8d14c4b42d62a75` |

`pre-commit.txt`：提交前对暂存树手动运行 `.githooks/pre-commit` 的原始输出。此时暂存树含本 README、上表文件与票 60 的修改，不含 `pre-commit.txt` 本身。随后的 `git commit` 又执行一次同一 hook，其输出另存于会话 scratchpad，结果见提交回报。
`pre-commit-1-failed-format.txt`：第一次手动运行的输出。票 60 文件有 Prettier 格式差异，原因是新增小节的嵌套列表少了一个空行，结果 FAIL。用 `pnpm docs:format` 只格式化该文件（差异只有这一个空行）后重跑，输出即 `pre-commit.txt`。
