# `es_new_descendants_client` 按 inode 授权文件访问、Developer ID 下受限 entitlement 的 provisioning，以及 deadline／缓存／崩溃语义有哪些第一方事实？

ID: 35
Type: research
Status: resolved
Assignee: none
Blocked by: none
Parent: 01
GitHub: none
GitHub last known: not-created
Sync: pending
Updated: 2026-11-01

地图：[durio macOS 初版：产品与架构规格决策地图](../map.md)。导入依据与状态含义见 [来源说明](../IMPORT.md)；同步动作见 [同步清单](../SYNC.md)。

前置：无（[macOS 初版采用哪条执行隔离路线及支持矩阵？](25-isolation-route.md#answer) 的 2026-11-01 修订决议 Q6 为本票输入；初步事实见 `docs/research/shared-inode-isolation-alternatives.md` 第 3.2 节）。下游：[E′：`es_new_descendants_client` 能否在执行监督器子树内按 inode 关闭别名访问并满足构建负载？](36-descendants-client-prototype.md) 以本票为前置；[随包 Node／Codex 的逐二进制签名流水线如何落地，登录钥匙串方案是否维持？](32-bundled-binary-signing-pipeline.md) 消费 provisioning 结论（输入，不作前置）。

## Question

按第一方资料（本机 SDK 27.2 `usr/include/EndpointSecurity/` 头文件、Apple 文档与 WWDC、Apple 工程师在开发者论坛的回复）核对以下事实，供 E′ 原型与签名流水线使用；只做资料研究，不运行 ES client、不申请 entitlement、不改系统配置。

1. **按 inode 授权的语义：** descendants client 下 `ES_EVENT_TYPE_AUTH_OPEN`、`AUTH_LINK`、`AUTH_RENAME`、`AUTH_CLONE`、`AUTH_COPYFILE`、`AUTH_EXCHANGEDATA`、`AUTH_CREATE`、`AUTH_UNLINK`、`AUTH_MOUNT` 的触发条件与字段；`es_file_t.stat` 是否为授权时刻的 stat、`st_nlink`／`st_ino`／`st_dev` 是否可靠；`es_respond_flags_result` 的缓存键（进程可执行文件，被打开文件）在「运行中新增别名」场景下是否会放行后续打开；`AUTH_LINK` 不支持缓存的含义；`es_mute_path_events`／target-path muting 与子树内进程的关系。
2. **deadline 与崩溃语义：** descendants client 的默认 deadline、`es_set_deadline_min_milliseconds`／`max` 的作用范围；client 崩溃、`es_delete_client` 或断开时在途 AUTH 事件与子树进程的处理（头文件与文档是否说明，论坛是否有 Apple 回复）；setuid／setgid 禁止的影响（`sudo`、`login`、Homebrew 等）。
3. **与 Seatbelt 的叠加：** 文档或头文件是否说明 ES AUTH 与 Seatbelt 的判定顺序；在 `sandbox-exec` 子进程内 ES 事件是否照常送达；参考实现（Claude Code／Codex／OpenCode 固定版本源码）是否使用 EndpointSecurity，若有则如何用。
4. **受限 entitlement 的分发要求：** Developer ID＋hardened runtime 下受限 entitlement 是否必须嵌入 provisioning profile（Apple 文档 Provisioning profiles／TN3125 等）；provisioning profile 与 Tauri bundler、公证、updater 的关系（与票 31 的事实衔接）；开发期无 entitlement 时 Apple 认可的测试路径（System Extensions 页「temporarily turning off SIP」的适用范围；AMFI 相关只记录，不建议）。
5. **申请流程与准入描述：** Apple 官方对 EndpointSecurity entitlement 的申请流程、用途描述要求与审核说明；论坛中 Apple 员工对 descendants client 用途（agent 动态沙箱）的表态与日期；个案周期只作非官方记录。
6. **性能资料：** Apple 关于 AUTH 事件延迟、构建类高频 open 负载下的公开建议或数据（WWDC 2019／2020 ES 相关 session、文档）；若无第一方数据，明确标为未知，交原型实测。

输出 `docs/research/endpoint-security-descendants-client.md`（主工作树，未提交／未推送）：固定观察日期、SDK／系统版本与来源；事实、推论、未知分开；引用头文件行号与文档 URL；不写成「已准入」或「已验收」。按 `research` skill 记录来源；resolution comment 链接本地报告。

相关上下文：

- 路线决议：[macOS 初版采用哪条执行隔离路线及支持矩阵？](25-isolation-route.md)
- 替代机制研究：`docs/research/shared-inode-isolation-alternatives.md`（第 3.2 节、来源 ES1–ES7）
- 签名研究：`docs/research/macos-signing-and-bundled-binaries.md`
- [随包 Node／Codex 的逐二进制签名流水线如何落地，登录钥匙串方案是否维持？](32-bundled-binary-signing-pipeline.md)

## Answer

结论（事实、Apple 员工表态与未知；详见报告，不选型、不改决议）：

- **provisioning（事实）**：`com.apple.developer.endpoint-security.client` 是受限 entitlement，必须由嵌入 bundle 的 provisioning profile 授权（TN3125；Apple「Signing a daemon with a restricted entitlement」明确点名 ES）。Developer ID 分发时，profile 放在 `<app>.app/Contents/embedded.provisionprofile`，App ID 须获批 Endpoint Security managed capability。独立可执行文件不能 claim，须放进 bundle；Apple 员工也说「require the client be inside a bundle」。Tauri 可用 `bundle > macOS > files` 把 profile 放进 `Contents/`。Tier A 自签名拿不到 profile（推论）。**未知**：`Contents/MacOS/` 下的第二个可执行文件能否沿用主 app 的 profile，还是必须做嵌套 app-like helper（交票 32）。
- **AUTH_OPEN 缓存（事实）**：缓存键为「(process executable file, file that will be opened)」，即可执行文件加文件对象，不含进程与路径；缓存是「single global cache shared across all ES clients」、best effort；写入、截断、删除会使条目失效；`cache=false` 保证不缓存。**未知（高风险）**：新增 hardlink 是否使缓存失效；子树外由其他 ES client（如 EDR）产生的缓存是否会让子树内同一可执行文件的 open 跳过 AUTH。在查清之前，「允许＋缓存」可能放行后来新增的别名，推论应一律 `cache=false`。
- **es_file_t（事实）**：`es_file_t` 带 `struct stat`，nlink 大于 1 时 `path`「undefined」；消息在操作挂起前同步入队，因此 stat 是请求时刻的快照（推论），挂起期间的外部 `link` 会造成竞态。`AUTH_LINK` 不支持缓存，每次都会送达；路径静音「No special provisions … for hard links」。
- **deadline（事实）**：默认 miss mode 是 `KILL`（杀 client）；min deadline 只对 descendants client 可用，默认为 0，可以超过系统默认值（uint32 毫秒，约 49 天）；max 只能下调。员工所说「没有 deadline 限制」是指可以配置，durio 须在 spawn 前显式设置 min 与 miss mode。系统默认 deadline 的数值未公开。
- **崩溃与断开（Apple 员工表态，无文档契约）**：client 消失后「all the restrictions it applied are removed」，在途 AUTH「allows everything」，之后的操作「fail open」。FAIL_CLOSED 只覆盖 deadline 超时和队列满。内核没有「监督器死亡则子树终止」的原语，员工建议两级 descendants client 架构。已打开的 fd 和 mmap 不受 AUTH 控制。
- **setuid（事实＋本机观察）**：子树内 setuid/setgid 程序被杀、不产生 exec 事件。本机受影响的包括 `sudo`、`su`、`login`，还有 `/bin/ps`、`/usr/bin/top`、`crontab`、`at`、`traceroute`、`security_authtrampoline`。
- **Seatbelt（事实＋推论）**：头文件与文档没有提到 Seatbelt，判定顺序**未知**；ES 是多个 MAC policy 之一，叠加时取最严（推论）。`sandbox-exec` 子进程仍是后代，事件应照常送达（推论，未验证）。Apple DTS 把 descendants client 定位为 `sandbox-exec`／SBPL 的受支持替代。
- **参考项目（事实）**：Codex `rust-v0.166.0`、sandbox-runtime `v0.0.81`、OpenCode `v2.2.5` 都不使用 EndpointSecurity API。Codex 只用 `systemextensionsctl` 检测第三方 EDR，前两者用 `sandbox-exec`。
- **准入（Apple 员工表态）**：Apple 员工称 agent／动态沙箱是主要用例（Security Engineer，2026-06），并有意推出 self-add 的 descendants 专用 entitlement（2026-09），但「can't make any promises」。目前只能申请全局 managed ES entitlement；表单字段、审核标准与周期**未知**，个案报告 4 个月以上（非官方）。
- **性能（未知）**：Apple 没有公开延迟或吞吐数据，只有定性建议（handler 尽量少做事、少用大量路径静音、靠缓存减少消息）。员工称单个事件的投递开销远小于一次 syscall。构建负载下的数据交原型 36 实测。

研究资产与状态：

- 报告：`docs/research/endpoint-security-descendants-client.md`（主工作树，未提交／未推送），SHA-256 `6667d3245f6d7be3e2383eae552d6ea5b56b6c686337463aba37d02044b09b56`。
- 观察日期 2026-11-01（Asia/Shanghai），抓取于 UTC 2026-10-31 约 20:35–20:50；本机 macOS 27.2（26B123），SDK `MacOSX27.2.sdk`。
- 没做的事：未运行任何 ES client 或需要 entitlement 的代码；未申请 entitlement（申请表单需登录，未访问）；未改系统配置（SIP、AMFI、nvram、defaults）；未安装、签名或公证；未读凭证；未执行下载内容；未使用 Grok。下载物只在会话临时目录 `scratchpad/research35/`。

## Comments

- 2026-11-01：由隔离路线票 2026-11-01 修订结案时创建；`GitHub: none`，远端创建待同步。
- 2026-11-01：研究子代理认领，报告拟存 docs/research/endpoint-security-descendants-client.md（主工作树，未提交／未推送）。
- 2026-11-01，resolution：研究完成，报告 docs/research/endpoint-security-descendants-client.md（主工作树，未提交／未推送，SHA-256：6667d3245f6d7be3e2383eae552d6ea5b56b6c686337463aba37d02044b09b56）；本票本地解决，远端创建与结论发布待同步。
- 2026-11-01：**E′ 出范围。**用户于 2026-11-01 在回顾票 34 的申请缘由后裁定：放弃 E′（`es_new_descendants_client` 按 inode 强制层），不向 Apple 申请 `com.apple.developer.endpoint-security.client` entitlement；macOS 初版的执行隔离以原生 Seatbelt 边界＋别名检测与披露为准，没有按 inode 的强制层（见[路线票第三次修订](25-isolation-route.md#answer)）。本票保持 resolved，事实归档，不再是初版依据。远端：发布结论后追加出范围评论。
