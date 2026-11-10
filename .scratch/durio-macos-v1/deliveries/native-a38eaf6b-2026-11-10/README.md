# 候选 a38eaf6b 原生复核：票 77／78／80（2026-11-10）

对象是签名 A `~/Durio-artifacts/2026-11-10/final-a38eaf6b/signed/a/durio.app`：外层 CDHash `f82df176b5c6bb84eaccc8f64b4e6f562832b576`，Identifier `app.durio.desktop.dev`，Team `4WSZ5T33CY`，`codesign --verify --deep --strict` 为 0。CDHash 与 builder 记录（[final-a38eaf6b](../final-a38eaf6b-2026-11-10/README.md)）一致。下文时间均为 UTC。各票按执行顺序分节，每节由对应执行者填写。

## 0 收尾与启动（票 77 执行者；[t00/s0-precheck.txt](t00/s0-precheck.txt)）

- 旧实例：开始时（13:09:40Z）没有任何 durio 进程在运行，048ea270 的 A 不需要 ⌘Q。真实数据区 host.log 的最后一条 shutdown 记录在 2026-11-09T19:58:34Z，为 `forced:false`，Gateway 11248 的收尾方式是 `OnTerminate`。这对应上一轮的 A（宿主 11208）自然退出。
- 数据区：沿用 `~/Library/Application Support/app.durio.desktop.dev`（v40），没有归档。已有 Workspace 为 `ws-60014fae` 和 `ws-card`，已有 Run 为 5 个（[t77/db-before.txt](t77/db-before.txt)）。
- 新 A：13:10:33Z 用 `open <bundle>` 启动，宿主 pid 89728，Gateway pid 89769（实例 `01a1c594…13f6`）。
- 启动诊断：核心库 v40，无需迁移；单实例 ✓；上次退出为正常退出；隔离自检 ✓；Gateway 启动 1 次、协议 v11、Node v26.13.0；工具链核对 ✓（[t00/s0-01-launch.png](t00/s0-01-launch.png)）。
- 模型服务：设置修订 1，OpenDesign · deepseek-v4.1-flash。凭证显示「可用」，说明为「登录钥匙串中有命名凭证「opendesign-p1」；值不显示。」（AX 文本）。
- SecurityAgent 监视：13:10:22Z 开始，13:15:49Z 由 STOP 文件停止，**0 次命中**（[t00/securityagent-watch.txt](t00/securityagent-watch.txt)）。整段没有出现钥匙串、TCC 或信任提示。

## 票 77：切换 Workspace 后发送区不再沿用上一 Workspace 的续作 Task

界面工具为 cmux-cua；本会话没有 Claude computer-use。Workspace 切换全部用 `open -a <A> <目录>` 完成（时间见 [t77/timeline.txt](t77/timeline.txt)）。全程**没有点发送**，ModelRequest 保持 23 次、Attempt 保持 25 次，Run 仍是 5 个（[t77/db-after.txt](t77/db-after.txt)）。每个状态都保存了完整 AX 文本（`t77/ax-*.tsv`）和整窗截图（`t77/shots/`）。

