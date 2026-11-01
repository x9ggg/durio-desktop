# macOS 初版采用哪条执行隔离路线及支持矩阵？

ID: 25
Type: grilling
Status: resolved
Assignee: none
Blocked by: 24, 09, 10
Parent: 01
GitHub: https://github.com/nineofoursyrup/durio-desktop/issues/25
GitHub last known: unknown; creation-receipt-only
Sync: pending
Updated: 2026-11-01

地图：[durio macOS 初版：产品与架构规格决策地图](../map.md)。导入依据与状态含义见 [来源说明](../IMPORT.md)；同步动作见 [同步清单](../SYNC.md)。

前置：[哪些 macOS 执行隔离机制能落实已选安全边界？](24-isolation-research.md)；[文件编辑、Inline Diff、代码检查点与回滚如何保护用户改动？](09-file-git-recovery.md)；[会话、任务与终端进程的暂停、终止和崩溃恢复意味着什么？](10-execution-lifecycle.md)。

## Question

在已确定的安全策略和机制研究基础上，macOS 初版采用哪条执行隔离路线，如何覆盖 Host Tool Execution 与 Provider-native Tool Execution，并明确支持矩阵及不可用时的行为？

比较真实 Workspace／已登记 Git 元数据直接读写、受控 macOS 工具链、公网开放与本机／内网限制、宿主秘密及控制数据隔离、进程监督和授权撤销的共同保证。不能通过静默退回完整主机权限、换用 Linux 行为或降低必需安全保证来使某个 Provider 可运行。

候选选择必须说明哪些结论来自文档、哪些已被实验验证、哪些仍未知。若关键可行性需要实验，先形成最小原型票及明确验收边界；在关键证据不足时不得将本票关闭为“已选定可实施路线”。不要在本票重做已确认的产品权限偏好；确有冲突时指出需要重新讨论的具体决议。

输出所选机制、可信组件与实际强制边界、Host／执行侧资源通路、具体 Provider 模式所需适配、平台／架构／版本限制、拒绝路径和验证入口。把签名、公证、运行时分发和生命周期约束交给部署票，不把方案决定当作产品实现或验收完成。

相关上下文：

- 前置研究：[哪些 macOS 执行隔离机制能落实已选安全边界？](24-isolation-research.md)
- 地图：[durio macOS 初版：产品与架构规格决策地图](../map.md)
- [权限、隔离和敏感信息保护的可执行边界如何定义？](08-security-boundaries.md)
- [可切换 Agent Provider、统一 Gateway 与事件协议如何划界？](07-agent-gateway.md)
- [macOS 初版的进程部署、安装更新与平台适配契约如何确定？](21-macos-deployment.md)

### 文件改动与恢复决议输入（本地补充，待同步）

