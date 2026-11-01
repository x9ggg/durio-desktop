# E′：`es_new_descendants_client` 能否在执行监督器子树内按 inode 关闭别名访问并满足构建负载？

ID: 36
Type: prototype
Status: resolved
Assignee: none
Blocked by: 34, 35
Parent: 01
GitHub: none
GitHub last known: not-created
Sync: pending
Updated: 2026-11-01

地图：[durio macOS 初版：产品与架构规格决策地图](../map.md)。导入依据与状态含义见 [来源说明](../IMPORT.md)；同步动作见 [同步清单](../SYNC.md)。

前置：[向 Apple 申请 `com.apple.developer.endpoint-security.client` entitlement 并记录结果](34-endpoint-security-entitlement-request.md)；[`es_new_descendants_client` 按 inode 授权文件访问、Developer ID 下受限 entitlement 的 provisioning，以及 deadline／缓存／崩溃语义有哪些第一方事实？](35-descendants-client-research.md)。下游：[各阶段的产品质量预算、支持矩阵与整体验收如何确定？](23-quality-and-acceptance.md) 的矩阵「已知残余」条目按本票结果更新（输入，不作前置）。

## Question

路线票 2026-11-01 修订决议把 E′（macOS 27.0 的 `es_new_descendants_client`）定为并行申请的叠加层：执行监督器作为子树根创建 descendants client，对子树内进程的 `AUTH_OPEN`、`AUTH_LINK`、`AUTH_RENAME`、`AUTH_CLONE`、`AUTH_EXCHANGEDATA` 等按被访问 inode 判定，关闭执行卷方案留下的「只读工具链资源与 durio.app 内外部植入别名」残余，并补强二级禁区的 hardlink 别名。本票在 entitlement 获批、研究票核对事实后，用最小原型验证其可行性与代价；不是产品实现，也不替代票 33 的准入证据。路线票同日第二次修订撤销执行卷后，E′ 改为全部载体（含 Workspace）的按 inode 强制层，以下固定条件、判据 1／3 与门控按此改写。

**固定条件：** 本机 macOS 27.x arm64；开发构建以嵌入 provisioning profile 的方式携带 entitlement（具体方式按票 35 与签名票 32）；合成 Workspace 位于与一级禁区同卷的数据卷（路线票第二次修订后不再有执行卷），合成 canary 位于一级与二级禁区位置；不使用真实凭证。

**通过判据：**

1. **别名关闭：** 在数据卷 Workspace、只读工具链目录、durio.app 资源目录内分别预置与运行中加入指向一级／二级 canary 的 hardlink，子树内进程读写均被拒，直接路径与 symlink 对照照旧；`AUTH_OPEN` 响应缓存不会放行后来加入的别名；`AUTH_LINK`／`RENAME`／`CLONE`／`EXCHANGEDATA` 不能把禁区 inode 带入授权范围。
2. **叠加行为：** 与 `sandbox-exec` 同时生效时判定顺序与拒绝可见性有记录；Seatbelt 的网络、mach 与进程规则不受影响；setuid／setgid 禁止对首个闭环工具链无影响或影响已记录。
3. **故障语义：** 监督器（client 持有者）崩溃、`es_delete_client`、断开时，子树进程的在途 AUTH 与后续行为有记录；监督器把 client 消失视作撤销并收束子树，记录从 client 消失到子树收束的窗口；不出现「client 消失即全放行且子树继续运行」的情形，否则记为必须由 Seatbelt 兜底的未决。
4. **性能：** 首个闭环（安装、测试、构建、dev server）在 E′ 开启与关闭下的耗时与 CPU 对比；deadline 配置下无误杀；数值供质量票预算。

**门控：** 判据 1 或 3 失败，E′ 不进矩阵，初版按路线票第二次修订的检测状态发行，不重新引入执行卷；判据 2 或 4 不理想，记录为条件准入供质量票裁定。准入判定由用户裁定。

**产物与约束：** 原型放 `.scratch/durio-macos-v1/prototypes/36-descendants-client/`；不读取真实凭证、不公证发布、不安装 system extension、不关闭 SIP 或 AMFI、不更改系统安全配置；entitlement 未获批前本票不开始。写代码遵守 `ub-mode`。提交／推送须另行授权。

