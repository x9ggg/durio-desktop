# 候选 048ea270 原生复核：计划行、审阅卡布局、74 剩余项（2026-11-10）

执行者：native-recheck 子 agent（Claude Code）。对象是签名 A `~/Durio-artifacts/2026-11-10/final-048ea270/signed/a/durio.app`：外层 CDHash `e98400f41caa74d2f232ed9e37361e7e8f431b29`，Apple Development，Team `4WSZ5T33CY`，`verify --deep --strict` 0，主程序 sha256 `e2a6b7c2…468a`（[binding/a-precheck.txt](binding/a-precheck.txt)）。INT `79678e64` 的产品字节等于 048ea270。下文时间均为 UTC（本地 +8）。

边界：未推送，未写 INT、main 或 GitHub；未改钥匙串、TCC、信任设置；凭证值没有读取、打印、键入，也没有截图；未向任何进程发信号；没有动 Wi-Fi。

## 0 收尾与启动（[run/s1-launch.txt](run/s1-launch.txt)）

- 旧 A（pid 41373，候选 60014fae）：经 cmux 发 ⌘Q，在「退出 durio」中点「确认退出并停止活动」后退出。host.log 记录 `shutdown forced:false`，没有残留进程（[shots/s0-01](shots/s0-01-quit-old-a-dialog.png)）。
- 数据区保留：沿用 60014fae 轮建立的 v40 数据区，没有归档。
- 新 A 用 `open <bundle>` 启动（宿主 11208，Gateway 11248）。五步诊断：核心库 v40 无需迁移，单实例 ✓，隔离自检 ✓，Gateway 启动 1 次、协议 v11，工具链核对 ✓（[shots/s1-01](shots/s1-01-launch.png)）。
- 模型服务仍是设置修订 1，凭证显示「可用」，说明为「登录钥匙串中有命名凭证「opendesign-p1」；值不显示。」。整轮没有出现任何提示。
- SecurityAgent 监视：17:57:05Z 开始，18:20:36Z 由 STOP 文件停止，**0 次命中**（[securityagent-watch.txt](securityagent-watch.txt)）。

## 1 计划行旧结论显示：通过

- 已有 Task `01a1c110` 的计划 v3 不在界面上，原因是 Verification 只显示 Workspace 中**最近的 Task**，而 R5 新建的 Task `01a1c124` 更晚。
- 为让旧 Task 重新成为最近的 Task，在旧 Task 上发了第 3 轮：「Reply with the single word OK…」。这一轮只有 1 个 ModelRequest 和 1 个 Attempt，HTTP 200，ToolCall 为 0。受理时宿主生成计划 v4，并沿用 v3 的调整：test 为 `npm test -- --run "a b"`（[plan/db-readback.txt](plan/db-readback.txt)）。
- VerifyReport（计划 v4）中，测试行为「未验证 · 最近的证据（ToolCall 01a1c115）已不适用于当前对象，需要重新检查」，下一行是「证据已失效：检查方法已变：证据运行的是 `npm run test`，当前计划是 `npm test -- --run "a b"`」。构建行为绿色「通过」（[p1](plan/p1-verifyreport-v4.png)）。
- 计划的测试行显示：橙色「未验证」；「v3 用户调整：必需，命令 npm test -- --run "a b"」；灰色事实行「历史证据（不计入当前结论）：通过：vitest 报告 通过 16／失败 0／跳过 0（共 16） · 退出码 0 · 计划 v2 · Run 01a1c115 …」；以及失效原因。这一行**没有绿色「通过」**（[p2](plan/p2-plan-v4-rows.png)）。
- 计划的构建行为绿色「通过 · ToolCall 01a1c115 的结果「通过」：被测输入、方法与工具链未变，仍适用」，事实行以「采用的证据：通过：只有退出码作依据 … 计划 v2」开头（[p3](plan/p3-plan-v4-build-row.png)）。AX 原文见 [plan/verification-ax-text.txt](plan/verification-ax-text.txt)。

