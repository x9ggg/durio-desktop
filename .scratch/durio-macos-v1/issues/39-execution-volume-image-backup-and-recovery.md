# V2 执行卷镜像的备份、损坏恢复与迁移语义是什么？

ID: 39
Type: grilling
Status: resolved
Assignee: none
Blocked by: none
Parent: 01
GitHub: none
GitHub last known: not-created
Sync: pending
Updated: 2026-11-01

地图：[durio macOS 初版：产品与架构规格决策地图](../map.md)。导入依据与状态含义见 [来源说明](../IMPORT.md)；同步动作见 [同步清单](../SYNC.md)。

前置：无。输入：[执行卷上的原生 Seatbelt 边界、别名检测、受控出口与模型中继能否在 macOS 上落实已选安全契约？](33-execution-volume-boundary-prototype.md)（Time Machine 备份 bundle 文件而不备份挂载卷、band 不自动收缩、强制 detach 后 fsck／git fsck 干净、`hdiutil` 已弃用改用 `diskutil image`）；[各阶段的产品质量预算、支持矩阵与整体验收如何确定？](23-quality-and-acceptance.md)（V2 镜像名义大小 64 GB、警告／阻止阈值与回收规则已定）；[本地持久化的写入责任、恢复一致性与保留边界是什么？](19-storage.md)（完整备份与迁移前快照不含索引与 Provider 私有状态）。

## Question

路线票把 Workspace、执行侧数据区与边界内 Provider 私有目录放在执行卷上；原型票 33 裁定 durio 管理的稀疏 APFS 镜像（V2）进支持矩阵。于是用户的项目代码默认住在数据卷上一个 sparsebundle 内：Time Machine 以 8 MiB band 为单位备份该文件而不备份挂载卷；持久化票的「完整备份」只覆盖核心库与 Blob 库，没有说明是否包含执行卷；镜像损坏、无法挂载或 band 丢失时，用户的 Workspace 不可用。

本票决定：durio 的完整备份是否包含执行卷镜像（或只记录「Workspace 由用户自行通过 Git／Time Machine 备份」并在登记时披露）；镜像无法挂载、`fsck_apfs` 失败或 Volume UUID 不符时的「执行卷损坏」状态与用户操作（`diskutil repairVolume`、从 Time Machine 恢复 bundle、放弃并新建镜像后 Workspace 走重新定位）；镜像迁移语义（换机、数据目录迁移、名义大小调整 `diskutil image resize` 的前提与风险）；V1 实卷用户与 V2 用户在上述语义上的差异；以及这些场景进入哪个阶段的验收清单。本票不实现，不操作用户真实卷。

相关上下文：

- [macOS 初版采用哪条执行隔离路线及支持矩阵？](25-isolation-route.md)
- [项目打开、切换与基础编辑工作台应提供怎样的完整体验？](22-project-workbench.md)（目录不可用、重新定位）
- [macOS 初版的进程部署、安装更新与平台适配契约如何确定？](21-macos-deployment.md)（V2 镜像管理、不代做卷操作）
- 原型报告：`../prototypes/33-execution-volume-boundary/REPORT.md`（主工作树，未提交／未推送）

## Answer

