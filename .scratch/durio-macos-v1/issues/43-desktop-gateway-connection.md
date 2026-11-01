# 43：桌面启动与 Gateway 连接

ID: 43
Type: task
Status: ready-for-agent
Assignee: none
Blocked by: none
Parent: 42
Stage: P0
GitHub: none
GitHub last known: not-created
Sync: pending
Updated: 2026-11-01

父规格：[42：P0 骨架](42-p0-skeleton.md)。本票沿用其技术栈、领域术语、ADR 与 P0 范围；编号为本地编号。

**What to build:** 用户启动 durio 桌面窗口，指定一个 Workspace 后能看到宿主保存并回读的工作目录信息，以及宿主实际拉起的 Gateway 的连接状态；连接失败有明确原因。交付后续 Pi 运行可直接使用的桌面入口、控制通道与最小数据基础。

**Blocked by:** None（可立即开始）。

## Acceptance criteria

- [ ] `tauri dev` 或开发构建可显示 React 主窗口与开发模式标识；使用已定的 Tauri／Rust／TypeScript 栈和钉住的 Node，Gateway 由宿主启动，无需用户在另一终端手动启动它。
- [ ] 用户可指定一处 Workspace；宿主保存最小 Project／Workspace 身份和关联，通过宿主查询接口回读并显示同一工作目录。核心库采用宿主独占的 rusqlite、WAL＋FULL；UI／Gateway 不直连数据库，不把 UI 内存当作持久记录。
- [ ] 每应用实例使用一个长驻 Gateway；通过 Unix socket、一次性 token 和 NDJSON 完成协议版本、实例身份及当前能力握手。界面所示连接状态来自宿主实际观测，连接成功不冒充尚未实现的 Pi 执行能力已就绪。
- [ ] Gateway 无法启动、认证失败或协议不兼容时，界面显示对应原因，不显示可运行或派发 Run。子进程 stdio 作为日志，不另作控制协议，日志不输出控制 token。
- [ ] 正常退出开发应用时收束其启动的 Gateway，方便重复启动验证；只处理本票的普通启动／退出路径，不加入崩溃重连或重建。
- [ ] 提供可重复的启动与握手行为检查，覆盖成功和拒绝路径，并手动确认窗口、Workspace 回读和真实连接状态；交付适用的格式、TypeScript 类型与 Rust 编译检查入口。按既定包职责和平台接缝组织实现，Rust 协议类型生成 TS 类型，不为未实现能力建立空包；代码遵守 `ub-mode`。

## Scope and handoff

本票不发送模型请求、不执行 shell，也不实现文件树、编辑器、Git、完整 Project 管理或 TCC 验收。Pi 运行和 Trace 由票 44 接续，执行监督器与 shell 通路由票 45 接续。没有既有产品代码需要单独 prefactor，不另设横向准备票。

## Comments

- 2026-11-01：用户确认四票拆分后通过 `to-tickets` 发布。规格就绪，未认领、未实施；GitHub 待同步。