| 步骤 | 操作 | 结果 | 结论 | 证据 |
| --- | --- | --- | --- | --- |
| 前置 | `open -a` 打开 ws-60014fae，点 Run 卡片「第 3 轮 eply with…」（Run `01a1c178`，Task `01a1c110`） | 工作目录为 ws-60014fae。发送区显示「继续任务「在当前空目录中创建一个 React＋TypeScript…」· 这次是第 4 轮」，选中卡片有描边，Trace 中继端点为 `…/runs/01a1c178…/v1`。列表中 4 张卡片都属于 ws-60014fae | — | [s1](t77/shots/s1-ws60014fae-continuing.png)、[ax-02](t77/ax-02-ws60014fae-continuing.tsv) |
| (1) 切走 | 13:14:00Z `open -a` 打开 ws-card | 工作台显示「已切换到已登记的文件夹 …/ws-card」，工作目录为 ws-card。发送区显示「新任务：发送后开始新的 Session／Task」，「新任务」按钮不可用。Run 列表只有 ws-card 的 1 张卡片（「Use only the write tool…」）。AX 文本中没有 ws-60014fae 任何卡片的文本，也没有 Trace 区 | **通过** | [s2](t77/shots/s2-switch1-ws-card.png)、[ax-03](t77/ax-03-switch1-ws-card.tsv) |
| (2) 切回 | 13:14:19Z `open -a` 打开 ws-60014fae | 发送区恢复为「继续任务「在当前空目录中创建一个 React＋TypeScript…」· 这次是第 4 轮」，即原 Task `01a1c110`。原来 4 张 Run 卡片都可见，「第 3 轮」卡片仍是选中状态，Trace 仍指向 Run `01a1c178`。列表中没有 ws-card 的卡片 | **通过** | [s3](t77/shots/s3-switch2-back-ws60014fae.png)、[ax-04](t77/ax-04-switch2-back-ws60014fae.tsv) |
| (3) 第二个来回 | 13:14:38Z 切到 ws-card，13:14:58Z 再切回 | 两次结果分别与 (1)、(2) 相同：在 ws-card 时只有 1 张卡片且显示「新任务」，切回后显示原 Task 第 4 轮、4 张卡片。每次 Run 列表都只含当前 Workspace 的 Run | **通过** | [s4](t77/shots/s4-switch3-ws-card.png)、[ax-05](t77/ax-05-switch3-ws-card.tsv)、[s5](t77/shots/s5-switch4-back-ws60014fae.png)、[ax-06](t77/ax-06-switch4-back-ws60014fae.tsv) |
| 切回后实际续作一轮 | — | 不发送真实模型请求 | **未验证**（自动化证据：前端用例 `turnContextView.test.ts`） | — |
| 受理后、列表刷新前再发送；旧 Task 残留时发送被拒 | — | 同上 | **未验证**（自动化证据：宿主 `TaskElsewhere` 的两处既有测试，以及评审修复 F2 的前端用例） | — |

验收第 3 项「在签名 A 上用 `open -a` 切换两个 Workspace，复核发送区与 Run 列表」：**通过**。验收第 1 项的界面表现（回到「新任务」、不显示别的 Workspace 的 Task 行与卡片、切回后原 Task 恢复）：**通过**，但「切回后可继续」只验证到显示层面，没有实际发送。

退出：13:15 经 cmux 发 ⌘Q，在「退出 durio」中点「确认退出并停止活动」。host.log 在 13:15:38Z 记录 `shutdown forced:false`，Gateway 89769 的收尾方式是 `OnTerminate`，之后没有 A 的残留进程（[t77/quit.txt](t77/quit.txt)、[s6](t77/shots/s6-quit-dialog.png)）。

### 观察（不在本票范围）

1. 在 1100 宽的窗口中，发送区处于「继续任务…」状态时，续作说明较长，会把右侧两个按钮挤成窄列：「新任务」显示为「新／任／务」一字一行，「加入编辑器选区」拆成 3 行（见 s1、s3、s5）。处于「新任务」状态时，两个按钮都是单行（s2、s4）。
2. 对 Run 卡片内的静态文本做 AX press，cmux 报告 `suspected_noop`，但界面实际选中了该 Run，续作行随之切换。点击事件冒泡到了卡片 `<li>`。这只是执行侧的记录。

## 票 78：诊断导出被保存面板取消时给出可见提示

执行者为票 78 原生验收执行者，界面工具为 cmux-cua（本会话没有 Claude computer-use）。保存面板由 `openAndSavePanelService` 托管，面板 AX 树为空，因此对服务 pid 后台发键（Escape、⇧⌘G、Return），Go to Folder 的候选行用前台像素双击。界面证据用 `screencapture -R` 截取窗口区域（`t78/shots/`），导出区文本另存 AX（`t78/ax-*.tsv`）。全程**没有点发送**，也没有出现钥匙串、TCC 或信任提示：SecurityAgent 监视从 13:18:21Z 运行到 13:26:43Z，**0 次命中**（[t78/securityagent-watch.txt](t78/securityagent-watch.txt)）。

