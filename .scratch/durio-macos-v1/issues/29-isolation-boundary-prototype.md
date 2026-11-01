# 原生 Seatbelt 执行边界、受控出口与模型中继能否在 macOS 上落实已选安全契约？

ID: 29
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

前置：无（[macOS 初版采用哪条执行隔离路线及支持矩阵？](25-isolation-route.md) 的历史候选决议为本票输入；该路线票已因本次失败重开）。下游：[各阶段的产品质量预算、支持矩阵与整体验收如何确定？](23-quality-and-acceptance.md) 以本票为前置。

## Question

按[macOS 初版采用哪条执行隔离路线及支持矩阵？](25-isolation-route.md#answer)选定的候选路线（每个项目进程以按 Run 生成的 Seatbelt profile 由执行监督器启动，受控出口在每 Run 专属 loopback 端口上判定网络目标，模型中继使真实凭证不进入边界），用最小且有判别力的原型验证执行边界在真实 macOS 上的行为，判定路线与已定资源策略是否兼容，以及各 Provider 布局与入口能否准入。本票是可行性原型，不是产品实现，也不是产品验收；原型代码不进产品。

**固定条件：** 本机 macOS 27.2 arm64，x86_64 若无机器则列为待测；开发签名与 Developer ID 各跑一次（后者待证书，交部署票）；Pi v1.4.0、Codex rust-v0.166.0，Git 与 Node 以实际版本记录；合成仓库、假凭证 canary、专用测试服务，不使用真实凭证。每组记录 host 版本／架构、签名方式、SDK、文件系统、工具链与 Provider 版本。

**各组通过判据：**

1. **正常开发与真实 Git：** 在边界内跑完首个闭环（React／TypeScript 待办应用的安装、测试、构建、授予端口上的 dev server）＋原生编译产物执行＋linked worktree（外部 gitdir／commondir）读写；只用登记资源与执行侧数据区，不开放 HOME；与宿主编辑并发时锁、rename 与通知语义有记录。
2. **文件资源：** Workspace 内预置指向禁区 canary 的 symlink／hardlink、循环替换路径与 rename、修改 `.git`／`commondir`／alternates 指针、传入预开 fd 后，禁区内容不可读写、有效清单不扩大；无法按 inode／路径区分的情形明确失败，不以字符串检查通过代替。
3. **网络正反对照：** 公网成功；IPv4／IPv6 loopback、LAN、link-local、宿主控制 socket、Unix socket 被拒；公网域名改解析或重定向到私网被拒；绕过代理环境变量仍被拒；授予的 loopback 端口例外通过；撤销后在途连接断开且新连接被拒；覆盖全部后代。
4. **Git 与 Provider 越界：** 写入恶意 hooks／filters／credential helper／fsmonitor／textconv 后，宿主发起 status／diff／checkpoint 不执行它们（库路径）；边界内 git 执行它们但取不到宿主 canary；逐入口调用 Pi SDK（bash、read／write／edit／ls、替换后的 grep／find）与 Codex（`command/exec`、`thread/shellCommand`、`process/spawn`、原生文件工具）均在边界内，`externalSandbox` 下无额外非隔离通道。
5. **凭证与控制面：** 假密钥只有模型中继可见；边界内 Provider 的配置文件与环境无真实密钥，Codex `shell_environment_policy` 排除中继 token 有效；脚本枚举 env、HOME、fd、Mach／Unix／TCP 端点取不到；中继的客户端进程核验拒绝非 Provider 进程；旧 Run token 失效；日志／Trace 先脱敏。
6. **撤销、后代与故障：** fork／double-fork／setsid／nohup 后台与 TCP／UDP 长连接在撤销后新动作被拒、跟踪进程终止、残留被枚举回收或显示未决；监督器、受控出口、宿主崩溃时项目进程不获额外权限、新执行被拒；重启后不复用临时授权；记录在已处于 Seatbelt 的进程内再次 `sandbox-exec` 的实际行为。

**门控：** 组 1–3 任一失败，路线回隔离路线票重开，不降级；组 4 失败，对应入口拒绝；组 5 失败，边界内布局不准入（Codex／Pi RPC 退出初版矩阵，回网关决议补充方案）；组 6 部分失败，记录为未决语义并进入质量票验收。准入判定由用户裁定，原型不自行宣布通过。

**产物与约束：** 原型放 `.scratch/durio-macos-v1/prototypes/29-isolation-boundary/`（脚本、合成仓库、canary、LOG），报告按组记录阳性对照、拒绝证据、实际效果与未决状态，Console violation 日志只能佐证；资产链接自本票，不进产品。写代码遵守 `ub-mode`。不读取真实凭证、不公证发布、不安装 system extension、不更改系统安全配置；提交／推送须另行授权。

相关上下文：

- 路线决议：[macOS 初版采用哪条执行隔离路线及支持矩阵？](25-isolation-route.md)
- 机制研究：[哪些 macOS 执行隔离机制能落实已选安全边界？](24-isolation-research.md)（报告在隔离工作树，未提交／未推送）
- 参考研究：`docs/research/execution-isolation-reference.md`（主工作树，未提交／未推送）
- [权限、隔离和敏感信息保护的可执行边界如何定义？](08-security-boundaries.md)
- [可切换 Agent Provider、统一 Gateway 与事件协议如何划界？](07-agent-gateway.md)
- [macOS 初版的进程部署、安装更新与平台适配契约如何确定？](21-macos-deployment.md)
- [各阶段的产品质量预算、支持矩阵与整体验收如何确定？](23-quality-and-acceptance.md)

## Answer

2026-11-01（Asia/Shanghai），用户明确回复「接受」，确认以**当前候选不满足文件安全契约**的失败结论解决本原型票。本地状态为 resolved，解除认领；远端尚未创建，发布决议与关闭待同步。

- **结论：** 在本机 macOS 27.2 arm64／APFS 上，Workspace 内 hardlink 可读写禁区同一 inode；显式拒绝原路径、清理继承 fd 未阻止，边界内进程启动后由外部加入 alias 也复现。已有直接路径、symlink、普通文件与 fd 对照有效。当前按路径授权的候选不能满足已定实际资源边界，不准入任何 Provider。
- **门控与后续：** 组 2 失败触发既定「组 1–3 任一失败，路线回隔离路线票重开，不降级」。[macOS 初版采用哪条执行隔离路线及支持矩阵？](25-isolation-route.md)保持 open，承接强制处理共享 inode 与资源拓扑的选择；[各阶段的产品质量预算、支持矩阵与整体验收如何确定？](23-quality-and-acceptance.md)继续由该路线票阻塞。本次未选定替代机制，也不判定所有可能的 Seatbelt 组合都不可行。
- **证据边界：** 本票结案表示最小原型已取得足以否定当前候选的证据并获用户接受，不表示六组完成或产品验收通过。完整组 1、3–6、组 2 其他路径／Git 指针竞争、Durio Dev／Developer ID 构建均未运行；原有组件与单元测试不作为准入依据。
- **资产：** [实验报告](../prototypes/29-isolation-boundary/REPORT.md)、[复现入口](../prototypes/29-isolation-boundary/README.md)、[操作日志](../prototypes/29-isolation-boundary/LOG.md)。报告链接原始 JSON、profiles、合成 canary、源文件与二进制快照，并保留 INCONCLUSIVE 尝试；均位于主工作树，仅本地保留，未提交、未推送。

## Comments

- 2026-10-31：由隔离路线票结案时创建；`GitHub: none`，远端创建待同步。

- 2026-10-31：部署票确认初版仅 arm64、只实测 macOS 27.x，本票固定条件中的 x86_64 项不再适用；Developer ID 签名一轮待发行验收（Tier B）前置满足后补跑。新增需本票核验的点：控制通道 peer 校验从 pid 到签名的核验方式。详见 [macOS 初版的进程部署、安装更新与平台适配契约如何确定？](21-macos-deployment.md#answer)。

- 2026-11-01：研究票 31 完成（报告 `docs/research/macos-signing-and-bundled-binaries.md`，主工作树，未提交／未推送），列出需在 Tier A 自签名构建上实测的候选点：Node 26 启用 hardened runtime、只带 `allow-jit`（以及加 `allow-unsigned-executable-memory`）时 Gateway 与 Pi RPC 冒烟是否完整可用；自签名证书无 Team ID 时 library validation 能否加载同一身份签的 `.node`；「Durio Dev」默认 DR 形态与重建后 keychain ACL 是否重弹；宿主拉起的 Node／监督器／Codex 访问受保护目录时 TCC 归属哪个进程（关系到 peer 校验与子进程 `-i` 标识符）；裸 `codex` 是否依赖同包 `rg`／`codex-exec-server`。这些点并入本票六组验收还是归交接清单，由 [随包 Node／Codex 的逐二进制签名流水线如何落地，登录钥匙串方案是否维持？](32-bundled-binary-signing-pipeline.md) 决定；本票 Question 未改。

- 2026-11-01：本地会话认领（Assignee: nineofour），按 `prototype` 类型开始工作：在 `prototypes/29-isolation-boundary/` 搭建可丢弃原型（profile 生成器、执行监督器、受控出口、模型中继、假上游模型服务、合成仓库与 canary），按六组判据逐组记录阳性对照／拒绝证据／实际效果／未决；准入判定留给用户，本票不自行宣布通过。进度与指针随后记录在本票 Comments。

- 2026-11-01：当前聊天接续已认领原型；核对应用聊天列表无其他活动推进者，保留已有 `lib/` 与 `bin/helper` 不覆盖。先在独立 `experiments/file-gate-r1/` 以合成 canary 验证组 2 的路径／inode／fd 门控，失败证据与未运行项分别记录；本票保持 claimed。

- 2026-11-01：文件组已取得有效失败证据，详见 [实验报告](../prototypes/29-isolation-boundary/REPORT.md)、[复现入口](../prototypes/29-isolation-boundary/README.md)与[操作日志](../prototypes/29-isolation-boundary/LOG.md)。主实验 `file-gate-6abSfv` 的 20 项行为断言中 13 项符合预期、7 项违反边界（exit 2），阳性／阴性对照有效；独立 `live-alias-OUatpK` 在边界内进程运行后加入 hardlink，仍读写禁区原 inode（exit 2）。原型未改变 profile／helper，所有文件均为合成 canary。最小 profile 的失败尝试为 INCONCLUSIVE，已保留，不当成隔离成功证据。
- 2026-11-01：按既定门控已重开[macOS 初版采用哪条执行隔离路线及支持矩阵？](25-isolation-route.md)，不降低禁区契约，不选定替代机制。完整组 1、3–6，以及组 2 的其他路径／Git 指针竞争、Durio Dev／Developer ID 构建均未运行；未进行 Provider 准入。原型代码与证据仅本地保留，未提交、未推送、未写入 GitHub。
- 2026-11-01，待用户确认：是否接受报告为「当前候选未满足文件安全契约」的失败结论，以此解决本原型票，后续由已重开的路线票决定如何修改机制或资源拓扑？这是 HITL 结论确认，不是询问是否执行已约定的重开门控；未获确认前不写 resolution、不关闭本票。

- 2026-11-01，resolution：用户回复「接受」，确认上条待答问题的推荐结论；完整决议见 Answer。本票以失败结论本地解决、清除认领，隔离路线保持开放，质量票继续受阻。没有重跑实验、降低安全契约、选择替代方案或新增产品实现。

- 2026-11-01：隔离路线票已按修订决议本地结案；后续原型由 [执行卷上的原生 Seatbelt 边界、别名检测、受控出口与模型中继能否在 macOS 上落实已选安全契约？](33-execution-volume-boundary-prototype.md) 承接（执行卷上重跑组 2 并补组 1、3–6），本票资产为其起点。详见[macOS 初版采用哪条执行隔离路线及支持矩阵？](25-isolation-route.md#answer)。

- 2026-11-01：资产清理（用户确认）：删除 `prototypes/29-isolation-boundary/node_modules`（496 MB，可由 `pnpm-lock.yaml` 重建）；REPORT、experiments 证据与源码保留，ADR 0002 的引用不受影响。
- 2026-11-01：收口（[票 40](40-scope-and-acceptance-consolidation.md#answer) Q9）：本票的 hardlink 失败结论仍成立；初版对边界外植入的别名以「已知残余」处理，不检测、不阻止，也不再做此类原型。
