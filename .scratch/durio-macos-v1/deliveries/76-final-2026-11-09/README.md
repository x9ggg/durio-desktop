# 76 最终候选完整重跑（INT 9c8d8c95，2026-11-09）

执行者：76 最终子 agent。对象：最终 A `final-9c8d8c95/signed/a/durio.app`（CDHash `5dfe72ac…`）、B（`5656207c…`），Team 4WSZ5T33CY。默认数据区 v40，只追加记录。Workspace 为 `~/Durio-artifacts/2026-11-09/76-ws-final`。绑定信息见 `binding/binding.md`，逐步事实见 `real-run/log.md`。本文件不关闭 47／76，也不改 18 行的定义。

## 计数与首个失败

- **本轮 ModelRequest 28 / Attempt 30**：主样本 27/27（第 1 轮 16/16，第 2 轮 11/11），R5 为 1/3。数据区累计 59/61（含上轮 31/31）。R1 已不设次数上限，截止时间之前完成。
- **首个失败**：第 1 轮第 16 次 ModelRequest 收到上游 HTTP 520，Run failed/model。按产品设计，收到 HTTP 响应后不重试，因此这是上游故障，不是产品缺陷。用户允许在同一 Task 续作，第 2 轮完成。
- **执行侧失误**：S1 第一次双击时，cmux 复用了旧 Finder 窗口，启动了旧 A′。发现后按产品流程退出，未发出任何请求。

## S1–S14

| 步骤 | 结果 | 要点 |
| --- | --- | --- |
| S1 | 通过 | Finder 双击最终 A；五步启动检查全部 ✓；无系统提示（首次误启 A′ 已记录） |
| S2 | 通过 | 设置修订 1，opendesign-p1「可用」，读取无钥匙串提示（条目由 A′ 创建，换成 A 后不再重弹）；工具链与登记一致；可派发 |
| S3 | 通过（经打开请求） | `open -a` 单实例转交；空目录、非 Git；无 TCC 提示 |
| S4 | 通过 | 键入样本原文 97 字（回读 verified）；真实 Pi 经中继发出；审批与 Seatbelt 边界可见 |
| S5 | 通过 | npm install 等 33 个 ToolCall 全部 exit 0；corepack/pnpm 不适用（本次未用 pnpm） |
| S6 | 失败 | Run 自然完成，拿到 VerifyReport（计划 v2）：「有必需条件未验证，未完成」。test/build 显示「尚未检查」，原因是 Agent 的实际命令与计划命令不一致；需求条件待审阅 |
| S7 | 通过 | 审批 listen 5173（批准一次，未存为规则）→ 在 127.0.0.1:5173 就绪；Run 结束后随之收束 |
| S8 | 通过 | Chrome 156 访问 127.0.0.1:5173：添加 3 条、完成 1 条、删除 1 条，刷新后保留。dev server 由执行者在产品终端启动 |
| S9 | 通过 | 文件树；Monaco 打开 App.tsx；xterm 和 ToolCall 输出可见 |
| S10 | 通过 | 逐文件处理：查看 index.html 的 Diff 后接受（版本 sha 与磁盘一致）；拒绝 .gitignore（恢复操作即删除，结果与磁盘一致） |
| S11 | 通过 | 整批拒绝因冲突而暂缓并逐项报告；选「只恢复无冲突项」，恢复 24 项；有前后清单；恢复后不沿用旧验证结果 |
| S12 | 通过 | 在界面内打开请求原文（已脱敏）和响应流；逐次 usage 可见；参考费用显示「未知」（不计为 0）；结果率分母为 0；可在核心库回读 |
| S13 | 通过 | ⌘Q 时协调停止终端，进程全部退出，5173 端口释放，`forced:false`；双击重开后历史可查 |
| S14 | 通过（13:57Z 补） | 按模式扫描 0 处命中；用户本人运行 `manual/s14-value-count.coordinator.sh` 按值计数，8 个位置全部 0（见下文「S14 按值计数」） |

