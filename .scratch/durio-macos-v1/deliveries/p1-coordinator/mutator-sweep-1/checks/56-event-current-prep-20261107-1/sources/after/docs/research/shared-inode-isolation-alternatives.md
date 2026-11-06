# 共享 inode（hardlink 别名）绕过执行边界的替代机制研究

研究日期：**2026-11-01（Asia/Shanghai）**。状态：只读研究加会话临时目录内的可丢弃实验，回答重开的路线票 [macOS 初版采用哪条执行隔离路线及支持矩阵？](../../.scratch/durio-macos-v1/issues/25-isolation-route.md) 在 [文件门控失败报告](../../.scratch/durio-macos-v1/prototypes/29-isolation-boundary/REPORT.md) 之后提出的问题：在保留真实 Workspace 直写、允许外部并发编辑、禁区实际资源不可访问三个契约的条件下，如何补足共享 inode 的强制隔离。**本报告不选型、不改决议、不降低禁区契约**；取舍留给路线票的 HITL 讨论。

做过的事：重读原型 29 的 profile、脚本与报告；核对本机 macOS 27.2（26B123）arm64 的 `link(2)`、`diskutil(8)`、`hdiutil(1)` 手册，SDK 27.2 的 EndpointSecurity 头文件（`usr/include/EndpointSecurity/`）与 FSKit 头文件，系统自带 Seatbelt profile 中实际出现的过滤器；在会话临时目录做两项可丢弃实验（跨卷 `ln`、用户态挂载稀疏 APFS 镜像后跨卷 `ln`）；抓取 Apple 的 entitlement 页、`es_new_descendants_client` 函数页、System Extensions 页和一条开发者论坛线程；检索 pnpm 文档。没做的事：没有改变系统配置、没有创建 APFS 卷、没有安装或签名任何东西、没有申请 entitlement、没有运行 Provider、没有读取真实凭证；镜像已卸载，残留文件只在会话临时目录。

证据标记：

- **事实**：第一方文档、头文件、手册原文。
- **本机观察**：本机命令或实验输出，限本机版本与观察时刻。
- **推论**：由事实与已定决议推出，未经原型。
- **未知**：没有第一方原文，或必须做受控实验才能确认。

## 1. 失败证据的精确含义

- **本机观察（原型 29）**：profile 对禁区目录写 `(deny file-read* file-write* (subpath …))`、对 Workspace 写 `(allow file-read* file-write* (subpath …))`。经 Workspace 内 hardlink 路径读写禁区 inode 成功；直接路径与 symlink 被拒；边界内用 `ln` 把禁区文件链接到 Workspace 被拒（EPERM）；边界内进程运行后由外部加入别名，仍可读写。
- **推论**：Seatbelt 文件规则按本次查找解析出的路径判定，不看同一 vnode 的其他名字；对 hardlink，解析出的路径就是别名路径，只命中获准前缀。Apple 没有 profile 语言文档，这是 27.2 上的观察，不是契约。
- **本机观察**：`/System/Library/Sandbox/Profiles/` 下 553 份 `.sb` 中出现的过滤器为 `extension`、`vnode-type`、`xattr`（匹配 xattr 名）、`require-entitlement`、`file-mode`、`device-conforms-to`、`storage-class`、`filesystem-name`；没有按 inode 或文件身份的过滤器。`file-mode` 按权限位匹配、按 inode 生效，但 Workspace 内的 0600 文件会被误拒、禁区内的 0644 文件会被误放，表达不了禁区。
- **事实（`link(2)`，本机手册）**：`[EXDEV] The link named by path2 and the file named by path1 are on different file systems`；`[EPERM]` 只针对 path1 是目录；没有按所有者限制 link 的条款。
- **推论（谁能制造别名）**：边界内进程不能（已证）。别名只能来自边界外、以用户身份运行的主体：用户本人；用户的其他工具；在 durio 之外运行过的项目代码（此时它已拥有用户全部权限）；durio 宿主自身（设计上禁止跨区 hardlink）；已被攻破的用户会话（超出安全票的可信基础）。每种机制的残余风险都取决于对「外部别名制造者」的威胁模型，这是待 HITL 裁定的前提（第 6 节 Q1）。

## 2. 禁区与别名载体

禁区（安全票与持久化票所定）与所在文件系统。本机观察：下列位置全部在数据卷 `/System/Volumes/Data`（`disk3s1`）。

