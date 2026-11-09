# 候选 60014fae 原生复核：74 首次使用、S6、mono-dash、R5 准备（2026-11-10）

执行者：native-recheck 子 agent（Claude Code）。对象：签名 A `~/Durio-artifacts/2026-11-09/final-60014fae/signed/a/durio.app`，CDHash `bace870560fe3297f4c7af41a8268de1f21759cd`，Apple Development（Team 4WSZ5T33CY），`verify --deep --strict` 0，主程序 sha256 `11829753…7556`（`binding/a-precheck.txt`）。INT `5dd26a5e`（产品字节 = 60014fae）。时间为 UTC（本地 +8）。未推送、未写 INT／main／GitHub；未改钥匙串、TCC、信任设置；未读、未打印、未键入凭证值；未向任何旧 PID 发信号。

## 0 收尾与归档（`run/s0-quit-and-archive.txt`）

- 旧 A（pid 3298，final-9c8d8c95）经 cmux ⌘Q →「确认退出并停止活动」退出（`shots/s0-01-quit-old-a-dialog.png`）；host.log `shutdown forced:false`，Gateway 3326 OnTerminate；无残留进程。
- 数据区改名归档（不删除）：`~/Library/Application Support/app.durio.desktop.dev` → `app.durio.desktop.dev.v40-76final-20261110`（改名前后逐文件 SHA 清单摘要一致 `3267c6a5…a399`）；`~/Library/Caches/app.durio.desktop.dev` → 同名后缀。

## 1 票 74 首次使用（空数据区）

`open <A>` 启动（宿主 41373，Gateway 41422）。SecurityAgent 监视全程 0 命中（`securityagent-watch.txt`）。

| 74 验收行 | 结果 | 事实 | 证据 |
| --- | --- | --- | --- |
| 1 Tier A 构建启动、.dev identifier、独立开发数据区 | 通过（启动方式为 `open`，非 Finder 双击） | identifier `app.durio.desktop.dev`，新建数据区 `~/Library/Application Support/app.durio.desktop.dev`，「已建立新的核心库 · 新数据区，核心库 v40」 | `shots/s1-01-first-launch-diagnostics.png`、`run/s1-launch.txt` |
| 2 随包运行时与资产 | 通过（观察） | 随包 Node v26.13.0、Gateway 协议 v11、pi-sdk 1.4.0／adapter 0.1.0；Monaco、xterm 正常；工具链页注明「随包的 Node 只供 durio 自身使用」 | 同上、`mono/` |
| 3 五步启动、独占、二次聚焦、诊断、降级 | 部分通过 | 五步：单实例 ✓、数据目录与迁移 ✓（新建 v40，快照「–」无需保护）、隔离自检 ✓、Gateway 1 次尝试 ✓、工具链「–」（未登记，符合首次）；二次实例经 `open -a` 转交 ✓。诊断导出与隔离降级本轮未复核 | `shots/s1-01…`、`shots/s3-01-open-request.png` |
| 4 首次模型设置、工具链登记、目录打开、工作台 | 通过 | 设置页键入 B6 地址、B7 model ID、B8 引用名 `opendesign-p1`，凭证框留空（「留空则保留钥匙串中已有的凭证」）→ 设置修订 1、凭证「可用」「启用」，无提示；「发现工具链」→ 勾选 Node（/opt/homebrew/bin/node → Cellar 26.8.2）与 npm（npm-cli.js），pnpm 未勾 →「已登记所选工具链」；`open -a` 打开 `~/Durio-artifacts/2026-11-10/ws-60014fae`（空、非 Git）「已打开并新登记」；工作台 Run／编辑器／终端可用 | `shots/s2-01…05`、`shots/s3-01` |
| 5 签名重建后 Keychain／TCC 不重弹 | 通过（Keychain）；TCC 未触及 | 新 CDHash 读取 A′ 建的条目：保存与 19 次请求均无 SecurityAgent；Workspace 不在受保护目录，未触发 TCC | `securityagent-watch.txt` |
| 6 记录构建、SDK、签名身份 | 通过 | `binding/a-precheck.txt`；构建记录见 INT `final-60014fae-2026-11-09/README.md` | — |

