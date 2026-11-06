# `es_new_descendants_client` 的按 inode 授权、deadline／缓存／崩溃语义与 Developer ID 下受限 entitlement 的 provisioning：第一方事实

观察日期：**2026-11-01（Asia/Shanghai）**。抓取时间 UTC 2026-10-31 约 20:35–20:50（Asia/Shanghai 2026-11-01 04:35–04:50）。本机：macOS 27.2（26B123）arm64；SDK `/Library/Developer/CommandLineTools/SDKs/MacOSX27.2.sdk`。

状态：只读研究报告，回答研究票 [35](../../.scratch/durio-macos-v1/issues/35-descendants-client-research.md) 的六个问题，供原型票 36（E′）与签名流水线票 32 使用。**本报告不选型，也不改决议**；不表示任何 entitlement 已获批，也不表示任何方案已通过验收。起点是 [`shared-inode-isolation-alternatives.md`](shared-inode-isolation-alternatives.md) 第 3.2 节与来源 ES1–ES7；本报告在其基础上补充、核对，不重复其全部内容。

做过的事：逐行阅读 SDK 27.2 的 `EndpointSecurity/{ESClient.h,ESTypes.h,ESMessage.h,ESMessageCore.h}`；用 `.md` 变体抓取 developer.apple.com 上的 Endpoint Security 文档、entitlement 页、TN3125、「Signing a daemon with a restricted entitlement」、Developer Account Help 的「managed capabilities」与「Supported capabilities (macOS)」页，以及 System Extensions 页；读取 WWDC 2019-702、2020-10159、2022-110345 页面内嵌的 transcript；阅读 Apple Developer Forums 的 Endpoint Security 相关线程，只把 Apple 员工（DTS Engineer、Security Engineer）的回复当作依据；把 Codex `rust-v0.166.0`、`@anthropic-ai/sandbox-runtime` `v0.0.81`、OpenCode `v2.2.5` 浅克隆到会话临时目录，只用 grep 检索；读取 tauri-docs 固定 commit 中的 provisioning profile 段落；用一条只读 `find` 列出本机系统目录里的 setuid/setgid 程序。

没做的事：没有创建或运行任何 ES client，也没有运行任何需要 entitlement 的代码；没有申请 entitlement（申请表单页要求登录，未登录、未提交）；没有改系统配置（未碰 SIP、AMFI、`csrutil`、`nvram`、`defaults`）；没有安装、构建、签名或公证；没有读取凭证或钥匙串；没有运行下载的任何代码；没有修改本报告与票 35 以外的文件；没有提交或推送。下载物位于 `/private/tmp/claude-501/-Users-nineofour-Durio-desktop/97dc0d51-11b2-42e9-a6bd-4a2aeab8ea22/scratchpad/research35/`（`web/`、`src/`），不属于仓库资产。未使用 Grok CLI（会话中 `grok-go` MCP 连接失败）。

证据标记：

- **事实**：SDK 头文件、Apple 文档、WWDC transcript 的原文；固定版本源码中读到的内容。
- **Apple 员工表态**：Apple 开发者论坛中带 Apple Staff 徽章的回复。论坛页只显示月份或相对时间（「3w」等，相对 2026-11-01），本报告照录。这是员工表态，不是 API 契约。
- **本机观察**：本机只读命令的输出，只适用于本机版本和观察时刻。
- **推论**：由上述证据推出，未经实验。
- **未知**：没有第一方原文，或必须做受控实验才能确认。

头文件行号指 SDK 27.2 中的物理行号。

---

## 0. 对起点报告的校正

- 起点报告第 3.2 节把 `es_new_descendants_client` 记为 `ESClient.h:792–830`。实际上 792–796 是 `es_new_client` 的声明，`es_new_descendants_client` 的文档注释与声明位于 **798–830**。`es_new_client` 的文档在 736–791。
- 起点报告写「`es_set_deadline_min_milliseconds` 等仅对 descendants client 可用」。准确地说，只有 **min** 系列（`set`/`get`，905–949）限定 descendants client；`es_set_deadline_max_milliseconds`（866–887）和 `es_set_deadline_miss_mode`（832–851）的文档没有这一限定，均为 `API_AVAILABLE(macos(27.0))`。
- 起点报告记录的申请周期「4 到 13 个月」，在 [F736042] 中只能核实到「4 months」（两名非 Apple 用户）。13 个月的出处本次没有找到，按未核实处理。

## 1. 按 inode 授权的语义

### 1.1 订阅范围与可见性

- **事实**（`ESClient.h:799–812`；[D-desc]）：descendants client「receives notify events for the calling process and auth+notify events for its descendant processes (the entire subtree rooted at the calling process)」，包括创建时已存在的后代和之后 fork/exec 出的后代，「All other processes are invisible」。「Path muting and target-path muting work normally」；进程静音只对子树内进程有效，对子树外进程返回 `ES_RETURN_ERROR`。
- **事实**（`ESClient.h:821`）：「Events will be delivered when a descendant submits the event or instigates it」。
- **事实**（WWDC20-10159 [W20]）：「AUTH messages are only delivered if there is no cached result and the message isn't being delivered to the same process that instigated the event」。由此可知，调用者（监督器）自身的操作不会收到 AUTH。
- **Apple 员工表态**（Kevin Elliott，DTS，2026-09，[F848882]）：「It is not possible for a child process to become invisible to its managing client.」「Endpoint security is built on top of kauth's hooks, which means its monitoring occurs at critical junction points which simply cannot be bypassed.」默认静音：「I don't think any of the default mutes would apply to your child processes; however … you can fully configure everything before you spawn your first child.」
- **事实**（`ESClient.h:752–760`，`es_new_client` 文档）：新 client 带有默认静音集，「most AUTH event variants are muted」，且该集合「may change across macOS releases」。头文件没有单独说明 descendants client 的默认静音集。**未知**：descendants client 的默认静音集具体包含什么（可用 `es_muted_paths_events` 在原型中读出）。

### 1.2 各 AUTH 事件的字段与缓存

`ESTypes.h:107–108`：「Currently, only ES_EVENT_TYPE_AUTH_OPEN must use es_respond_flags_result. All other AUTH events must use es_respond_auth_result.」