## 2 审阅卡布局：三种宽度都通过

复现按 62 场景进行（[card/watch.sh](card/watch.sh) 只改了 WS 路径，时间线见 [card/timeline-external-writes.log](card/timeline-external-writes.log)）：

1. 新建 `ws-card`，只放 README.md 和 config.txt（18 B），用 `open -a` 打开，界面显示「已打开并新登记」。
2. 在产品外运行 watch.sh。
3. 点「新任务」后输入「Use only the write tool, no bash: create hello.txt … bye.txt …」。Run `01a1c17b` 有 2 个 MR、2 个 Attempt，均为 200；有 2 个 write ToolCall，都是 exit 0。
4. watch.sh 在 1794247450683 向 config.txt 追加内容。
5. 逐文件接受 config.txt，界面显示「已接受 · 742177c07d9d」。
6. 在产品外再追加一次，config.txt 变为 92 B（`e5cd98fb7183`）。

结果，config.txt 的卡片显示：修改 ·「归属不确定」·「不在 Agent 写入范围」·「待审阅 · 请重新确认当前磁盘版本」，「拒绝此文件（恢复）」不可用。

| 窗宽 | config.txt 状态 | 文件卡按钮 | 批次头 | 证据 |
| --- | --- | --- | --- | --- |
| 1100（默认） | 181px、1 行，与两个标签同在一行 | 三个按钮在下一行，作为一组靠右 | 状态 1 行，两个按钮靠右 | [c1](card/c1-w1100-review.png)、[ax](card/c1-w1100-ax.tsv) |
| 460 | 180px、1 行，单独占一行 | 三个按钮同一行、靠右，没有拆字 | 状态 1 行，按钮组换到下一行并靠右 | [c2](card/c2-w460-review.png)、[ax](card/c2-w460-ax.tsv) |
| 400 | 180px、1 行；第二个标签换到下一行 | 按钮组换行：先 2 个，再 1 个，所在行左对齐；按钮高度都是 27，没有拆字 | 状态 1 行，按钮组靠右 | [c3](card/c3-w400-file-cards.png)、[c4](card/c4-w400-batch-header.png)、[ax](card/c3-w400-ax.tsv) |

三种宽度下都没有出现一字一行，也没有按钮标签在词中断开。400px 下有两处已知观察（与 review-card-layout README「观察（未改）」一致，不在本票范围）：按钮组换行后在本行左对齐；Facts 行的「字节」被拆成「字／节」。窗宽用 System Events 的 `set size` 调整，测完恢复为 1100×760。

## 3 票 74 剩余项

### 3a Go to Folder（Tier A，签名 A 11208；面板宿主 openAndSavePanelService）

| 尝试 | 操作（对面板服务 pid 发键） | 结果 | 证据 |
| --- | --- | --- | --- |
| R | 服务 17901：⇧⌘G，键入 `/Users/nineofour/Durio-artifacts/2026-11-10/diag-out/goto/`（候选行正确），按前台 Return | **整个保存面板关闭**；没有写出文件（goto 目录为空，home 下也没有新的 `durio-diagnostics*`）；界面没有提示，按钮恢复为「导出诊断包」。与交接观察一致（推断为 `Ok(None)`，本轮没有插桩） | [g2](goto/g2-goto-opened.png)、[g3](goto/g3-goto-path-typed.png)、[g4](goto/g4-after-return-panel-gone.png) |
| E1 | 服务 18906：同样键入路径后按前台 Escape | **只关闭 Go to Folder，保存面板保留**，Where 不变（nineofour） | [g5](goto/g5-goto-typed-before-escape.png)、[g6](goto/g6-after-escape-panel-stays.png) |
| E2 | 重复 E1，路径换成 `…/diag-out/direct/` | 同 E1，保存面板保留（2/2）；之后对保存面板按 Escape 取消，没有写出文件，界面没有提示 | [g9](goto/g9-escape-repeat-before.png)、[g10](goto/g10-escape-repeat-after.png)、[g11](goto/g11-panel-cancelled.png) |
| 写出 | ⇧⌘G，键入路径，在 Go to Folder 窗口（2361）中前台像素**双击候选行**，Where 变为 goto，再对面板后台按 Return | **写出** `diag-out/goto/durio-diagnostics.jsonl`，界面显示「诊断包 已导出到 …」 | [g7](goto/g7-candidate-dblclick-where-goto.png)、[g8](goto/g8-exported.png) |

