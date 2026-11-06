# 票 76：P1 固定样本与阶段验证方案（草稿）

日期：2026-11-04。分支 `codex/p1-76-plan`，基线 `7e7c46e20aae2ac4ac701d79f09467ad44e217ec`（集成分支 `codex/p1-remaining` tip）。责任票：[76：完成 P1 固定样本与阶段验收](../../../issues/76-p1-stage-acceptance.md)；父规格：[47](../../../issues/47-p1-create-and-run.md)。

**本文件只是方案。** 起草时未实施产品代码，未运行产品测试、真实模型、Keychain、证书／签名或 TCC 操作，未构建 Tier A，未读取 env 或凭证。`<待绑定>` 由票 74 产出及执行前核对填写；`<待用户定>` 由用户在授权时给出。旧 P0 的真实调用授权（票 46）不继承。以下任何一步都不构成 P1 通过；父票 47 与票 76 的接受和关闭交用户决定。

来源适用顺序沿用父规格：用户后续明确指示 → [票 40](../../../issues/40-scope-and-acceptance-consolidation.md#answer) 收口 → 责任票现行 Answer → [47 的 18 行映射](../../../issues/47-p1-create-and-run.md#18-行验收映射)。结果规则见[验收契约](../../../../../docs/acceptance/README.md)：通过／失败／未验证／不适用；任一门槛非通过，P1 不通过。

## 1. 固定样本

### 1.1 需求原文（不改写）

- [票 02](../../../issues/02-scope-and-stages.md#answer)：「从**非 Git 空目录**创建并运行一个 **React＋TypeScript 纯前端待办应用**，作为固定验收样本。其核心行为是添加、完成、删除条目，并在刷新后保留数据。Node 是首批项目工具链的一部分；这个固定样本不增加后端服务范围。」
- 同票闭环：「选择空目录并给出任务；Agent 生成项目、安装依赖、运行测试与构建、启动开发服务器；用户能在外部浏览器实际操作核心功能，并能在 durio 审阅／接受改动、回退及查询关联请求与用量。命令退出 0、端口监听或单张静态界面不能单独证明“项目已创建并运行”。」
- [p1.md](../../../../../docs/acceptance/stages/p1.md) 跨模块 1：「空目录到真实运行（首个闭环：生成、安装、测试、构建、启动，外部浏览器可操作，durio 内审阅／接受／回退／查请求）」，证据「自动＋手动」。
- [票 76 验收标准](../../../issues/76-p1-stage-acceptance.md#acceptance-criteria) 第 2、3 条：从双击应用开始，经真实 Pi 生成；没有新增后端服务；外部浏览器添加／完成／删除并刷新确认保留；durio 内文件／终端输出、逐文件或整批审阅接受／拒绝、检查点恢复及请求查询都可操作。

### 1.2 技术栈约束

文档已定：React、TypeScript、纯前端、无后端服务；Node 为用户登记的项目工具链，随包 Gateway Node 不充当项目 Node（票 47 §10、票 54）。

文档**未定**：包管理器（npm／pnpm）、构建工具、测试框架、刷新保留的实现方式、Pi 收到的任务输入原文。本方案不把它们加成门槛；执行时如实记录 Pi 的实际选择（见绑定位 B9、B10）。

### 1.3 交给 Pi 的任务输入（2026-11-04 用户裁定 D1：采用本原文）

仅由 1.1 原文转写，不增加要求：

> 在当前空目录中创建一个 React＋TypeScript 的纯前端待办应用：可以添加、完成、删除条目，刷新页面后条目仍然保留。不要添加后端服务。完成后安装依赖、运行测试和构建，并启动开发服务器。

执行前把上述原文写入 `binding/sample-input.txt` 并计算 SHA-256 冻结，执行中不再修改。不指定包管理器：Pi 在已登记且获授权的工具链范围内自行选择（D1）。

### 1.4 验收步骤

| 步骤 | 动作 | 观察（不以单项替代闭环） | 证据 |
| --- | --- | --- | --- |
| S1 | 从 Finder 双击 B1 绑定的 Tier A 构建 | 五步启动诊断全部通过、无开发终端维持；数据区为 B12 | 截图、宿主日志片段、进程表（只列 durio 进程） |
| S2 | 首次配置：模型服务（B6–B8）与凭证（R2）；登记工具链（B9） | 设置修订号、凭证状态「可用」、工具链核对状态；Run 面板可派发 | 截图、核心库只读回读 |
| S3 | 打开 B11 绑定的非 Git 空目录 | Workspace 呈现；空目录基线建立 | 截图、`ls -A` 与 `git rev-parse` 失败输出 |
| S4 | 输入 1.3 的任务，发出 | 真实 Pi 经中继发出请求；工具调用经授权、Seatbelt 与写入保护 | Run／ModelRequest／ToolCall ID、Trace 截图 |
| S5 | 依赖安装 | 安装命令经产品路径、在边界内完成；若实际使用 pnpm，覆盖 corepack 首次获取（55 登记风险）；未使用则如实记「本次未覆盖 corepack 路径」，不为覆盖它另行发起真实生成（D1） | ToolCall 输出、退出事实、下载落点核对 |
| S6 | 测试、构建 | Verification Plan 来源、实际命令、对象版本、退出与报告；零测试／skip 不判通过 | VerifyReport 截图与回读 |
| S7 | 启动开发服务器 | 启动中→就绪→实际地址；就绪依据对应受管实例 | 服务状态截图、监听地址 |
| S8 | 外部浏览器（B14）打开实际地址：添加、完成、删除条目；刷新 | 三种操作实际生效；刷新后数据保留 | 每步截图或录屏；浏览器与地址 |
| S9 | durio 内查看文件与终端输出 | 文件树、Monaco 打开生成文件；终端／命令输出可查看 | 截图 |
| S10 | 审阅、接受与拒绝／回退：操作粒度逐文件或整批任选其一（D6） | 审阅、接受、拒绝／回退各须有适用证据（择一只指粒度）；接受绑定实际版本；拒绝／回退结果与磁盘一致 | 截图、Change Batch 回读 |
| S11 | 检查点恢复（在 S8 证据归档之后，因为会改变样本） | 恢复结果逐项报告；恢复后不继承旧验证 | 截图、恢复前后文件清单与哈希 |
| S12 | 请求查询与用量 | 从 Run 打开逐次 ModelRequest 原文、响应、usage（缺失≠0）、参考费用与结果率（票 75） | 截图、核心库回读 |
| S13 | ⌘Q 退出后重开（双击） | 历史 Session／Run／请求仍可查询；后台作业状态与退出协调一致 | 截图、日志 |
| S14 | 凭证泄露计数 | 数据区、执行侧数据区、日志、Workspace、交付目录中凭证值匹配数（只计数，不输出值） | `real-run/credential-leak-counts.txt` |

## 2. 绑定位（执行前填写，执行中不改）

| 编号 | 绑定对象 | 值 | 来源／取得方式 |
| --- | --- | --- | --- |
| B1 | Tier A 构建提交（完整 SHA）与产品代码提交 | `<待绑定>` | 票 74 Closeout |
| B2 | bundle 路径 | `<待绑定>` | 票 74 |
| B3 | 主可执行文件 SHA-256；bundle 全文件清单 SHA-256 | `<待绑定>` | `capture-binding.sh` |
| B4 | cdhash；签名身份（期望 Authority 为「Durio Dev」）；identifier（期望 `app.durio.desktop.dev`）；TeamIdentifier | `<待绑定>` | `codesign -dvvv` 只读输出 |
| B5 | 随包运行时：Node（`fetch-sidecars.mjs` 现为 v26.13.0）、Gateway adapter 版本、Pi SDK `@earendil-works/pi-coding-agent` 版本（基线 `packages/gateway/package.json` 为 1.4.0）、监督器构建 | `<待绑定>` | bundle 内资产与 74 记录 |
| B6 | Provider Binding：控制侧 Pi SDK；模型服务 OpenDesign／OpenAI Responses；Base URL | `<待绑定>`（P0 为 `https://amr-link.open-design.ai/v1`，不自动沿用） | 用户提供 |
| B7 | model ID 与参数；durio 模型设置修订号 | `<待绑定>`（P0 为 `deepseek-v4.1-flash`，不沿用其能力描述） | 用户提供；设置面板 |
| B8 | 凭证来源：登录钥匙串 service `app.durio.desktop.dev.model-service`、account（凭证引用名） | `<待绑定>` | 用户提供；R2 |
| B9 | 项目工具链：node／npm／pnpm 实际路径、版本、文件身份；`COREPACK_HOME`（执行侧替代 home）；pnpm 是否为 corepack shim | `<待绑定>` | 工具链面板登记结果；版本见下方注 |
| B10 | Pi 实际选用的包管理器、构建工具、测试框架 | 执行后记录 | ToolCall 与 `package.json` |
| B11 | Workspace 路径：空、非 Git（自身及上级无仓库）、非拒绝位置；是否处于 TCC 保护目录 | `<待绑定>` | 用户指定；`ls -A`、`git -C … rev-parse` |
| B12 | 数据区：`~/Library/Application Support/app.durio.desktop.dev/`（固定、不可配置）；执行前 schema 版本与 `core.db` SHA-256；备份位置 | `<待绑定>` | 只读回读、复制备份 |
| B13 | 自动检查对象：在 B1 上的 `pnpm check` 记录（复用或新跑） | `<待绑定>` | `pnpm check:evidence` |
| B14 | 外部浏览器名称与版本 | `<待绑定>` | 用户指定 |
| B15 | 本次授权记录（逐项 R1–R9 的同意原文、时间、截止） | `<待用户定>` | 用户回复原文 |
| B16 | 各子票 48–75 关闭状态与接受候选 | `<待绑定>` | 逐票元数据 |

**工具链版本注：** 票 55 实施时本机为 Homebrew node v26.8.2／npm 11.19.1／pnpm 12.16.1（仅供参考，执行时重新记录）。Homebrew pnpm 是 corepack shim；在替代 `COREPACK_HOME` 为空时，**任何 pnpm 调用（包括 `pnpm --version`）都可能触发下载**。因此绑定阶段只记录 pnpm 路径与文件身份，不运行它；版本在 R6 授权下由产品路径首次运行时取得。npm 已在 55 经产品路径实测安装；pnpm／corepack 闭环未测（[55 协调者核对](../../../issues/55-authorized-seatbelt-command.md#closeout-record2026-11-03本地关闭)、[76 Comments](../../../issues/76-p1-stage-acceptance.md#comments)）。若 Pi 实际使用 pnpm，S5 必须经产品路径实测该段；未使用时该风险记「不适用（本次未用 pnpm）」，不记通过。

## 3. 既有 18 行逐行

行定义见[父规格映射](../../../issues/47-p1-create-and-run.md#18-行验收映射)，承接子票见[入口覆盖表](../../../README.md#既有-18-行验收的子票覆盖)。截至基线，已关闭的子票为 48–56、62，其余均 open；未关闭票的证据须在其 Closeout 后按 B1 核对适用性。「已有自动证据」只列已关闭票的入口，不表示本行已通过。

| 行 | 承接子票 | 已有自动证据（截至基线） | 76 需补（手动／真实，或核对适用性） | 结果 |
| --- | --- | --- | --- | --- |
| 跨模块 1：空目录到真实运行 | 61、63、65、68、74、76 | 无（均 open） | S1–S14 全部；子票端到端自动用例在 B1 上适用 | 未验证 |
| 跨模块 2：批准／拒绝／取消／过时审批 | 57、58、59 | 无（均 open） | 仅核对子票自动证据适用于 B1；固定样本中遇到的审批如实记录 | 未验证 |
| 跨模块 3：安装／工具／模型／网络故障 | 54、55、61、64、70、76 | [54 Closeout](../../../issues/54-register-toolchain.md#closeout-record2026-11-03本地关闭)（缺工具诊断）、[55 Closeout](../../../issues/55-authorized-seatbelt-command.md#closeout-record2026-11-03本地关闭)（产品路径 npm 安装实测；[交付](../../55-authorized-seatbelt-command/README.md)） | 断网手动（R5）；S5 若用 pnpm 则 corepack／pnpm 产品路径实测（R6）；4xx／5xx／鉴权／断流只用假上游，不用真实调用制造 | 未验证 |
| 跨模块 4：开发服务器退出／端口占用 | 64、65、66 | 无（均 open） | 核对适用性；S7 观察真实就绪状态 | 未验证 |
| 跨模块 5：历史／Trace／未知 | 60、70、71 | 无（均 open） | S12、S13 的真实请求回读 | 未验证 |
| 跨模块 6：Gateway 崩溃／强杀重启 | 56、59、72、73 | [56 Closeout](../../../issues/56-durable-command-replay.md#closeout-record2026-11-04本地关闭)（Accepted 后 SIGKILL 记录仍在；[交付](../../56-durable-command-replay/README.md)） | 强杀手动（R8）：在 Tier A 中强杀 Gateway 后核对、重建需明确继续 | 未验证 |
| 责任 1：工作台 P1（票 22） | 49、50、51、52、60、73 | [49](../../../issues/49-open-workspace.md#closeout-record)、[50](../../../issues/50-edit-and-save.md#closeout-record2026-11-03本地关闭)、[51](../../../issues/51-buffer-and-external-changes.md#closeout-record2026-11-03本地关闭)、[52](../../../issues/52-file-tree-and-search.md#closeout-record2026-11-03本地关闭) Closeout | 系统对话框与 TCC 手动：49 只测了 ad-hoc debug 构建的桌面文件夹，Tier A 行为取 74 结果（R4） | 未验证 |
| 责任 2：任务控制（票 20） | 57、58、59、62、63、66、68、73 | [62 Closeout](../../../issues/62-version-bound-review.md#closeout-record2026-11-03本地关闭)（[交付](../../62-version-bound-review/README.md)） | 核对适用性；S10、S11 中的实际显示 | 未验证 |
| 责任 3：非 Git 保护与回退（票 09） | 53、62、63 | [53](../../../issues/53-change-batch-baseline.md#closeout-record2026-11-03本地关闭)、[62](../../../issues/62-version-bound-review.md#closeout-record2026-11-03本地关闭) Closeout | S10、S11 实测；核对 63 证据 | 未验证 |
| 责任 4：生命周期 P1（票 10） | 55、58、59、64、66、72、73 | [55 Closeout](../../../issues/55-authorized-seatbelt-command.md#closeout-record2026-11-03本地关闭) | 退出手动（S13 的 ⌘Q 协调） | 未验证 |
| 责任 5：Trace 与用量 P1（票 11） | 60、70、71 | 无（均 open） | S12 真实请求经中继入库的回读 | 未验证 |
| 责任 6：Verification P1（票 12） | 67、68 | 无（均 open） | 核对适用性；S6 的真实 Verification 记录属跨模块 1 | 未验证 |
| 责任 7：单路径模型服务（票 15） | 69、70、75 | 无（69 已整合但 open，真实 Keychain A／B 待授权） | 核对 69 A／B 结论与 70、75 证据；真实发送值可追溯（S12） | 未验证 |
| 责任 8：权限与安全（票 08） | 54、55、57、59、61 | [54](../../../issues/54-register-toolchain.md#closeout-record2026-11-03本地关闭)、[55](../../../issues/55-authorized-seatbelt-command.md#closeout-record2026-11-03本地关闭) Closeout | S14 凭证计数；核对 57、59、61 | 未验证 |
| 责任 9：Agent Gateway（票 07） | 56、60、61 | [56 Closeout](../../../issues/56-durable-command-replay.md#closeout-record2026-11-04本地关闭) | 核对适用性 | 未验证 |
| 责任 10：持久化 P1（票 19） | 48、53、56、69、71、72 | [48](../../../issues/48-upgrade-snapshot.md#closeout-record2026-11-03本地接受与关闭)、[53](../../../issues/53-change-batch-baseline.md#closeout-record2026-11-03本地关闭)、[56](../../../issues/56-durable-command-replay.md#closeout-record2026-11-04本地关闭) Closeout | S14「凭证无明文」在真实数据区计数；B12 迁移前快照回读 | 未验证 |
| 责任 11：部署 Tier A（票 21） | 49、54、55、69、72、73、74 | [49](../../../issues/49-open-workspace.md#closeout-record)、[54](../../../issues/54-register-toolchain.md#closeout-record2026-11-03本地关闭)、[55](../../../issues/55-authorized-seatbelt-command.md#closeout-record2026-11-03本地关闭) Closeout | S1 双击与五步、二次启动聚焦、S13 关窗继续／退出；Keychain／TCC 重建后不重弹取 74 结果并核对与 B1–B4 同一签名身份 | 未验证 |
| 责任 12：隔离（票 25） | 55、57、59、61、64、66 | [55 Closeout](../../../issues/55-authorized-seatbelt-command.md#closeout-record2026-11-03本地关闭)（真实 sandbox-exec、产品路径禁区／loopback） | S1 自检结果；固定样本 ToolCall 的执行边界一行 | 未验证 |

## 4. 真实动作授权清单

每项单独同意或拒绝；未同意的项不执行，相应行保持「未验证」。授权写入 B15，超出截止或预算即停止，追加需新授权。

| 编号 | 对象 | 动作 | 影响 | 停止条件 |
| --- | --- | --- | --- | --- |
| R1 | OpenDesign 真实模型调用（详见 4.1） | 固定样本 Task 内由 Pi 发出的 ModelRequest，含产品有限修复 | 订阅额度消耗；请求／响应原文落入 B12 数据区 | 达到请求上限或截止；鉴权／参数错误；出现未知副作用；记录失效 |
| R2 | 登录钥匙串 service `app.durio.desktop.dev.model-service`、account B8，值为**真实** OpenDesign 凭证 | 用户本人在 durio 设置中输入并保存；之后宿主在发送边界读取 | 登录钥匙串新增一项，ACL 信任 B4 签名身份；agent 不接触、不输出值 | 出现授权对话框（由用户决定允许／拒绝并记录）；同名条目事先存在（先核对来源）；任何值出现在日志或截图中 |
| R3 | 「Durio Dev」签名身份与 B2 bundle | 只读核验签名（`codesign -dvvv`）；76 不创建证书、不签名、不重建 | 无写入 | 76 实际执行文件须与本次冻结的 B1–B4 完全对应，不对应即停止；与 74 所验证构建的比较按 D3（不同合法构建之间 cdhash 可以不同，不据此一律回到 74） |
| R4 | TCC 隐私授权 | 默认**不做**：Workspace 放在非保护位置，Tier A 的 TCC 行为取 74 结果。若用户要求 76 内实测，另列对象（哪个目录）与是否重置 | 可能在系统设置留下授权记录 | 出现授权窗由用户操作；不重置 TCC 数据库 |
| R5 | 本机网络（跨模块 3 断网手动） | 用户亲手断网（D5）：关闭 Wi-Fi 仅在确认没有其他有效上游通路（有线、VPN、热点等）时适用；agent 不修改防火墙、hosts、VPN 或其他网络配置。执行前准备离线可读的步骤与记录表；在单独 Task 发一次输入，观察失败并截图；先确认 Run 已终止或停止已落实，再恢复网络，避免恢复后自动续发 | 整机断网同时中断本 agent 会话，只能由用户亲手完成；上游是否收到请求按实际证据记录，不能确认的发送效果保持未知 | 存在其他有效上游通路；Run 终止／停止未落实前不得恢复网络；尝试次数超过产品重试策略 |
| R6 | 公网 registry（`registry.npmjs.org`）与 corepack | 固定样本依赖安装；若用 pnpm，corepack 首次下载 pnpm 到执行侧 `COREPACK_HOME` | 下载只应落在 Workspace 与执行侧替代 home | 任一 EPERM／越界访问；单命令超时（产品默认 10 分钟）；需要额外资源 |
| R7 | 真实开发数据区 B12（D2：使用固定开发数据区，验收后保留现场） | 执行前正常退出 durio，确认相关写入者（宿主、Gateway、监督器）均已收束，再做完整、一致且经校验的备份：`core.db` 连同 WAL／SHM、Blob 目录及关联文件一并备份并逐文件 SHA-256 校验，不只复制运行中的 `core.db`；Tier A 首启可能迁移（自动快照）；运行写入真实记录 | 日常数据区新增 76 的 Session／Run；不删除既有记录；不默认授权清空、覆盖或恢复原数据区 | 写入者未确认收束；迁移失败或快照缺失；备份校验不一致 |
| R8 | Tier A 的 Gateway（或宿主）进程 | 按精确 PID `kill -9`，一次；不用宽泛 `pkill` | 在途操作中断；开发服务器后台作业状态待核对 | PID 不属于 B2 bundle；重开后核对未完成前不继续新动作 |
| R9 | 本机桌面操作 | cmux-cua 驱动 Tier A 窗口；外部浏览器 B14 访问 loopback 开发服务器；dev server 监听本机端口 | 本机窗口焦点与端口占用 | 端口被无关进程占用时不处理该进程；对话框涉及授权时交用户 |

### 4.1 R1 真实模型细项

| 项目 | 内容 |
| --- | --- |
| Provider／模型 | 控制侧 Pi SDK（B5）→ 本机中继 → OpenDesign／OpenAI Responses；Base URL B6、model ID B7；凭证仅来自 R2 的 Keychain 条目，不用 env 文件 |
| 请求次数／费用上限 | `<待用户定>`：不预设建议值（2026-11-04 用户裁定 R1，不采用原草稿的 ≤ 100 次）。执行授权时由用户明确次数或费用上限、截止时间与停止规则。计数口径须区分 ModelRequest（逻辑请求）与实际发送的 Attempt；产品自动重试产生的 Attempt 计入预算；R5 断网场景同样计入预算，不预先按「零上游请求」排除 |
| 费用 | OpenDesign 为订阅，不按请求猜摊月费（票 15）；以请求次数与 usage 原值为准 |
| 截止时间 | `<待用户定>`（具体日期时刻，本地时区）；过期未完成即停止，已完成部分照实记录 |
| 重试边界 | 重试计入预算；只允许产品策略内的自动重试（票 15 默认：暂态故障每逻辑调用 ≤ 2 次重试、总 deadline 20 分钟），不得手动重发失败请求；Run 失败后不重新从空目录生成，除非用户新授权（新尝试另立身份，首个失败保留） |
| 失败时保留 | Run／ModelRequest／Attempt／ToolCall 记录与 Blob、数据区副本、Workspace 原状、日志、截图、首个失败的阶段与已知效果；不删除、不覆盖 |

## 5. 执行顺序

| 阶段 | 内容 | 产出（`deliveries/76-p1-stage-acceptance/` 下） |
| --- | --- | --- |
| E0 | 前置核对：74、75 及全部子票关闭（B16）；取得 R1–R9 授权；填写 B1–B15 | `binding/binding.md`、`binding/sample-input.txt`、`binding/capture-*.txt` |
| E1 | 在 B1 上记录 `pnpm check`（树一致可复用既有记录并说明来源） | `checks/` |
| E2 | 备份数据区（R7），校验哈希；双击启动（S1） | `real-run/data-area-before.txt`、截图 |
| E3 | 首次配置与工具链登记（S2，R2） | 截图、回读 |
| E4 | 打开空 Workspace（S3），发出固定样本任务（S4–S7，R1、R6） | `real-run/`、截图 |
| E5 | 外部浏览器实际操作（S8，R9）——先归档再进入下一阶段 | 截图／录屏 |
| E6 | durio 内文件、终端、审阅、检查点恢复、请求查询（S9–S12） | 截图、回读 |
| E7 | 退出与重开（S13）；强杀（R8）；断网（R5，用户亲手） | `manual/` |
| E8 | 凭证计数（S14）；逐行核对 18 行；`evidence-digest.sh` 生成清单 | `artifact-receipt.txt`、本方案的结果栏 |
| E9 | 把 18 行结果追加到 [p1.md 结果表](../../../../../docs/acceptance/stages/p1.md#结果)，写入票 76 Delivery record；交用户决定接受与关闭 | — |

E5 必须在 E6 的恢复之前；E7 的强杀与断网放在固定样本证据归档之后，避免影响主样本。E9 不自动关闭 47 或 76，不推送、不写 GitHub。

## 6. 证据与失败处理

- 每项证据绑定 B1 与具体对象（Run、ToolCall、文件版本）；截图在操作当时取得并核对已写盘（cmux-cua 目标目录须先存在）。单张截图或原型结果不替代行为证据。
- 首个失败原样保留并写明阶段、已知效果和缺口；不改写 18 行或验收项迁就结果，不以重复真实调用制造或掩盖故障。故障场景用假上游、受控进程等子票夹具。
- 真实步骤失败后：停止依赖它的后续步骤，已获授权且不依赖它的步骤可继续并如实标注；修复产品须形成新候选并重新绑定，受影响行重验，旧结果保留。
- 授权、预算、截止任一触顶即停止；不在会话中自行延长。
- 结果栏只用通过／失败／未验证／不适用；「不适用」须写理由（例如未用 pnpm）。

## 7. 辅助文件

- [checklist.md](checklist.md)：执行时逐项勾选的空表。
- [capture-binding.sh](capture-binding.sh)：只读记录 B1–B5、B9、B11、B12 的文件事实；不运行 pnpm、不访问钥匙串或网络。
- [evidence-digest.sh](evidence-digest.sh)：对证据目录生成 SHA-256 清单；只读输入，以 macOS 自带 `/bin/link` 原子创建精确输出路径。输出父目录须支持硬链接；已有或并发出现的文件、目录、symlink 均拒绝发布，不支持硬链接时安全失败。

两份脚本均需显式参数，无默认动作；本次起草未运行。

## 8. 待裁定与文档不明确处（起草时的建议；裁定见 8.1）

| 编号 | 问题 | 依据 | 建议 |
| --- | --- | --- | --- |
| D1 | 任务输入原文、包管理器是否指定 | 1.2、1.3；文档未定 | 用 1.3 草稿，不指定包管理器；工具链登记 node＋npm＋pnpm，实际选择如实记录 |
| D2 | 「双击开始」只能使用固定数据区，不能像 69 B 那样隔离 HOME | 票 19／21 数据区不可配置；76 验收标准第 2 条 | 用真实开发数据区并事先备份（R7） |
| D3 | 74 验证「重建后 Keychain／TCC 不重弹」的构建与 76 绑定的构建若不是同一个，责任 11 证据是否仍适用 | 74 验收标准第 5 条、76 第 1 条 | 签名身份（B4 的 Authority／identifier）一致即复用 74 结论，并在 76 记录两者 cdhash；不一致则回到 74 |
| D4 | 票 23 写「小＝固定样本（…脚本生成并冻结）」，与 76「经真实 Pi 生成」不同 | [票 23 结论](../../../issues/23-quality-and-acceptance.md#结论)、76 第 2 条 | 票 23 指 P4 观察值的样本档位；76 不另建脚本样本 |
| D5 | 断网方式未定（整机断网或只阻断上游） | p1.md 跨模块 3「断网手动」 | 整机断网由用户亲手完成；不改系统防火墙或 hosts |
| D6 | 「逐文件或整批」只要求其一 | 76 第 3 条、跨模块 1 | 按原文择一即可，实际做法如实记录，不另加门槛 |
| D7 | 69 的真实 Keychain A／B（合成值）尚未授权，R2 是真实凭证 | [69 待授权计划](../../69-model-settings-keychain/keychain-acceptance/README.md) | A／B 先于 R2 完成；三者对象（service／account）互不重叠 |

### 8.1 用户裁定（2026-11-04）

用户只裁定方案，不授权执行 R1–R9，也不代替票 69 A、B 的正式授权。等 74 候选、预算、对象与实际执行条件齐备后，再提交真实动作授权请求。

| 编号 | 裁定 |
| --- | --- |
| R1 | 不采用固定 100 次建议值。执行授权时再明确次数或费用上限、截止时间与停止规则；次数口径说明 ModelRequest 与实际发送 Attempt 的区别，重试计入预算；断网场景不预先按「零上游请求」排除在预算之外（已改 4.1）。 |
| D1 | 采用 1.3 草稿原文，不指定包管理器；Pi 在已登记且获授权的工具链范围内选择；执行前冻结任务文本及哈希。实际使用 pnpm 才覆盖 corepack 路径；未使用就如实记本次未覆盖，不为覆盖它额外增加一次真实生成任务（已改 1.3、S5）。 |
| D2 | 使用固定开发数据区，验收后保留现场。执行前先正常退出并确认相关写入者已收束，再做完整、一致且经校验的备份；不能只复制运行中的 `core.db` 而漏掉 WAL 或关联 Blob。不默认授权清空、覆盖或恢复原数据区；具体 R7 操作仍待执行授权（已改 R7）。 |
| D3 | 优先让 76 使用 74 已验证的同一 bundle。若构建不同，不能仅凭 Authority 名称和 identifier 复用：核对证书指纹、DR（designated requirement）兼容性、相关 entitlements、访问 Keychain／TCC 的宿主与辅助进程，以及相关实现和环境是否改变；能证明证据仍适用才复用，否则补受影响检查，不机械重跑全部 74。区分两种比较：不同合法构建之间 cdhash 可以不同；76 实际执行文件必须与本次冻结的 B1–B4 完全对应（已改 R3）。 |
| D4 | 采纳解释并作为本次明确澄清：76 必须从非 Git 空目录由真实 Pi 生成，不能用脚本预填样本替代；票 23 的脚本冻结样本用于可重复观察／复验，不增加为 76 的生成前置。原歧义保留在上表 D4 与票 23 记录中，另在票 23、76 追加澄清。 |
| D5 | 断网由用户亲手操作；执行前准备离线可读步骤和记录方式。关闭 Wi-Fi 仅在确认没有其他有效上游通路时适用；不擅自修改防火墙、hosts、VPN 或其他网络配置。先确认 Run 终止或停止已落实，再恢复网络。删除「没有上游请求到达服务端」的预设结论，按实际证据记录；不能确认的发送效果保持未知（已改 R5）。 |
| D6 | 逐文件或整批任选一种操作粒度即可，不要求两套都手动重做；「择一」不意味着只做接受：审阅、接受、拒绝／回退及请求查询仍须有适用证据（已改 S10）。 |
| D7 | 69 的合成凭证 A、B 先完成，再进入真实凭证 R2；沿用上一轮对脚本修正、固定候选及正式授权的要求；A、B、R2 使用不同的 service＋account 组合，真实凭证不复用合成条目。 |