2026-11-01（Asia/Shanghai），本票以**出范围**关闭。用户开票即问「能否有不需要新建卷的方案」，两轮 HITL（Q1–Q10，用户均按推荐）后裁定采用不建卷的方案 A：撤销路线票的「执行卷」不变量，Workspace 留在原文件系统，一级禁区改为「边界内不可造别名（强制）＋外部植入别名按 inode 集合检测并停止 Run＋E′ 为按 inode 强制层」。完整决议记录在 [macOS 初版采用哪条执行隔离路线及支持矩阵？](25-isolation-route.md#answer) 的「第二次修订」各节，本票不重复。

于是本票的全部问题随 durio 管理的镜像一起消失：没有 bundle 文件需要进完整备份，没有镜像损坏状态与 `diskutil repairVolume`／Time Machine 恢复路径，没有换机或名义大小调整的迁移语义，V1 与 V2 的差异不存在。Workspace 的备份责任不变：持久化票的完整备份只覆盖核心库与 Blob 库，用户代码由用户自己的 Git 与 Time Machine 负责，持久化票已明示，不另开票。

本会话未操作任何真实卷、未删除原型镜像（`../prototypes/33-execution-volume-boundary/experiments/volumes/v2.sparsebundle` 的处置仍由用户决定）、未提交、未推送、未创建 GitHub 票。

## Comments

- 2026-11-01：由质量票 23 结案时从地图雾区「V2 镜像的备份、容量回收与损坏恢复策略」毕业创建（容量与回收阈值已由质量票给出，本票只剩备份、损坏恢复与迁移语义）；`GitHub: none`，远端创建待同步。
- 2026-11-01：本地会话认领（Assignee: nineofour），按 `grilling` 类型处理。用户开票即问「能否有不需要新建卷的方案」，本票先回溯执行卷不变量的来源（票 25 修订、研究报告、原型 29／33 证据），给出不建卷候选及其代价后再与用户讨论；本次不改动路线决议、不操作真实卷。
- 2026-11-01：回溯结论：执行卷不变量来自原型 29「Workspace 内预置 hardlink 可读写禁区 inode」与研究报告 `docs/research/shared-inode-isolation-alternatives.md`；不建卷的候选里只有「威胁模型收口＋别名检测，按 inode 强制交 E′」（下称方案 A）成立，uid 分离仍须迁出 HOME 且需守护进程、FSKit 本身即新卷、VM 共享目录同样暴露别名、副本不堵洞且破坏直写契约。V2 镜像已无需用户建卷与管理员。首轮待答 Q1–Q3（推荐项待用户确认，尚无决议）：
  - Q1 顾虑定位：用户的顾虑是「项目必须搬进 durio 管理的卷／镜像」这类产品与数据安全代价，而非手动建卷的操作负担（推荐：是）。
  - Q2 路线：采用方案 A，撤销执行卷不变量；一级禁区保护改为「边界内不可造别名（强制，`file-link` 对 Workspace／执行侧数据区外的源一律拒绝，临时授权亦然）＋外部植入别名按一级禁区 inode 集合检测并停止 Run＋E′ 为按 inode 强制层」；残余为「已拥有用户全部权限的外部主体可借道」，写入 ADR 0002 第二次修订（推荐：是；若否则维持 V，本票按原题继续）。
  - Q3 E′ 申请：无论 Q2 结果，用户本人尽快用 `wizards/34-apple-es-entitlement.sh` 提交票 34 的 entitlement 申请（推荐：是）。
- 2026-11-01：用户回复「都是推荐答案」，确认 Q1–Q3：顾虑是项目须搬进 durio 管理的卷／镜像的产品与数据安全代价；采用方案 A，撤销执行卷不变量；用户本人本周提交票 34 的 entitlement 申请。第二轮待答 Q4–Q10（推荐项待用户确认，尚无决议）：
  - Q4 检测分层、反应与验收场景：一级按 (dev, ino) 精确比对一级禁区 inode 集合，命中即移除 Workspace 侧名字、停止 Run、显示未决；二级只用 `st_nlink` 启发式并放行登记缓存库的 inode，命中只披露；安全票场景拆为「边界内自身行为强制阻止」与「外部植入别名一级检测／二级披露，E′ 后回到强制」（推荐：是）。
  - Q5 `file-link` 不变量进验收：不新开原型票；P1 L2 隔离套件加「临时授权期间 `link()` 禁区文件到 Workspace 仍 EPERM」与「数据卷重跑 file-gate 非 EXDEV 项」两条断言（推荐：是）。
  - Q6 拓扑回退：执行侧数据区回到 `~/Library/Caches/<identifier>/exec/`；Provider 私有目录回到应用数据区 `providers/`；Evals／多 Agent 副本放应用数据区 `copies/`；该 Run 获授的私有目录／副本从其一级 inode 集合剔除；启动序列去掉执行卷挂载（推荐：是）。
  - Q7 `/private/tmp` 与 pnpm 12：`/private/tmp` 整体仍不授予，只授予 `pnpm-store-operation-locks-<uid>` 字面路径；pnpm 12 改为待实现期验证（推荐：是）。
  - Q8 磁盘上限与 V3：沿用数据卷阈值，副本 ≤20 GB 改为数据卷计量；初版不做独立卷识别与矩阵状态（推荐：是）。
  - Q9 E′ 角色与票 36：E′ 成为全部载体的按 inode 强制层；票 36 固定条件改为数据卷 Workspace，判据 3 增加 client 消失视作撤销；E′ 不可得时按 Q4 状态发行、不重新引入执行卷（推荐：是）。
  - Q10 结案与落笔：#39 关为出范围；裁定写入票 25 作第二次修订；ADR 0002 追加修订；GLOSSARY 删执行卷、改写三条；票 08／13／14／19／21／22／23／33／34／36 追加澄清；`docs/acceptance/`、README、SYNC 同步（推荐：是）。
- 2026-11-01，resolution：用户回复「都是」确认 Q4–Q10。本票关闭出范围，地图 Out of scope 登记一行；路线票 25 写入第二次修订并追加评论；ADR 0002、GLOSSARY、`docs/acceptance/`、README、SYNC 与下游票同步。清除认领。本地关闭不等于 GitHub 已关闭。