相关上下文：

- 路线决议：[macOS 初版采用哪条执行隔离路线及支持矩阵？](25-isolation-route.md)
- 替代机制研究：`docs/research/shared-inode-isolation-alternatives.md`（第 3.2 节）
- 执行卷原型：[执行卷上的原生 Seatbelt 边界、别名检测、受控出口与模型中继能否在 macOS 上落实已选安全契约？](33-execution-volume-boundary-prototype.md)
- [随包 Node／Codex 的逐二进制签名流水线如何落地，登录钥匙串方案是否维持？](32-bundled-binary-signing-pipeline.md)

## Answer

2026-11-01，本票关闭出范围，未运行原型。用户于 2026-11-01 在回顾票 34 的申请缘由后裁定：放弃 E′（`es_new_descendants_client` 按 inode 强制层），不向 Apple 申请 `com.apple.developer.endpoint-security.client` entitlement；macOS 初版的执行隔离以原生 Seatbelt 边界＋别名检测与披露为准，没有按 inode 的强制层（见[路线票第三次修订](25-isolation-route.md#answer)）。前置票 34 同日关闭出范围；研究票 35 的事实归档。判据与门控保留为将来重新引入时的起点，不恢复本票。

## Comments

- 2026-11-01：由隔离路线票 2026-11-01 修订结案时创建；`GitHub: none`，远端创建待同步。

- 2026-11-01：研究票 35 已解决，本票剩余前置为 34。原型须纳入其事实：① AUTH 响应一律 `cache=false`，并验证子树外其他 ES client 的缓存是否会放行子树内的 open；② client 消失即 fail open、已打开 fd 与 mmap 不受控，故 Seatbelt 基底不可移除，并评估 Apple 员工建议的两级 descendants client 架构；③ spawn 前显式设置 deadline min 与 miss mode（默认 KILL 会杀监督器）；④ `es_file_t.path` 在 nlink 大于 1 时 undefined，判定只用 `stat`；⑤ 子树内 setuid 程序（本机含 `sudo`、`su`、`login`、`/bin/ps`、`/usr/bin/top`、`crontab`、`at`、`traceroute`）被杀，组 1 须记录对首个闭环与常见脚本的影响；⑥ 原型构建需含 ES capability 的 Apple Development provisioning profile，Tier A 自签名不可用。详见[`es_new_descendants_client` 按 inode 授权文件访问、Developer ID 下受限 entitlement 的 provisioning，以及 deadline／缓存／崩溃语义有哪些第一方事实？](35-descendants-client-research.md#answer)。

- 2026-11-01：隔离路线票第二次修订撤销执行卷，本票 Question 已改写：E′ 为全部载体的按 inode 强制层；固定条件改为与一级禁区同卷的数据卷 Workspace；判据 1 的载体改为数据卷 Workspace、只读工具链、durio.app；判据 3 增加「监督器把 client 消失视作撤销并收束子树」；门控失败时初版按检测状态发行、不重新引入执行卷。前置（34、35）不变。详见[macOS 初版采用哪条执行隔离路线及支持矩阵？](25-isolation-route.md#answer) 的「第二次修订」各节与[V2 执行卷镜像的备份、损坏恢复与迁移语义是什么？](39-execution-volume-image-backup-and-recovery.md#answer)。

- 2026-11-01：讨论票 32 已解决：随包 Node／Codex 改为预签名后经 `bundle.macOS.files` 放 `Contents/Helpers/`，执行监督器现仍为 `externalBin`。本票原型构建若需为监督器嵌入含 ES capability 的 provisioning profile，而独立可执行文件无法嵌入 profile（票 35），则按票 32 的路径把监督器包装为 `Contents/Helpers/` 下的 app-like helper 经 files 交付；具体方式在 entitlement 获批后于票 32 追加。详见[随包 Node／Codex 的逐二进制签名流水线如何落地，登录钥匙串方案是否维持？](32-bundled-binary-signing-pipeline.md#answer)。
- 2026-11-01：用户放弃 E′，本票随票 34 关闭出范围，无原型资产。远端：创建后以出范围说明关闭。