| 禁区 | 位置 | durio 能否迁移 |
| --- | --- | --- |
| 应用数据区（核心库、Blob 库、索引库、Provider 私有区、备份、账本、日志） | `~/Library/Application Support/<identifier>/` | 能，但持久化票已定「固定、不可配置」 |
| 宿主凭证库 `~/Library/Keychains` 与 securityd 类服务 | 数据卷 | 不能 |
| durio 控制 socket | 应用数据区 `run/` | 能；且 profile 已拒全部 Unix socket，与文件别名无关 |
| 真实 HOME 其余部分（`~/.ssh`、`~/.aws`、`~/.config/gh`、shell rc 等） | 数据卷 | 不能 |
| 其他 Workspace | 用户选择 | 不能 |

别名载体指边界内进程被授予的任何可读路径：别名放进去就能读。

| 载体 | 授权 | 谁能在其中放置别名 |
| --- | --- | --- |
| Workspace，登记的 gitdir／commondir／alternates | 读写 | 用户、用户工具、在外部运行过的项目代码 |
| 执行侧数据区（替代 HOME、TMPDIR、缓存）、边界内 Provider 私有目录、Evals 与多 Agent 临时副本 | 读写 | 同上（若与禁区同卷） |
| 登记的只读工具链资源（`/opt/homebrew`、`~/.nvm` 等；本机均为用户所有、无需管理员即可写） | 只读 | 任何以用户身份运行的进程 |
| durio.app 自身（`/Applications`，用户所有） | 只读 | 同上 |
| 系统路径（`/usr`、`/bin`、`/System`，密封系统卷） | 只读 | 无。本机观察：`ln /usr/bin/true <数据卷目录>` 返回 EPERM |
| `/private/tmp`（sticky，所有本机用户可写） | 若授予 | 任何本机用户 |

**推论**：凡与禁区同一文件系统、且可被外部主体写入的授权路径都是别名载体。可写授权是最常见的载体，只读工具链是最难消除的载体。`/private/tmp` 不应授予；TMPDIR 指向执行侧数据区已决。

## 3. 候选机制

### 3.1 V：卷拓扑分离（执行卷）

核心：hardlink 不能跨文件系统（事实，EXDEV）。把边界内进程的全部可写授权路径放在不含禁区 inode 的文件系统（下称执行卷）上，禁区留在数据卷。于是 Workspace、执行侧数据区、Provider 私有目录、临时副本内不可能存在指向禁区 inode 的 hardlink。这是内核构造性保证，不依赖 Seatbelt 规则，不新增可信组件，不新增弃用 API。

**本机观察**（临时目录实验，已清理）：

- `hdiutil create -size 64m -type SPARSE -fs APFS` 加 `hdiutil attach -nobrowse -owners on -mountpoint <用户目录>`：uid 501、无管理员授权即成功；挂载后设备号 16777239，数据卷为 16777230。
- 数据卷文件向镜像卷 `ln`：`Cross-device link`（EXDEV）。`ln -s`：成功且可读，但 symlink 由 Seatbelt 按目标路径判定，原型已证可拒。镜像卷内 hardlink：成功（nlink 2）。`cp -c` 跨卷：退出 0；克隆或复制都是不同 inode，未核对实际方式。
- `stat(2)` 的 `st_dev` 在系统卷与数据卷（同一卷组）上报同一值：`/`、`/usr/bin/true`、`~` 都是 16777230；`statfs`（`df`）则区分 `disk3s3s1` 与 `disk3s1`。**推论**：判定「同一文件系统」要用 `statfs` 的挂载身份，不能只比 `st_dev`；更可靠的做法是把它并入隔离自检的阳性与阴性对照：从数据卷探针文件向 Workspace `link()` 必须返回 EXDEV。

执行卷的三种形态：

- **V1 启动容器内新增 APFS 卷**：共享容器空间，原生性能，Time Machine、Spotlight、FSEvents 常规。事实（`diskutil(8)`）：`apfs addVolume` 「Ownership of the affected disks is required」，自定义挂载点「you must be root」，默认挂载到 `/Volumes/<名>`。**推论**：需用户一次性管理员操作（磁盘工具或 `sudo diskutil`）；durio 只引导与核对，不代做，与部署票「不代装」一致。
- **V2 durio 管理的稀疏镜像**：无需管理员（本机观察）；durio 启动时 attach 到自定义路径。**未知**：构建负载下的性能、崩溃后镜像一致性、稀疏镜像增长与回收、Time Machine 对镜像文件的整体备份、Spotlight。票 30 已证 APFS 镜像上 FSEvents 可用。
- **V3 已有的其他卷**（外接 SSD、其他 APFS 卷）：天然满足。exFAT 没有 hardlink；票 30 记录了 `._*` 伴随事件。