**启动**：13:18:30Z 时没有 durio 进程。签名 A 的外层 CDHash 为 `f82df176…b576`，与记录一致。13:18:31Z 用 `open <bundle>` 启动，沿用真实数据区。宿主 pid 93933，Gateway pid 93948（实例 `01a1c59c…4904`）。启动诊断：v40 无需迁移；单实例 ✓；上次退出为正常退出；隔离自检 ✓；Gateway 启动 1 次、协议 v11；工具链核对 ✓（[t78/launch.txt](t78/launch.txt)、[s0](t78/shots/s0-launch.png)）。

| 步骤 | 操作 | 结果 | 结论 | 证据 |
| --- | --- | --- | --- | --- |
| (1) 保存面板直接取消 | 13:19Z 点「导出诊断包」→ 对面板服务 94384 按 Escape | 面板打开期间按钮为「正在导出诊断包…」（灰），旧提示被清空。取消后按钮恢复为「导出诊断包」，下方出现橙色 `active` 圆点和「诊断包 未导出：保存面板已取消或没有返回保存位置，未写出文件。在「前往文件夹」里按 Return 会关闭整个保存面板；请双击候选目录后再存储。」。随后再点一次按钮即可打开新的面板，说明按钮可用。没有写出文件，`diag-out/direct` 中仍只有上一轮 02:19 的文件 | **通过** | [c1-01](t78/shots/c1-01-panel-open.png)、[c1-02](t78/shots/c1-02-after-cancel.png)、[ax-c1](t78/ax-c1-after-cancel.tsv) |
| (2) Go to Folder 中按 Return | 13:20:34Z 再次导出 → ⇧⌘G（预填上次目录）→ 键入 `…/diag-out/a38eaf6b-goto/`（候选行正确）→ 对 Go to Folder 窗口按 Return | **整个保存面板关闭**，面板服务的窗口全部消失，与 048ea270 §3a 的 R 一致。界面显示与 (1) 相同的「未导出」及原因，按钮恢复可用。因为面板打开期间提示已被清空（g1），这条是新产生的提示，不是 (1) 的残留。`a38eaf6b-goto/` 为空，`diag-out` 中没有 13:00Z 之后写入的文件，HOME 下也没有新的 `durio-diagnostics*` | **通过**（Return 关闭整个面板的行为仍在，但界面已如实提示） | [g1](t78/shots/g1-goto-opened.png)、[g2](t78/shots/g2-goto-path-typed.png)、[g3](t78/shots/g3-after-return.png)、[ax-g3](t78/ax-g3-after-return.tsv)、[g-no-write](t78/g-no-write.txt) |
| (3) 正常导出到数据区外 | 13:21:47Z 导出 → ⇧⌘G → 键入 `~/Durio-artifacts/2026-11-10/diag-out/a38eaf6b/` → 前台双击候选行（Where 变为 a38eaf6b）→ 对面板按 Return | 界面显示绿色圆点和「已导出到 /Users/nineofour/Durio-artifacts/2026-11-10/diag-out/a38eaf6b/durio-diagnostics.jsonl」。文件大小 14024 B，sha256 `baac90cc…38f1`，权限 0600，mtime 13:22:40Z。内容共 26 行：metadata 1 行（`app.durio.desktop.dev`、`logsAvailable=true`、`startup.state=finished`、协议 11、macOS 27.3／aarch64）、日志 24 行（host 7、gateway 7、supervisor 10）、summary 1 行（`invalidLogRecords=0`、`logsTruncated=false`）。结构与 048ea270 §3b 相同 | **通过** | [n1](t78/shots/n1-goto-typed.png)、[n2](t78/shots/n2-where-a38eaf6b.png)、[n3](t78/shots/n3-exported.png)、[ax-n3](t78/ax-n3-exported.tsv)、[n-export-structure](t78/n-export-structure.txt) |
| (4) blocked 场景导出 | 先退出真实数据区的 A。按 048ea270 §3c D2：holder.py 对 HOME=`~/Durio-artifacts/b` 的数据区持锁，13:24:18Z `open -n --env HOME=… --stdout/--stderr <bundle>` 启动 | 只出现「durio · 启动诊断」窗口，内容为「启动已阻止 · 单实例核对失败（无法转交打开请求：原实例没有接收打开请求）」，没有子进程。stderr 与 holder 的转交记录（`W10=`）都和上一轮一致。附带复核：在 blocked 窗口中取消面板，同样显示「未导出」及原因。之后经 Go to Folder 双击候选行导出到 `diag-out/a38eaf6b-blocked/`，界面显示「已导出到 …/a38eaf6b-blocked/durio-diagnostics.jsonl」。文件 501 B（与 048ea270 相同），sha256 `d1875ef9…50e6`，权限 0600，只有 metadata 与 summary 两行，`logsAvailable=false`，`startup.state=failed`，敏感模式扫描全部为 0 | **通过**（行为与 048ea270 记录一致） | [b-launch](t78/b-launch.txt)、[b1](t78/shots/b1-blocked-diagnostics.png)、[b3](t78/shots/b3-blocked-cancelled.png)、[b5](t78/shots/b5-where-blocked.png)、[b6](t78/shots/b6-blocked-exported.png)、[b-export-structure](t78/b-export-structure.txt)、[b-holder.log](t78/b-holder.log) |