| 事件 | 结构体（`ESMessage.h`） | 字段 | 缓存（头文件原文） | 其他说明 |
| --- | --- | --- | --- | --- |
| `AUTH_OPEN` | `es_event_open_t` 294–313 | `fflag`（内核 FFLAG 掩码，不是 `O_*`）、`file` | 「Cache key for this event type: (process executable file, file that will be opened)」（305） | 响应时须用 `FREAD`/`FWRITE` 等 FFLAG 值（300–303） |
| `AUTH_LINK` | `es_event_link_t` 384–398 | `source`（已有对象）、`target_dir`、`target_filename` | 「does not support caching」（391） | — |
| `AUTH_RENAME` | `es_event_rename_t` 505–535 | `source`；`destination_type` 区分 `existing_file` 与 `new_path{dir, filename}` | 不支持缓存（522） | 「can fire multiple times for a single syscall」（519–520） |
| `AUTH_CLONE` | `es_event_clone_t` 1043–1057 | `source`、`target_dir`、`target_name` | 不支持缓存（1050） | — |
| `AUTH_COPYFILE` | `es_event_copyfile_t` 1059–1084 | `source`、`target_file`（可为 NULL）、`target_dir`、`target_name`、`mode`、`flags` | 不支持缓存（1074） | 指 copyfile 系统调用，「Not to be confused with copyfile(3)」（1070） |
| `AUTH_EXCHANGEDATA` | `es_event_exchangedata_t` 725–737 | `file1`、`file2` | 不支持缓存（731） | — |
| `AUTH_CREATE` | `es_event_create_t` 661–711 | `destination_type`；`existing_file` 或 `new_path{dir, filename, mode}`；`acl`（版本 ≥ 2） | 不支持缓存（692） | 可对单次 syscall 触发多次（689–690） |
| `AUTH_UNLINK` | `es_event_unlink_t` 342–357 | `target`、`parent_dir` | 不支持缓存（351） | 可对单次 syscall 触发多次（348–349） |
| `AUTH_MOUNT` | `es_event_mount_t` 400–412 | `statfs`、`disposition`（版本 ≥ 8） | 「Cache key … (process executable file, mount point)」（406） | — |

另外，`AUTH_MMAP`（`es_event_mmap_t` 359–382）的缓存键为「(process executable file, source file)」（373），其 `max_protection` 注释说明 ES 是多个 MAC policy 之一：「policies evaluated after Endpoint Security may narrow it further」（365–367）。

**推论（触发条件）**：头文件对各事件只说明「将要发生的操作」（例如 open 为「The file that will be opened」），没有逐条列出触发它的系统调用。`copyfile(3)` 与 `clonefile(2)` 各自对应哪些事件，以及 `AUTH_EXCHANGEDATA` 在 APFS 上对应 `exchangedata(2)` 还是 `renamex_np(RENAME_SWAP)`，都属于**未知**，需在原型中逐个系统调用实测。

### 1.3 `es_file_t` 与 stat

- **事实**（`ESMessageCore.h:12–33`）：`es_file_t` 由 `path`、`path_truncated` 和 `struct stat stat` 组成，`stat` 的说明是「stat of file. See `man 2 stat` for details」。原文还写：「For files with a link count greater than 1, the absolute path given may not be the only absolute path that exists, and which hard link the emitted path points to is undefined.」FAT 系文件系统上，空文件的 `st_ino` 为 999999999（20）。路径会在约 16K 处截断，「not considered API」（25–26）。
- **事实**（`ESClient.h:707–709`）：「it is guaranteed that before control is returned to the caller, the associated ES message has been created and enqueued … Message delivery is asynchronous (even for auth evnts), but enqueing is fully synchronous.」
- **推论**：`stat` 在消息创建时填充，而消息在操作被挂起之前同步入队。因此它是「授权请求发出时刻」的快照，不是 client 作出响应时刻的值。头文件没有承诺 `st_nlink` 在挂起期间保持不变。假如外部进程在 AUTH 挂起期间对同一 inode 执行 `link`，快照里的 `st_nlink` 就已经过时。`st_ino` 与 `st_dev` 是 inode 身份，挂起期间不会改变（推论）。**未知**：头文件没有说明 `stat` 是否经过 `vnode_getattr` 实时获取，也没有说明 APFS 克隆、firmlink 与 `st_dev` 的对应关系。
- **事实**（`ESClient.h:341–348`，`es_mute_path`）：「Path-based muting applies to the real and potentially firmlinked path … No special provisions are made for files with multiple ("hard") links」。在用反转 target-path 静音监视写入时，「you will need to check if the file(s) of interest are also reachable via additional hard links outside of the paths you are observing.」

### 1.4 `es_respond_flags_result` 与缓存

- **事实**（`ESClient.h:109–140`）：`authorized_flags`「will mask the flags in event being responded to; pass 0 to deny and UINT32_MAX to allow」。缓存说明：「Cache key is generally the involved files, with modifications to those files invalidating the cache entry. A cache hit leads to no AUTH event being produced, while still producing a NOTIFY event normally.」「Enabling caching caches authorized_flags. Subsequent cache hits will result in the event being allowed only if the flags of the event are a subset of the flags in authorized_flags, and denied otherwise.」[D-flags] 只写了「The caching semantics depend on the specific event type」。
- **事实**（WWDC20-10159 [W20]）：
  - 「Many of the AUTH events can cache the combined result from the ES client responses, and this is stored in a single global cache shared across all ES clients.」
  - 「The cache strategy used by EndpointSecurity is best effort, and entries may expire at any time.」
  - 「EndpointSecurity … will automatically invalidate cached entries, for example, if a file is written, truncated, deleted and many more.」
  - 「if an ES client sets the cache flag in the response APIs to false, ES will guarantee not to cache that result, even if another client does request that it be cached.」
  - 「we do not support invalidating individual cache entries.」「ES will automatically clear the cache when a new client connects or an existing client disconnects.」
- **事实**（`ESClient.h:750`、680–691）：新 client 创建成功时所有缓存被清空；`es_clear_cache` 清除「the shared cache for all ES clients and is hence rate limited」，过于频繁时返回 `ES_CLEAR_CACHE_RESULT_ERR_THROTTLE`。
- **事实**：`AUTH_LINK`「does not support caching」（`ESMessage.h:391`），`es_respond_*` 文档写「The cache argument is ignored for events that do not support caching」（`ESClient.h:97`、121）。所以每次 `link` 都会产生 AUTH，client 无法用缓存省掉其中任何一次。

**「运行中新增别名」场景的推论与未知**：

