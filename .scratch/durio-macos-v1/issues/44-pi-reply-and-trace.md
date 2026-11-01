# 44：发送一句话，收到 Pi 回复并查看 Trace

ID: 44
Type: task
Status: ready-for-agent
Assignee: none
Blocked by: 43
Parent: 42
Stage: P0
GitHub: none
GitHub last known: not-created
Sync: pending（创建时保留对票 43 的依赖；该前置已在本地完成）
Updated: 2026-11-02（票 43 带缺口关闭，前置已满足）

父规格：[42：P0 骨架](42-p0-skeleton.md)。本票沿用其技术栈、领域术语、ADR 与 P0 范围；编号为本地编号。

**What to build:** 用户在 durio 中发送一句话，由 Gateway 内的真实 Pi SDK 经宿主模型中继访问测试假上游，看到回复，并能点开已保存的请求原文、响应流和 usage。成功、错误和记录缺口都以实际事实显示，尽早验证 Pi SDK 改写 base URL 的核心接缝。

**Blocked by:** [43：桌面启动与 Gateway 连接](43-desktop-gateway-connection.md)。该票于 2026-11-02 经用户明确接受限定 CRAP 缺口后本地关闭，**前置已满足，本票可开始**；保留依赖边用于追溯。依赖已可用的桌面、Workspace 记录、Gateway 控制通道和宿主核心库。票 43 的 CRAP 接受不扩展到本票；若修改其列明函数，结合真实行为补测试或重构。

## Acceptance criteria

- [ ] 一次已接受的 UI 输入由宿主登记一个 Run，建立所需 Session／Task／Turn／AgentInstance 与既有 Project／Workspace 的关联，固定 Pi SDK Provider Binding；Run、ModelRequest、Attempt 独立编号，若返回 Accepted 则以宿主事务提交为边界。界面显示真实运行状态和 Pi 输出，不用模拟 Pi 事件替代 SDK 执行。
- [ ] 首先验证固定版本 Pi SDK 的 base URL 指向每 Run 的本机中继。宿主内 Tokio 中继校验 Run token、注入合成上游凭证并转发 Responses 请求；假上游证明实际收到该请求，错误 token 不产生上游发送。记录实际 SDK／adapter 版本及接线路径，原型中继实验不能替代该证据。
- [ ] 复用原型 33 的假上游及其启动、端口、请求观察和关闭接缝，补足请求正文捕获与可控故障场景；保留原型历史证据。此票只启用文本回复，不加载用户既有 Pi 扩展或未接入宿主的默认工具，不携入执行卷、Seatbelt、受控出口或 Codex 实验。
- [ ] 中继记录最终应用协议请求、响应事件顺序与时间、错误及结束状态；核心库保存来源、元数据和 usage，原始请求／响应进入内容寻址 Blob 库，先保存 Blob 再写引用。用户从 Run 打开详情时通过宿主持久查询读取，能够与假上游捕获的请求对应，不用会话气泡或重建 Prompt 替代实际 payload。
- [ ] 宿主持久化及日志之前完成脱敏；合成上游凭证不交给 UI／Gateway，已知秘密不出现在数据库、Blob、日志或 UI 返回数据中。服务商 usage 原值与来源保留，最终／累计事件不重复计量，未返回的字段显示缺失而不是 0。
- [ ] 假上游的 HTTP 错误、流中断和未返回 usage 分别呈现实际结果；保留已收到的可用事件与错误体，不补造成功 final。通过宿主持久化接缝注入写失败时，显示记录失败／缺口，停止新的依赖动作，不继续无记录运行。
- [ ] 若所用 SDK 确实无法改写 base URL，保留失败依据并按父票的 provider stream hooks 备选补充票 11 的版本、入口与采集覆盖清单；凭证归属和 Trace 保证继续成立。不能把 hooks 存在或假上游可访问记成中继路径已通过；必需保证不满足时明确未完成及所需决策。
- [ ] 自动行为检查贯通真实 Pi SDK、Gateway、Rust 宿主、中继与假上游，覆盖上述成功、认证、脱敏、缺失和故障行为；手动确认窗口输入、回复和持久 Trace 详情。运行本票适用的格式、类型、编译及行为检查，代码遵守 `ub-mode`。

## Scope and handoff

本票不发起真实 OpenDesign 调用、不实现 shell 工具或完整模型设置界面；假上游只作为测试配置。票 45 在该链上加入工具往返，票 46 接入用户的实际服务配置并完成五行手动验收。普通存取和当前写失败处理不扩大为耐久性、断电、磁盘损坏、迁移或崩溃恢复验收。

## Comments

- 2026-11-01：用户确认四票拆分后通过 `to-tickets` 发布。规格就绪，须先完成票 43；未认领、未实施，GitHub 待同步。
- 2026-11-02：票 43 已按用户明确的限定接受本地关闭，本票前置已满足。保持 `ready-for-agent`、未认领、未实施；未删除依赖边或启动实现。