- **脱敏**：只做模式扫描（[t78/scripts/diagscan.py](t78/scripts/diagscan.py)），没有读取或打印内容。正常导出中 `sk-`、Authorization、Bearer、x-api-key、api_key、secret、password、token 的命中都是 0。≥40 字符的长串有 32 处，按 JSON 路径归类：28 处是工具链的 env／path／identity／realPath 路径串，4 处是 `self-check-<uuid>` Run id，没有像凭证的值（[n-export-structure](t78/n-export-structure.txt) 末尾）。
- **验收项对应**：「取消或未返回路径时显示未导出及原因、按钮状态与事实一致」对应 (1)(2)，通过。「正常导出与 blocked 场景导出不变」对应 (3)(4)，通过。「在签名 A 上复核 Return 收起 Go to Folder 的路径」对应 (2)，通过。

**退出**：
- 真实数据区的 A：经 cmux 发 ⌘Q，在「退出 durio」中点「确认退出并停止活动」。host.log 在 13:23:56Z 记录 `shutdown forced:false`，Gateway 93948 与 supervisor 93942 的收尾方式都是 `OnTerminate`，之后没有残留进程（[t78/quit-real.txt](t78/quit-real.txt)、[q1](t78/shots/q1-quit-dialog.png)）。
- blocked 实例：13:26Z 同样经 ⌘Q 和退出确认，进程自然退出（[t78/b-quit.txt](t78/b-quit.txt)、[b7](t78/shots/b7-quit-dialog.png)）。
- holder：由 STOP 文件释放（日志中有 `released`）。隔离数据区只剩 `durio.lock` 和空的 `run/`。
- 结束时没有 A 的进程。

### 观察（不在本票范围）

1. 未导出提示的圆点是橙色（`active`），不是红色。这与实施记录中「`null` 给出 `active` 色调」一致。
2. cmux 对 `openAndSavePanelService` 窗口截图时得到全白图像（与 048ea270 的 g1-servicewin-blank 相同），所以面板证据改用 `screencapture -R` 截取区域。

## 票 80：降级实例退出时清理 activate.sock

执行者为票 80 原生验收执行者，界面工具为 cmux-cua（本会话没有 Claude computer-use）。全程没有点发送，没有向任何进程发信号，也没有出现钥匙串、TCC 或信任提示。强行结束路径按约定不测。

**前置**（[t80/precheck.txt](t80/precheck.txt)）：13:28:58Z 时没有 durio 进程。签名 A 外层 CDHash 为 `f82df176…b576`，`codesign --verify --deep --strict` 为 0。隔离 HOME `~/Durio-artifacts/dg` 的数据区 `run/` 中只有 048ea270 D1 遗留的 `activate.sock`（mtime 2026-11-09T18:14:10Z），host.log 最后一条是那一轮的 `shutdown forced:false`。为了让本轮结论不受这个残留影响，把它移到 `t80/stale/` 作为旁证（socket 文件 git 不收录，stat 见 [stale/…stat.txt](t80/stale/prev-048ea270-activate.sock.stat.txt)）。数据区其他内容没有改动，移走后 `run/` 为空。