- 缓存键是「（进程可执行文件，被打开文件）」，即可执行文件与目标文件，**不是进程，也不是路径**。按 `es_file_t` 的语义，「被打开文件」是对象本身（推论：按 vnode／inode）。如果 durio 对某个 inode 回答「允许＋缓存」，那么之后对这个 inode 的任何名字（包括后来新增的 hardlink 别名），只要由**同一可执行文件**打开，都可能直接命中缓存，不再产生 AUTH。
- 头文件与 WWDC 列出的失效条件是「modifications to those files」，以及「written, truncated, deleted and many more」。**未知**：新增 hardlink（`link` 使 `st_nlink` 增加）、`rename`、`chmod` 是否会使该 inode 的 open 缓存失效。没有第一方原文说明。
- **未知（高风险）**：缓存是「single global cache shared across all ES clients」，键里没有进程身份。系统中可能还有其他 ES client（例如 EDR，见第 3.3 节 Codex 的检测清单）。如果子树外某进程执行同一可执行文件（如 `/bin/cat`）打开同一 inode，其他 client 允许并缓存了结果，那么子树内进程随后的同类 open 是否会命中这条缓存，从而绕过 descendants client？文档没有说明 descendants client 与全局缓存的隔离方式。WWDC 中「cache the combined result from the ES client responses」和「clear the cache when a new client connects」暗示缓存按当前 client 集合合成，但没有涉及只看子树的 client。这一点必须在原型中实测，或向 Apple 求证。
- **推论（保守做法）**：对 `AUTH_OPEN` 一律以 `cache=false` 响应。WWDC 原文保证「ES will guarantee not to cache that result」，代价是每次 open 都要往返用户态（见第 6 节）。如果改用缓存，判定就只能依赖「inode 身份不变则结论不变」，而这与「运行中新增别名」的威胁正好冲突。

### 1.5 target-path 静音与子树内进程

- **事实**（`ESClient.h:351–401`）：target-path 静音按事件定义「target path」，例如 OPEN 为被打开文件，LINK 与 RENAME 为源和目的两个路径，CLONE 为「Both the source file and target path」，COPYFILE 为源与目的，EXCHANGEDATA 为两个文件。有多个 target path 时，普通静音下「the event is suppressed only if ALL paths are muted」；反转静音下「the event is selected if ANY target path is muted」。
- **事实**（`ESClient.h:650–658`）：反转静音不会清除默认静音集，并且要求「Make sure the client has no auth subscriptions before doing so」。
- **事实**（WWDC20 [W20]）：「adding a large number of paths can potentially have an adverse affect on performance. Muting by process audit token is generally a better way to mute events without as much overhead.」
- **推论**：target-path 静音以路径为单位，并且明确「No special provisions … for hard links」。用它来缩小 durio 要处理的 open 数量（例如静音 `/System`、`/usr`）是可行的。但静音不能用作按 inode 的拒绝判据：别名可以位于任何没有静音的路径下。target-path 静音对子树内所有进程统一生效，与发起事件的进程无关。

## 2. deadline 与崩溃语义

### 2.1 deadline

- **事实**（`ESMessage.h:2709–2714`）：`deadline` 是「The Mach absolute time before which an auth event must be responded to. If a client fails to respond to auth events prior to the `deadline`, the client will be killed.」并且「Each message can contain its own unique deadline, and some deadlines can vary substantially.」
- **事实**（`ESClient.h:832–851`，`ESTypes.h:859–872`；[D-miss]）：`es_set_deadline_miss_mode` 的默认值为 `ES_DEADLINE_MISS_MODE_KILL`（「Kill the client」）；另有 `FAIL_CLOSED`（「Deny the operation … but don't kill the client」）和 `FAIL_OPEN`（「Allow the operation … but don't kill the client」）。使用 `FAIL_CLOSED` 时，「if an `AUTH` message is dropped because the message queue was full, it will be `DENY`ed instead of the usual `ALLOW` behaviour」。由此可知，队列满时默认是 ALLOW。
- **事实**（`ESClient.h:866–887`；[D-dlmax]）：`es_set_deadline_max_milliseconds(client, events, count, ms)` 按事件类型**降低**上限；返回 `ES_RETURN_ERROR`「if milliseconds exceeds system default」；到期后「The kernel will automatically unblock operations based on the client's deadline miss mode」。
- **事实**（`ESClient.h:904–934`；[D-dlmin]）：`es_set_deadline_min_milliseconds` 的 client「Must be a descendants client」。events 中不得包含 `AUTH_BOOTSTRAP_CHECK_IN` 和 `AUTH_BOOTSTRAP_LOOK_UP`。「The default minimum deadline is 0 (no floor)」；「The minimum is not capped by the system default. Setting a minimum above the system default is permitted and will effectively extend deadlines beyond the system default.」理由是「Descendants clients can already kill or suspend their child processes directly, furthermore no system daemons are the children of ES clients」。
- **事实**（WWDC20 [W20]）：「When a deadline is missed, an implicit ALLOW is applied as the response, but the result will not be cached」。这是 2020 年的描述，早于 27.0 的 miss mode。
- **Apple 员工表态**：
  - Security Engineer，2026-06，[F832204]：「deadline enforcement exists to break deadlocks and protect critical system daemons. Alice can only block processes she could already kill or suspend anyway. System daemons will never be a descendant and as such descendants clients can extend deadlines.」
  - Kevin Elliott，DTS，2026-09，[F845644]：「es_new_descendants_client does NOT have the same deadline limitations as the standard ES client … From the calling processes perspective, they'll just block in exec until you approve or deny.」
  - Kevin Elliott，「1w」，[F851230]：「Only auth events can trigger termination. However, when using es_new_descendants_client, even that can be avoided by using es_set_deadline_min_milliseconds to increase the deadline to an arbitrarily long value and using es_set_deadline_miss_mode to change to something other than ES_DEADLINE_MISS_MODE_KILL.」「Max uint32_t milliseconds is ~49 days.」
- **推论（调和员工表态与头文件）**：「没有 deadline 限制」指的是可以配置，而不是默认没有。按头文件，默认 min 为 0，此时适用系统默认 deadline，miss mode 默认为 KILL，即监督器进程会被杀。durio 必须在订阅 AUTH 之前显式设置 min deadline 和 miss mode。**未知**：系统默认 deadline 的数值（头文件与文档都没有给出，只说「can vary substantially」）。

### 2.2 client 崩溃、`es_delete_client` 与断开