凭证路径真实请求：S4 第 1 个 ModelRequest 即 HTTP 200，Run 凭证来源「登录钥匙串 opendesign-p1（设置修订 1）」。未单独另发请求。

Go to Folder 观察项本轮未复核。

## 2 S4–S7 与 S6 复核

- S4：键入样本原文 97 字（sha256 `6851c40e…3616`）。Run 1 `01a1c110-1b30-7070-a6cb-5aa0edd73fff` completed，32 个 ToolCall 全部 exit 0；Pi 自然运行 `npm test`、`npm run build`、`npm run dev -- --host 127.0.0.1 --port 5173 --strictPort`（`run/run1.txt`）。
- S7：listen localhost:5173 审批 → 批准一次（未存为规则），127.0.0.1:5173 监听；Run 结束后 dev server 随之收束（被信号 15 终止）（`shots/s7-01-approval-listen-5173.png`）。
- Run 1 的 VerifyReport 为计划 v1：受理 Turn 1 时 Workspace 为空，没有 package.json，只有 requirement 与「测试：没有可执行的命令」，因此无法检查 test／build（`shots/s6-01-verifyreport-turn1-plan-v1.png`）。与 76-final 一样，计划需要在有 package.json 之后的新 Turn 才含命令，所以同一 Task 发第 2 轮「请再运行一次测试和构建，确认都通过。」。
- Run 2 `01a1c115-60b4-765f-b8ea-62b71df767c4` completed，2 个 ToolCall：`npm run test`（hex `6E706D2072756E2074657374`）、`npm run build`（hex `6E706D2072756E206275696C64`），无 cd、无管道、无 `; echo`。
- **S6 通过**：VerifyReport（计划 v2）test「通过：vitest 报告 通过 16／失败 0／跳过 0（共 16）」、build「通过：只有退出码作依据」，均为 ToolCall 01a1c115、计划 v2、被测输入 18 个文件；`verification_check` 两行 conclusion passed。总结论仍为「有必需条件未验证，未完成」，唯一未过项是 requirement（待需求审阅或用户验收，按设计）（`shots/s6-02…03`、`run/s6-verify.txt`）。

## 3 mono-dash（逐键键入，截图各一）

| 表面 | 结果 | 证据 |
| --- | --- | --- |
| 终端命令 `echo a -- b --port 1`：输入框、命令卡、xterm 输出 | 通过：空格与两个连字符分明；存储 hex `6563686F2061202D2D2062202D2D706F72742031` | `mono/m1-*` |
| 管道 `cat` 标准输入 `x -- y`：输入框、cat 输出 | 通过 | `mono/m2-*` |
| Agent `npm run dev -- --host 127.0.0.1 --port 5173 --strictPort`：审批卡、终端（Run 起的 dev server）卡、ToolCall #28 | 通过 | `mono/m3-*`、`mono/terminal-session-hex.txt` |
| 另存为 `it's--a.txt`：输入框、编辑器标签与标题、文件树 | 通过；文件名字节 `6974 2773 2d2d 612e 7478 74` | `mono/m4-*` |
| Verification 改用的命令 `npm test -- --run "a b"`：输入框、计划行 | 通过；计划 v3（adjusted，script:test）存储原样，无 `E28094` | `mono/m5-*` |

另存为的前提：编辑器只在文件被外部修改或删除时提供「另存为…」。执行者在 Workspace 用 shell 新建 `mono-probe.txt`，在产品中打开，再从 shell 删除，然后另存为 `it's--a.txt`。Workspace 因此多出 `it's--a.txt`（16 B）。

## 计数

- 本轮 ModelRequest 19 / Attempt 19（Run 1 17/17，Run 2 2/2），全部 completed／HTTP 200。新数据区累计 Run 2／MR 19／Attempt 19／ToolCall 34（`run/counts-pre-r5.txt`）。

## 异常与观察