规则与矩阵含义：

- 不变量：Workspace、登记的 Git 目录（含 linked worktree 的主仓库）、执行侧数据区、边界内 Provider 私有目录、Evals 与多 Agent 临时副本全部位于执行卷；durio 不在执行卷放任何禁区数据。应用数据区仍固定在数据卷，但其中供边界内 Provider 写入的私有目录须迁到执行卷，这需要向持久化票追加澄清。
- 同卷 Workspace（如 `~/code/foo`）：要么拒绝作为可执行 Workspace，要么以显式矩阵条目「同卷：hardlink 别名不在强制范围（检测模式）」接受。后者是可见的契约收窄，须用户裁定。
- 残余：只读工具链资源与 durio.app 在数据卷且用户可写，外部主体仍可在其中植入别名（第 2 节）；执行卷内不同 Workspace 之间的别名仍可能（Tier 2）。

代价：项目须迁到执行卷（路径变化、一次性迁移）；linked worktree 的主仓库同迁；事实（pnpm 文档）：store 与项目不在同一磁盘时 pnpm 回退为复制，但 HOME 已替换、store 会随执行侧数据区落在执行卷；`git clone --local` 跨卷改为复制。

与既有决议：不冲突。需澄清持久化票（Provider 私有区拓扑）、工作台票（登记规则增加卷检查，复用「卷未挂载」状态）、部署票（执行侧数据区位置、启动序列增加执行卷挂载核对）。

### 3.2 E′：Endpoint Security descendants client（macOS 27.0 起）

**事实**（SDK 27.2 `usr/include/EndpointSecurity/ESClient.h:798–830`）：`es_new_descendants_client`，`API_AVAILABLE(macos(27.0))`。「receives notify events for the calling process and auth+notify events for its descendant processes (the entire subtree rooted at the calling process)… All other processes are invisible」。「Requires the com.apple.developer.endpoint-security.client entitlement」「Does NOT require root privilege」「Does NOT require TCC approval」。「The caller and its descendants can't execute setuid/setgid binaries unless the caller has an effective uid of 0」。`es_set_deadline_min_milliseconds` 仅对 descendants client 可用，`max` 对所有 client 可用（均 27.0）。

**事实**（`ESTypes.h`、`ESMessage.h`、`ESMessageCore.h`）：AUTH 事件包括 `OPEN`（用 `es_respond_flags_result` 按打开标志授权；缓存键为「进程可执行文件，被打开文件」）、`LINK`（`source`、`target_dir`、`target_filename`，不支持缓存）、`RENAME`、`CLONE`、`COPYFILE`、`EXCHANGEDATA`、`CREATE`、`UNLINK`、`MOUNT`。`es_file_t` 含 `path` 与 `struct stat stat`，即授权时可得 dev、ino、nlink、uid、mode。

**事实**（Apple 文档与论坛）：entitlement 页「You must request this entitlement from Apple」；函数页可用性「macOS: 27.0.0 -」；2026-06 论坛线程中 Apple Security Engineer：「The primary use case we envision for this is agents. es_new_descendants_client() is effectively a new feature for creating dynamic sandboxes」；DTS：「The entitlement isn't restricted to system extensions and never has been」「most ES clients are actually just LaunchDaemons」「no issue with attaching it to an agent or helper tool」。另有论坛个案称申请耗时数月以上（非官方；研究票 35 未找到「13 个月」的出处）；没有官方时限与准入标准。

**推论（设计）**：执行监督器作为子树根创建 descendants client；对 `AUTH_OPEN` 按被打开 inode 判定，`st_nlink > 1` 且不能证明所有名字都在授权范围内即拒绝，或直接按禁区 inode 集合拒绝；对 `AUTH_LINK`、`RENAME`、`CLONE`、`EXCHANGEDATA` 补按 inode 的规则。判定对象是 inode 而非路径，因此对所有载体（含只读工具链与 durio.app）同样有效，也不受外部运行时植入影响。Seatbelt 继续负责网络、mach 与进程规则，两者叠加。

**未知**：Apple 是否向 coding agent 桌面应用批准该 entitlement及周期；Developer ID 分发下受限 entitlement 的 provisioning profile 嵌入要求（交签名票）；client 崩溃或断开时在途 AUTH 的处理（论坛无答复）；构建类负载下每次 open 经用户态授权的性能与 deadline；与 `sandbox-exec` 子进程的叠加行为。全部需原型。

