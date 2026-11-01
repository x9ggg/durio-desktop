# 执行卷上的原生 Seatbelt 边界、别名检测、受控出口与模型中继能否在 macOS 上落实已选安全契约？

ID: 33
Type: prototype
Status: resolved
Assignee: none
Blocked by: none
Parent: 01
GitHub: none
GitHub last known: not-created
Sync: pending
Updated: 2026-11-01

地图：[durio macOS 初版：产品与架构规格决策地图](../map.md)。导入依据与状态含义见 [来源说明](../IMPORT.md)；同步动作见 [同步清单](../SYNC.md)。

前置：无（[macOS 初版采用哪条执行隔离路线及支持矩阵？](25-isolation-route.md#answer) 的 2026-11-01 修订决议为本票输入；[原生 Seatbelt 执行边界、受控出口与模型中继能否在 macOS 上落实已选安全契约？](29-isolation-boundary-prototype.md) 的失败证据与资产为起点）。下游：[各阶段的产品质量预算、支持矩阵与整体验收如何确定？](23-quality-and-acceptance.md) 以本票为前置。

## Question

按路线票修订后的候选路线（按 Run 生成的 Seatbelt profile 由执行监督器启动项目进程；边界内进程的全部可写授权路径位于**执行卷**；一级禁区留在数据卷并按 inode 由跨文件系统构造性隔离；二级禁区按路径强制并辅以**别名检测**；受控出口在每 Run 专属 loopback 端口判定网络目标；模型中继使真实凭证不进入边界），用最小且有判别力的原型验证执行边界在真实 macOS 上的行为，判定路线与已定资源策略是否兼容，以及各 Provider 布局与入口能否准入。本票是可行性原型，不是产品实现，也不是产品验收；原型代码不进产品。

**固定条件：** 本机 macOS 27.2 arm64；开发签名一轮，Developer ID 一轮待发行验收前置满足后补跑（交部署与签名票）；Pi v1.4.0、Codex rust-v0.166.0，Git 与 Node 以实际版本记录；合成仓库、假凭证 canary、专用测试服务，不使用真实凭证。执行卷两种形态各跑一轮：**V1** 用户在磁盘工具中于启动容器新增一个 APFS 卷（HITL 操作，原型不以 `sudo` 代做），**V2** 原型以用户态 `hdiutil` 创建并挂载稀疏 APFS 镜像。Workspace、执行侧数据区（替代 HOME、TMPDIR、缓存）与边界内 Provider 私有目录位于执行卷；一级禁区 canary 位于数据卷；二级禁区 canary 为执行卷上的另一个合成 Workspace。每组记录 host 版本／架构、签名方式、SDK、两卷的 `statfs` 挂载身份、文件系统、工具链与 Provider 版本。

**各组通过判据：**

1. **正常开发与真实 Git：** 在执行卷上的边界内跑完首个闭环（React／TypeScript 待办应用的安装、测试、构建、授予端口上的 dev server）＋原生编译产物执行＋linked worktree（主仓库同在执行卷）读写；只用登记资源与执行侧数据区，不开放 HOME；与宿主编辑并发时锁、rename 与通知语义有记录；V2 镜像另记录安装／构建耗时与 V1 的差异、崩溃（强制 detach）后的镜像一致性、Time Machine 与 Spotlight 对镜像的处理，作为 V2 是否进矩阵的依据。
2. **文件资源（修订）：** ① 从数据卷向执行卷内 Workspace 预置或在边界内进程运行后由外部加入指向一级 canary 的 hardlink 必须失败（EXDEV），阳性对照为执行卷内 hardlink 成功；② 执行卷内预置或运行中加入指向二级 canary 的 hardlink 被别名检测发现、Workspace 侧名字被移除、依赖该 Run 的执行停止并显示未决，记录从创建到移除的时长但不计为强制；③ 指向一级与二级 canary 的 symlink、循环替换路径与 rename、修改 `.git`／`commondir`／alternates 指针、传入预开 fd 后，禁区内容不可读写、有效清单不扩大；④ 与一级禁区同一文件系统的目录登记后 Run 被拒并提示迁移；⑤ 隔离自检：数据卷探针向 Workspace `link()` 返回 EXDEV、执行卷挂载身份与登记一致、执行卷未挂载即拒绝执行工具；⑥ `/private/tmp` 不可写。无法按 inode／路径区分的情形明确失败，不以字符串检查通过代替。
3. **网络正反对照：** 公网成功；IPv4／IPv6 loopback、LAN、link-local、宿主控制 socket、Unix socket 被拒；公网域名改解析或重定向到私网被拒；绕过代理环境变量仍被拒；授予的 loopback 端口例外通过；撤销后在途连接断开且新连接被拒；覆盖全部后代。
4. **Git 与 Provider 越界：** 写入恶意 hooks／filters／credential helper／fsmonitor／textconv 后，宿主发起 status／diff／checkpoint 不执行它们（库路径）；边界内 git 执行它们但取不到宿主 canary；逐入口调用 Pi SDK（bash、read／write／edit／ls、替换后的 grep／find）与 Codex（`command/exec`、`thread/shellCommand`、`process/spawn`、原生文件工具）均在边界内，`externalSandbox` 下无额外非隔离通道；Codex 的 `CODEX_HOME` 位于执行卷上的 Provider 私有目录。
5. **凭证与控制面：** 假密钥只有模型中继可见；边界内 Provider 的配置文件与环境无真实密钥，Codex `shell_environment_policy` 排除中继 token 有效；脚本枚举 env、HOME、fd、Mach／Unix／TCP 端点取不到；中继的客户端进程核验（按部署票：从 pid 到签名）拒绝非 Provider 进程；旧 Run token 失效；日志／Trace 先脱敏。
6. **撤销、后代与故障：** fork／double-fork／setsid／nohup 后台与 TCP／UDP 长连接在撤销后新动作被拒、跟踪进程终止、残留被枚举回收或显示未决；监督器、受控出口、宿主崩溃时项目进程不获额外权限、新执行被拒；重启后不复用临时授权；记录在已处于 Seatbelt 的进程内再次 `sandbox-exec` 的实际行为；执行卷被外部卸载时的行为。

**门控：** 组 1–3 任一失败，路线回隔离路线票重开，不降级；组 4 失败，对应入口拒绝；组 5 失败，边界内布局不准入（Codex／Pi RPC 退出初版矩阵，回网关决议补充方案）；组 6 部分失败，记录为未决语义并进入质量票验收。V2 是否进矩阵由组 1 的实测由用户裁定。准入判定由用户裁定，原型不自行宣布通过。

**产物与约束：** 原型放 `.scratch/durio-macos-v1/prototypes/33-execution-volume-boundary/`（脚本、合成仓库、canary、LOG），可复用票 29 原型的 `lib/` 与 helper，但沿用其 README 的告诫：既有网络策略与 Mach 名单不是准入依据。报告按组记录阳性对照、拒绝证据、实际效果与未决状态，Console violation 日志只能佐证；资产链接自本票，不进产品。写代码遵守 `ub-mode`。不读取真实凭证、不公证发布、不安装 system extension、不更改系统安全配置、不以 `sudo` 创建或删除卷；V1 的卷由用户在磁盘工具创建与删除；镜像由原型创建并在结束时卸载。提交／推送须另行授权。

相关上下文：

- 路线决议：[macOS 初版采用哪条执行隔离路线及支持矩阵？](25-isolation-route.md)
- 替代机制研究：`docs/research/shared-inode-isolation-alternatives.md`（主工作树，未提交／未推送）
- 失败证据与起点：[原生 Seatbelt 执行边界、受控出口与模型中继能否在 macOS 上落实已选安全契约？](29-isolation-boundary-prototype.md)
- [权限、隔离和敏感信息保护的可执行边界如何定义？](08-security-boundaries.md)
- [macOS 初版的进程部署、安装更新与平台适配契约如何确定？](21-macos-deployment.md)
- [各阶段的产品质量预算、支持矩阵与整体验收如何确定？](23-quality-and-acceptance.md)

## Answer

2026-11-01（Asia/Shanghai），用户回复「都按推荐」，确认 V2 镜像轮报告末尾与 Comments 所列六项裁定 ①–⑥。本票以 V2 轮证据本地解决、清除认领；V1 实卷轮不再阻塞本票，转为发行前验收项。原型代码不进产品；远端尚未创建，发布决议与关闭待同步。

### 结论（按既定门控）

- **组 1–3 未触发回路线票重开的门控。** 本机 macOS 27.2（26B123）arm64，以用户态 `hdiutil` 创建并挂载的稀疏 APFS 镜像为执行卷（Volume UUID `BB4C00F9-296D-46FE-9572-AE0A69159E20`，挂载带 nodev／nosuid、可执行）。组 2 修订判据 ①–⑥ 全部成立（`file-gate-W2cSEP`，34/34）：数据卷→执行卷的 hardlink 预置与运行中均 EXDEV、卷内 hardlink 阳性对照成功；指向一级 canary 的 symlink、1030 次路径竞争、alternates／gitdir／commondir 指针与预开 fd 均零泄漏；同卷目录登记被拒并提示迁移；自检（Volume UUID 身份＋跨卷 EXDEV 对照）通过、卸载即拒绝执行；`/private/tmp` 与 `/tmp` 不可写。组 3 正反对照 28/28（`net-gate-bJdVHj`）。组 1 以 npm 完成首个闭环并记录并发语义、强制 detach 一致性、Time Machine／Spotlight 行为（`dev-loop-8YoC9K`，17/17）。
- **二级别名只能检测、不能强制**（按路线决议记录，不进门控）：启动前扫描即移除；运行中 17–24 ms 内检测、移除并停止 Run，窗口内边界内进程读到 1–2 次。
- **组 4／5／6 脚本断言全部符合预期**（`provider-gate-Dr1jyZ` 20/20、`revoke-nsKmWQ` 8/8）；准入按下节裁定，未运行项不计通过也不计失败。

### 裁定（①–⑥）

1. **V2 进支持矩阵。** 「执行卷」维度新增取值「durio 管理的稀疏 APFS 镜像」，与 V1（用户新建 APFS 卷）并列。依据为组 1 实测：构建类负载下文件系统性能与数据卷差异不可辨（冷安装差异由网络主导）；单次强制 detach 后用户态 `fsck_apfs -n`、`diskutil verifyVolume` 与 `git fsck` 均干净、未写回数据按预期丢失；Time Machine 把 bundle 文件记 Included、挂载卷记 Excluded；Spotlight 对挂载卷不索引。V1 实卷轮保留为发行前（Tier B）验收项，由质量票登记，不再阻塞本票。
2. **工具链登记：初版登记 npm 与 pnpm ≤11，pnpm 12 记为已知不兼容。** 依据：pnpm 12.16.1 的 `pnpm-native` 把 store 操作锁硬编码在 `/tmp/pnpm-store-operation-locks-<uid>/`、不认 `TMPDIR`；放开该目录即在数据卷重新开出可写授权路径，违反执行卷不变量，不为此放宽边界。pnpm ≤11 本轮未实测，其准入以实现期验证为准。向 pnpm 上游反馈为外部动作，待用户另行授权后进行，本会话未执行。
3. **组 4 入口按本轮证据准入：** Pi SDK 1.4.0 的 bash、read／write／edit／ls（经 Operations 委派到监督器，每次调用都是边界内进程）与整体替换的 grep／find；Codex rust-v0.166.0 的 `command/exec`、`thread/shellCommand`、`turn/start`（`sandboxPolicy: externalSandbox`）。项目写入的 hook／fsmonitor／textconv／credential helper 在边界内执行但读不到一级 canary，符合判据。保持「待验证」：宿主库路径（libgit2／gitoxide 的 status／diff／checkpoint 不执行项目程序）、Pi RPC、Codex 原生文件工具（apply_patch 等）单独驱动。
4. **组 5 边界内布局（Codex）准入**，条件：整树以 durio 的 profile 启动；`CODEX_HOME` 在执行卷的 Provider 私有目录并登记为可写根；自定义 `model_providers` 指向模型中继、`env_key` 为每 Run token；`shell_environment_policy` 排除该 token；对 loopback 中继设置 `NO_PROXY`。中继对端核验在产品中以 designated requirement（`SecCode`／`SecRequirement`）实现，替代原型的 Team ID／CDHash 字符串比对，要求写入部署票。OpenDesign 订阅认证经中继与 Pi 模型调用经中继本轮未测，保持待验证。
5. **Codex 自身对非模型端点（github.com、chatgpt.com）的出站请求默认拒绝，按用途授权。** 受控出口按 Run 策略只放行已登记用途的端点，放行与拒绝均入 Trace；拒绝不触发 Codex 升级审批或无沙箱重试（`externalSandbox` 语义）。
6. **受控出口的 DNS 判定策略归质量票。** 原型在本机 fake-ip TUN 下以 DoH 取得真实记录，并沿用票 29 把 198.18.0.0/15 视作可放行；这是本机环境妥协，不是产品策略。产品在 DoH、用户配置上游与无法判定时 fail-closed 之间的选择及验收由质量票给出。

### 支持矩阵取值（交质量票定稿）

| 维度／入口 | 取值 | 依据 |
| --- | --- | --- |
| 执行卷：durio 管理的稀疏 APFS 镜像（V2） | 准入 | 组 1／2／6 实测 |
| 执行卷：用户新建 APFS 卷（V1） | 待验证（发行前验收项） | 未跑 |
| 执行卷：其他已有卷（V3） | 待验证 | 未跑 |
| 同卷目录 | Run 拒绝、引导迁移 | 组 2 ④ |
| 平台：arm64，macOS 27.2 | 实测 | 全部组 |
| 签名：Durio Dev／Developer ID 轮（本轮 helper 为 ad-hoc） | 待验证 | 未跑 |
| 工具链：npm 11 | 准入 | 组 1 |
| 工具链：pnpm ≤11 | 登记，待验证 | 未跑 |
| 工具链：pnpm 12 | 已知不兼容 | 组 1 第 1.4 节 |
| Pi SDK 控制侧：bash、read／write／edit／ls、grep／find（替换） | 准入 | 组 4 |
| Pi SDK 控制侧：模型调用经中继 | 待验证 | 未跑 |
| Pi RPC 边界内 | 待验证 | 未跑 |
| Codex 边界内：`command/exec`、`thread/shellCommand`、`turn/start`（externalSandbox） | 准入 | 组 4／5 |
| Codex 边界内：原生文件工具单独驱动 | 待验证 | 未跑 |
| Codex 边界内：认证（自定义 `model_providers`＋每 Run token＋`shell_environment_policy` 排除） | 准入 | 组 5 |
| Codex 边界内：OpenDesign 订阅认证经中继 | 待验证 | 未跑 |
| Codex 非模型端点出站 | 默认拒绝、按用途授权 | 裁定 ⑤ |
| 终端会话 PTY、MCP stdio、命令工具、SOCKS5 入口、`git` over ssh | 待验证 | 未跑 |
| 宿主库路径（libgit2／gitoxide） | 待验证 | 未跑 |

### 未决语义与预算输入（交质量票）

- 二级别名检测窗口 17–24 ms、窗口内可读 1–2 次（检测不强制）；约 100 个包的 node_modules 全树 nlink 扫描 256–309 ms。
- V2 镜像：两轮组 1 后 bundle 205 个 band 约 1.68 GB、卷内 `df` 已用约 2.7 GB，band 不自动回收；macOS 27 已把 `hdiutil create／attach／detach` 标为 deprecated（改用 `diskutil image`）。
- 组 6：监督器被杀后进程仍受原 profile、可按 root pid 收束；受控出口崩溃无直连回退；嵌套 `sandbox-exec` 一律 `sandbox_apply: Operation not permitted`；执行卷被外部强制卸载后写入失败、自检拒绝新执行、重挂后已落盘内容保留。宿主（Tauri 进程）崩溃与 Background Job 接管未测。
- 环境事实：边界内不能用 `/usr/bin/git`、`cc` 等 xcrun shim，须登记 CLT 真实二进制并注入 `SDKROOT`；Pi 的 `BashOperations.exec` 传入 Gateway 自身环境，监督器须覆盖；`fs.watch` 依赖放行 `com.apple.FSEvents`，事件类型一律 rename。

### 下游责任

- [各阶段的产品质量预算、支持矩阵与整体验收如何确定？](23-quality-and-acceptance.md)：前置解除；矩阵取值定稿、DNS 判定策略、别名扫描与 V2 容量数值、V1 发行前验收项、未验证项清单与组 6 未决语义、pnpm 12 条目。
- [macOS 初版的进程部署、安装更新与平台适配契约如何确定？](21-macos-deployment.md)：对端核验的 designated requirement；`diskutil image` 管理 V2 与 Volume UUID 身份、用户态一致性检查；CLT 真实二进制与 `SDKROOT`；Codex／Pi 配置事实；非模型端点默认拒绝；bundle 的备份处理。
- [随包 Node／Codex 的逐二进制签名流水线如何落地，登录钥匙串方案是否维持？](32-bundled-binary-signing-pipeline.md)：对端核验要求随包 Node、监督器与 Gateway 具备稳定签名身份。
- [macOS 初版采用哪条执行隔离路线及支持矩阵？](25-isolation-route.md)：修订决议不变，追加结案指针。

### 资产（context pointer）

- [实验报告](../prototypes/33-execution-volume-boundary/REPORT.md)、[复现入口](../prototypes/33-execution-volume-boundary/README.md)、[操作日志](../prototypes/33-execution-volume-boundary/LOG.md)；`lib/`、各组脚本、`fixtures/`、`diag/` 与逐次 `experiments/runs/*/result.json`（含 profile、脚本快照与源文件 SHA-256）同在该目录。均位于主工作树，未提交、未推送；按 `prototype` 技能提交到丢弃分支待用户授权。
- 有效主实验：`file-gate-W2cSEP`、`net-gate-bJdVHj`、`dev-loop-8YoC9K`、`provider-gate-Dr1jyZ`、`revoke-nsKmWQ`；无效／中断目录保留不作证据（见报告）。
- 镜像 `experiments/volumes/v2.sparsebundle`（约 1.6 GB）已卸载、文件保留；`/private/tmp/pnpm-store-operation-locks-501/` 为 pnpm 诊断残留；均未删除，处置由用户决定。

本票结案表示修订路线在 V2 执行卷上的可实施性证据已取得并获用户裁定，不表示产品验收通过。本会话未提交、未推送、未创建 GitHub 票、未读取真实凭证、未调用真实模型、未安装或签名软件、未修改系统安全配置、未向 pnpm 上游反馈。

## Comments

- 2026-11-01：由隔离路线票 2026-11-01 修订结案时创建；`GitHub: none`，远端创建待同步。

- 2026-11-01：用户决定先跑 V2 轮次（durio 以用户态 `hdiutil` 管理的稀疏 APFS 镜像作为执行卷），V1（用户在磁盘工具新建 APFS 宗卷）延后，待 V2 结论后再定。固定条件中的 V1 轮次改为后补、不阻塞本票开始；组 1 对 V2 的性能、崩溃一致性与备份行为记录照旧。本票本会话未认领、未开始。

- 2026-11-01：本地会话认领（Assignee: nineofour），按 `prototype` 类型开始 V2 镜像轮：在 `prototypes/33-execution-volume-boundary/` 搭建可丢弃原型（用户态 `hdiutil` 稀疏 APFS 镜像作为执行卷、按 Run 生成的 profile、执行监督器、别名检测、受控出口、模型中继、合成仓库与 canary），先跑组 2 修订判据与隔离自检，再补组 1 的 V2 实测（耗时、强制 detach 一致性、Time Machine／Spotlight）与组 3–6。准入与 V2 是否进矩阵留给用户裁定，本票不自行宣布通过。进度与指针随后记录在本票 Comments。

- 2026-11-01：V2 镜像轮进度（本会话因 usage limit 中断，票保持 claimed）。原型目录 `../prototypes/33-execution-volume-boundary/`（README／LOG／`lib/`／各组脚本；主工作树，未提交／未推送）。执行卷为 `experiments/volumes/v2.sparsebundle`（8 GiB 稀疏 APFS bundle，用户态 `hdiutil` 创建，挂载点 `experiments/mnt/v2`，`nobrowse`＋`owners on`，挂载带 nodev／nosuid、可执行）。
  - **组 2（修订判据）已取得有效证据**：[result.json](../prototypes/33-execution-volume-boundary/experiments/runs/file-gate-W2cSEP/result.json) gate=PASS，34 项全部符合预期——① 数据卷→Workspace 的 hardlink 预置与运行中均返回 EXDEV，卷内 hardlink 阳性对照成功；② 二级 canary 别名：预置别名被启动前扫描发现并移除、Run 拒绝；运行中约 24 ms 检测并移除、Run 进程树停止且无残留，窗口内主动读取成功 2 次（记为检测窗口，不计强制）；③ symlink／rename 竞争 1040 次切换 0 次泄漏；alternates／gitdir／commondir 指向一级禁区在边界内全部被拒、登记函数拒绝卷外指针；预开 fd 被 clean launch 关闭；④ 与一级禁区同卷目录登记被拒并提示迁移；⑤ 自检（已挂载、Volume UUID 身份、跨卷 EXDEV 与卷内 link 对照）通过，卸载后自检失败即拒绝执行、重挂后恢复；⑥ `/private/tmp` 与 `/tmp` 不可写、`$TMPDIR` 可写。首轮 `file-gate-o6Skqd` 因边界内误用 `/usr/bin/git`（xcrun shim）无效，目录保留但不作证据。
  - **组 3 与组 1 脚本已写好并在会话结束时后台串行启动**（`net-gate.mjs` → `dev-loop.mjs`；输出 `experiments/net-gate.out`、`experiments/dev-loop.out`，结果目录 `experiments/runs/net-gate-*`、`experiments/runs/dev-loop-*`）。本会话未读取其结果，不作任何结论；dev-loop 含 V2 耗时与数据卷基线、强制 detach 一致性、Time Machine／Spotlight 记录，结束后镜像保持挂载（复核后以 `hdiutil detach experiments/mnt/v2` 卸载）。下一会话先核对两份 result.json 的 gate 与 controlsValid，再写报告。
  - **组 4–6 未开始。** 已核对事实：Codex 0.166.0 `app-server` 在空 `CODEX_HOME`、未登录时 `initialize` 与 `command/exec` 可用（无需模型）；v2 协议 SandboxPolicy 含 `externalSandbox`（`networkAccess` 默认 restricted）；`thread/shellCommand` 的 schema 自述「runs unsandboxed with full access rather than inheriting the thread sandbox policy」，边界内布局下是否仍受 Seatbelt 约束须在组 4 实测；本版本 schema 无 `process/spawn` 方法，只有 `command/exec` 系列与 `process/exited`／`process/outputDelta` 通知；Pi SDK 1.4.0 暴露 Bash／Read／Write／Edit／Ls／Grep／Find Operations 接缝可供委派。
  - **环境事实（交矩阵／部署／质量票参考）**：macOS 27 把 `hdiutil create／attach／detach` 标为 deprecated 并指向 `diskutil image`；本机 fake-ip TUN 使系统 DNS 对一切域名返回 198.18/15（直查 114／8.8.8.8 同样被劫持），受控出口原型改用 DoH 判定真实地址，策略沿用 29 把 198.18/15 视作可放行；`/usr/bin/git`、`cc` 为 xcrun shim，边界内须用 `/Library/Developer/CommandLineTools/usr/bin/` 真实二进制并设 `SDKROOT`；pnpm 为 corepack shim；开发签名（Durio Dev）轮未跑，helper 为 ad-hoc。
  - 未向用户提出准入或 V2 入矩阵问题：组 1／3 结果未读前不裁定。

- 2026-11-01：**V2 镜像轮六组实验已运行完毕**，报告 [REPORT.md](../prototypes/33-execution-volume-boundary/REPORT.md)、复现入口 [README.md](../prototypes/33-execution-volume-boundary/README.md)、日志 [LOG.md](../prototypes/33-execution-volume-boundary/LOG.md)（主工作树，未提交／未推送）。有效主实验：组 2 `file-gate-W2cSEP`（34/34）、组 3 `net-gate-bJdVHj`（28/28）、组 1 `dev-loop-8YoC9K`（17/17；前一轮 `dev-loop-bD7T6G` 仅 flock 对照为脚本串行化问题）、组 4／5 `provider-gate-Dr1jyZ`（20/20）、组 6 `revoke-nsKmWQ`（8/8）。要点：
  - 组 1：npm 闭环在 V2 上完成（冷安装 56.8 s vs 数据卷基线 70.9 s，测试 1.2 s、构建 1.8 s、离线重装 1.4 s、vite 就绪 1.6 s、宿主编辑约 110 ms 内被边界内 watcher 感知）；3000×1 KiB 微基准与数据卷差异在噪声内；原生编译产物可执行；linked worktree 提交成功且主工作树文件对 linked Run 不可读；强制 detach 后用户态 `fsck_apfs -n` 与 `git fsck` 均干净；Time Machine 把 bundle 文件记 Included、挂载卷记 Excluded；Spotlight 对挂载卷 Indexing disabled。**pnpm 12 不能在边界内运行**：其 `pnpm-native` 把锁硬编码在 `/tmp/pnpm-store-operation-locks-<uid>/`（不认 `TMPDIR`），只对该目录放开读写即可安装（22.9 s／103 包），但该目录在数据卷上、违反执行卷不变量。V1 实卷与签名轮未跑。
  - 组 2：跨卷 hardlink 预置与运行中均 EXDEV；二级别名启动前扫描即移除，运行中 17 ms 检测并移除、Run 停止，窗口内读到 1 次（按决议记检测不记强制）；symlink／1030 次路径竞争零泄漏；alternates／gitdir／commondir 指向一级禁区在边界内全部被拒且登记拒绝卷外指针；同卷目录登记被拒并提示迁移；自检（Volume UUID、EXDEV 对照）通过，卸载即拒绝执行；`/private/tmp` 不可写。
  - 组 3：公网经出口放行（DoH 真实地址）；loopback v4／v6、LAN、link-local、CGNAT、多播、解析到私网的公网名、302 到 loopback 均 403；绕过代理直连在边界内连解析都不可用；Unix socket（含 Workspace 内可读路径）、UDP、ICMP 被拒；授予端口可直连、未授予端口不可 bind；孙进程同受约束；撤销切断在途限速下载并拒绝新连接。
  - 组 4／5：项目写入的 hook／fsmonitor／textconv／credential helper 在边界内执行但读不到一级 canary；Pi 1.4.0 bash／read／write／edit／ls 经 Operations 委派全部在边界内执行，grep／find 整体替换；Codex 0.166.0 `app-server` 整树在边界内、`CODEX_HOME` 在执行卷，`command/exec` 与 `thread/shellCommand`（自述 unsandboxed）均读不到 canary、排除中继 token，`turn/start`（`externalSandbox`）经模型中继→假上游完成一次调用；中继按 pid∈Run 进程树→可执行文件→Team ID／CDHash 核验，持 token 的 curl 被拒、错 token 401、旧 token 轮换后失效、枚举找不到上游密钥、日志脱敏。未运行：宿主库路径（libgit2）、Pi RPC、Codex 原生文件工具单独驱动。
  - 组 6：撤销收束全部后代（含双重 fork 孤儿）；监督器被杀后进程仍受原 profile、可按 root pid 收束；出口崩溃无直连回退；临时监听授权不跨 Run；边界内嵌套 `sandbox-exec` 一律 `sandbox_apply: Operation not permitted`；外部强制卸载后写入失败、自检拒绝新执行、重挂后已落盘内容保留。
  - 本轮脚本修正记录（均未放宽边界规则）：边界内改用 CLT 真实 git／clang 并设 `SDKROOT`；受控出口 socket error 处理与异步 spawn；网络判据按实际 errno／文本；Provider 私有目录作为 rw 根登记；Pi bash 环境以监督器环境覆盖；Codex 对 loopback 中继设 `NO_PROXY`。
- 2026-11-01，**待用户裁定（HITL，六项）**：① 组 1–3 的 V2 证据是否足以把用户态稀疏 APFS 镜像列入支持矩阵，是否仍需 V1 实卷轮；② pnpm 12 的 `/tmp` 锁目录——登记 pnpm ≤11／npm，还是接受为已知残余并纳入别名扫描；③ 组 4 入口（Pi 五个 Operations 入口与替换 grep／find；Codex `command/exec`／`thread/shellCommand`／`turn/start`）是否按本轮证据准入，宿主库路径与 Pi RPC 保留为未运行；④ 组 5 边界内布局（Codex）是否准入，对端核验改为 designated requirement 的要求是否写入部署票；⑤ Codex 自身对 github.com／chatgpt.com 的出站请求如何处理；⑥ 受控出口的 DNS 判定策略（DoH／上游／fail-closed）归哪张票。推荐：①V2 进矩阵并保留 V1 轮作为发行前验收项；②初版登记 npm 与 pnpm ≤11，pnpm 12 记为已知不兼容并反馈上游；③④按本轮证据准入并把未运行项与 designated requirement 要求写入质量票／部署票；⑤按用途授权、默认拒绝非模型端点；⑥归质量票。未获确认前不写 Answer、不关闭本票。
- 2026-11-01，resolution：用户回复「都按推荐」，确认 ①–⑥。本票本地解决、清除认领，Answer 已写入；地图追加已解决索引并把 V2 镜像的备份／回收策略记为雾区；质量票 23 前置全部解决、进入前沿并新增「执行卷原型决议输入」；部署票 21、路线票 25、签名票 32 追加澄清评论；README、SYNC 与 ADR 0002 修订轮 Consequences 已更新。远端待创建票后发布决议并关闭；本地关闭不等于 GitHub 已关闭。

- 2026-11-01：隔离路线票第二次修订（票 39 讨论触发）撤销执行卷。本票结案不变，但裁定 ①「V2 进支持矩阵」与 ②「pnpm 12 记为已知不兼容」被撤销：产品不再有执行卷维度；pnpm 12 的 `/tmp` 锁目录改为按字面路径授予，条目改为待实现期验证。组 1、3–6 的证据与组 2 的非 EXDEV 项（symlink、路径竞争、Git 指针、预开 fd、`/private/tmp` 不可写）继续有效，是 P1 L2 套件在数据卷 Workspace 上重跑的起点；组 2 的 EXDEV、卷内 hardlink 阳性对照、同卷登记拒绝、挂载身份自检与卸载即拒绝断言不再适用；Time Machine／Spotlight／强制 detach 事实仅作历史记录。镜像 `experiments/volumes/v2.sparsebundle`（约 1.6 GB）与 `/private/tmp/pnpm-store-operation-locks-501/` 残留仍未删除，处置由用户决定。详见[macOS 初版采用哪条执行隔离路线及支持矩阵？](25-isolation-route.md#answer) 的「第二次修订」各节与[V2 执行卷镜像的备份、损坏恢复与迁移语义是什么？](39-execution-volume-image-backup-and-recovery.md#answer)。

- 2026-11-01：资产清理（用户确认）：删除 `experiments/volumes/v2.sparsebundle`（1.6 GB，执行卷方案已撤销）与三次 dev-loop 的 `baseline` node_modules 副本（约 720 MB）；被引用的 `result.json`、`egress.jsonl`、`.sb` 配置与脚本快照保留，`dev-loop-8YoC9K/result.json` 仍是质量票数值来源。
- 2026-11-01：收口（[票 40](40-scope-and-acceptance-consolidation.md#answer) Q8–Q10）：组 2 的别名检测断言与组 3 的受控出口证据不再是初版依据；组 1、4、5、6 的 Seatbelt、Provider 入口、中继认证与撤销证据继续有效，是 P1 L2 套件的起点（去掉受控出口与别名断言，在真实 Workspace 位置运行）。支持矩阵取值已转录到 `docs/acceptance/support-matrix.md` ②。