- **事实**（头文件）：`es_delete_client` 只说明「freeing resources and disconnecting from the ES subsystem」，返回 `ES_RETURN_ERROR` 表示「resources were leaked」（`ESClient.h:951–963`）；删除后指针无效（788–790）。`es_sync_client` 注释写「If the ES client is destroyed, all sync blocks are called」（726）。**头文件与文档都没有说明 client 消失时在途 AUTH 的处置，也没有说明子树进程会怎样。**
- **Apple 员工表态**（均为 Kevin Elliott，DTS）：
  - 2026-09，[F845950]：「When the client goes away, all the restrictions it applied are removed. The team is definitely interested in providing more "persistent" options, but nothing like that exists today.」关于在途 AUTH：「there's a bit of a race condition here between the kernel deciding the client is dead vs. missing its deadline. In the second case, whatever es_deadline_miss_mode_t you'd set up would apply. However, I don't think that's actually all that useful, since all future requests would be allowed.」关于之后的操作：「right now things basically "fail open".」
  - 「3w」，[F850253]：「When the es_new_descendants_client goes away, every restriction it applied goes away.」pending AUTH_EXEC：「It "allows" everything.」两类 client 有无差异：「No.」历史版本：「This is how it's always worked.」
  - 「1w」，[F852760]：outstanding AUTH 在 crash、disconnect、delete 时「No restrictions are applied to the client, so they'd (presumably) be approved.」FAIL_CLOSED 只覆盖「missed deadlines and queue overflow」；是否有机制在 client 丢失期间保留拒绝：「No, not within our APIs.」两类 client 的差异仅在于「the scope of what process they monitor and the degree of deadline configurability」。
  - 2026-09，[F845644]：「If the client goes away, all the restrictions it applied are removed.」
- **Apple 员工表态**（Kevin Elliott，「2w」，[F851230]）：内核层面「nothing like this currently exists」，即没有在所有控制者消失后阻止继承成员继续执行的机制。他的建议是：「An es_new_descendants_client can defend itself from all child activity. External events may still terminate it, but its children cannot.」并给出两级或三级架构：第一级进程只负责用 descendants client 防护自身与第二级进程；第二级进程负责主要监控并 spawn 工作负载；第三级可选，用全局 `es_new_client` 防御系统范围的攻击。[F845950] 中也说：「there are a variety of [ways] you could set things up such that the descendants exit if the guard dies」。
- **Apple 员工表态**（Kevin Elliott，2026-09，[F848882]）：「The only reason an ES client would be destroyed is because you destroyed it.」
- **Apple 员工表态**（Kevin Elliott，「23h」，[F853203]）：「There isn't any way to block I/O to an already open file. If you want to stop access under those circumstances, then your only option is to terminate the process.」并指出 mmap 让 I/O「isn't necessarily "detectable"」。
- **推论**：在 client 存活期间，AUTH 拒绝是强制的；client 一旦丢失就**全部 fail open**，包括正在挂起的 AUTH。FAIL_CLOSED 不覆盖这种情况。因此 E′ 的安全性取决于「监督器死亡时子树必然终止」，而这需要 durio 自己构造。员工建议的两级架构和后代的自我终止都是用户态方案，不是内核保证。另外，已打开的 fd 和 mmap 不受后续 AUTH 影响，「按 inode 拒绝 open」只对尚未打开的对象有效。

### 2.3 setuid/setgid 禁止

- **事实**（`ESClient.h:822–824`；[D-desc]）：「The caller and its descendants can't execute setuid/setgid binaries unless the caller has an effective uid of 0. Blocked execs are killed before they run and generate no exec event; subscribers observe the process dying via ES_EVENT_TYPE_NOTIFY_EXIT.」
- **本机观察**（macOS 27.2，`find … -perm -4000 -o -perm -2000`，只查 `/bin /sbin /usr/bin /usr/sbin /usr/libexec` 一层）：`/bin/ps`、`/usr/bin/{at,atq,atrm,batch,crontab,login,newgrp,quota,su,sudo,top,write}`、`/usr/libexec/{authopen,security_authtrampoline}`、`/usr/sbin/{postdrop,postqueue,traceroute,traceroute6}`。`/opt/homebrew/bin` 与 `Cellar` 前四层中没有 setuid/setgid 文件。
- **推论**：子树内 `sudo`、`su`、`login` 必然失败（进程被杀，没有 exec 事件），这与「不提权」一致。比较意外的是 **`ps` 与 `top`**：构建脚本、测试框架和进程管理工具常调用 `ps`，在子树内会被杀。`AuthorizationExecuteWithPrivileges` 依赖 `security_authtrampoline`，同样不可用。Homebrew 本身不是 setuid，`brew install` 在需要 `sudo` 的步骤（例如部分 cask 的 pkg 安装）会失败。被杀进程不产生 exec 事件，durio 只能根据 `NOTIFY_EXIT` 诊断；可以考虑在用户可见的执行日志中标注原因。**未知**：「killed」的信号与退出状态（影响错误提示），以及 `ps` 被拒后常见工具链的失败表现。两者都交原型测量。

## 3. 与 Seatbelt 的叠加；参考实现

### 3.1 判定顺序与事件送达

- **事实**：头文件与 Endpoint Security 文档中**没有出现** `sandbox`、`Seatbelt` 字样（本次 grep 四个头文件）。唯一涉及多个 MAC policy 顺序的原文是 `es_event_mmap_t` 的「The kernel seeds this value and passes it to each MAC policy in turn … policies evaluated after Endpoint Security may narrow it further」（`ESMessage.h:363–368`）。
- **Apple 员工表态**（Quinn，DTS，2025-03，[F777509]）：「the sandbox programming language (SBPL) has never been documented for third-party use, and thus is not considered API. That's why everything within `<sandbox.h>` is deprecated」。2026-09 追加：「macOS 27 introduced an alternative approach for third-party developers to sandbox child processes, namely the `es_new_descendants_client` mechanism … If you find yourself reaching for `sandbox-exec` and custom SBPL code … you should consider that alternative.」
- **Apple 员工表态**（Kevin Elliott，[F848882]）：ES「is built on top of kauth's hooks」。
- **推论**：ES 与 Sandbox.kext 都是内核 MAC 框架下的 policy，一个操作要求所有 policy 都允许。即使判定顺序未知，「两者叠加，取最严」这一结论成立。但「Seatbelt 已拒绝的操作是否还会产生 AUTH 消息」取决于顺序，**未知**。这影响 durio 能否从 ES 侧观察到 Seatbelt 的拒绝。
- **推论**：`sandbox-exec` 通过 exec 目标程序进入沙箱，目标进程仍是监督器的后代，按 `ESClient.h:803–805`（包括「any forked or exec'd afterward」）应照常送达事件。**未知**：没有第一方原文专门说明 Seatbelt 沙箱内进程的事件送达，需原型验证。
- **推论**：Apple 员工把 descendants client 定位为 `sandbox-exec` 的替代品，durio 把两者叠加使用并不违背这一点。不过「SBPL 不是 API」这一风险仍由路线票承担，本报告不作评判。

### 3.2 参考实现（只作对照）

