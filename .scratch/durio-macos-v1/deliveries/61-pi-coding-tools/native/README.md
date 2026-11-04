# 票 61 原生观察：受管写入的未保存门控、busy 点与用户操作提示（2026-11-04）

## 构建与环境

- 代码：分支 `codex/p1-61-pi-coding-tools` 工作区，内容即随后提交的实现（构建之后只改了 `file_tools.rs` 中 grep 的 `-C` 参数始终给出、补测试；与本观察的写入路径无关）。
- 构建：`deliveries/50-edit-and-save/scripts/desktop-check.sh build`（页面经 `tauri://` 加载）。`target/debug/durio-desktop` SHA-256 `7247963c952e51fb4504fc8fe65083220ca71b6fd4cfa9a6b7a17f17a17c1385`；`target/debug/durio-supervisor` `0383a0fa68a11029cccc147f62742e2d65349c2ba2477ec24057abe292c82e89`。
- 隔离 HOME：会话 scratchpad 下 `n61/iso/home`；`desktop-check.sh seed` 经产品打开流程预置 Workspace `n61/ws61`（`durio-marker.txt`、`notes.md`），核心库 v23。
- 模型：`DURIO_MODEL_*` 开发接缝指向本机假上游 `scripts/fake-upstream/serve.mjs`（`127.0.0.1:62403`），合成凭证经环境变量传入。未调用真实模型，未读写 Keychain，未改 TCC、证书或签名。结束后数据区 `grep -rl` 合成凭证 0 命中，`run/` 为空；假上游按 PID 结束（核对其 cwd 为本 worktree）。
- 工具链：界面「发现工具链」只读发现本机 Homebrew node／npm 后「确认登记所选」（只写隔离数据区）。
- 驱动：cmux-cua（AX 点击、前台键入、像素点击）；GUI 锁取得并释放。前台键入在本机会丢第一个字符，发送框输入前多打两个空格。

## 观察

| # | 步骤 | 观察 | 证据 |
| --- | --- | --- | --- |
| 1 | 打开 `durio-marker.txt`，在 Monaco 里键入使缓冲未保存（草稿写入 `buffer_draft`）；发送 `durio-fake:gated-write`，发送门控选「只用磁盘版发送」 | Pi 提出 `write durio-marker.txt`；宿主登记 ToolCall 与 `tool_step`（运行中、目标真实路径），**写入之前**弹出宿主写入门控「Run 01a1a3ef 要写入你正在编辑的文件，你的修改尚未保存：durio-marker.txt」与三个选项；核心库 `buffer_decision` 有 `hostWrite`／该 Run／未选择，磁盘仍是 `DURIO_WORKSPACE_MARKER`，尚无 Change Batch。同一时刻 AX 文件树行为「durio-marker.txt durio 正在修改此文件」（门控是模态层，盖住了树上的点） | `61-n01-host-write-gate.png`、`61-n01-ax-during-gate.txt`、`core-db-during-gate.txt` |
| 2 | 点「让 durio 先写，我的缓冲保留待合并」 | 决定记为 `writeFirst`；随后取得写入归属、建立 Change Batch（基线）并写入：ToolCall `exited 0`、执行者为执行监督器；磁盘变为 `WRITTEN_BY_DURIO`；草稿仍在；编辑器标签显示「磁盘已改变」、缓冲保留，文件树不再有 busy 点；Run 完成（`SYNTHETIC_GATED_WRITE_DONE`） | `61-n02-after-write-first.png`、`core-db-after-choice.txt` |
| 3 | 编辑器「用磁盘版本替换」清掉未保存缓冲。新任务 `durio-fake:shell-gated`（命令持有本 Workspace 写入归属，直到出现 `durio-go`）；再开新任务 `durio-fake:gated-write` | 第二个 Run 的写入步排在写入归属后（ToolCall 与步骤运行中、没有门控）；文件树 `durio-marker.txt` 后出现 busy 点 `●` | `61-n03-busy-dot-while-write-waits.png`、`core-db-while-busy.txt` |
| 4 | 选中 `durio-marker.txt`，「重命名」为 `renamed.txt` 并确认 | 没有改名，对话中提示「durio 正在修改此文件（durio-marker.txt）：可以等待它写完，或仍执行；执行后 Agent 的下一步会重新核对。」，按钮变为「仍执行」／「等待」 | `61-n04-rename-busy-warning.png` |
| 5 | 点「等待」；之后在 Workspace 里建立 `durio-go` | 对话关闭、目录没有变化、`file_operation` 0 行；第一个 Run 的命令以 5 退出后，排队的写入取得归属并完成，busy 点消失 | `core-db-while-busy.txt`、`61-n05-after-write-dot-gone.png` |
| 6 | 假上游收到的请求 | 每次模型发送都经中继到达假上游；工具结果按 call_id 带回 | `upstream-requests-summary.txt` |

**未在原生界面构造的路径：** 「仍执行」（改名后 Agent 下一步重新核对）、新建与删除的提示、「保存并继续」「放弃我的修改并继续」两个门控选项、门控等待中停止 Run（撤回）只由自动测试覆盖（`fileTreeView.test.ts`、`buffers::tests`、`run_manager::tests::files`）。第 1 步 busy 点被门控模态层遮住，只有 AX 证据；第 3 步另行构造了无门控的等待来截取可见的点。

## 文件与 SHA-256

| 文件 | SHA-256 |
| --- | --- |
| `61-n01-ax-during-gate.txt` | `89a76161e13c081db9124763d722d9aaf5b8b383b665bb7fe9ae45ff4c029480` |
| `61-n01-host-write-gate.png` | `c58839ee4666c871df37aa796701671fc054e9af9932e2fa35dc7fcaee8c71c6` |
| `61-n02-after-write-first.png` | `7403c53137c7587d933166269fa218979803711b422db56471247ae85822dfe2` |
| `61-n03-busy-dot-while-write-waits.png` | `a31b83666d871580066c2a6d341d9be05e7e6bd4113ef87001c8e3f0b4b00855` |
| `61-n04-rename-busy-warning.png` | `c26eecce3af2d215538b9476e473772ad0e87cec414cea976ae4b497143ccaa1` |
| `61-n05-after-write-dot-gone.png` | `98509a5d03a9e709b69b338ce825566aad03ad31d76c2de69d6098b70bb3880f` |
| `app-launch.log` | `e31657e8bd0f91a99a4d9d05cb7629f18f410d04ee82feac01f1392db7048fcf` |
| `core-db-after-choice.txt` | `2372544dccb29f008dd02838b9fefd1865810b18493b12e9fa69613bec9f3ebe` |
| `core-db-during-gate.txt` | `f663be27876f334ab9ef495d111ba7919fa20914e648a55d60688d7805ffa2e2` |
| `core-db-while-busy.txt` | `f3c764c859b634c993cdb6092a117c25704645f362dec3fd146c19720b0caed2` |
| `upstream-requests-summary.txt` | `64b7fa25de05a2d4376ec4f76da3a03af15ab66c1684fa360b9144bda7e89cfe` |