结论：Return 结束 Go to Folder 时仍会关闭整个面板，并且静默不写文件，这一点复现了。Escape 在本机 macOS 27.3 的 Tier A 上**不会**关闭整个面板，与交接观察不一致。经候选行双击，可以通过 Go to Folder 完成真实导出；blocked 场景里同样的方法也成功了，见 3c。

### 3b 诊断导出（Tier A）：通过

- 文件为 `~/Durio-artifacts/2026-11-10/diag-out/goto/durio-diagnostics.jsonl`，8063 B，sha256 `de19b1d8…1acd`，权限 0600，位于数据区之外（[diag/d1-structure.txt](diag/d1-structure.txt)）。
- 内容共 16 行：
  - 1 行 metadata：identifier `app.durio.desktop.dev`，`logsAvailable=true`，`startup.state=finished`，report 含 dataArea、gateway、isolation、previousExit、store、toolchain，`gatewayProtocolVersion=11`，macOS 27.3／aarch64。
  - 14 行日志：host 3、gateway 3、supervisor 8。
  - 1 行 summary：`invalidLogRecords=0`，`logsTruncated=false`。
- 脱敏只用模式扫描，钥匙串值从未读取（[diag/d2-redaction-scan.txt](diag/d2-redaction-scan.txt)）：
  - `sk-…`、Authorization、Bearer、x-api-key、api_key、secret、password、token 的命中都是 0。
  - 16 处 ≥40 字符的长串逐一归类，分别是路径、工具链 identity（卷 uuid／inode）和 `self-check-<uuid>` Run id，没有像凭证的值。

### 3c 隔离降级（Tier A）：通过（未改 TCC、信任设置或钥匙串）

触发方式：`open -n --env HOME=<隔离目录>` 让签名 A 使用独立数据区，这种 HOME 覆盖方法见 memory 中票 49 的实测。真实数据区和钥匙串都没有触碰。两个子场景都没有改系统设置，也不需要用户操作。

- **D1 隔离自检降级**（[degrade/d1-readback.txt](degrade/d1-readback.txt)、[d1-ax-text.tsv](degrade/d1-ax-text.tsv)）
  - 设置：HOME=`/Users/nineofour/Durio-artifacts/dg`，长度 35。这样 `run/activate.sock` 为 103 字节，可以 bind；`run/supervisor.sock` 为 105 字节，超过 SUN_LEN。这对应 host.rs 单测 `an_unavailable_supervisor_socket_…` 中的控制入口失败。
  - 启动诊断显示「**降级模式** 新数据区，核心库 v40；仍可浏览历史与编辑文件」，隔离自检为 ✗「无法建立执行监督器控制 socket：path must be shorter than SUN_LEN」，Gateway ✓（[d1-01](degrade/d1-01-startup.png)）。
  - 工作台照常注册：第二个同 HOME 的 `open -n … -a A ws` 经 activate.sock 转交，显示「已打开并新登记」。
  - 编辑器保存 notes.txt 成功，显示「已保存 · 磁盘版本 fd65fc04 · 44 B」，磁盘内容随之改变（[d1-03](degrade/d1-03-edit-saved.png)）。
  - 终端「运行」被拒，提示「隔离自检未通过，不执行命令：无法建立执行监督器控制 socket：…」（[d1-02](degrade/d1-02-terminal-refused.png)）。
  - 发送区显示「隔离自检未通过：… · 不开始新 Run；浏览、编辑与诊断照常」。
  - ⌘Q 后经退出审阅确认，自然退出：host.log 记录 `shutdown forced:false`，Gateway OnTerminate。
  - 未覆盖：一是隔离 HOME 下是新数据区，没有已有 Run，所以「已有 Run 可查询」没有原生演示；二是隔离 HOME 下没有配置模型服务（配置需要写钥匙串，属于禁止项），发送区同时显示「未配置模型服务」，所以「新 Run 被隔离门控拒绝」只以界面文案为证，没有实际发送。