| 项目 | 固定版本 | 是否使用 EndpointSecurity API | 观察 |
| --- | --- | --- | --- |
| OpenAI Codex | tag `rust-v0.166.0`，commit `6ff1e1ca3b30fc8b914720681fcf5fe62e95f856` | **否** | 全仓 grep `EndpointSecurity`/`es_new_client`/`es_new_descendants`/`endpoint-security` 只命中 `codex-rs/cli/src/doctor/security.rs`。该文件通过 `/usr/bin/systemextensionsctl list`（207 行）检测第三方 EDR 系统扩展（CrowdStrike Falcon、BeyondTrust、Microsoft Defender、SentinelOne、Jamf Protect，178–205 行），并提示管理员为 Codex 加排除项（93–94 行）。macOS 隔离使用 `/usr/bin/sandbox-exec`（`codex-rs/sandboxing/src/seatbelt.rs:58–62`） |
| `@anthropic-ai/sandbox-runtime` | tag `v0.0.81`（`package.json` name/version 一致），commit `c40cf14a65d025e3cd27f071f13a73c12b3b1f92` | **否** | 无 ES 引用。macOS 用 `/usr/bin/sandbox-exec -p <profile>`（`src/sandbox/macos-sandbox-utils.ts:1596`）；对读拒绝路径追加 `file-write-unlink` 拒绝规则以防移动绕过（518–610 行注释）。没有按 inode／hardlink 的处理 |
| OpenCode | tag `v2.2.5`，commit `9bbb8ce18c80f099e0e448775f59d965ead40a21` | **否** | 无 ES 引用，也没有 `sandbox-exec`、seatbelt、bwrap、landlock 引用 |

**推论**：三个参考项目都没有使用 ES，也就没有可以对照的 descendants client 实现，E′ 没有参考实现可循。Codex 的 doctor 检测从侧面印证：用户机器上常驻第三方 ES client 是现实情形，这与第 1.4 节的全局缓存问题直接相关。

## 4. 受限 entitlement 的分发要求

### 4.1 是否必须嵌入 provisioning profile

- **事实**（TN3125「Entitlements on macOS」[D-tn3125]）：「*restricted entitlements* must be authorized by a provisioning profile.」「A Mac app that uses no restricted entitlements doesn't need a provisioning profile.」「macOS supports provisioning profiles for both App Store and Developer ID distribution. Some entitlements are not supported by Developer ID profiles.」位置：「macOS expects to find the profile at `MyApp.app/Contents/embedded.provisionprofile`.」「A standalone executable can't claim a restricted entitlement because there's no place to embed the provisioning profile … wrap it in an app-like structure.」Developer ID profile 带有 `ProvisionsAllDevices`，有效期「far in the future」。
- **事实**（「Signing a daemon with a restricted entitlement」[D-daemon]）：「the Endpoint Security API is usable from a daemon but requires that the daemon has the `com.apple.developer.endpoint-security.client` entitlement, and that it's authorized by a provisioning profile.」做法是 Xcode 先用 Custom Network Protocol capability 注册 App ID 并生成 profile，再「follow the instructions on Provisioning with managed capabilities to add the Endpoint Security additional capability to your App ID」。最终结构中 `Contents/embedded.provisionprofile` 与 `Contents/MacOS/<exe>` 并列。页内还建议：「If the API youʼre using supports system extensions, avoid this issue by switching from a daemon to a system extension.」
- **事实**（WWDC20-10159 [W20]）：「This is a restricted entitlement, and you can request a provisioning profile via the link shown here.」
- **事实**（Developer Account Help「Provisioning with managed capabilities」[D-mc]）：「Managed capabilities require approval from Apple to use. Once approved, capabilities can be added to your Xcode targets …」「Once you've updated your App ID configuration with managed capabilities, eligible provisioning profiles automatically include the entitlements.」验证方法：「security cms -D -i <file path to provisioning profile>」。
- **事实**（「Supported capabilities (macOS)」[D-sc]）：该表（ADP／Developer ID／Apple Developer 三列）**没有列出 Endpoint Security**，只列出「System Extension」等公共 capability。本次抓取的是 HTML，表格勾选状态没有渲染出来，未能读取。
- **事实**（示例项目页 [D-monitor]）：步骤为「Generate your Developer ID certificate」「Request the Endpoint Security entitlement」「build and sign both the app and the extension with your Developer provisioning profile」。
- **Apple 员工表态**（Kevin Elliott，2026-09，[F848882]）：「Our signing infrastructure is going to require the client be inside a bundle.」DTS（[F832204]）：「The entitlement isn't restricted to system extensions and never has been … most ES clients are actually just LaunchDaemons」；「there's certainly no issue with attaching it to an agent or helper tool」，但「I'd probably still recommend against just adding it into the "middle" of a full scale application」。
- **结论（事实层面）**：Developer ID 加 hardened runtime 分发时，`com.apple.developer.endpoint-security.client` 必须由嵌入 bundle 的 Developer ID provisioning profile 授权，位置为 `<bundle>.app/Contents/embedded.provisionprofile`；对应 App ID 必须获批并启用 Endpoint Security managed capability。claim 该 entitlement 的可执行文件必须位于 bundle（或 app-like 结构）内。
- **未知**：
  1. ES client 若是 `durio.app/Contents/MacOS/` 下与主程序并列的第二个可执行文件，能否沿用主 app 的 profile（同一 App ID、同一 `com.apple.application-identifier`）？还是必须做成嵌套的 app-like helper（例如 `Contents/Library/…/Supervisor.app`），并拥有自己的 App ID 和 profile？第一方文档只给出了 daemon 单独包装的例子。
  2. Developer ID profile 是否支持该 managed capability：Apple 示例和现有商业 ES 产品是 Developer ID 分发的，因此推论为支持，但本次没有读到表格勾选。
  3. profile 缺失或不匹配时进程在启动时的具体表现：推论为被 AMFI 拒绝启动，没有读到第一方原文。

### 4.2 与 Tauri bundler、公证、updater 的关系（衔接票 31）

