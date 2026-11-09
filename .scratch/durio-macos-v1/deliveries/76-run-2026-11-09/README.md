# 76 Tier A 固定样本运行（2026-11-09）

执行者：76 样本子 agent。对象：A′ `~/Durio-artifacts/2026-11-09/k2ad/a/durio.app`（CDHash `bec636f2…`，Team 4WSZ5T33CY，产品 `d347ecba`／INT `fa7a15fb`），默认数据区 v40，钥匙串凭证 `opendesign-p1`，Workspace `~/Durio-artifacts/2026-11-09/76-ws`。绑定见 `binding/binding.md`，逐步事实见 `real-run/log.md`。本文件不关闭 47／76，不改 18 行定义。

## 计数与首个失败

- **ModelRequest 31 / Attempt 31**（上限 30 / 40）。ModelRequest **越线 1**：MR=30 后于 10:14:24Z 点停止，第 31 次已在 10:14:16Z 发出。全部 200、无自动重试；之后 0 次模型请求。
- **首个失败**：R1 预算越线（执行侧，非产品缺陷）。Run 停止后 failed/model/"This operation was aborted" 由该操作造成。
- **首个产品侧异常（原因未定）**：系统「打开文件夹」面板 cmux 与用户都无法操作（cmux 光标覆盖窗撤掉后用户仍点不动）；Workspace 最终经「打开请求」（`open -a`，单实例转交）进入，用户按 Esc 关闭面板后排队请求自动生效。
- 其它观察：WebView 输入框把 `--` 替换为破折号（终端命令被改写）；整批恢复遇已恢复文件按 changedSince 冲突整批暂缓，「只恢复无冲突项」可完成；Verification Plan v1 在空目录受理时生成，未识别后来出现的 package.json 测试入口。

## S1–S14

| 步骤 | 结果 | 要点 |
| --- | --- | --- |
| S1 | 通过 | Finder 双击；首启 4✓＋工具链「–」（未登记，S2 前状态）；重开 5/5 ✓；无系统提示 |
| S2 | 通过 | 产品内发现并登记 node/npm/pnpm；修订 1 凭证「可用」；Run 面板可派发 |
| S3 | 通过（经打开请求） | 空、非 Git；系统面板路径见上「异常」，该路径本轮未验证 |
| S4 | 通过 | 样本原文键入（97 字符回读一致）；真实 Pi 经中继；审批、Seatbelt 边界可见 |
| S5 | 通过 | npm install exit 0，下载落在 Workspace 与执行侧替代 home；corepack/pnpm：不适用（未用 pnpm） |
| S6 | 未验证 | ToolCall 内 tsc、vitest 33 通过、build exit 0；VerifyReport「有必需条件未验证」，Run 因预算被停，验证未完成 |
| S7 | 通过 | listen 5173 审批（批准一次，未存规则）→ 127.0.0.1:5173 就绪；Run 停止后随之收束 |
| S8 | 通过 | Chrome 156：添加 3／完成 1／删除 1／刷新保留。dev server 为执行者经产品终端重启（Agent 实例已随 Run 收束） |
| S9 | 通过 | 文件树、Monaco 打开 App.tsx、终端 xterm 输出、ToolCall 输出 |
| S10 | 通过 | 逐文件：Diff、接受 README（绑定 sha256＝磁盘）、拒绝 .gitignore（恢复＝删除，与磁盘一致） |
| S11 | 通过 | 整批恢复逐项报告；只恢复无冲突项 27 项；前后清单留档；node_modules 被排除 |
| S12 | 未验证 | Trace 汇总与逐次 usage、参考费用未知（不计 0）、结果率分母 0 已见；核心库逐次回读；**界面内请求原文／响应流未打开** |
| S13 | 通过 | ⌘Q 协调停止终端、全部进程退出、正常退出标记；双击重开历史可查 |
| S14 | 未验证 | 模式法 0（假阳性均为第三方包）；按值计数需用户运行 `manual/s14-value-count.sh` |

R8、R5 结果见下节。

## 18 行（本轮）

全部仍为 **未验证**：E0 前置不满足（62、63、68、74、75 open），且 S6、S12、S14、R5 未验证，R1 越线。各行本轮新增的真实证据：跨模块 1 → S1–S13；跨模块 2 → 真实 listen 审批批准、keep 审批随 Run 停止 stale；跨模块 3 → 未覆盖（R5 待用户）；跨模块 4 → S7 就绪与随 Run 收束；跨模块 5 → S12、S13；跨模块 6 → R8（见下）；责任 1 → S3（面板异常）、S9；责任 2 → S10、S11；责任 3 → S10、S11；责任 4 → S13；责任 5 → S12；责任 6 → S6 未完成；责任 7 → 修订 1、凭证每次发送前重读（界面说明）、31 次可追溯；责任 8 → S14 未完成；责任 9 → Gateway 1 次启动、中继端点；责任 10 → 数据区前副本、v40 无迁移；责任 11 → S1、S13 双击；责任 12 → 隔离自检通过、ToolCall 执行边界与 `/tmp` 拒绝。