## S14 按值计数（2026-11-09 追加）

- 用户本人约 13:57Z 运行协调者版脚本 `manual/s14-value-count.coordinator.sh`（与执行者原稿 `manual/s14-value-count.sh` 相比：用 `grep -f` 读进程替换，值不进命令行参数；并增加 76-ws、76-data-before、76-run-2026-11-09 三个位置）。钥匙串授权选「允许」，不是「始终允许」；`securityagent-watch.txt` 记录 SecurityAgent 13:57:25–27Z，末行为协调者停止监视。
- 输出全部为 0：默认数据区 Application Support、Caches、Workspace 76-ws／76-ws-final、数据区备份 76-data-before／76-final-data-before、证据目录 76-final-2026-11-09／76-run-2026-11-09（原文见 `manual/s14-value-count.coordinator.txt`）。
- 结论：**S14 通过**。凭证值从未被读取或写入任何日志。

## K2／T1 复核

- K2：**PASS**。A 创建条目、B 读取，全程无提示（SecurityAgent 0 命中），假上游 2 次 authOk；删除后回验 44（`k2/README.md`）。
- T1：**PASS**。A、B 访问 `~/Documents/durio-t1-20261109` 均未弹 TCC，都读到了 probe.txt（`t1/README.md`）。

## 64 原生步骤 1–8

全部**通过**。系统「智能引号和破折号」为默认开启，步骤 4 的对照证实替换确实生效。终端命令、标准输入、另存为、文件路径、改用的命令，存储的字节都是原样 `--` 和直引号。另发现等宽字体把 ` --` 渲染得粘连，属于显示问题，见 `repair64/README.md`。

## R8

**PASS**。对 Gateway 254（属于 A 的 bundle，当时没有进行中的 Run）执行一次 `kill -9`，约 2 s 后自动拉起 2565（「已连接」）。之后 ⌘Q 正常退出，shutdown 同时列出 254 和 2565；复核 cdhash 后双击重开（宿主 3298），上次退出状态 clean，数据库 v40 ready，Gateway connected，隔离 passed，计数不变。降级态出现时间太短，未观察到（`manual/r8/`）。

## R5

**通过**。用户亲手断网，离线采集脚本记录：断网时发出 1 次 → 1 个 ModelRequest、3 个 Attempt，均为 upstreamUnreachable（DNS），约 5.4 s 后 Run failed，卡片显示失败、没有卡住；网络恢复前 Run 已终止，恢复后没有续发（`manual/r5/README.md`）。

## 18 行（本轮）

全部仍为**未验证**：E0 前置不满足（50、51、62、63、64、67、68、74、75 仍 open），且 S6 失败（S14 原为未验证，13:57Z 按值计数后为通过）。各行本轮新增的真实证据：

- 跨模块 1：S1–S13。
- 跨模块 2：真实 listen 审批，批准一次。
- 跨模块 3：R5 断网闭环；第 1 轮上游 520。
- 跨模块 4：S7 就绪并随 Run 收束；终端 dev server 在退出时被协调停止。
- 跨模块 5：S12、S13。
- 跨模块 6：R8。
- 责任 1：S3、S9、T1。
- 责任 2、3：S10、S11。
- 责任 4：S13。
- 责任 5：S12。
- 责任 6：S6 失败。
- 责任 7：修订 1，28 次请求可追溯，K2。
- 责任 8：S14 通过（模式 0；按值 8 处均 0）。
- 责任 9：Gateway 中继。
- 责任 10：数据区备份；v40 无迁移。
- 责任 11：S1、S13 双击；K2/T1 重建后不重弹。
- 责任 12：隔离自检；Seatbelt 边界。

## 回执

`artifact-receipt-main.txt` 在 R8 之前生成；`artifact-receipt-final.txt` 为最终清单。
