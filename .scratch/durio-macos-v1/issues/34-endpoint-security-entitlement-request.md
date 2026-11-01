# 向 Apple 申请 `com.apple.developer.endpoint-security.client` entitlement 并记录结果

ID: 34
Type: task
Status: resolved
Assignee: none
Blocked by: none
Parent: 01
GitHub: none
GitHub last known: not-created
Sync: pending
Updated: 2026-11-01

地图：[durio macOS 初版：产品与架构规格决策地图](../map.md)。导入依据与状态含义见 [来源说明](../IMPORT.md)；同步动作见 [同步清单](../SYNC.md)。

前置：无（[macOS 初版采用哪条执行隔离路线及支持矩阵？](25-isolation-route.md#answer) 的 2026-11-01 修订决议 Q6 为本票输入）。下游：[E′：`es_new_descendants_client` 能否在执行监督器子树内按 inode 关闭别名访问并满足构建负载？](36-descendants-client-prototype.md) 以本票为前置。

## Question

E′ 叠加层依赖受限 entitlement `com.apple.developer.endpoint-security.client`；Apple 文档明确「You must request this entitlement from Apple」，申请入口在 [System Extensions and DriverKit](https://developer.apple.com/system-extensions/) 的「Request an Entitlement」（联系表单 https://developer.apple.com/contact/request/system-extension/ ，需登录 Apple ID）。本票是 HITL 任务：由用户用项目的 Apple Developer Program 账号提交申请并记录受理与结果，使 E′ 原型与后续发行成为可能。本票不做任何产品决策，也不运行 ES client。

需要用户完成的清单：

1. 确认账号状态：Apple Developer Program 会员有效，相关协议（含 Paid Applications Agreement，论坛个案显示缺少该协议时表单返回「Unauthorized」）已接受。
2. 打开申请表单，选择 Endpoint Security 类别。
3. 用途描述建议口径：桌面 coding agent 的动态沙箱——以 macOS 27 的 `es_new_descendants_client` 只对自身进程子树做文件 open／link／rename 授权，不监控其他进程、不需 root 或 TCC；用于阻止被约束的项目进程通过共享 inode 访问用户凭证与应用控制数据；分发方式为 Developer ID。
4. 记录提交日期、请求编号或确认邮件标题、所用账号角色；不在票内记录任何凭证或账号密码。
5. 收到 Apple 结论后记录：批准／拒绝／附加条件、是否要求 provisioning profile、对应 Team ID 下的可用范围、以及对发行流水线（签名票 32）的要求。

## Submission kit

2026-11-01 核对版。申请表单本身需登录，本会话未访问（Chrome 扩展未连接），字段清单仍无第一方资料；下列依据为 Apple Developer Account Help、System Extensions 页与论坛中 Apple 员工回复，非官方个案单独标注。与 Question 清单不一致处以本节为准。本节不含 Team ID、账号与凭证。

### A. 入口：先查 Capability Requests 标签，再用联系表单

1. **Capability Requests 标签（2025-06-20 上线）**：developer.apple.com → Certificates, Identifiers & Profiles → Identifiers → 点开 App ID → 「Capability Requests」标签 → 找到 Endpoint Security → 「Request」→ 提交表单。Account Help 写明「Required role: Account Holder」；组织账号须由 Account Holder 代表团队提交。该标签显示可申请能力、请求状态与 Apple 备注；帮助页没有列出具体能力，Endpoint Security 是否在列表中要在页面上看。
2. **联系表单（entitlement 文档指向的路径）**：若标签里没有 Endpoint Security，用 System Extensions 页「Request an Entitlement」指向的 https://developer.apple.com/contact/request/system-extension/ ，类别选 Endpoint Security。
3. **explicit App ID**：Capability Requests 入口以 App ID 为单位，先在 Identifiers 注册 explicit App ID `app.durio.desktop`（发行）与 `app.durio.desktop.dev`（开发；identifier 由部署票定为不改）。联系表单入口不要求先注册，但获批后启用能力与生成 profile 同样只对 explicit App ID 生效（Quinn 2022-12：wildcard profile 不带 additional capabilities）。
4. 记录实际使用的入口。

### B. 账号前置

- Apple Developer Program 会员有效；提交者为 Account Holder，或由 Account Holder 提交。
- 协议已接受；论坛个案称缺 Paid Applications Agreement 时表单返回「Unauthorized」（非官方）。
- Apple 的批准／拒绝通知发到提交请求的 Apple ID 邮箱（Quinn 2020-05）；记录所用 Apple ID 的角色，不记账号或密码。

### C. 表单字段准备

字段清单无第一方资料。2020 年个案称联系表单不问 bundle identifier、只有自由文本用途字段，且开发与 Developer ID 发行的授权分别授予、需在自由文本里一并提出（非官方，可能已过时）。按最可能被问到的项准备：

| 项 | 填写 |
| --- | --- |
| 能力类别 | Endpoint Security（不是 Network Extension／DriverKit） |
| App 名称 | Durio |
| Bundle ID | `app.durio.desktop`（发行）；`app.durio.desktop.dev`（开发） |
| Team ID／团队名 | 账号实际值，不记入本票 |
| 是否 system extension | 否：ES client 是 app bundle 内的 helper 可执行文件（执行监督器），以 descendants client 运行 |
| 平台／最低版本 | macOS 27.0，Apple silicon |
| 分发方式 | Developer ID＋hardened runtime＋公证，非 Mac App Store；同时需要 Development profile |
| 订阅事件 | `AUTH_OPEN`、`AUTH_LINK`、`AUTH_RENAME`、`AUTH_CLONE`、`AUTH_EXCHANGEDATA`、`AUTH_COPYFILE`，仅限自身子树 |
| 网址 | 若必填，填仓库或产品页；否则留空 |
| 用途描述 | 见 D |

### D. 用途描述（英文，可直接粘贴；若有字数限制先删第二段末句与第三段）

```
Durio is a native macOS desktop application (Tauri 2 with a Rust host; bundle ID app.durio.desktop, development build app.durio.desktop.dev) for AI-assisted software development. It runs coding agents that execute project build, test, and tool commands on the user's own Mac, and it must keep those agent-driven processes away from the user's credentials and from Durio's own control data.

We request the Endpoint Security entitlement solely to call es_new_descendants_client() (macOS 27) from a per-run supervisor executable inside our app bundle. The supervisor subscribes to AUTH_OPEN, AUTH_LINK, AUTH_RENAME, AUTH_CLONE, AUTH_EXCHANGEDATA, and AUTH_COPYFILE for its own descendant processes only, and decides each event by the target file's device and inode against a local deny list. This closes hard-link alias access that our existing path-based Seatbelt profiles cannot see. Responses use cache=false, and deadlines are configured with es_set_deadline_min_milliseconds. We do not observe any process outside our subtree, do not install a system extension or daemon, and do not transmit events anywhere; all decisions stay on the user's machine. Apple engineers on the Developer Forums have described agent dynamic sandboxing as the primary intended use of es_new_descendants_client (threads 832204 and 845644).

The app is distributed outside the Mac App Store with Developer ID, hardened runtime, and notarization. We need the capability for both Development and Developer ID provisioning profiles for the App IDs above. Thank you.
```

### E. 提交后立即记录（追加到 Comments）

- 提交日期、所用入口、提交者角色、请求 ID、Request History 中的状态（如「Submitted」，类型可能显示为 Team）。Quinn（2026-08）：此类请求生成 10 字符请求 ID，不另发请求编号或 ACK 邮件，状态在开发者网站查看；2023 年个案另有 9 位 8 开头的 ACK 编号，二者记其一即可。
- 查看状态：Identifiers → App ID → Capability Requests → 「Status」；Apple 备注也显示在该标签。
- 周期无官方数字：个案从不足 1 个月到 13 个月（2020–2023），2023 年有 4 个月无回应的报告。久无回应时，论坛线程 736042 中 DTS 曾请当事人直接发邮件并引用线程（非官方做法）。

### F. 收到结论后（写入 Answer 并解决）

- 记录批准／拒绝／附加条件、通知日期与标题、Capability Requests 中的最终状态与 Apple 备注。
- 获批后：Identifiers → App ID → Capabilities 标签 → Enable「Endpoint Security」→ Save；在 Profiles 分别生成 Development 与 Developer ID profile（生成时「may be prompted to choose from managed entitlements」）；用 `security cms -D -i <profile>` 核对 Entitlements 含 `com.apple.developer.endpoint-security.client`。记录可用范围（Team 或 App ID）与是否覆盖 Developer ID profile。
- 交接：profile 嵌入与逐二进制签名交[签名票 32](32-bundled-binary-signing-pipeline.md)；E′ 原型交[原型票 36](36-descendants-client-prototype.md)。

### G. 可选（不影响本票解决）

- 向 Feedback Assistant 提交 enhancement request，要求提供只开放 `es_new_descendants_client` 的 self-add entitlement：Kevin Elliott（2026-09）请开发者提交并回帖编号，已有他人提交的 FB24830531。若 Apple 推出，Tier A／开发构建也能启用 E′。

### 来源

- Account Help：[Capability requests](https://developer.apple.com/help/account/capabilities/capability-requests)、[Provisioning with capabilities](https://developer.apple.com/help/account/reference/provisioning-with-managed-capabilities/)、[Release notes 2025-06-20](https://developer.apple.com/help/account/release-notes/)；[System Extensions](https://developer.apple.com/system-extensions/)（「Request an Entitlement」）。
- 论坛 Apple 员工回复：[133494](https://developer.apple.com/forums/thread/133494)（Quinn 2020-05／07：邮件通知、manual signing）、[655467](https://developer.apple.com/forums/thread/655467)（Quinn 2020-07：explicit App ID → profile allowlist，「For deployment, yes」）、[673190](https://developer.apple.com/forums/thread/673190)（Quinn 2022-12：wildcard profile 不带 additional capabilities）、[736042](https://developer.apple.com/forums/thread/736042)（Quinn 2023-08：ACK 编号之问；4 个月无回应个案）、[841639](https://developer.apple.com/forums/thread/841639)（Quinn 2026-08：10 字符请求 ID、无 ACK 邮件、状态在开发者网站）、[832204](https://developer.apple.com/forums/thread/832204)（Kevin Elliott／Security Engineer 2026-06：agents 为主要用例）、[845644](https://developer.apple.com/forums/thread/845644)（Kevin Elliott 2026-09：self-add entitlement 意向、请提 bug）。
- 非官方：[653877](https://developer.apple.com/forums/thread/653877)（2020：表单不问 bundle ID）、[mjtsai.com 2020-11-23](https://mjtsai.com/blog/2020/11/23/requesting-entitlements-still-broken/)（自由文本字段、开发与发行分别授予、4–6 周到 10 个月）。

## Answer

2026-11-01，本票关闭出范围，未提交申请。用户于 2026-11-01 在回顾票 34 的申请缘由后裁定：放弃 E′（`es_new_descendants_client` 按 inode 强制层），不向 Apple 申请 `com.apple.developer.endpoint-security.client` entitlement；macOS 初版的执行隔离以原生 Seatbelt 边界＋别名检测与披露为准，没有按 inode 的强制层（见[路线票第三次修订](25-isolation-route.md#answer)）。Submission kit 与引导脚本 `wizards/34-apple-es-entitlement.sh` 保留为资料；将来若重新引入 E′，以新的规划工作处理，不恢复本票。

## Comments

- 2026-11-01：由隔离路线票 2026-11-01 修订结案时创建；`GitHub: none`，远端创建待同步。提交后先在此追加「已提交、待回复」评论，收到 Apple 结论并记入 Answer 后才解决。

- 2026-11-01：研究票 35 补充清单项：申请对象是全局 managed ES entitlement（目前没有 descendants 专用的 self-add entitlement，Apple 员工 2026-09 表示有意推出但「can't make any promises」）；获批后需在 App ID 启用 Endpoint Security capability 并生成含该 capability 的 provisioning profile（开发与 Developer ID 各一份）；申请表单可注明用途为 `es_new_descendants_client` 的 agent 动态沙箱。详见[`es_new_descendants_client` 按 inode 授权文件访问、Developer ID 下受限 entitlement 的 provisioning，以及 deadline／缓存／崩溃语义有哪些第一方事实？](35-descendants-client-research.md#answer)。

- 2026-11-01：nineofour 认领（wayfinder 会话）。本会话只核对表单入口与字段、准备可直接粘贴的提交材料并记录在本票；表单提交必须由用户本人用项目 Apple Developer 账号完成，代理不代为提交、不登录账号。

- 2026-11-01：Submission kit 已写入本票（入口、账号前置、字段准备、英文用途描述、提交后记录项、获批后步骤、来源）。核对结果与 Question 清单有两处不同：① 2025-06 起可在 Identifiers → App ID → Capability Requests 标签直接申请，需 Account Holder 角色，状态与 Apple 备注在该标签查看，联系表单作为后备入口；② Apple 员工（2026-08）称此类请求只生成 10 字符请求 ID、不另发 ACK 邮件，清单第 4 项改为记录请求 ID 与标签内状态。表单字段清单仍无第一方资料。等待用户本人提交；收到 Apple 结论前不解决。

- 2026-11-01：引导脚本 [wizards/34-apple-es-entitlement.sh](../wizards/34-apple-es-entitlement.sh) 已生成（`bash … ` 提交申请，7 步；`bash … result` 记录 Apple 结论，3 步），按 Submission kit 逐步打开页面、给出字段与英文用途描述，并把提交信息写回本票 Comments、README 与 SYNC.md；状态文件 `wizards/34-apple-es-entitlement.state` 只存角色、入口、日期、请求 ID 与状态，不存 Team ID 或账号。结论记录后仍需 wayfinder 会话结案。

- 2026-11-01：隔离路线票第二次修订撤销执行卷后，E′ 从「叠加层，关闭只读载体残余」改为「全部载体（含 Workspace）的按 inode 强制层」，是初版之后唯一按 inode 强制的方案。Submission kit 中的用途描述（closes hard-link alias access that our existing path-based Seatbelt profiles cannot see）仍准确，提交材料无需改动。用户在票 39 讨论中承诺本周内本人提交。详见[macOS 初版采用哪条执行隔离路线及支持矩阵？](25-isolation-route.md#answer) 的「第二次修订」各节与[V2 执行卷镜像的备份、损坏恢复与迁移语义是什么？](39-execution-volume-image-backup-and-recovery.md#answer)。
- 2026-11-01：用户询问为何要申请 entitlement，回顾安全票 08 → 路线票 25 → 原型 29 hardlink 失败 → 两次修订 → E′ 的链条后，在「继续申请／放弃 E′」中选择放弃。本票关闭出范围，取消认领；票 36 同时关闭，路线票写第三次修订。远端：创建后以出范围说明关闭，不发布 Submission kit 以外的提交记录。