- **事实**（tauri-docs commit `ec113a503f1c195e3ccfda705f3f5cfe608093bd`，`src/content/docs/distribute/macos-application-bundle.mdx:193–213`）：`tauri.conf.json > bundle > macOS > files` 可写 `"embedded.provisionprofile": "./profile-name.provisionprofile"`，文件被复制到「`<product-name>.app/Contents/embedded.provisionprofile`」。这是 Tauri 文档里唯一出现 provisioning profile 的地方，没有专门的 `provisioningProfile` 配置项（本次 grep 签名文档 `distribute/Sign/macos.mdx` 无「provision」）。
- **事实**（同一 tauri-docs 的 `distribute/Sign/macos.mdx:184`）：「Notarization is required when using a _Developer ID Application_ certificate.」
- 关于 Tauri 逐二进制 entitlements 与 updater 整包替换 `.app` 的行为，见 [`macos-signing-and-bundled-binaries.md`](macos-signing-and-bundled-binaries.md) 第 2、5 节，本报告不重复。
- **推论**：profile 作为 `Contents/` 内的普通文件参与 bundle 签名（`_CodeSignature/CodeResources` 会覆盖它）。updater 替换整个 `.app` 时 profile 随包更新，不需要额外处理。Developer ID profile 的有效期「far in the future」，但证书轮换或 App ID 变更后 profile 必须重新生成，并随新版本发布。如果 ES client 是嵌套 helper 并拥有自己的 profile，Tauri 的 `files` 映射只能放到 `Contents/` 下的路径，嵌套 helper 的 profile 与签名顺序必须由 durio 自己的签名流水线（票 32）处理。**未知**：公证服务是否检查受限 entitlement 与 profile 是否匹配（Apple 文档没有说明）。
- **推论（Tier A 自签名）**：自签名证书没有 Team ID，拿不到 provisioning profile（与签名研究 7.8 的推论一致），因此无法 claim 该 entitlement，E′ 在 Tier A 下不可用。这与 [F777509] 中 Nix 维护者的表述一致：ad-hoc 签名无法使用这一「privileged entitlement」。该维护者不是 Apple 员工，这里只作佐证。

### 4.3 开发期没有 entitlement 时的测试路径

- **事实**（System Extensions 页 [D-sysext]）：「If you plan to … use the EndpointSecurity API, you'll need to request an entitlement from Apple. While your request is in review, you can test system extensions on your Mac by temporarily turning off System Integrity Protection.」
- **推论**：原文的对象是「system extensions」。关闭 SIP 能否让一个非系统扩展的 app／helper 在没有 profile 的情况下 claim ES entitlement，第一方没有说明，列为**未知**。社区常见的做法还有调整 AMFI 相关启动参数，本报告只记录有这类做法，不核实、不建议；它们都会降低整机安全性，与本票「不改系统配置」的约束冲突，是否允许在专用测试机上使用交由原型票 36 与安全决策处理。
- **推论**：Apple 认可的正路是在开发期也拿到含 ES capability 的 Development profile（示例页写「Developer provisioning profile」），而这同样以获批为前提。

## 5. 申请流程与准入描述

- **事实**：entitlement 页 [D-ent] 写「You must request this entitlement from Apple」，并指向 System Extensions 页；System Extensions 页的「Request an Entitlement」链接到 `https://developer.apple.com/contact/request/system-extension/`（需 Apple 账号登录，本次没有访问表单内容）。Developer Account Help [D-mc] 写「Managed capabilities require approval from Apple」，Certificates, Identifiers & Profiles 中有「Capability Requests」标签页。
- **未知**：申请表单要求填写的用途描述字段、审核标准、时限。本次读到的第一方页面都没有给出。
- **Apple 员工表态（用途定位）**：
  - Security Engineer，2026-06，[F832204]：「The primary use case we envision for this is agents. `es_new_descendants_client()` is effectively a new feature for creating _dynamic sandboxes_. Agents are inherently non-deterministic and subject to prompt injection attacks … Using `es_new_descendants_client()` in combination with the new `es_set_deadline_min()` you can create an interactive UX for approving agent operations.」
  - Kevin Elliott，2026-06，[F832204]：「The most obvious would be constraining AI agents.」
  - Kevin Elliott，2026-09，[F845644]：「a local macOS application that coordinates AI-assisted software development work … is one of the primary use cases es_new_descendants_client was designed for.」
- **Apple 员工表态（申请与未来 entitlement）**：
  - Kevin Elliott，2026-09，[F845644]：「I don't know where things stand here, but the intention is that es_new_descendants_client can be used much more broadly than the ES API. In practice, that will probably mean a new self-add entitlement (meaning, you don't need our specific approval).」随后请开发者提交 enhancement request。楼主（非 Apple）报告提交了 FB24830531。
  - Quinn，DTS，「3w」，[F777509]：「Personally I'd like to see us add a new entitlement that enables just `es_new_descendants_client`. We could then relax it access restrictions … We already have an ER on file for that … However, there are both business and technical issues to be resolved with that, so I can't make any promises.」
  - Quinn，2026-08，[F841639]：10 字符格式的请求 ID「doesn't generate separate a request number or an initial ACK email」；状态在开发者网站可见；「I'm not involved in the approval process, so I can't offer any insight into the timeline.」
- **非官方个案**：[F736042]（2023-08）两名非 Apple 用户称申请 4 个月没有回应；[F849235]（「4w」，标题「Average wait time on processing?」，零回复，本次未展开）。
- **推论**：目前唯一的途径是申请现有的 managed ES entitlement，它同时开放全局 `es_new_client`，没有只开放 descendants client 的细分 entitlement。Apple 员工公开表示 agent 是主要用例，并有意推出 self-add entitlement，但明确「can't make any promises」。准入与周期都属于**未知**。

## 6. 性能资料

- **事实**（WWDC20-10159 [W20]）：
  - 「AUTH events are synchronous, which means after we enqueue the message for the ES clients, the operation is held up in the kernel and unable to resume until a response is received or a deadline expires.」
  - 「EndpointSecurity attempts to cache as much as possible in order to reduce the number of messages that are required to be delivered for AUTH events.」
  - 「It is recommended that your ES clients perform as little work as possible in their event handler block. This typically means that you shouldn't perform a lot of I/O or large CPU-intensive tasks.」
  - 关于大量路径静音的性能影响，见第 1.5 节。
- **事实**（WWDC22-110345 [W22]）：「Muting is an important tool we give you to prevent deadlocks, hangs, and watchdog timeouts, and to manage the performance impact of your solutions」。
- **事实**（`ESClient.h:741–746`）：「Messages are handled strictly serially and in the order they are delivered … Messages can be responded to out of order by returning control before calling es_respond_*」，需要 `es_retain_message`。除 `es_delete_client` 外的 API 可并发调用（777–786）。`ES_NEW_CLIENT_RESULT_ERR_TOO_MANY_CLIENTS`（`ESTypes.h:393–394`）表明每个系统的 client 数量有上限，但上限值没有公开。
- **事实**（`ESMessage.h:2716–2745`）：`seq_num` 与 `global_seq_num` 用于检测丢弃，「Dropped events generally indicate that more events were generated in the kernel than the client was able to handle」。
- **Apple 员工表态**（Kevin Elliott，「1w」，[F851230]）：「the delivery overhead of an individual ES event is SO much smaller than a syscall that your client should be able to process events FAR faster than your descendants can generate them」；「if you actually test this, I think you'll find that the machine starts to become unusably slow WELL before the message volume becomes a problem.」他还建议自行编写多线程压测工具。[F848882]：防止漏事件的方法是「keeping the handler fast enough」和「adding parallel clients」。
- **WWDC 2019**：session 702「System Extensions and DriverKit」的 transcript 中没有 ES 性能内容（只涉及 DriverKit）。**WWDC 2025／2026**：本次检索没有找到 Endpoint Security 或 descendants client 相关 session，列为**未知**。
- **未知**：Apple 没有公开任何 AUTH 往返延迟数值、每秒事件上限，或构建类负载（大量 `open`，如 `node_modules` 解析、`cargo`、`tsc`）的基准。对 `AUTH_OPEN` 不缓存时的开销没有第一方数据，必须交原型票 36 实测。