与既有决议：不是守护进程或系统扩展，不与部署票冲突；只支持 27.0 起，与矩阵一致。

### 3.3 U：执行身份分离（专用服务用户）

**推论**：DAC 按 inode 生效，0600 与 0700 对象对其他 uid 不可读，与路径无关。**本机观察**：`~` 为 `drwxr-x---+`；`~/Library`、`~/.ssh`、`~/Desktop` 为 700；`/opt/homebrew` 为 755、用户所有。

代价：需一次性管理员安装（隐藏用户加以该用户运行的监督器守护进程），与部署票「不安装 LaunchAgent 或守护进程」以及「不提权」姿态冲突；服务用户不能遍历 750 的 HOME，Workspace 仍须迁出 HOME，等于叠加 V；Workspace 内文件所有者混合，需继承 ACL，`git`、`rm -rf`、编辑器行为待验；执行侧数据区须移出 `~/Library`；卸载清理。残余：HOME 内 644 的含密文件只有路径保护。

判断：能关闭 Tier 1 的全部载体，但代价与冲突最大；作为 E′ 不可得时的后备记录。

### 3.4 F：FSKit 中介卷（macOS 26 与 27）

**事实**（SDK 27.2 FSKit 头文件）：`FSPathURLResource`（macOS 26.0）「A resource that represents a path in the system file space」，`initWithURL:writable:`；`FSClient.mountSingleVolumeForResource:`（macOS 27.0）需 `com.apple.developer.fskit.mount` entitlement，「The system mounts the volume within the /Volumes/ directory」「The caller can only mount modules that are visible to them」。论坛个案（2025-09，预发布，经搜索摘要、未直接抓取）：路径资源可用 `mount` 命令挂载；CPU 占用 100% 到 150%，对比 macFUSE 40%。

**推论**：durio 扩展把 Workspace 以 `/Volumes/<ws>` 暴露给边界内进程，每次 open 后对后端 fd 做 `fstat`，拒绝 nlink 大于 1 且不能证明在范围内的 inode；作为独立文件系统天然阻断跨卷 hardlink。

代价与未知：路径不透明（与 VM 共享目录同类问题）、性能、mmap、锁与 FSEvents 语义、扩展启用流程、`fskit.mount` entitlement 是否受限、V3 API 新。判断：不建议初版；记录。

### 3.5 D：检测与反应（非强制）

设计：复用工作台票的常开监听，对 create 与 rename 事件做 `stat` 检查 `st_nlink`；登记时与定期对 Workspace、执行侧数据区、只读工具链资源扫描；发现别名即 unlink Workspace 侧名字（原 inode 不受影响）、停止相关 Run、显示未决。

**推论**：从创建到反应有窗口，已打开的 fd 不受影响，不能单独满足组 2 门控；但对 V 留下的只读载体与 Tier 2 提供可见性。成本：`stat` 逐文件廉价，大型 `node_modules` 的全量扫描需预算，交质量票。

### 3.6 VM 再评估

**推论**：virtiofs 宿主端按共享根内的名字打开文件，共享目录内的别名同样指向禁区 inode（未验证）。VM 不是 hardlink 的修复，除非共享目录本身位于执行卷，即仍是 V。VM 维持原来基于其他理由的后备地位。

### 3.7 Seatbelt 内部选项（已排除）

没有 inode 过滤器；`file-mode` 不可用（第 1 节）；显式 deny 原路径无效（已证）；`sandbox_init` 不可嵌套。

## 4. 组合与残余

| 组合 | Workspace 与可写区内别名 | 只读工具链与 durio.app 内别名 | 其他 Workspace | 新增可信组件 | 外部审批或权限 |
| --- | --- | --- | --- | --- | --- |
| V | 关（构造性） | 开 | 开 | 无 | V1 需用户一次管理员操作 |
| V 加 D | 关 | 检测 | 检测 | 无 | 同上 |
| E′ 叠加 Seatbelt | 关 | 关 | 关 | 监督器内 ES client | entitlement 申请 |
| V 加 D 加 E′ | 关 | 关 | 关 | 同上 | entitlement 申请 |
| U（须叠加 V） | 关 | 关（0600 与 0700） | 部分 | 守护进程加隐藏用户 | 管理员安装 |
| F | 关 | 关 | 关 | FSKit 扩展 | `fskit.mount` entitlement 未知 |
| D 单独 | 检测 | 检测 | 检测 | 无 | 无 |