1. mono-dash 调整后，VerifyReport 正确判为计划 v3、test「证据已失效：检查方法已变」（`mono/m5-verifyreport-v3-stale.png`）；但同一页的计划 v3「测试」行仍显示「通过 · … 计划 v2」的绿色结果，与总结论并列，容易误读。计划 v3 让 S6 之后的 VerifyReport 变成 script:test 未验证；S6 判定用的是调整前的计划 v2 截图与数据库记录。
2. 编辑器路径框的 pixel 点击之后页面会跳动（可能是 Monaco 获取焦点），第一次打开 `mono-probe.txt` 没有成功；之后改从文件树打开。这是执行侧的问题。
3. Run 1 结论里 Agent 说 curl 复查端口返回 “Operation not permitted”，这是因为 Seatbelt 拒绝 loopback，属于设计行为。

## 4 R5 准备（未判定）

- 新任务框（点「新任务」后）已键入「列出当前目录中的文件」，未发送（`manual/r5/r5-00-prepared-task.png`）。
- 采集脚本 `manual/r5/r5-collect.sh`：与 76-final 的版本相比，只改了路径，时长改为 25 分钟，Attempt 查询改为 limit 3。窗口 1826，PID 52383，16:20:40Z 启动，输出写到 `manual/r5/offline/`。
- SecurityAgent 监视（PID 40746）继续运行，等 R5 结束后由执行者停止。

## R5 判定（2026-11-10 追记，用户亲手断网）

**结论：通过。** 用户回复「已恢复」后，执行者创建 `manual/r5/STOP`，采集器在 16:37:47Z 退出（日志末行 `exit (stop=yes)`）。核心库副本回读见 `manual/r5/r5-readback.txt`。

| 时间（UTC） | 事实 | 来源 |
| --- | --- | --- |
| 16:29:08.230Z | Run `01a1c124-5d06-70e0-8f59-287a4a3c5f14` 受理（新 Task，输入「列出当前目录中的文件」，凭证来源为登录钥匙串 opendesign-p1） | readback |
| 16:29:08.247Z | ModelRequest #1 的 Attempt 1 为 upstreamUnreachable | readback |
| 16:29:09.467Z | Attempt 2 为 upstreamUnreachable，与上一次间隔 **1.220 s** | readback |
| 16:29:14.174Z | Attempt 3 为 upstreamUnreachable，与上一次间隔 **4.707 s** | readback |
| 16:29:14.188Z | Run 结束：failed／model。ToolCall 0 个，stop_requested_at 为空，说明是自然失败 | readback |
| 16:29:09–16:29:22Z | 采集器探测：curl 报 `Could not resolve host`，网络处于断开状态 | `offline/collect.log` |
| 16:29:29Z 起 | 网络恢复：首次 TLS 035，16:29:38Z 起 curl 返回 404 | 同上 |
| 16:29:16Z–16:37:44Z | 计数一直是 Run 3／MR 20／Attempt 22，网络恢复后没有续发 | 同上 |

- 计数：1 个 ModelRequest、3 个 Attempt，都是 upstreamUnreachable。两次间隔 1.22 s 和 4.71 s，分别落在票 15 保留的 0.75–1.25 s 和 3–5 s 区间内。
- 卡片（`manual/r5/r5-01-card-failed.png`，16:29:19Z）原文为「● 失败 · 模型调用 · 第 1 轮 · 列出当前目录中的文件」，正文是「无法连接模型服务：网络不可用，或服务地址无法访问。请检查网络后重新发送；连接错误原文见 Trace 中各次 Attempt 的记录」，与要求逐字一致，不含 JSON。
- Trace（`manual/r5/r5-02-trace-attempts-dns.png`）里每次 Attempt 都标为「无法连接上游」，并显示原文 `error sending request for url (https://amr-link.open-design.ai/v1/responses)：client error (Connect)：dns error：error resolving DNS：failed to lookup address information: nodename nor servname provided, or not known`。
- 注意：核心库中 `run.status_detail` 仍是 `durio-relay API error (502): {"message":"durio relay: 无法连接上游","type":"durio_relay"}`。界面卡片不显示这段文字，所以只记录，不影响判定。
- SecurityAgent 监视：在 16:38:28Z 通过 STOP 文件停止，全程 0 次命中。

最终计数：本轮 ModelRequest 20／Attempt 22（S4–S6 共 19/19，R5 1/3）。
