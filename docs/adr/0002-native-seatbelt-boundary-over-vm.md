---
status: accepted
date: 2026-10-31
---

# 原生 Seatbelt 执行边界加受控出口，而非 macOS 虚拟机

> 2026-11-01 修订：路径授权未阻止 hardlink 别名后，路线经 HITL 修订，见文末「2026-11-01 修订」。原选择的历史依据保留。
>
> 2026-11-01 第二次修订：执行卷不变量撤销，外部植入的别名改为检测，按 inode 的强制交 descendants client，见文末「2026-11-01 第二次修订」。首次修订的历史依据保留。
>
> 2026-11-01 第三次修订：放弃 descendants client（E′）与 entitlement 申请，初版定格为 Seatbelt＋检测与披露，见文末「2026-11-01 第三次修订」。

durio 的 macOS 初版用按 Run 生成的 Seatbelt profile（经 `/usr/bin/sandbox-exec` 命令行）启动每个项目进程，由不持凭证的执行监督器跟踪与停止进程树；profile 内拒绝全部网络，只放行每 Run 专属的 loopback 端口，由宿主受控出口（HTTP CONNECT／SOCKS5，解析后按实际地址判定）实现“公网开放、本机／内网拒绝”；模型中继使真实模型凭证不进入边界；durio 应用本身不启用 App Sandbox。不采用本机 macOS 虚拟机作为初版隔离单位。这样做是因为已定策略要求真实 Workspace 直写、运行项目产物与用户工具链、多 Agent 并行 Run，且 Intel 与 Apple silicon 都在范围；Seatbelt 也是 Codex CLI 与 Claude Code 在 macOS 上的生产做法。代价是接口已弃用且无公开文档、profile 启动后静态、后代进程回收弱于整机停止，因此以隔离自检失败即拒绝执行、支持矩阵只列实测版本、VM 作为后备路线来约束。准入以原型票证据为准。详细契约见决策票 [macOS 初版采用哪条执行隔离路线及支持矩阵？](../../.scratch/durio-macos-v1/issues/25-isolation-route.md#answer)（GitHub：nineofoursyrup/durio-desktop#25）。

## Considered Options

- **独立 App Sandbox 执行服务（XPC service＋entitlement）**：user-selected entitlement 不允许执行所选目录内程序，`network.client` 无法区分公网与本机。未采用。
- **本机 macOS VM＋virtiofs 共享目录＋自建出口**：整机停止与 guest 隔离更强，但限 Apple silicon、需维护恢复镜像与 guest 内工具链、路径与文件语义待证、NAT／bridge 不满足禁区，且 macOS 许可协议限每台电脑 2 份虚拟实例。未采用，保留为后备路线。
- **Network Extension content filter**：需系统扩展批准与相应签名／provisioning，对 Run 归属与回环覆盖待证。未采用，列为后续增强。

## Consequences

- profile 静态：授权扩大对新命令即时生效、长进程需重启；收窄只能重启或撤销。
- 不走受控出口的网络客户端在边界内直接失败，初版声明不支持直连 DNS、raw UDP／ICMP、QUIC 与 git over ssh。
- 控制侧 Provider 的文件工具也经监督器在边界内执行；边界内 Provider（Codex App Server、Pi RPC）必须以 `externalSandbox` 关闭自带沙箱并经模型中继认证，无法经中继的认证方式不准入。
- 宿主对项目仓库的读取只用不执行外部程序的 Git 库；任何 `git` 命令都在边界内运行。
- 任一自检或原型必需项失败时拒绝对应模式，不退回无边界执行。

## 2026-11-01 修订：执行卷、分层禁区与别名检测

[文件门控原型](../../.scratch/durio-macos-v1/prototypes/29-isolation-boundary/REPORT.md) 证明 Seatbelt 文件规则按本次查找路径判定，Workspace 内的 hardlink 可读写禁区同一 inode，系统 profile 也没有按 inode 的过滤器。我们维持原生 Seatbelt 路线，但把文件边界的强制依据从「路径规则」改为「文件系统拓扑加路径规则」：边界内进程的全部可写授权路径（Workspace、登记的 Git 目录、执行侧数据区、边界内 Provider 私有目录、Evals 与多 Agent 副本）必须位于不含一级禁区文件的已挂载文件系统（执行卷），因为 `link(2)` 跨文件系统必返回 EXDEV，hardlink 别名在内核层面不可能存在；禁区分为必须按文件身份关闭的一级（应用数据区、凭证库与安全服务、控制通道、HOME 内凭证位置）与按路径强制加别名检测的二级（HOME 其余、其他 Workspace）；与一级禁区同卷的目录可编辑但不可作为 Run 目标；隔离自检增加跨卷 `link()` 返回 EXDEV 的对照。macOS 27 新增的 `es_new_descendants_client`（只对自身进程子树授权、不需 root 与 TCC、事件带 `struct stat` 可按 inode 拒绝）作为并行申请 entitlement 的叠加层，用于关闭同卷只读工具链目录内被外部植入别名的残余；获批前该残余以检测与披露处理。详见 [路线票修订决议](../../.scratch/durio-macos-v1/issues/25-isolation-route.md#answer)。

### Considered Options（修订轮）

- **专用服务用户运行项目进程（uid 分离）**：DAC 按 inode 生效，能关闭 0600／0700 载体；但需管理员安装隐藏用户与守护进程，与部署票「不安装守护进程」冲突，HOME 为 750 仍须迁出项目，Workspace 内文件所有者混合。未采用，记为叠加层不可得时的后备。
- **FSKit 中介卷**：以独立文件系统暴露 Workspace 并在每次 open 时按 inode 校验；路径不透明、性能与语义未知、依赖新 API 与 entitlement。未采用。
- **仅检测与反应**：从别名出现到移除存在窗口，已打开的 fd 不受影响，不满足「实际访问被强制阻止」。只作补充。
- **macOS VM 共享目录**：宿主端按共享根内的名字打开文件，同样暴露别名；不是此问题的修复，维持原后备地位。

### Consequences（修订轮）

- 项目必须位于执行卷（用户一次性用磁盘工具新建 APFS 卷，或 durio 管理的稀疏镜像，或其他已有卷）；`~/code` 一类同卷目录可浏览编辑但 Run 被拒并引导迁移。
- 执行侧数据区与边界内 Provider 私有目录离开 `~/Library`，迁至执行卷；`/private/tmp` 不授予。
- 同卷只读工具链目录与 durio.app 内由外部植入的别名是已知残余，以登记时与周期扫描加披露处理，直至 descendants client 叠加层可用。
- 判定「同卷」用 `statfs` 挂载身份，因为同一卷组内 `st_dev` 不区分系统卷与数据卷。
- 2026-11-01 原型票 33 的 V2 镜像轮证实两项不变量在 macOS 27.2 arm64 上成立（跨卷 hardlink 预置与运行中均 EXDEV，路径判定对 symlink／竞争／Git 指针有效；二级别名只能检测），用户裁定 durio 管理的稀疏 APFS 镜像进入矩阵；详见[原型票决议](../../.scratch/durio-macos-v1/issues/33-execution-volume-boundary-prototype.md#answer)。

## 2026-11-01 第二次修订：撤销执行卷，别名改为检测，按 inode 的强制交 descendants client

执行卷把 hardlink 别名在内核层堵死，但代价是用户的每个项目都必须搬进独立 APFS 卷或 durio 管理的稀疏镜像：代码住在 sparsebundle 里，带来备份、损坏恢复、换机迁移、镜像回收与「同卷只能编辑不能 Run」双状态的永久产品代价。重新审视威胁模型后我们撤销这项不变量：原型 29 已证边界内进程造不出指向禁区的 hardlink（`link()` 返回 EPERM），因此别名只能由边界外、以用户身份运行的主体放置（用户本人、用户的其他工具、已被攻破的用户会话），而这些主体本来就能直接读取禁区并访问公网，借道 durio 的 Agent 不增加其能力。初版因此改为：(i) 边界内不可造别名，强制，profile 对 Workspace 与执行侧数据区之外的任何源一律不放行 `file-link`，临时授权也不例外；(ii) 外部植入的别名按一级禁区的 (dev, ino) 集合精确检测，发现即移除 Workspace 侧名字、停止相关 Run 并显示未决，二级禁区的别名只以启发式披露；(iii) macOS 27 的 `es_new_descendants_client` 获批并通过原型后成为全部载体的按 inode 强制层。Workspace 留在原处，执行侧数据区与 Provider 私有目录回到原拓扑，启动序列不再挂载任何卷。详见[路线票第二次修订](../../.scratch/durio-macos-v1/issues/25-isolation-route.md#answer)与[触发本次修订的讨论票](../../.scratch/durio-macos-v1/issues/39-execution-volume-image-backup-and-recovery.md#answer)。

### Considered Options（第二次修订轮）

- **维持执行卷（V2 镜像已实测准入）**：构造性关闭别名、不依赖 Apple 审批，并附带镜像名义大小的磁盘上限；但项目必须迁入镜像，备份／损坏／迁移问题、`hdiutil` 弃用追踪与双状态会永久留在产品里，descendants client 到来后也不会有人把用户的项目再搬出来。未采用。
- **只等 descendants client 再开放 Run**：保留按 inode 强制，但 entitlement 申请尚未提交、周期与结果未知，开发构建也拿不到受限 entitlement，等于把初版的执行能力押在 Apple 的决定上。未采用；改为获批后的强制层。
- **uid 分离、FSKit、VM**：定位与首次修订相同；uid 分离本身仍须把项目迁出 HOME，FSKit 中介卷本身就是新卷，VM 共享目录同样暴露别名，都不是「不建卷」的方案。未采用。

### Consequences（第二次修订轮）

- 安全契约收窄并显式记录：对边界外主体植入的 hardlink 别名，初版承诺的是检测、移除、停止 Run 与披露，不是强制阻止；边界内自身的所有绕过路径（直接路径、symlink、路径竞争、Git 指针、预开 fd、在边界内新建 hardlink）仍是强制阻止。
- 一级与二级禁区的区分保留，但含义变为检测精度与反应强度的差别，不再是「按 inode 强制」与「按路径强制」的差别。
- 临时授权不能变成永久别名依赖 profile 生成器永不放行外部源的 `file-link`，这条不变量进入 P1 的 L2 隔离套件。
- 失去镜像名义大小的磁盘上限，改用数据卷空闲阈值；`/private/tmp` 仍不整体授予，但 pnpm 12 的锁目录可按字面路径授予。
- 原型 33 的 Seatbelt、受控出口、Provider 与撤销证据继续有效，只有组 2 的 EXDEV 与挂载身份断言不再适用；验收套件改在数据卷 Workspace 上运行。

## 2026-11-01 第三次修订：放弃 descendants client，初版定格为检测与披露

第二次修订把按 inode 的强制交给 `es_new_descendants_client`，前提是向 Apple 申请受限 entitlement 并获批。用户在回顾申请缘由后决定不申请：它把初版的一项安全能力押在 Apple 审批的周期与结果上，而第二次修订已经把边界外植入别名的承诺收窄为检测、移除、停止 Run 与披露，这一承诺不依赖 E′ 即可兑现。于是初版的执行隔离定格为原生 Seatbelt 边界＋别名检测与披露，没有按 inode 的强制层；uid 分离、FSKit 与 VM 维持排除／后备地位，不因此启用。代价是边界外主体植入的 hardlink 别名在初版只能被发现与处置，不能被阻止；这条收窄继续显式写在支持矩阵与安全契约里。重新引入按 inode 强制时另开规划并另立或修订 ADR。决策票：[macOS 初版采用哪条执行隔离路线及支持矩阵？](../../.scratch/durio-macos-v1/issues/25-isolation-route.md#answer) 第三次修订。