## 对 durio 的推论

以下全部是**推论**，交路线票 25、原型票 36 与签名票 32 处理，不构成决议。

1. **判定方式**：按 inode 判定需要 `stat.st_dev`、`st_ino` 与 `st_nlink` 的组合。`path` 对 nlink 大于 1 的文件「undefined」（`ESMessageCore.h:22–23`），只能用于展示，不能作为判据。`st_nlink` 是请求时刻的快照，挂起期间的外部 `link` 会造成竞态。如果需要禁区 inode 集合以外的规则，监督器可以在响应前自己用 `fstatat`／`getattrlist` 复核，但复核本身也有 TOCTOU 窗口，原型需要量化。
2. **缓存**：对 `AUTH_OPEN` 默认 `cache=false`。在「新增 hardlink 是否失效缓存」和「全局缓存是否跨 client 作用域命中」查清之前，缓存「允许」可能让后来加入的别名绕过判定。`AUTH_LINK` 无法缓存，每次都会送达，可以作为发现别名创建的检查点，但它只覆盖子树内发起的 `link`；外部制造的别名只能在后续 `AUTH_OPEN` 时通过 nlink 或 inode 集合发现。
3. **生命周期**：必须在 spawn 第一个子进程之前完成订阅、静音、`es_set_deadline_min_milliseconds` 与 `es_set_deadline_miss_mode` 的设置。client 丢失即 fail open，因此执行监督器死亡时必须让 Run 子树终止。Apple 没有提供内核原语，员工建议的是两级 descendants client 架构；进程组、kqueue `NOTE_TRACK` 都可能被 `setsid` 或双重 fork 绕过，需要结合 `AUTH_EXEC` 约束（ES 没有 `AUTH_FORK`，fork 只有 `NOTIFY_FORK`）或监督器心跳。这一点应写入原型 36 的门控用例。
4. **已打开 fd 与 mmap 不受控**：Workspace 内的进程如果在别名出现之前就打开了 inode，后续访问不经过 AUTH。按 inode 拒绝只能约束「打开」这个时刻。这与起点报告 D 方案「已打开的 fd 不受影响」的残余相同。
5. **兼容性代价**：子树内 `ps`、`top`、`sudo`、`su`、`login`、`crontab`、`at`、`traceroute` 以及 Authorization Services 提权都会被杀。需要在 Run 的诊断与文档中说明，并纳入原型 36 的工具链冒烟测试。
6. **签名与分发**：E′ 需要获批的 managed capability，以及嵌入的 Developer ID provisioning profile。只有 Tier B（Developer ID）可行，Tier A 与开发者本地构建无法启用 E′，因此需要后备路线（与票 25 的支持矩阵相关）。监督器作为 ES client 应放在 bundle 内的可执行文件或嵌套 helper 中；是否需要单独的 App ID 与 profile 交票 32 原型确认。
7. **准入不确定**：目前只能申请全局 ES entitlement，周期与结果不可预测。Apple 有意提供 self-add entitlement，但没有承诺。路线不应假设在初版时间内获批。

## 未核实／未知清单

1. descendants client 的默认静音集内容（可在原型中用 `es_muted_paths_events` 读出）。
2. `es_file_t.stat` 的采集时机，以及挂起期间 `st_nlink` 的竞态窗口。
3. 新增 hardlink、`rename`、`chmod` 是否使 `AUTH_OPEN` 缓存条目失效。
4. 全局缓存与 descendants client 的隔离：子树外进程由其他 client 产生的缓存，是否会让子树内同一可执行文件的 open 跳过 AUTH。
5. 各 AUTH 事件与具体系统调用（`clonefile`、`copyfile(3)`、`renamex_np(RENAME_SWAP)`、`exchangedata`）的对应关系。
6. 系统默认 deadline 数值，以及 `ES_NEW_CLIENT_RESULT_ERR_TOO_MANY_CLIENTS` 的上限。
7. client 丢失时在途 AUTH 的处置：Apple 员工的说法是「allows」或「presumably approved」，并提到与 deadline 判定存在竞态，但没有文档契约。
8. ES 与 Sandbox.kext 的判定顺序；Seatbelt 已拒绝的操作是否仍产生 AUTH；`sandbox-exec` 子进程内的事件送达（推论为照常，未验证）。
9. setuid 被拒时的信号与退出状态，以及常见工具链调用 `ps` 失败后的表现。
10. ES entitlement 能否由 `Contents/MacOS/` 下的第二个可执行文件沿用主 app 的 profile，还是必须做成嵌套 app-like helper。
11. Developer ID profile 对 Endpoint Security managed capability 的支持（推论支持；表格勾选未读到）。
12. profile 缺失或不匹配时的启动表现；公证是否检查受限 entitlement 与 profile 是否匹配。
13. 关闭 SIP 能否让非系统扩展的 ES client 在没有 profile 的情况下运行（System Extensions 页只说系统扩展）。
14. 申请表单的用途描述字段、审核标准与周期；descendants 专用 self-add entitlement 是否推出及推出时间。
15. AUTH 往返延迟与构建负载下的开销：没有第一方数据。
16. WWDC 2025／2026 是否有 ES 或 descendants client session：本次没有找到。
17. 起点报告中「13 个月」申请周期的出处。

## 来源索引

SDK（`H=/Library/Developer/CommandLineTools/SDKs/MacOSX27.2.sdk/usr/include/EndpointSecurity/`，本机 macOS 27.2 26B123）：

