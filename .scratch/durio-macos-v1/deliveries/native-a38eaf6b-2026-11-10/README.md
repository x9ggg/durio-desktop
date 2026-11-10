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