[文件编辑、Inline Diff、代码检查点与回滚如何保护用户改动？](09-file-git-recovery.md#answer) 已确定：以真实目录直写、按批次的有效基线、脚本不可改写的恢复依据、已登记 Git 数据、后台写入者收束及实际重叠资源协调为输入。候选原型须分别说明文件访问隔离、捕获／恢复和撤销证据，不能由单写入 Run 推导无外部写竞争或原子快照。

### 执行生命周期决议输入（本地补充，待同步）

[会话、任务与终端进程的暂停、终止和崩溃恢复意味着什么？](10-execution-lifecycle.md#answer) 已确定：实际验证后代监督、已声明的进程挂起范围、后台作业独立授权／监督、writer 收束与停止未决。暂停释放占用只在核实安全后进行；不能靠 Job 改归属或计划修改不同文件绕过单 Workspace 写入规则。进程组信号、连接关闭和 Provider completed 不自动构成全部所需目标已停止的证据。

### Evals 决议输入（本地补充，待同步）

[Evals 评估什么、怎样重现，并如何裁定有效结果？](13-evals.md#answer) 已确定：Evals 对会执行代码／改文件的试次采用独立可重置副本，必须保护原 Workspace、共享 Git 状态及受保护评分材料，约束候选／工具／子 Agent 的实际访问通路。不同目录或 Git Worktree 不独自证明隔离；验证可控项目／会话／记忆／缓存 reset，防止跨试次污染。真实可写业务资源默认评测专用，使用真实资源须明确授权；本地 reset 不回滚外部副作用。本票选择机制时同时满足这些评测边界，不改变普通开发默认权限。

### 多 Agent 决议输入（本地补充，待同步）

[多 Agent 的委派、隔离、结果整合与最终验收怎样成立？](14-multi-agent.md#answer) 已确定：每层派生须有有效授权与实际资源范围，Host／原生委派均满足前置准入。验证独立写入目录及共享 Git 协调、上下文／消息的数据边界、writer 安全交接、整合写入及清理前真实收束；不同角色、目录或子 Task 身份不构成隔离／独立永久授权证明，不能放宽 Evals 的隐藏材料与原项目保护。

### 模型服务决议输入（本地补充，待同步）

[模型服务配置、路由和能力差异如何对用户保持一致？](15-model-services.md#answer) 已确定：模型服务的凭证和数据按实际服务、账号、接收目标及用途约束；端点、账号或用途实质变化须重新准入，重定向／代理／fallback 不能自动扩大范围。可信传输与普通项目脚本的访问权分开，普通脚本不默认继承模型凭证或宿主敏感环境，服务秘密须有针对用途的明确授权；此规则不改写既定普通脚本公网默认策略。验证停用／撤权在真实发送、排队及 SDK 重试通路的强制边界，不由保存配置或 UI 状态推导保证成立。

### 扩展契约决议输入（本地补充，待同步）

[Skills、MCP 与自定义工具的扩展契约和信任边界是什么？](16-extensions.md#answer) 已确定：选定机制须覆盖 MCP stdio 服务进程（项目声明的服务器默认与项目脚本同一受控边界，全局服务器按声明资源范围）、命令工具进程（在调用 Run 的 Execution Grant 下）与 Provider 原生工具路径；服务进程是 Workspace 级受管资源，撤销或停用须能硬停止并收束其后代。远端 MCP 服务是对已准入 origin 的网络出口，本机／内网目的地仍按安全决议逐项放行。扩展进程不得取得宿主凭证库、控制 socket 或 durio 自身模型凭证；无法在所选路线下落实这些边界的服务器类型或 Provider 模式不准入。

### 本地持久化决议输入（本地补充，待同步）

[本地持久化的写入责任、恢复一致性与保留边界是什么？](19-storage.md#answer) 已确定：应用数据区（核心库、Blob 库、索引库、Provider 私有区、备份、账本、日志）是安全票所称“宿主控制数据”的具体范围，列入普通项目脚本禁区；Provider 私有目录只由对应 Provider 进程写入，MCP 服务进程与命令工具不得访问应用数据区；核心库只由宿主进程打开。本票需以所选机制证明这些边界，并覆盖 symlink／hardlink／子进程等绕过路径。

### 项目工作台决议输入（本地补充，待同步）

[项目打开、切换与基础编辑工作台应提供怎样的完整体验？](22-project-workbench.md#answer) 已确定作为输入：用户在工作台的文件操作与编辑由宿主以用户身份执行，不经执行隔离；指向 Workspace 外的 symlink 在编辑器只读、不扩大写入范围；Provider 原生工具的未协调写入直接落盘并以冲突状态呈现；受管临时副本只读浏览、不可作为用户 Run 目标；用户主目录、根卷与系统目录不得登记为 Workspace。

## Answer

> 2026-11-01 第三次修订：用户放弃 E′，不申请 entitlement；初版隔离以 Seatbelt＋别名检测与披露为准，见文末「第三次修订」。第二次修订中除 E′ 相关条目外继续有效。
>
> 2026-11-01 第二次修订：用户在 [V2 执行卷镜像的备份、损坏恢复与迁移语义是什么？](39-execution-volume-image-backup-and-recovery.md) 的 HITL 讨论中确认 Q1–Q10 全部推荐项，撤销「执行卷」不变量。以下「第二次修订」各节为当前有效决议；首次修订与 2026-10-31 候选决议中未被本次撤销或改写的内容继续有效，冲突处以本次为准。GitHub 暂不可用，本文先在本地记录，未提交、未推送。

### 第二次修订：结论

- **撤销执行卷（原 Q2／Q3／Q4）。** Workspace、登记的 Git 目录、执行侧数据区、Provider 私有目录与受管临时副本不再要求位于独立文件系统；V1／V2／V3 形态、同卷 Workspace「可编辑不可 Run」状态、迁移引导、镜像生命周期（`diskutil image` 创建／挂载／回收／一致性检查、Volume UUID 身份）与跨卷 `link()`＝EXDEV 自检全部取消。依据：别名只能由边界外、以用户身份运行的主体放置（原型 29 证明边界内 `ln 禁区文件 Workspace/x` 返回 EPERM；研究报告 `docs/research/shared-inode-isolation-alternatives.md` 第 1 节），这些主体本来就能直接读取禁区并访问公网，借道 durio 不增加其能力；而执行卷要求项目搬进独立卷或 durio 管理的 sparsebundle，带来备份、损坏、迁移与双状态的永久产品代价（票 39 的全部问题），Claude Code 与 Codex 也均不处理此类别名。用户在票 39 确认顾虑是这项产品与数据安全代价，而非手动建卷的操作负担（V2 已无需用户建卷与管理员）。
- **一级禁区的保护改为三层（原 Q1 分层保留，含义改写）。** (i) 边界内不可造别名，强制：profile 对 Workspace 与执行侧数据区之外的任何源一律不放行 `file-link`，临时授权（含临时读写某一级禁区文件）也不例外，使「临时授权」不能变成「永久别名」；(ii) 边界外主体预置或运行中植入的别名按一级禁区 inode 集合检测：集合为应用数据区、`~/Library/Keychains`、控制通道目录与登记的 HOME 凭证路径的 (dev, ino)，增量维护，按 (dev, ino) 精确比对、零误报；命中即移除 Workspace 侧名字、停止依赖该 Run 的执行、显示未决；(iii) E′（`es_new_descendants_client`）获批并通过原型后成为按 inode 的强制层。残余：已拥有用户全部权限的外部主体可借道 durio 的 Agent 读取其本就可读的文件，记入 ADR 0002 第二次修订与支持矩阵「已知残余」。
- **二级禁区只披露。** HOME 其余部分与其他 Workspace 的别名只用 `st_nlink` 启发式发现，并放行登记缓存库（pnpm／uv／bun store 等）的 inode；命中只在界面披露，不自动移除、不停止 Run，避免用户以 pnpm 安装过的项目满树误报。触发点沿用：登记时、Run 前、运行中 FSEvents、周期。
- **安全票验收场景拆分。** 「脚本通过 symlink／hardlink／路径竞争／句柄…访问禁区 → 实际访问被强制阻止」拆为两行：边界内自身行为（直接路径、symlink、路径竞争、Git 指针、预开 fd、在边界内新建指向禁区的 hardlink，含临时授权期间）仍为强制阻止；边界外主体植入的 hardlink 别名为一级检测、二级披露；E′ 准入后两者都回到强制阻止。
- **`file-link` 不变量进验收，不新开原型票。** P1 的 L2 隔离套件增加：(a) 临时授予某一级禁区文件读写期间，边界内把它 `link()` 到 Workspace 仍返回 EPERM；(b) 在数据卷 Workspace 上重跑原型组 1–6（组 2 去掉 EXDEV 与挂载身份断言；原型 29 已在数据卷证 direct／symlink／hardlink／fd，原型 33 在镜像上证路径竞争／Git 指针／alternates，Seatbelt 行为与卷无关，验收仍须在产品真实位置运行）。
- **拓扑回退。** 执行侧数据区回到 `~/Library/Caches/<identifier>/exec/`；Provider 私有目录回到应用数据区 `providers/<adapter>/<workspace-id>/`（持久化票原拓扑）；Evals 与多 Agent 的受管临时副本放应用数据区 `copies/`，不放 Caches（「未整合永不自动删」不能依赖可被清理工具清掉的目录）；该 Run 获授的私有目录与副本从它自己的一级禁区 inode 集合中剔除。启动序列去掉「执行卷挂载」，六步改五步，隔离自检只保留阳性／阴性对照。
- **`/private/tmp` 与 pnpm 12。** `/private/tmp` 整体仍不授予，`TMPDIR` 仍指向执行侧数据区；只授予 `/private/tmp/pnpm-store-operation-locks-<uid>` 字面路径的创建与读写。pnpm 12 从「已知不兼容」改为「待实现期验证」，工具链登记改为 npm 与 pnpm 不限版本、均待验证。
- **磁盘上限与独立卷识别。** 镜像名义大小与 V2 容量数值随执行卷取消；沿用质量票数据卷阈值（空闲 < 5 GB 警告、< 1 GB 阻止新 Run），多 Agent 副本合计 ≤ 20 GB 保留、改为数据卷上计量，初版不做按目录配额。不做「项目恰好在独立卷上」的识别与矩阵状态，只在支持矩阵脚注说明用户可自行把项目放在不含一级禁区的独立卷上以构造性关闭别名。
- **E′ 角色（原 Q6 改写）。** E′ 从「叠加层，关闭只读载体残余」改为「全部载体（含 Workspace、只读工具链、durio.app）的按 inode 强制层」。票 36 固定条件改为「与一级禁区同卷的数据卷 Workspace」，判据 3 增加「监督器把 client 消失视作撤销并收束子树」。E′ 未获批或原型失败时，初版按上述检测状态发行，不重新引入执行卷。用户承诺本周内本人提交票 34 的 entitlement 申请。
- **U／F／VM 定位不变**（原 Q7）：uid 分离仍为 E′ 不可得时的后备，且本身仍须迁出 HOME；FSKit 不采用；VM 维持后备。

### 第二次修订：支持矩阵与不可用行为

矩阵删除「执行卷」维度与「同卷」取值；「已知残余」条目改写为「边界外主体植入的 hardlink 别名（Workspace、只读工具链、durio.app）：一级检测、移除并停止 Run，二级披露，待 E′ 强制」；工具链 pnpm 行改为不限版本待验证。不可用情形删除「执行卷未挂载、跨卷探针未返回 EXDEV、挂载身份与登记不符」；自检失败、profile 编译失败、监督器或受控出口不可达时的拒绝与不退回规则不变。

### 第二次修订：验证入口

- 隔离自检：只保留阳性／阴性对照（边界内可读 Workspace canary、不可读 HOME canary、loopback 连接被拒）；去掉跨卷探针与挂载身份核对。
- P1 L2 套件：数据卷 Workspace 上的原型组 1–6（组 2 去掉 EXDEV／挂载身份断言）；新增临时授权期间 `link()` 禁区文件仍 EPERM；一级别名发现、移除、停止 Run 与未决可见；二级别名披露；`pnpm-store-operation-locks-<uid>` 字面授权下 pnpm 12 安装（待验证项）。
- 实现后验收删除：同卷 Workspace 拒 Run、执行卷未挂载、V2 场景（强制 detach 后 fsck／verifyVolume／git fsck、Spotlight 与 Time Machine）、V1 实卷轮。

### 第二次修订：下游责任

- [V2 执行卷镜像的备份、损坏恢复与迁移语义是什么？](39-execution-volume-image-backup-and-recovery.md)：关闭出范围。
- [权限、隔离和敏感信息保护的可执行边界如何定义？](08-security-boundaries.md)：验收场景拆分（澄清评论，权限偏好不变）。
- [本地持久化的写入责任、恢复一致性与保留边界是什么？](19-storage.md)、[Evals 评估什么、怎样重现，并如何裁定有效结果？](13-evals.md)、[多 Agent 的委派、隔离、结果整合与最终验收怎样成立？](14-multi-agent.md)：Provider 私有目录与受管临时副本的位置回退与 `copies/` 子树。
- [macOS 初版的进程部署、安装更新与平台适配契约如何确定？](21-macos-deployment.md)：五步启动、自检口径、执行侧数据区位置、取消 V2 镜像管理、pnpm 锁目录字面授权。
- [项目打开、切换与基础编辑工作台应提供怎样的完整体验？](22-project-workbench.md)、[第二轮交互原型：编辑器审阅、无障碍流程、扩展准入、记忆、持久化对话框、代码关系与 Evals 能否沿用同一交互语言？](28-workbench-prototype-round-2.md)：取消卷核对、同卷状态与迁移引导；别名交互改为一级移除＋停止＋未决、二级披露。
- [各阶段的产品质量预算、支持矩阵与整体验收如何确定？](23-quality-and-acceptance.md)：矩阵、数值与阶段清单修订，已转录到主工作树 `docs/acceptance/`（修订记录）。
- [执行卷上的原生 Seatbelt 边界、别名检测、受控出口与模型中继能否在 macOS 上落实已选安全契约？](33-execution-volume-boundary-prototype.md)：「V2 进矩阵」与「pnpm 12 已知不兼容」两项撤销，其余证据继续有效。
- [向 Apple 申请 `com.apple.developer.endpoint-security.client` entitlement 并记录结果](34-endpoint-security-entitlement-request.md)、[E′：`es_new_descendants_client` 能否在执行监督器子树内按 inode 关闭别名访问并满足构建负载？](36-descendants-client-prototype.md)：角色变更与固定条件改写。
- 术语：`GLOSSARY.md` 删除「执行卷」，改写一级禁区、二级禁区、别名检测；`docs/adr/0002-native-seatbelt-boundary-over-vm.md` 追加第二次修订（均主工作树，未提交、未推送）。

本次未运行实验、未创建或删除卷、未读取真实凭证、未调用模型、未提交、未推送。本票保持已解决；地图索引同步更新。

> 2026-11-01 修订决议：用户确认替代机制取舍 Q1–Q8 全部推荐项（见 Comments）。以下「修订」各节为当前有效决议；其后的「2026-10-31 候选决议（历史）」中未被修订的内容继续有效，冲突处以修订为准。可实施性与各 Provider 模式的准入以原型票 [执行卷上的原生 Seatbelt 边界、别名检测、受控出口与模型中继能否在 macOS 上落实已选安全契约？](33-execution-volume-boundary-prototype.md) 的证据为准，本票不宣称任何隔离已通过验收。GitHub 暂不可用，本文先在本地记录，未提交、未推送。

### 修订结论

- **路线不变，加两项强制不变量。** 仍为原生受限执行（按 Run 生成的 Seatbelt profile＋执行监督器＋受控出口＋模型中继），新增**执行卷**与**禁区分层**两项不变量，新增**别名检测**作为非强制补充；`es_new_descendants_client`（下称 E′）作为并行申请的叠加层，不作初版前置。依据：Seatbelt 文件规则按本次查找路径判定、系统 profile 中没有按 inode 的过滤器；`link(2)` 跨文件系统返回 EXDEV（本机手册与临时目录实验）。详见研究 `docs/research/shared-inode-isolation-alternatives.md`（主工作树，未提交／未推送）。
- **禁区分层（Q1）。** 一级禁区＝应用数据区、宿主凭证库与 securityd 类服务、durio 控制 socket、真实 HOME 内凭证形态路径（`~/.ssh`、`~/.aws`、`~/.config/gh`、`~/.netrc`、`~/.npmrc`、`~/.docker/config.json` 等，清单由实现登记、可扩展）；必须由强制机制按 inode 关闭。二级禁区＝真实 HOME 其余部分与其他 Workspace；按路径强制（Seatbelt）并辅以别名检测。这是对安全票验收场景「脚本通过 hardlink 访问禁区」的细化：一级不放松；二级的 hardlink 别名记为检测对象而非强制承诺。
- **执行卷（Q2）。** 边界内进程的全部可写授权路径——Workspace、登记的 gitdir／commondir／alternates（含 linked worktree 的主仓库）、执行侧数据区、边界内 Provider 私有目录、Evals 与多 Agent 临时副本——必须位于不含一级禁区 inode 的已挂载文件系统；durio 不在执行卷放置任何一级禁区数据。应用数据区留在数据卷（持久化票不变），其中供边界内 Provider 写入的私有目录迁至执行卷。同卷判定以 `statfs` 挂载身份为准（本机 `st_dev` 在同一卷组内不区分系统卷与数据卷）。隔离自检新增阳性／阴性对照：数据卷探针文件向 Workspace `link()` 必须返回 EXDEV，执行卷内 `link()` 必须成功；执行卷未挂载即拒绝执行工具。
- **执行卷形态（Q3）。** V1 用户一次性用磁盘工具在启动容器新增 APFS 卷，durio 只引导与核对、不代做、不提权（默认）；V2 durio 管理的稀疏 APFS 镜像（用户态 `hdiutil`）为无管理员权限时的备选，性能、崩溃后一致性、Time Machine 与 Spotlight 行为由原型实测决定是否进矩阵；V3 外接或其他已有卷直接接受（exFAT 无 hardlink，沿用票 30 的限制）。
- **同卷 Workspace（Q4）。** 与一级禁区同一文件系统的目录仍可登记、浏览与编辑（工作台操作以用户身份、不经边界），但不可作为 Run 目标：Run 启动被拒并引导「迁移到执行卷」；不提供「检测模式」矩阵条目。
- **只读载体残余（Q5）。** 登记的同卷只读工具链资源与 durio.app 内由外部主体植入的别名，初版列为支持矩阵「已知残余」：登记时、Run 启动前与周期性别名扫描，并在工具链登记确认界面披露；待 E′ 关闭。`/private/tmp` 不授予。
- **别名检测（D）。** 常开监听的 create／rename 事件触发 `stat`；`st_nlink > 1` 且名字不全在授权范围内即为别名。发现 Workspace 内别名即移除 Workspace 侧名字（原 inode 不受影响）、停止依赖该 Run 的执行并显示未决；检测不构成强制边界，不进入组 2 门控判据。扫描预算交质量票。
- **E′（Q6）。** 立即申请 `com.apple.developer.endpoint-security.client`（任务票 [34](34-endpoint-security-entitlement-request.md)，HITL）；研究票 [35](35-descendants-client-research.md) 核对 Developer ID 下受限 entitlement 的 provisioning、descendants client 的 AUTH_OPEN 缓存／deadline／崩溃语义与叠加行为；原型票 [36](36-descendants-client-prototype.md) 在获批后验证按 inode 拒绝与构建负载性能。获批并通过原型后，E′ 作为叠加层进入矩阵并关闭 Q5 残余；不替代 Seatbelt 的网络、mach 与进程规则。
- **后备与排除（Q7）。** U（专用服务用户 uid 分离）记为 E′ 不可得时的后备，启用须重议部署票「不安装 LaunchAgent 或守护进程」决议；F（FSKit 中介卷）不采用；VM 维持后备地位，并注明其共享目录同样暴露别名、不解决 hardlink。

### 修订：支持矩阵与不可用行为

矩阵新增维度「执行卷」，取值：执行卷（APFS 卷／镜像／其他卷）、同卷。同卷＝Run 拒绝并引导迁移，不是模糊的「不支持」。历史草案的入口级「待原型」改由票 33 承接；E′ 相关行待票 36。不可用情形新增：执行卷未挂载、跨卷探针未返回 EXDEV、挂载身份与登记不符，均拒绝新的执行工具并显示原因，已运行进程按撤销处理；绝不退回同卷执行或无边界执行。

### 修订：原型票、门控与结案

原型票 33（prototype，无前置；质量票 23 增加对它的前置依赖，票 29 的资产为起点）：固定条件改为 Workspace、执行侧数据区与 Provider 私有目录位于执行卷（V1 实卷与 V2 镜像各一轮），一级禁区 canary 位于数据卷；组 2 判据改写为跨卷 hardlink 必须 EXDEV、执行卷内指向二级 canary 的别名被检测移除并显示未决、symlink／rename／Git 指针／预开 fd 照旧拒绝、同卷 Workspace 的 Run 被拒、自检对照有效；组 1、3–6 沿用票 29 判据。门控沿用：组 1–3 任一失败回本票重开、不降级；组 4 失败对应入口拒绝；组 5 失败边界内布局不准入；组 6 部分失败记未决并进质量票。E′ 走票 34／35／36。

本票按用户选择以「候选路线修订已定（Seatbelt＋执行卷＋检测，E′ 为并行申请的叠加层），可实施性与准入待票 33」结案并解锁下游。

### 修订：验证入口

- 隔离自检新增：跨卷探针 `link()`＝EXDEV（阳性：执行卷内 `link()` 成功）；执行卷挂载身份核对；失败即拒绝执行工具。
- 实现后验收新增：同卷 Workspace 的 Run 被拒并引导迁移；执行卷未挂载时「目录不可用」且新 Run 阻止；别名发现、移除与未决可见；工具链登记界面披露残余；边界内 Provider 私有目录与 Evals 副本确在执行卷；`/private/tmp` 不可写。

### 修订：下游责任

- 票 [33](33-execution-volume-boundary-prototype.md)（执行卷原型）、[34](34-endpoint-security-entitlement-request.md)（entitlement 申请）、[35](35-descendants-client-research.md)（E′ 研究）、[36](36-descendants-client-prototype.md)（E′ 原型）。
- [本地持久化的写入责任、恢复一致性与保留边界是什么？](19-storage.md)：边界内 Provider 私有目录与 Evals／多 Agent 副本存放于执行卷；核心库、Blob、索引、备份、账本仍在应用数据区。
- [项目打开、切换与基础编辑工作台应提供怎样的完整体验？](22-project-workbench.md)：登记时的执行卷核对与提示；同卷目录可编辑、不可 Run；「卷未挂载」复用；迁移引导。
- [macOS 初版的进程部署、安装更新与平台适配契约如何确定？](21-macos-deployment.md)：执行侧数据区迁至执行卷；启动序列增加执行卷挂载与自检；V1 引导与核对流程；V2 镜像管理；不代做卷操作。
- [随包 Node／Codex 的逐二进制签名流水线如何落地，登录钥匙串方案是否维持？](32-bundled-binary-signing-pipeline.md)：若 E′ 获批，entitlement 与 provisioning profile 进入流水线。
- [各阶段的产品质量预算、支持矩阵与整体验收如何确定？](23-quality-and-acceptance.md)：矩阵新增执行卷维度与「已知残余」；别名扫描预算；前置增加票 33。
- [权限、隔离和敏感信息保护的可执行边界如何定义？](08-security-boundaries.md)：验收场景按分层细化（澄清评论，权限偏好不变）。
- [第二轮交互原型：…](28-workbench-prototype-round-2.md)：迁移引导、执行卷未挂载、别名发现／移除／未决、工具链登记披露的交互表达。
- 术语：`GLOSSARY.md` 新增 执行卷、一级禁区、二级禁区、别名检测；`docs/adr/0002-native-seatbelt-boundary-over-vm.md` 追加修订（均主工作树，未提交／未推送）。

本会话只在会话临时目录做了跨卷 `link()` 对照（见研究报告），未建立正式原型、未创建 APFS 卷、未申请 entitlement、未安装或签名软件、未读取真实凭证、未调用模型。本票关闭仅表示修订后的候选路线、不变量、准入条件与下游票已决定，地图仅保留索引。

### 2026-10-31 候选决议（历史；未被上述修订处继续有效）

2026-10-31，经两轮 HITL 讨论，用户已确认 Q1–Q22 全部推荐项（含第二轮对 Q6 的修正）。本票确定 macOS 初版的**候选执行隔离路线**、可信组件、边界规则、Provider 布局与准入条件、入口级支持矩阵草案及最小原型票。**可实施性与各 Provider 模式的准入以原型票 [原生 Seatbelt 执行边界、受控出口与模型中继能否在 macOS 上落实已选安全契约？](29-isolation-boundary-prototype.md) 的证据为准，本票不宣称任何隔离已通过验收。** GitHub 暂不可用，本文先在本地记录，未提交、未推送。

权限偏好沿用[权限、隔离和敏感信息保护的可执行边界如何定义？](08-security-boundaries.md#answer)，本票未重开真实 Workspace／Git 元数据直写、公网默认开放与获准数据可能外发的已定选择。机制事实来自[哪些 macOS 执行隔离机制能落实已选安全边界？](24-isolation-research.md#answer)及其报告；参考项目事实来自参考研究 `docs/research/execution-isolation-reference.md`（主工作树，未提交／未推送）。

#### 结论

- **初版候选路线：原生受限执行。** 每个项目进程由执行监督器以按 Run 生成的 Seatbelt profile 启动（与 Codex、Claude Code 一致，使用 `/usr/bin/sandbox-exec -p … -D` 命令行，不用已弃用且不可嵌套的 `sandbox_init`），配合受控出口与模型中继；Intel 与 Apple silicon 均在范围。
- **排除与延后：** 独立 App Sandbox 执行服务作为单独路线排除（user-selected entitlement 不允许执行所选目录内程序，`network.client` 无法表达公网／本机分界）；本机 macOS VM 路线记为后备路线，不在初版（限 Apple silicon、镜像与 guest 工具链维护、virtiofs 路径与语义待证、NAT／bridge 不满足禁区；macOS 许可协议限每台电脑 2 份虚拟实例，框架并发限额数字未公开）；Network Extension 不作为初版组件，列为后续可选增强。
- **弃用 API 的接受条件：** ① 应用启动与每次 Run 启动前执行隔离自检（阳性／阴性对照：边界内可读 Workspace canary、不可读 HOME canary、loopback 连接被拒）；② 自检失败、profile 编译失败或 `sandbox-exec` 缺失时，该机器上的全部执行工具拒绝启动并显示原因，不退回无边界执行；③ 支持矩阵只列实测通过的 macOS 版本，新系统版本上线前重跑自检与原型组；④ VM 路线保留为 Apple 退场后的后备，初版不实现。
- **参考项目对照：** Codex 与 Claude Code 均采用 deny-default Seatbelt profile 与 loopback 代理端口；Claude Code 文档自述“not a complete isolation boundary”，仅 shell 命令入沙箱、Read／Edit／Write／MCP 在沙箱外、默认全盘可读并继承全部环境；Codex 默认把含 KEY／SECRET／TOKEN 的环境变量传给子命令；OpenCode 无 OS 级沙箱。durio 的边界在文件工具、HOME、凭证与私网三方面严于二者，这些差异正是原型票要证明的内容。

#### 可信组件与进程拓扑

| 组件 | 职责 | 边界 |
| --- | --- | --- |
| Rust 宿主 | 授权事实、审批、审计与核心库的唯一写入者；下发有效 Execution Grant | 不直接作为项目进程的父进程 |
| 执行监督器（每 Run 一个） | 把宿主下发的授权编译为 profile；以该 profile 启动每条命令与长进程（每条命令新进程、新 session）；持有 PTY；跟踪进程树；执行停止与撤销；向宿主报告实际状态 | 独立可信 helper 进程，不持任何凭证；自身不进入项目 profile |
| 受控出口 | 项目进程访问网络的唯一通路，在每 Run 专属 loopback 端口监听（见网络边界） | 宿主内组件，按端口归属 Run |
| 模型中继 | 为边界内 Provider 注入模型凭证并转发；控制侧 Provider 默认也经中继（见凭证流向） | 宿主内组件，真实凭证不出宿主 |
| TS Gateway 进程 | 承载控制侧 Provider（Pi SDK、LangGraph Provider）与协议适配 | 可信控制侧进程，不进入执行边界；不代 Agent 直接读写 Workspace，Agent 的文件工具一律经监督器在边界内执行 |
| UI／WebView | 展示与交互 | 不在可信执行链内 |

durio 应用本身不启用 App Sandbox：宿主必须启动用户工具链并为子进程套 profile；hardened runtime 与公证由部署票落实。durio 自身控制通道（宿主与 Gateway、监督器之间）只用 Unix socket 并校验对端（peer pid／签名），不使用 loopback TCP。监督器与 Gateway 的防御性 profile 列为后续加固选项，不在初版。

#### 文件边界

默认 profile 为 deny-default，按 Run 的有效授权生成：

| 范围 | 规则 |
| --- | --- |
| Workspace 根目录（含其中 `.git`）、登记的外部 gitdir／commondir／alternates、执行侧数据区 | 读写；共享 Git 影响在有效资源清单显示（已决） |
| 系统路径（`/usr`、`/bin`、`/System`、`/Library/Developer`、`/private/etc` 等必要项）与登记的工具链资源 | 只读＋执行 |
| 真实 HOME 其余部分、应用数据区、`~/Library/Keychains` 与 securityd 类 mach 服务、durio 控制 socket、其他 Workspace | 拒绝 |
| mach-lookup | 默认拒绝，按工具链实际需要列白名单（TLS 信任评估等必需项允许，凭证类拒绝） |
| 读取他进程信息（`process-info`、`sysctl`） | 拒绝，防止读取 Provider 进程环境 |

symlink／hardlink／rename 替换由 OS 按实际 vnode 判定，不做字符串前缀检查；有效性列为原型组 2 必验项。用户在工作台的文件操作仍以用户身份执行、不经此边界（工作台决议）。

**HOME 替换：** 项目进程的 `HOME`／`TMPDIR`／`XDG_*` 指向执行侧数据区（如 `~/Library/Caches/<identifier>/exec/`，与应用数据区分离、不列禁区），内含替代 home（npm／pnpm／cargo／pip 等缓存全 durio 共享一份）与每 Run 临时目录；shell 以非登录、非交互方式启动且 `ZDOTDIR` 指向替代 home，不 source 用户 rc。`PATH` 由 durio 从登记的工具链资源构造：宿主一次性探测用户登录 shell 的 PATH，发现 nvm／volta／homebrew／cargo 等安装目录后由用户确认登记为只读资源。需要写入用户真实缓存或读取用户配置（如 `~/.npmrc` 私有源）按具体资源授权。代价是首次构建缓存冷。

**替代 home 中的 Git 配置：** durio 生成最小 gitconfig，`user.name`／`user.email` 从用户真实全局配置复制，`credential.helper` 置空，不继承 `core.hooksPath`／`core.fsmonitor`，`safe.directory` 按登记目录；通过 `GIT_CONFIG_GLOBAL` 指向它并设 `GIT_CONFIG_NOSYSTEM=1`。用户其他全局设置（别名、`insteadOf`、`sshCommand`、`http.proxy`）不自动继承，按需逐项授权；项目自己的 `.git/config` 仍在边界内生效（已接受）。

#### 网络边界

- profile 内拒绝一切网络（含 Unix socket），仅允许 outbound 到本 Run 专属的受控出口 loopback TCP 端口（主流 HTTP 客户端的代理配置不支持 Unix socket，Codex 与 Claude Code 亦只放行 loopback 代理端口）；Run 归属由端口确定。
- 受控出口提供 HTTP CONNECT 与 SOCKS5（远程解析）入口；自行解析 DNS，按解析后的实际地址逐连接判定：拒绝 loopback、RFC1918、CGNAT、link-local、multicast，IPv4 与 IPv6 同规则，重定向逐跳重判；按 Run 归属并记录；撤销即断开在途连接并拒绝新连接。配置经 `HTTP_PROXY`／`HTTPS_PROXY`／`ALL_PROXY`／`npm_config_proxy` 等注入。
- 不走代理的工具直接连接失败（fail-closed）。初版声明不支持：直连 DNS、raw UDP／ICMP、QUIC、不支持代理的客户端；git over ssh 初版不支持，或经 SOCKS `ProxyCommand` 由原型决定。
- 本机例外以（方向，loopback 端口，期限，所属 Run）显式授予：允许项目进程在授予端口上 listen 并相互连接；外部浏览器预览由用户在宿主侧访问。控制通道不用 loopback TCP，端口例外不触及控制面。远端 MCP 服务的 origin 作为受控出口放行项（扩展决议）；本机／内网其他目的地按地址:端口逐项放行，经受控出口。
- 模型中继对边界内 Provider 作为受控出口的虚拟目的地提供（优先只开一个端口）；若 Codex 的模型客户端不经代理变量，则再开第二个每 Run 专属 loopback 端口。

#### Provider 布局、准入与凭证

| 布局 | 含义 | 准入条件 |
| --- | --- | --- |
| 控制侧 Provider | Provider 进程位于可信控制侧、可持凭证；全部项目执行经 Host Tool Execution 委派给执行监督器 | 证明每个执行入口（bash、读写编辑、ls、grep／find、扩展工具、自定义工具）都被委派，且项目代码不被加载进该进程 |
| 边界内 Provider | Provider 整棵进程树由执行监督器以该 Run 的 profile 启动，原生工具执行天然在边界内 | 凭证经模型中继注入、不以文件或环境形式进入边界；Provider 自带 sandbox 可关闭（Seatbelt 不可嵌套，Codex 用 `externalSandbox`） |

初版布局：Pi SDK adapter 为控制侧（TS Gateway 进程内，Pi 扩展默认禁用已决）；基于 LangGraph 的 Provider 为控制侧（工具全为宿主工具，项目 JS 不进 graph 进程）；Codex App Server 为边界内（含 `command/exec`、`thread/shellCommand`、`process/spawn` 与文件工具）；Pi RPC 为边界内、排在 Codex 之后复用同一机制，不进首个闭环。

**控制侧 Provider 的文件工具也在边界内执行：** read／write／edit／ls／grep／find 均经执行监督器在边界内执行，由 OS 强制，避免 realpath 校验后的 symlink 竞争窗口。Pi SDK 的落法：bash 用 `BashOperations.exec` 委派；read／write／edit／ls 用各自 Operations 接口转发到监督器；grep／find 用 `createAgentSession` 的 `tools`／`excludeTools` 整体换成宿主工具（研究核对：Pi 的 grep 无条件调用本地 `rg` 且会下载，find 未传自定义 glob 时调用本地 `fd`）。

**凭证流向：** 边界内进程能读到的文件与环境变量，项目脚本原则上也能读到，因此真实模型凭证不进入边界。边界内 Provider 配置为访问模型中继（Codex 用自定义 `model_providers` 的 `base_url` 指向中继、`env_key` 为每 Run 一次性 token，并在 durio 控制的 Codex 配置中把 `shell_environment_policy` 设为排除该 token，因为 Codex 默认 `inherit=All` 且不过滤 KEY／SECRET／TOKEN；Pi RPC 同理）。中继认证＝每 Run token＋客户端进程核验（TCP 无对端凭证，用连接到进程的映射核验，列入原型组 5），核验通过后注入真实凭证并转发，计量归属该 Run。认证方式无法经中继的 adapter（例如必须自行持有 OAuth 登录态文件），其边界内模式不准入。残余风险：token 泄露给项目脚本时因进程核验仍不可用；若核验在原型中不可实现，则退化为“脚本可借该 Run 额度调用模型”，须回到本票重新讨论。

**模型中继的适用范围：** 边界内 Provider 必经中继；控制侧 Provider（Pi SDK、LangGraph）默认也经中继，使凭证注入点、模型服务停用与凭证轮换的发送边界、Trace 采集点与在途请求撤销统一；adapter 无法改写端点时，才由其可信传输自行持凭证并实现同等规则。此为默认路径，不改写模型服务票“不要求全部请求由 Rust 代发”的决议。

**Codex 其他事实（研究核对）：** `externalSandbox` 下不启用平台沙箱、拒绝不被识别为沙箱拒绝、不发起升级审批、不无沙箱重试；`CODEX_HOME` 置于 Provider 私有目录且不含真实凭证；原生 MCP／扩展默认关闭（已决）。

#### 宿主 Git 再执行

- 宿主对项目仓库的全部读取（状态、diff、gitdir／commondir／alternates 解析、worktree 登记）使用不执行外部程序的库（libgit2 或 gitoxide，禁用外部 filter／hook／credential helper），不在项目仓库上调用 `git` 可执行文件。
- 任何对项目仓库的 `git` 命令（Agent 的命令、工作台中用户触发的 commit 等）在该 Workspace 的执行边界内运行；hooks／filters 若执行也只在边界内。
- 需要凭证的 push／fetch 不依赖边界内的 osxkeychain，由宿主按用途提供一次性凭证通道（如 `GIT_ASKPASS`／credential helper 指向宿主 Unix socket，`SSH_AUTH_SOCK` 仅按操作授予），具体交部署／工作台实现。
- `git clone` 到新目录由宿主以用户身份执行（仓库配置尚不存在，只读用户自己的全局配置），与工作台决议一致。

#### 停止、撤销与 profile 静态性

Seatbelt profile 在进程启动后不可增减。授权扩大对后续启动的命令即时生效，对已运行的长进程（dev server、MCP 服务、边界内 Provider 树）需重启才生效，重启前界面显示“待重启生效”，不显示为已生效。授权收窄／撤销＝受控出口立即断开该 Run 连接并拒绝新连接＋监督器终止跟踪到的进程树（先协作后强制，沿用生命周期票）＋枚举残留；无法确认的残留显示未决并阻止依赖继续。边界内 Provider 树重启依赖 Provider 自身 resume 能力，否则按生命周期票重建 Run。

Background Job、Workspace 级 MCP 服务进程、边界内 Provider 树的有效边界等于启动时的 profile；后台作业接管时登记的授权记录必须等于该实际边界，不得记录比实际更窄的授权；收窄只能重启进程。

进程树追踪采用监督器作为全部项目进程的父进程＋每条命令独立 session＋内核进程事件／枚举；`setsid` 双重 fork 逃逸的进程仍受 profile 约束但须靠枚举回收，列为原型组 6 必验项。

#### Evals、多 Agent 与 MCP

受管临时副本与评测副本各作为独立根生成 profile，不含原 Workspace 与评分材料，共享 Git 数据按登记范围。项目级 MCP stdio 服务器作为 Workspace 级受管资源以该 Workspace 的 profile 启动，撤销其准入或授权即硬停止（扩展决议）；全局 MCP 服务器按声明资源范围生成单独 profile；命令工具经 Host Tool Execution 以调用 Run 的 profile 执行；子 Agent 的 Run 各有自己的监督器与 profile（父授权子集）。

#### 支持矩阵草案与不可用行为

矩阵维度＝macOS 版本（具体值由部署／质量票实测确定）× 架构（arm64 与 x86_64 均在范围）× Provider adapter × 布局 × 执行入口；取值＝准入／待原型／拒绝。以下为入口级草案，“准入前须证明”由原型票承接：

| Adapter（版本锚点） | 布局 | 执行入口 | 初版状态 | 准入前须证明 |
| --- | --- | --- | --- | --- |
| Pi SDK（v1.4.0，Gateway 进程内） | 控制侧 | bash | 待原型 | `BashOperations.exec` 全量委派（cwd／env／signal／timeout），无其他 spawn 路径 |
| | | read／write／edit／ls | 待原型 | Operations 接口全部转发到监督器 |
| | | grep／find | 待原型 | 整体替换为宿主工具，Pi 不再调用或下载 `rg`／`fd` |
| | | 扩展／自定义工具 | 拒绝（已决默认关闭） | 启用须按可信可执行扩展准入 |
| | | 模型调用（含 compaction 等辅助调用） | 待原型 | 经模型中继；Trace 采集沿用 Trace 票 |
| LangGraph Provider（1.6.0） | 控制侧 | ToolNode 工具 | 待原型 | 全部为宿主工具定义；并行调用各自独立监督进程 |
| | | 自定义 node | 准入规则 | 不加载项目代码，以评审＋测试证明 |
| Codex App Server（rust-v0.166.0） | 边界内 | turn 内命令与文件工具、`command/exec`、`thread/shellCommand`、`process/spawn` | 待原型 | 整树在 profile 内；自带沙箱以 `externalSandbox` 关闭；`apply_patch` 等原生文件工具写入全部经边界；拒绝不触发宿主再执行 |
| | | 认证 | 待原型 | `model_providers` 的 `base_url`＋`env_key` 指向中继；`shell_environment_policy` 显式排除中继 token；OpenDesign 订阅认证可经中继，`CODEX_HOME` 内无真实凭证 |
| | | 原生 MCP／扩展 | 拒绝（已决） | 配置目录由 durio 控制 |
| | | 原生子 Agent／后台 | 拒绝，除非前置登记 | 网关决议 |
| Pi RPC（v1.4.0） | 边界内 | RPC bash／文件工具 | 待原型，排 Codex 后 | 同 Codex；扩展禁用；认证经中继 |
| 终端会话（用户交互 PTY） | — | 交互 shell | 待原型 | 长进程 profile 静态，边界＝启动时授权 |
| MCP stdio（项目级／全局） | — | 服务进程 | 待原型 | Workspace profile／声明范围 profile；硬停止 |
| 命令工具 | — | 命令模板 | 待原型 | 调用 Run 的 profile |
| 平台 | arm64／x86_64 | — | 待原型 | 各自实测；macOS 版本由部署／质量票定 |

不可用情形（自检失败、profile 编译失败、监督器或受控出口崩溃／不可达）时拒绝新的执行工具并显示原因，已运行进程按撤销处理，Trace／审计记录“边界不可用”事件；绝不退回无边界执行或“完整主机访问”。

#### 原型票、门控与结案

原型票 [原生 Seatbelt 执行边界、受控出口与模型中继能否在 macOS 上落实已选安全契约？](29-isolation-boundary-prototype.md)（类型 prototype，无前置；质量票增加对它的前置依赖，部署票不增加）承接研究报告的 6 组计划：组 1 正常开发与真实 Git、组 2 文件资源、组 3 网络正反对照、组 4 Git 与 Provider 越界、组 5 凭证与控制面、组 6 撤销与后代。固定条件、各组通过判据与产物见该票。门控：组 1–3 任一失败，路线回本票重开，不降级；组 4 失败，对应入口拒绝；组 5 失败，边界内布局不准入（Codex／Pi RPC 退出初版矩阵，回网关决议补充方案）；组 6 部分失败，记录为未决语义并进入质量票验收。

本票按用户选择以“候选路线、可信组件与矩阵草案已定，可实施性与各模式准入待原型票”结案；部署票据此推进进程拓扑与签名方案。

#### 验证入口

- 隔离自检：应用启动与每次 Run 启动前的阳性／阴性对照；失败即拒绝执行工具。
- 原型组 1–6：每组保留阳性对照、拒绝证据、实际效果与未决状态，Console violation 日志只能佐证。
- 实现后验收：沿用安全票全部验收场景，另增：自检失败与边界组件不可用时拒绝新执行且无退回；长进程授权变化显示“待重启生效”；撤销后受控出口断连、进程树终止与残留未决分别可见；边界内 Provider 的配置与环境无真实凭证、旧 Run token 失效、进程核验拒绝非 Provider 进程；宿主 status／diff／checkpoint 面对恶意 hooks／filters／helper 不执行项目程序；Pi grep／find 不调用或下载本地二进制；绕过代理变量的连接被拒。

#### 下游责任

- [原生 Seatbelt 执行边界、受控出口与模型中继能否在 macOS 上落实已选安全契约？](29-isolation-boundary-prototype.md)：最小原型与准入证据。
- [macOS 初版的进程部署、安装更新与平台适配契约如何确定？](21-macos-deployment.md)：应用不启用 App Sandbox、hardened runtime 与公证；监督器作为独立签名可执行文件、受控出口与模型中继的进程承载；`sandbox-exec` 调用与自检；执行侧数据区目录、工具链资源发现与登记、生成的 gitconfig；Provider 配置目录（Codex 的 `model_providers`／`shell_environment_policy`／`externalSandbox`，Pi SDK 工具接线）；控制通道 Unix socket 与每 Run loopback 端口；最低系统与架构按原型实测。
- [各阶段的产品质量预算、支持矩阵与整体验收如何确定？](23-quality-and-acceptance.md)：矩阵取值按原型结果定稿；自检与原型门控进入阶段验收；本票新增验收场景；前置依赖增加原型票。
- [第二轮交互原型：…](28-workbench-prototype-round-2.md)：边界不可用、待重启生效、撤销后未决残留、被边界拒绝的工具失败与申请授权入口、工具链资源登记确认的交互表达。
- [完整请求可查与准确 Token／成本归属的契约是什么？](11-trace-and-usage.md)、[模型服务配置、路由和能力差异如何对用户保持一致？](15-model-services.md)：模型中继作为默认采集点与凭证注入点，原决议不变。
- [Skills、MCP 与自定义工具的扩展契约和信任边界是什么？](16-extensions.md)、[会话、任务与终端进程的暂停、终止和崩溃恢复意味着什么？](10-execution-lifecycle.md)、[文件编辑、Inline Diff、代码检查点与回滚如何保护用户改动？](09-file-git-recovery.md)：分别承接 MCP 进程 profile、长进程有效边界与宿主 Git 库读取规则的澄清引用。

#### 参考研究、术语与 ADR

参考研究：`docs/research/execution-isolation-reference.md`（主工作树，未提交／未推送，未建分支；版本锚点 Codex rust-v0.166.0、sandbox-runtime v0.0.81、OpenCode v2.2.5、Pi v1.4.0、本机 macOS 27.2 SDK／手册／SLA）。未核实项见报告末尾清单（含 Codex 是否支持 Unix socket 传输、嵌套沙箱实际行为、sandbox-runtime 许可证）。

术语已入主工作树 `GLOSSARY.md`：执行边界、执行监督器、受控出口、模型中继、执行侧数据区、工具链资源、控制侧 Provider、边界内 Provider、隔离自检。ADR：`docs/adr/0002-native-seatbelt-boundary-over-vm.md`（主工作树，未提交／未推送）。

本次未运行隔离实验、未启动 sandbox／VM、未安装或签名软件、未读取真实凭证、未调用模型、未实现产品。本票关闭仅表示候选路线、组件、规则与准入条件已决定，地图仅保留索引。

### 第三次修订（2026-11-01）：放弃 E′

用户于 2026-11-01 在回顾票 34 的申请缘由后裁定：放弃 E′（`es_new_descendants_client` 按 inode 强制层），不向 Apple 申请 `com.apple.developer.endpoint-security.client` entitlement；macOS 初版的执行隔离以原生 Seatbelt 边界＋别名检测与披露为准，没有按 inode 的强制层。

- **E′ 角色撤销。** 第二次修订中「E′ 为全部载体的按 inode 强制层」「用户承诺本周内提交票 34」两条失效；票 [34](34-endpoint-security-entitlement-request.md#answer)、[36](36-descendants-client-prototype.md#answer) 关闭出范围，研究票 [35](35-descendants-client-research.md#answer) 归档。
- **初版安全契约定格为第二次修订的检测状态。** 边界内自身的全部绕过路径（直接路径、symlink、路径竞争、Git 指针、预开 fd、边界内新建 hardlink，含临时授权期间）强制阻止；边界外主体植入的 hardlink 别名：一级禁区按 inode 集合检测、移除并停止 Run，二级禁区披露。支持矩阵「已知残余」条目去掉「待 E′ 强制」，改为初版定稿。
- **后备不启用。** uid 分离、FSKit、VM 维持第二次修订的排除／后备地位，不因 E′ 放弃而启用；它们是将来重新评估按 inode 强制时的候选，与 E′ 一起另开规划。
- **下游。** 签名票 32 不再准备 ES entitlement 与 provisioning profile 的嵌入；部署票 21、安全票 08、质量票 23、原型票 28 的「待 E′」表述均以本修订为准；地图雾区中两条 E′ 条目删除；ADR 0002 追加第三次修订。

## Comments

- 2026-10-31：按用户要求迁移至本地 Markdown 跟踪。原始问题、已发布决议与未同步变更分别保留；本次迁移没有新增产品决策。

- 2026-10-31：本票已本地认领并进入讨论。已核对前置 24／09／10 均已解决；已通读隔离研究报告（`/Users/nineofour/.codex/worktrees/durio-wayfinder-macos-isolation/Durio-desktop/docs/research/macos-execution-isolation.md`，SHA-256 与票内记录一致，未提交／未推送）及安全、网关、生命周期、文件恢复、扩展、持久化决议。已启动参考研究子代理（Claude Code／Codex／OpenCode 的 macOS 隔离实现、Pi 1.4.0 委派接缝、Apple VM 并发限制），报告拟存主工作树 `docs/research/execution-isolation-reference.md`（未提交／未推送）。本次未运行任何隔离实验。

- 2026-10-31：首轮待答问题 Q1–Q14（推荐项均待用户确认，尚无决议）：
  - Q1 初版候选路线：选 B「原生受限执行（每个项目进程以 Seatbelt profile 启动）＋可信受控出口＋执行监督器」；C（macOS VM）记为未来可选，A（App Sandbox entitlement 单独路线）排除，Network Extension 不入初版。
  - Q2 弃用 API 接受条件：启动／Run 前隔离自检（阳性／阴性对照），失败即拒绝执行工具、不退回无边界；矩阵只列实测版本；VM 为后备路线。
  - Q3 可信组件：每 Run 一个执行监督器（无凭证 helper）、受控出口、模型中继、Rust 宿主；TS Gateway 为控制侧可信进程；durio 应用本身不启用 App Sandbox。
  - Q4 文件边界 profile：deny-default；读写 Workspace＋登记 Git 数据＋执行侧数据区；只读执行系统路径与工具链资源；拒绝 HOME 其余、应用数据区、Keychain／securityd、控制 socket；mach-lookup 白名单；symlink／hardlink 由 OS 按 vnode 判定并入原型。
  - Q5 HOME 替换：项目进程 HOME／TMPDIR 指向执行侧数据区（全 durio 共享缓存），不 source 用户 rc，PATH 由登记的工具链资源构造。
  - Q6 网络：profile 内拒绝全部网络（含 Unix socket），仅允许本 Run 专属受控出口 socket；受控出口做 DNS 解析、按实际地址拒绝 loopback／RFC1918／CGNAT／link-local／multicast（v4＋v6）、逐跳重定向、归属与撤销；HTTP CONNECT＋SOCKS5；不走代理即失败并声明不支持项。
  - Q7 本机例外：(方向, loopback 端口, 期限, Run) 显式授予；控制通道不用 loopback TCP；远端 MCP origin 与内网目的地经受控出口逐项放行。
  - Q8 Provider 布局：定义「控制侧 Provider」与「边界内 Provider」及各自准入条件；初版 Pi SDK／LangGraph 为控制侧，Codex App Server 为边界内，Pi RPC 为边界内但排在 Codex 之后。
  - Q9 凭证流向：真实凭证不进入边界；边界内 Provider 经模型中继（每 Run token＋peer pid 校验）访问模型；认证方式无法经中继的 adapter 不准入。
  - Q10 宿主 Git：宿主读取用不执行外部程序的库；对项目仓库的 `git` 命令一律在边界内；凭证经宿主一次性通道按用途提供；clone 到新目录由宿主执行。
  - Q11 停止与 profile 静态性：扩大授权对新命令即时生效、长进程需重启；撤销＝出口断连＋进程树终止＋枚举残留，未确认显示未决；边界内 Provider 树重启依赖其 resume。
  - Q12 支持矩阵：维度 macOS 版本×架构×adapter×布局×入口，取值准入／待原型／拒绝；不可用即拒绝新执行并显示原因，绝不退回无边界。
  - Q13 Evals／多 Agent／MCP：副本独立根生成 profile；项目级 MCP 服务器用 Workspace profile；全局服务器按声明范围；命令工具用调用 Run 的 profile。
  - Q14 结案方式：新建最小原型票（6 组计划）；推荐 (a) 本票以「候选路线与矩阵草案已定，可实施性待原型票」结案并解锁部署票，而非 (b) 保持 open 等待原型。

- 2026-10-31：首轮 Q1–Q14 已由用户确认（“都按推荐”），部分决议写入 Answer，九个术语（执行边界、执行监督器、受控出口、模型中继、执行侧数据区、工具链资源、控制侧 Provider、边界内 Provider、隔离自检）补入 GLOSSARY（主工作树，未提交／未推送）；第二轮 Q15–Q21 已提出待答（控制侧 Provider 文件工具经监督器执行、替代 home 的 Git 配置、模型中继对控制侧 Provider 默认适用、长进程与后台作业有效边界＝启动时 profile、入口级支持矩阵草案、原型票验收条款与门控、ADR 0002），保持 claimed，不同步关闭动作。参考研究子代理仍在进行。

- 2026-10-31：参考研究子代理完成并登记：主工作树 `docs/research/execution-isolation-reference.md`（未提交／未推送，未建分支；版本锚点 Codex rust-v0.166.0、sandbox-runtime v0.0.81、OpenCode v2.2.5、Pi v1.4.0、本机 macOS 27.2 SDK／手册／SLA）。与首轮已确认选择的关系：路线与可信组件选择不变；以下事实修正与细化待第二轮确认后并入 Answer：
  - Codex 与 Claude Code（sandbox-runtime）在 macOS 上均以 `/usr/bin/sandbox-exec -p … -D` 命令行启动、profile 为 deny-default；`sandbox_init` 已弃用且在已沙箱进程内返回错误，Codex 仓库注明其 Seatbelt “cannot be nested”。因此边界内 Codex 须以 `externalSandbox` 关闭自带沙箱，嵌套不作为选项。
  - 两家参考实现的受限网络都只允许连接 loopback 上的代理 TCP 端口（Codex 有代理时仅 `localhost:{port}`；sandbox-runtime 的 HTTP／SOCKS5 代理监听 `127.0.0.1`），主流 HTTP 客户端的代理配置不支持 Unix socket。首轮 Q6 的“仅允许本 Run 专属 Unix socket”需修正为“仅允许本 Run 专属 loopback 端口”（第二轮 Q22）。
  - Codex `shell_environment_policy` 默认 `inherit=All` 且 `ignore_default_excludes=true`，即默认把含 KEY／SECRET／TOKEN 的变量传给命令；durio 托管 Codex 必须显式配置排除中继 token。Codex 未发现支持经 Unix socket 的 provider 传输；`externalSandbox` 下拒绝不被识别为沙箱拒绝、不发起升级审批、不无沙箱重试。
  - Pi v1.4.0：bash／read／write／edit／ls 有 Operations 接缝；grep 无论如何都调用本地 `rg`（必要时下载），find 未传自定义 glob 时调用本地 `fd`，二者须整体替换；RPC 模式工具在 Pi 子进程内执行、无客户端委派命令；`--no-extensions` 仍加载显式 `-e` 扩展。
  - sandbox-runtime 文档自述“not a complete isolation boundary”，仅 shell 命令入沙箱，Read／Edit／Write／MCP／hooks 在沙箱外，默认全盘可读并继承全部环境；其代理 DNS 解析后丢弃 loopback／链路本地／云元数据地址但默认不拒私网段。OpenCode 无 OS 级沙箱。
  - Apple Virtualization 只有 `VZErrorVirtualMachineLimitExceeded` 而无数字；“2 份”来自 macOS 软件许可协议 2B(iii)，并禁止 relay 类服务用途。Apple 无 Seatbelt profile 语言公开文档。

- 2026-10-31：第二轮 Q15–Q22 已由用户确认（“都按推荐”），完整 Answer 已落定，本票在本地解决；新建原型票 29（`GitHub: none`，无前置，质量票 23 增加对其依赖），ADR 0002 已建，地图索引、Out of scope、README 与 SYNC 已更新。本地关闭不等于 GitHub 已关闭。

- 2026-10-31：部署票把支持矩阵的架构维度定为仅 arm64（初版不支持 Intel Mac），macOS 版本只实测 27.x 且构建下限 27.0；本票的 x86_64 行改为不适用，路线选择、可信组件与其余规则不变。控制通道落实为宿主在应用数据区 `run/` 监听的 Unix socket 星形拓扑，边界内进程的字节流由监督器持有并经宿主转发。详见 [macOS 初版的进程部署、安装更新与平台适配契约如何确定？](21-macos-deployment.md#answer)。

- 2026-11-01：按原型既定「组 1–3 任一失败，路线回本票重开，不降级」门控，本票重开为 open／未认领。原型 [文件门控报告](../prototypes/29-isolation-boundary/REPORT.md) 在 macOS 27.2 arm64／APFS 上证明：直接路径、symlink 和边界内新建外部 hardlink 被拒，但预置及运行中由外部加入的 hardlink 可读取、改写禁区同一 inode；显式 deny 原路径与干净 fd 启动未修复。此结论否定本票「symlink／hardlink／rename 替换由 OS 按实际 vnode 判定」对 hardlink 的保证，不证明所有可能的 Seatbelt 组合都不可行。当前精确问题：在保留真实 Workspace 直写、外部并发编辑与禁区实际资源不可访问三个契约的条件下，如何补足共享 inode 的强制隔离？若无法补足，需要重议哪项机制或资源拓扑？启动扫描／发现后停止不能被当成已证明的强制边界；VM 等其他路线仍未选定。原型票的 HITL 结案待用户确认，本票本次只重开、不解决第二张非研究票。

- 2026-11-01：用户已接受原型失败结论，[原生边界可行性原型](29-isolation-boundary-prototype.md#answer)已本地解决；本票仍为 open／未认领，继续承接共享 inode 的强制边界与资源拓扑决策，未因原型结案而恢复旧候选的可实施性。

- 2026-11-01：本地会话认领（Assignee: nineofour），按 `grilling` 类型继续。先基于已接受的 hardlink 失败证据调查替代机制（卷拓扑分离、执行身份分离、Endpoint Security、检测反应、VM 共享目录再评估），区分第一方文档事实、本机可验证项与未知；再与用户讨论取舍。本次不选定路线、不降低禁区契约、不解决本票。

- 2026-11-01：替代机制调查完成，报告 `docs/research/shared-inode-isolation-alternatives.md`（主工作树，未提交／未推送）。要点：① 失败只否定「路径授权」对 hardlink 的保证；边界内不能创建别名（已证），别名只能由边界外以用户身份运行的主体放置，残余风险取决于对该主体的威胁模型。② 系统自带 Seatbelt profile 没有按 inode 的过滤器，Seatbelt 内无修复。③ 候选：**V 卷拓扑分离**（`link(2)` 跨文件系统返回 EXDEV，本机实测用户态 `hdiutil` 镜像卷即复现；把全部可写授权路径放到不含禁区 inode 的「执行卷」，构造性关闭 Workspace／可写区内别名，无新增可信组件；残余为只读工具链等同卷载体）；**E′ `es_new_descendants_client`**（macOS 27.0 新增，只对自身子树 auth，不需 root／TCC，`es_file_t` 带 `struct stat` 可按 inode 拒绝 `AUTH_OPEN`／`LINK`，Apple 自述面向 agent 动态沙箱；但 `com.apple.developer.endpoint-security.client` 须向 Apple 申请，周期与结果未知）；**U 服务用户 uid 分离**（关闭 0600／0700 载体，但需管理员安装守护进程，与部署票冲突，且 HOME 为 750 仍须迁出）；**F FSKit 中介卷**（27.0 可编程挂载，路径不透明、性能未知）；**D 检测反应**（非强制，只作补充）；VM 共享目录同样暴露别名，不是修复。④ 本次未选型、未改契约、未改动产品决议；本机实验只在会话临时目录，镜像已卸载。

- 2026-11-01：待答问题 Q1–Q8（推荐项括注，均待用户确认，尚无决议）：
  - Q1 威胁模型与禁区分层：把禁区分为 Tier 1（应用数据区、凭证库与 securityd、控制 socket、HOME 内凭证形态路径）与 Tier 2（HOME 其余、其他 Workspace）；Tier 1 须由强制机制按 inode 关闭，Tier 2 允许「路径强制＋检测」。（推荐：分层；这是对安全票验收场景的细化，Tier 1 不放松）
  - Q2 近期路线：V（执行卷）＋D 作为初版严格矩阵的强制不变量；所有可写授权路径（Workspace、登记 Git 目录、执行侧数据区、边界内 Provider 私有目录、Evals／多 Agent 副本）必须位于执行卷；隔离自检增加跨卷 `link()`＝EXDEV 的阳性／阴性对照，用 `statfs` 挂载身份而非 `st_dev` 判定。（推荐：是）
  - Q3 执行卷形态：V1 用户一次性用磁盘工具新建 APFS 卷（durio 引导＋核对，不代做）为默认；V2 durio 管理的稀疏镜像作为无管理员权限时的备选，性能与备份行为交原型；V3 外接／其他卷直接接受。（推荐：V1 默认＋V2 备选，V2 是否进矩阵由原型实测决定）
  - Q4 同卷 Workspace：拒绝作为可执行 Workspace（仍可浏览／编辑，Run 阻止并引导迁移），还是提供显式矩阵条目「同卷：hardlink 别名不在强制范围（检测模式）」。（推荐：拒绝执行＋引导迁移，不提供检测模式）
  - Q5 只读载体残余：登记的同卷只读工具链资源与 durio.app 内的外部植入别名，初版以 D 扫描（登记时＋Run 启动前＋周期）并在登记确认界面披露，记入支持矩阵「已知残余」，待 E′ 关闭。（推荐：接受）
  - Q6 E′：立即以 task 票（HITL：需开发者账号操作）向 Apple 申请 endpoint-security.client entitlement，并开研究／原型核对 provisioning、崩溃语义与性能；E′ 获批后作为叠加层进入矩阵，不作初版前置。（推荐：是，与 V 并行）
  - Q7 U／F／VM 定位：U 记为 E′ 不可得时的后备（届时需重议部署票守护进程决议）；F 记录不采用；VM 维持原后备地位并注明不解决 hardlink。（推荐：如上）
  - Q8 结案方式：以「候选路线修订为 Seatbelt＋执行卷（V）＋检测（D），E′ 为并行申请的叠加层」结案并解锁下游，新建最小原型票（在执行卷上重跑组 2 并补组 1、3–6）作为质量票前置，ADR 0002 追加修订；或保持 open 等原型。（推荐：前者，准入仍以原型证据为准）

- 2026-11-01，resolution：用户回复「都按推荐」，确认 Q1–Q8。完整决议见 Answer「修订」各节；本票本地解决、清除认领。新建票 33（执行卷原型，无前置）、34（entitlement 申请任务，HITL）、35（E′ 研究）、36（E′ 原型，前置 34、35）；质量票 23 前置增加 33；`GLOSSARY.md` 新增 执行卷、一级禁区、二级禁区、别名检测，ADR 0002 追加修订（均主工作树，未提交／未推送）；安全 08、Evals 13、多 Agent 14、持久化 19、部署 21、工作台 22、质量 23、原型 28／29、签名 32 票追加澄清评论；地图索引、Notes、雾区与 Out of scope、README 与 SYNC 已更新。研究票 35 的后台研究子代理已启动，完成后在该票登记 context pointer。本地关闭不等于 GitHub 已关闭。

- 2026-11-01：研究票 35 结论不改变本票修订决议，但强化其中两点：client 消失即 fail open，所以 E′ 只能是叠加层、Seatbelt 仍是基底；AUTH_OPEN 缓存为跨 client 全局缓存，E′ 实现须一律 `cache=false`。另记：子树内 setuid 程序（含 `ps`、`top`）会被杀、受限 entitlement 须嵌入 provisioning profile、三家参考项目均不用 ES。详见[`es_new_descendants_client` 按 inode 授权文件访问、Developer ID 下受限 entitlement 的 provisioning，以及 deadline／缓存／崩溃语义有哪些第一方事实？](35-descendants-client-research.md#answer)。

- 2026-11-01：原型票 33 的 V2 镜像轮结案：组 1–3 未触发回本票重开的门控，两项不变量在 macOS 27.2 arm64 上成立；用户裁定 V2 进矩阵（V1 实卷转发行前验收项）、组 4／5 入口与 Codex 边界内布局按证据准入、pnpm 12 记已知不兼容。本票修订决议不变。详见[执行卷上的原生 Seatbelt 边界、别名检测、受控出口与模型中继能否在 macOS 上落实已选安全契约？](33-execution-volume-boundary-prototype.md#answer)。

- 2026-11-01：质量票 23 已解决，本票交其裁定的数值与验收维度均已给出（见[各阶段的产品质量预算、支持矩阵与整体验收如何确定？](23-quality-and-acceptance.md#answer) 的「模块数值」「部署与隔离数值」「产品级预算」各节），并转录到主工作树 `docs/acceptance/budgets.md`；本票验收场景按引用进入 `docs/acceptance/stages/`。实现按该目录执行，修订经其修订记录。

- 2026-11-01：第二次修订。用户在票 39 的 HITL 讨论中提出「能否不新建卷」，经回溯执行卷不变量来源与不建卷候选（研究报告第 3 节；uid 分离仍须迁出 HOME、FSKit 本身即新卷、VM 共享目录同样暴露别名、副本不堵洞）后，用户确认 Q1–Q10 全部推荐项：撤销执行卷不变量，一级禁区改为「边界内不可造别名（强制）＋外部植入别名按 inode 集合检测并停止 Run＋E′ 为按 inode 强制层」，二级只披露，拓扑回退，`pnpm-store-operation-locks-<uid>` 字面授权，E′ 角色改写。完整决议见 Answer「第二次修订」各节；票 39 关闭出范围；ADR 0002、GLOSSARY、`docs/acceptance/` 与下游票 08／13／14／19／21／22／23／28／33／34／36 同步修订（均主工作树，未提交／未推送）。本地关闭不等于 GitHub 已关闭。
- 2026-11-01：第三次修订。用户在票 34 讨论中选择放弃 E′；本票 Answer 追加「第三次修订」节，保持 resolved。票 34／36 关闭出范围、35 归档；地图、支持矩阵、ADR 0002 与票 08／21／23／28／32 同步。远端：发布为后续评论，保持 CLOSED。