| 步骤 | 操作 | 结果 | 结论 | 证据 |
| --- | --- | --- | --- | --- |
| (1) 降级启动 | 13:29:05Z `open -n --env HOME=/Users/nineofour/Durio-artifacts/dg --stdout/--stderr <bundle>`（HOME 长度 35） | 宿主 pid 99752，Gateway pid 99758。启动诊断显示「**降级模式** 核心库 v40，无需迁移；仍可浏览历史与编辑文件。」，隔离自检为 ✕「无法建立执行监督器控制 socket：path must be shorter than SUN_LEN」，Gateway ✓，上次退出为正常退出。host.log 的 startup 事件中 `isolation.state=failed`，detail 相同。运行期 `run/` 中有 `activate.sock` 和 `gateway.sock`（均为 13:29:06Z），没有 `supervisor.sock` | **通过** | [s1-startup](t80/s1-startup.txt)、[s1](t80/shots/s1-startup.png) |
| (2) 二次打开经 activate.sock 转交 | 13:29:44Z 同 HOME `open -n --env HOME=… -a <A> ~/Durio-artifacts/dg/ws` | 4 秒后只剩宿主 99752 一个 durio-desktop 进程，第二个进程的 stdout/stderr 均为空。工作台显示「已切换到已登记的文件夹 /Users/nineofour/Durio-artifacts/dg/ws」，工作目录为 dg/ws，降级提示照旧。说明转交经运行期存在的 `activate.sock` 完成 | **通过** | [s2-second-open](t80/s2-second-open.txt)、[s2](t80/shots/s2-after-second-open.png) |
| (3) ⌘Q 后回读 `run/` | 经 cmux 发 ⌘Q，在「退出 durio」中点「确认退出并停止活动」 | host.log 在 13:30:11Z 记录 `shutdown forced:false`、`problems:[]`，Gateway 99758 的收尾方式为 `OnTerminate`，之后没有 durio 进程。13:30:23Z 回读：`run/` 目录 mtime 为 13:30:11Z，**没有任何条目**（`find run -mindepth 1` 为空），不含 `activate.sock`，也不含 `gateway.sock`。数据区顶层在本轮新写了 `exit.marker`（13:30:11Z），其余与启动前相同 | **通过** | [s3-quit-readback](t80/s3-quit-readback.txt)、[s3](t80/shots/s3-quit-dialog.png) |
| (4) 对照：真实数据区正常退出（可选） | 13:30:31Z `open <bundle>`（真实数据区），⌘Q 后同样确认退出 | 启动前 `run/` 已为空（票 78 执行者 13:23:56Z 退出后的状态）。启动后隔离自检 passed，运行期 `run/` 中有 `activate.sock`、`gateway.sock`、`supervisor.sock`。宿主 424 在 13:31:08Z 记录 `shutdown forced:false`，Gateway 440 与 supervisor 434 的收尾方式均为 `OnTerminate`。13:31:19Z 回读 `run/` **为空**，不再像 R7 那样残留 `activate.sock` | **通过** | [s4-real](t80/s4-real.txt)、[s4](t80/shots/s4-real-quit-dialog.png) |

- **验收项对应**：AC1「降级实例正常退出后 `run/` 不残留 activate.sock」在签名 A 上通过，覆盖 `close_exiting_runtime` 与 `.manage(Activation)` 的接线（见 (1)–(3)）。正常退出路径同样通过（见 (4)），与协调者「同时修正正常退出」的裁定一致。「强退路径仍由下次启动清理」按约定没有测：本轮启动前已经人工移走残留，所以 (1) 也不构成对 `remove_stale_socket` 的复核。AC2（真实入口夹具）属于自动化证据，本轮不涉及。
- **结束**：13:31:19Z 起没有任何 durio 进程。两次退出都是自然退出，没有向进程发信号。