- **D2 无锁启动诊断（blocked profile，对应 N 的 blocked-1）**（[degrade/d2-readback.txt](degrade/d2-readback.txt)、[d2-export-structure.txt](degrade/d2-export-structure.txt)）
  - 合成持锁者 [degrade/holder.py](degrade/holder.py) 由 N 的 holder.py 改写，对 HOME=`/Users/nineofour/Durio-artifacts/b` 的数据区取 flock，收到转交请求后回 0。
  - 签名 A 只显示「durio · 启动诊断」窗口，内容为「启动已阻止 · 单实例核对失败（无法转交打开请求：原实例没有接收打开请求）」，没有子进程（[d2-01](degrade/d2-01-blocked-diagnostics.png)）。
  - 导出（同样经 Go to Folder 双击候选行）得到 501 B 文件，`logsAvailable=false`，不含持锁者日志，扫描全部为 0（[d2-02](degrade/d2-02-blocked-exported.png)）。
  - ⌘Q 后确认退出，进程自然退出；holder 由 STOP 文件释放。数据区只剩 `durio.lock` 和空的 `run/`，blocked 进程没有写入。

## 计数

- 本轮 ModelRequest 3 次、Attempt 3 次，全部 completed／200：计划行的第 3 轮 1/1，卡片 Run 2/2。ToolCall 共 2 个，都是 write。降级场景没有模型请求。
- 数据区累计：Run 5、MR 23、Attempt 25、ToolCall 36（[run/counts.txt](run/counts.txt)）。

## 异常与观察

1. Escape 的行为与交接观察不一致（见 3a），Return 的行为与交接一致。
2. 用 `open -a` 切换到 ws-card 后，发送区仍显示「继续任务「在当前空目录中创建一个 React＋TypeScript…」· 这次是第 4 轮」，工作目录却已经是 ws-card，Run 卡片也仍是 ws-60014fae 的；点「新任务」后恢复正常。如果此时直接发送，是否会把另一个 Workspace 的 Task 接到 ws-card，本轮**未验证**，建议协调者裁定是否另行复现。
3. 执行侧问题：AX 点击输入框后，用前台 `type_text` 输入时首字符两次丢失。Turn 3 的输入因此存成了「eply with…」，终端命令变成「cho degraded-probe」（被拒，不影响判定）。
4. D1 退出后，隔离数据区的 `run/activate.sock` 残留，`gateway.sock` 已清理。下次启动会先删除残留 socket（instance.rs），影响很小，只作记录。
5. Verification 只显示最近的 Task。要复核旧 Task 的计划行，只能先发一轮让它重新成为最近的 Task，所以本轮看到的是计划 v4（沿用 v3 的调整），不是 v3。

## 74 能否关闭（逐项，供协调者判定）

- 验收 3「五步启动、数据区独占、二次聚焦、启动诊断、隔离自检降级」在 Tier A 上**全部有证据**：五步与二次转交见 60014fae 轮，诊断导出见 3b，无锁诊断见 D2，隔离降级见 D1。
- Go to Folder 是观察项，不是验收行：Return 仍会关闭整个面板并静默不写文件，Escape 不会；经候选行可以完成导出。是否需要产品修复或提示，由协调者按第 64 步的裁定处理。
- 验收 1、2、4、5、6 已在 60014fae 轮通过，本轮没有出现反例。