## 5. 对现有决议的影响（裁定后处理）

- 持久化票 19：边界内 Provider 私有目录与 Evals 副本的存放卷。
- 工作台票 22：Workspace 登记增加卷检查；复用「卷未挂载」。
- 部署票 21：执行侧数据区位置；启动序列增加执行卷挂载核对；若选 E′，签名票 32 增加 entitlement 与 provisioning。
- 安全票 08：若裁定分层禁区或威胁模型，验收场景「脚本通过 hardlink 访问禁区」按裁定改写。
- ADR 0002：裁定后追加修订或新建 ADR。

## 6. 留给 HITL 的取舍

1. 威胁模型与禁区分层：是否把禁区分为 Tier 1（应用数据区、凭证库与 securityd、控制 socket、HOME 内凭证形态路径）与 Tier 2（HOME 其余、其他 Workspace），Tier 1 必须按 inode 强制关闭，Tier 2 允许路径强制加检测。
2. 近期路线：是否以 V 加 D 作为初版严格矩阵的强制不变量，隔离自检增加跨卷 `link()` 返回 EXDEV 的对照。
3. 执行卷形态：V1 默认、V2 备选、V3 直接接受，V2 是否进矩阵由原型决定。
4. 同卷 Workspace：拒绝执行并引导迁移，还是提供显式「检测模式」矩阵条目。
5. 只读载体残余：是否接受为初版已知残余，并以 D 扫描加登记时披露处理。
6. E′：是否立即申请 entitlement，并开研究与原型核对 provisioning、崩溃语义与性能。
7. U、F、VM 的定位。
8. 结案方式：候选路线修订后结案并新建原型票，还是保持 open 等待原型。

## 来源索引

| 编号 | 来源 |
| --- | --- |
| [L1] | 本机 `link(2)` 手册 ERRORS（EXDEV、EPERM） |
| [L2] | 本机 `diskutil(8)` 手册 `apfs addVolume`；`hdiutil(1)` attach 选项 |
| [L3] | 原型 29 的 [REPORT.md](../../.scratch/durio-macos-v1/prototypes/29-isolation-boundary/REPORT.md) 与 `experiments/runs/file-gate-6abSfv/explicit_deny.sb` |
| [L4] | `/System/Library/Sandbox/Profiles/*.sb` 过滤器统计（本机） |
| [ES1] | SDK 27.2 `usr/include/EndpointSecurity/ESClient.h`：`es_new_client` 735–780，`es_new_descendants_client` 798–830，deadline 880–950 |
| [ES2] | `ESTypes.h` 事件枚举；`ESMessage.h` `es_event_link_t` 393–398、`es_event_open_t` 309–313；`ESMessageCore.h` `es_file_t` 29–33 |
| [ES3] | https://developer.apple.com/documentation/bundleresources/entitlements/com.apple.developer.endpoint-security.client |
| [ES4] | https://developer.apple.com/documentation/endpointsecurity/es_new_descendants_client(_:_:) |
| [ES5] | https://developer.apple.com/system-extensions/ （Request an Entitlement） |
| [ES6] | https://developer.apple.com/forums/thread/832204 （2026-06，DTS 与 Security Engineer 回复） |
| [ES7] | https://developer.apple.com/forums/thread/736042 （申请周期个案，非官方） |
| [FS1] | SDK 27.2 `FSKit.framework/Headers/FSResource.h`（`FSPathURLResource` 410–430）、`FSClient.h`（36–53）、`FSKitDefines.h`（V1 为 15.4、V2 为 26.0、V3 为 27.0） |
| [FS2] | https://developer.apple.com/documentation/fskit/fspathurlresource |
| [P1] | https://pnpm.io/npmrc （`package-import-method`；跨盘 store 回退为复制） |
| [X1] | 本机实验记录：会话临时目录 `scratchpad/xdev/`，不入仓库，会随会话清理 |

> 2026-11-01 补记：研究票 35 的报告 `endpoint-security-descendants-client.md` 已核实并修正本文第 3.2 节的三处细节（函数注释行号 798–830、只有 deadline min 限定 descendants client、申请周期个案无「13 个月」出处），并补充 client 消失即 fail open、AUTH_OPEN 缓存为跨 client 全局缓存、受限 entitlement 须嵌入 provisioning profile 等事实；本文其余结论不变。