| 键 | 位置 |
| --- | --- |
| [H-Client] | `H` + `ESClient.h`：respond 87–140；`es_mute_path` 332–407；`es_mute_path_events` 409–437；反转静音说明 650–664；`es_clear_cache` 680–691；`es_sync_client` 700–734；`es_new_client` 736–796；`es_new_descendants_client` 798–830；miss mode 832–864；deadline max 866–902；deadline min 904–949；`es_delete_client` 951–963 |
| [H-Types] | `H` + `ESTypes.h`：AUTH 响应规则 98–109；事件枚举 110–312（27.0 新增 300–309）；`es_new_client_result_t` 378–395；`es_clear_cache_result_t` 397–406；`es_deadline_miss_mode_t` 859–872 |
| [H-Msg] | `H` + `ESMessage.h`：open 294–313；unlink 342–357；mmap 359–382；link 384–398；mount 400–412；rename 505–535；create 661–711；exchangedata 725–737；clone 1043–1057；copyfile 1059–1084；`es_message_t` 2698–2788 |
| [H-Core] | `H` + `ESMessageCore.h`：`es_file_t` 12–33；`es_process_t` 35–126 |

Apple 文档（抓取于 UTC 2026-10-31 约 20:37–20:45，`.md` 变体，滚动版本）：

| 键 | URL |
| --- | --- |
| [D-es] | https://developer.apple.com/documentation/endpointsecurity.md |
| [D-desc] | https://developer.apple.com/documentation/endpointsecurity/es_new_descendants_client(_:_:).md （availability「macOS: 27.0.0 -」） |
| [D-flags] | https://developer.apple.com/documentation/endpointsecurity/es_respond_flags_result(_:_:_:_:).md |
| [D-dlmin] | https://developer.apple.com/documentation/endpointsecurity/es_set_deadline_min_milliseconds(_:_:_:_:).md |
| [D-dlmax] | https://developer.apple.com/documentation/endpointsecurity/es_set_deadline_max_milliseconds(_:_:_:_:).md |
| [D-miss] | https://developer.apple.com/documentation/endpointsecurity/es_set_deadline_miss_mode(_:_:).md |
| [D-delete] | https://developer.apple.com/documentation/endpointsecurity/es_delete_client(_:).md |
| [D-client] | https://developer.apple.com/documentation/endpointsecurity/client.md |
| [D-open] | https://developer.apple.com/documentation/endpointsecurity/es_event_open_t.md |
| [D-monitor] | https://developer.apple.com/documentation/endpointsecurity/monitoring-system-events-with-endpoint-security.md |
| [D-ent] | https://developer.apple.com/documentation/bundleresources/entitlements/com.apple.developer.endpoint-security.client.md |
| [D-tn3125] | https://developer.apple.com/documentation/technotes/tn3125-inside-code-signing-provisioning-profiles.md （修订记录最新 2024-02-06；「Entitlements on macOS」「Profile location」两节） |
| [D-daemon] | https://developer.apple.com/documentation/xcode/signing-a-daemon-with-a-restricted-entitlement.md |
| [D-mc] | https://developer.apple.com/help/account/reference/provisioning-with-managed-capabilities （HTML） |
| [D-sc] | https://developer.apple.com/help/account/reference/supported-capabilities-macos （HTML；表格勾选未渲染） |
| [D-sysext] | https://developer.apple.com/system-extensions/ （「Request an Entitlement」；表单 https://developer.apple.com/contact/request/system-extension/ 需登录，未访问） |

WWDC（页面内嵌 transcript）：

| 键 | URL |
| --- | --- |
| [W20] | https://developer.apple.com/videos/play/wwdc2020/10159/ （Build an Endpoint Security app） |
| [W22] | https://developer.apple.com/videos/play/wwdc2022/110345/ （What's new in Endpoint Security） |
| [W19] | https://developer.apple.com/videos/play/wwdc2019/702/ （System Extensions and DriverKit；无 ES 性能内容） |

Apple Developer Forums（只引用 Apple Staff 回复；日期为页面所示）：

| 键 | URL | Apple 员工与日期 |
| --- | --- | --- |
| [F832204] | https://developer.apple.com/forums/thread/832204 | Kevin Elliott（DTS）、Security Engineer，2026-06 |
| [F845950] | https://developer.apple.com/forums/thread/845950 | Kevin Elliott、Quinn（DTS），2026-09 |
| [F845644] | https://developer.apple.com/forums/thread/845644 | Kevin Elliott、Quinn，2026-09（accepted answerId 905537022） |
| [F848882] | https://developer.apple.com/forums/thread/848882 | Kevin Elliott、Quinn，2026-09 至「3w」 |
| [F850253] | https://developer.apple.com/forums/thread/850253 | Kevin Elliott，「3w」 |
| [F852760] | https://developer.apple.com/forums/thread/852760 | Kevin Elliott，「1w」 |
| [F851230] | https://developer.apple.com/forums/thread/851230 | Kevin Elliott，「2w」「1w」 |
| [F853203] | https://developer.apple.com/forums/thread/853203 | Quinn「4d」、Kevin Elliott「23h」 |
| [F842442] | https://developer.apple.com/forums/thread/842442 | Quinn，2026-08（「added in macOS 27 beta」） |
| [F777509] | https://developer.apple.com/forums/thread/777509 | Quinn，2025-03、2026-09、「3w」 |
| [F841639] | https://developer.apple.com/forums/thread/841639 | Quinn，2026-08 |
| [F736042] | https://developer.apple.com/forums/thread/736042 | Quinn，2023-08（周期个案为非 Apple 用户所述） |
| [F849235] | https://developer.apple.com/forums/tags/endpointsecurity 列表所示 thread 849235 | 零回复，未展开 |

参考项目与 Tauri（浅克隆或 raw 获取，只 grep，不执行）：

| 键 | 位置 |
| --- | --- |
| [R-codex] | https://github.com/openai/codex/tree/rust-v0.166.0 （commit `6ff1e1ca3b30fc8b914720681fcf5fe62e95f856`）：`codex-rs/cli/src/doctor/security.rs`、`codex-rs/sandboxing/src/seatbelt.rs` |
| [R-srt] | https://github.com/anthropic-experimental/sandbox-runtime/tree/v0.0.81 （commit `c40cf14a65d025e3cd27f071f13a73c12b3b1f92`）：`src/sandbox/macos-sandbox-utils.ts` |
| [R-oc] | https://github.com/sst/opencode/tree/v2.2.5 （commit `9bbb8ce18c80f099e0e448775f59d965ead40a21`） |
| [T-bundle] | https://github.com/tauri-apps/tauri-docs/blob/ec113a503f1c195e3ccfda705f3f5cfe608093bd/src/content/docs/distribute/macos-application-bundle.mdx （193–213） |
| [T-sign] | https://github.com/tauri-apps/tauri-docs/blob/ec113a503f1c195e3ccfda705f3f5cfe608093bd/src/content/docs/distribute/Sign/macos.mdx （184） |
