# 执行隔离参考：Codex、Claude Code、OpenCode、Pi 的 macOS 隔离实现与 Provider 委派接缝

观察日期：**2026-10-31（Asia/Shanghai）**，抓取时间 UTC 14:45–15:15（当地 22:45–23:15）。状态：只读研究报告，供 [macOS 初版采用哪条执行隔离路线及支持矩阵？](../../.scratch/durio-macos-v1/issues/25-isolation-route.md) 使用；**不选型**，不构成支持矩阵或准入结论。未安装软件，未启动 sandbox／VM／Network Extension，未读取凭证，未运行任何参考项目。

存放说明：写在主工作树 `/Users/nineofour/Durio-desktop`（branch `main`）的 `docs/research/`，**未提交、未推送**。克隆的源码和抓取的页面放在会话临时目录 `/private/tmp/claude-501/-Users-nineofour-Durio-desktop/483ee88d-c3ca-4930-959c-28b90ee71c05/scratchpad/`（`src/`、`web/`），不属于仓库资产，会随会话清理。Apple 平台机制（App Sandbox、XPC、VZ 共享目录、vmnet、Network Extension）的第一方事实见既有报告 [macOS 执行隔离机制研究](macos-execution-isolation.md)，本文不重复，只补参考项目实现、Provider 接缝和 Apple 的两个具体问题。

## 版本锚点

| 对象                                 | 固定基线                                                                                                                                                                                                                                                                      | 获取方式                                                                                                                                                                                                                   |
| ------------------------------------ | ----------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | -------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| OpenAI Codex                         | tag `rust-v0.166.0`，commit `6ff1e1ca3b30fc8b914720681fcf5fe62e95f856`（2026-10-29）                                                                                                                                                                                          | blobless 克隆后检出 `codex-rs/{sandboxing,protocol,config,core,app-server*,model-provider-info,login}`；所问文件在该版本**均存在**，但 Seatbelt 实现已从 `core/src/seatbelt.rs` 迁到 `codex-rs/sandboxing/src/seatbelt.rs` |
| Codex 官方文档                       | `developers.openai.com/codex/{concepts/sandboxing,agent-approvals-security,config-reference,auth}.md`，滚动版本                                                                                                                                                               | `text/markdown` 原文；仓库内 `docs/sandbox.md` 等只剩指向官网的链接                                                                                                                                                        |
| @anthropic-ai/sandbox-runtime（srt） | tag `v0.0.81`，commit `c40cf14a65d025e3cd27f071f13a73c12b3b1f92`（2026-10-19）；main 当时为 `98a4016d…`                                                                                                                                                                       | 完整克隆 `github.com/anthropics/sandbox-runtime`                                                                                                                                                                           |
| Claude Code 文档                     | `code.claude.com/docs/en/sandboxing.md`，滚动版本，抓取 2026-10-31 14:52 UTC                                                                                                                                                                                                  | Markdown 原文；页面没有版本号，文中引用的行为门槛以“v2.1.xxx 起”标出                                                                                                                                                       |
| OpenCode                             | tag `v2.2.5`，commit `9bbb8ce18c80f099e0e448775f59d965ead40a21`（2026-10-30）；`github.com/sst/opencode` 现重定向到 `anomalyco/opencode`                                                                                                                                      | codeload tarball；读 `SECURITY.md`、v1 文档 `packages/web/src/content/docs/permissions.mdx`、v2 文档 `services/www/src/docs/content/permissions.mdx`                                                                       |
| Pi                                   | tag `v1.4.0`，commit `4a080252f06caf63a525d7873c5d94d3c23887e0`（`git ls-remote` 确认 tag 指向此 commit；`packages/coding-agent/package.json` version 1.4.0）                                                                                                                 | codeload tarball                                                                                                                                                                                                           |
| Apple                                | 本机 `MacOSX27.2.sdk`（SDKSettings Version 27.2）头文件；本机 macOS 27.2（26B123）的 `/Library/Documentation/License.lpdf` 英文版 SLA（文件 mtime 2026-10-23）；`sandbox-exec(1)`（2017-03-09）、`sandbox(7)`（2010-01-29）手册；developer.apple.com Virtualization 文档 JSON | `www.apple.com/legal/sla/` 的 PDF 本次 TLS 连接失败，改用本机随系统安装的 SLA                                                                                                                                              |

证据标记：**事实**＝本次读到的第一方文档或固定版本源码（实现细节可能随版本变化，不是稳定契约）；**推论**＝由事实与 durio 已定策略推出；**未知**＝未找到第一方原文。未使用 Grok 或二手资料。

durio 已定策略（作为推论的对照基准）：真实 Workspace 直接读写；公网默认开放、本机／内网／链路本地默认拒绝；宿主凭证与 durio 控制数据是项目脚本禁区；后代进程与权限撤销受同一边界约束；Provider 原生工具执行也须满足同一边界。

---

## 1. OpenAI Codex（rust-v0.166.0）

### 1a. macOS Seatbelt profile

| #   | 事实                                                                                                                                                                                                                                                                                                                                                                                                | 来源                                                         |
| --- | --------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | ------------------------------------------------------------ |
| 1   | profile 由三份 `.sbpl` 常量加动态生成段拼成：`seatbelt_base_policy.sbpl`、`seatbelt_network_policy.sbpl`、`seatbelt_preferences_policy.sbpl`（仅全盘可读时）、`seatbelt_read_only_platform_defaults.sbpl`（仅受限读启用 platform defaults 时），由 `create_seatbelt_command_args_with_profile` 组装                                                                                                 | [C-seatbelt] L21–27、L878–1115                               |
| 2   | **默认 deny**：`(deny default)`，注释写明参考 Chrome 的 sandbox policy                                                                                                                                                                                                                                                                                                                              | [C-base] L7–8                                                |
| 3   | 进程：`(allow process-exec)`、`(allow process-fork)`、`(allow signal (target same-sandbox))`、`(allow process-info* (target same-sandbox))`；注释 “child processes inherit the policy of their parent”                                                                                                                                                                                              | [C-base] L10–16                                              |
| 4   | sysctl：只读白名单（`hw.*`、`kern.osversion`、`kern.proc.pid.` 前缀、`net.routetable.` 前缀等）；额外 `(allow sysctl-write (sysctl-name "kern.grade_cputype"))` 供 Java                                                                                                                                                                                                                             | [C-base] L24–82                                              |
| 5   | mach-lookup（基础）：仅 `com.apple.system.opendirectoryd.libinfo`、`com.apple.PowerManagement.control`；开网时再加 `com.apple.bsd.dirhelper`、`opendirectoryd.membership`、`SecurityServer`、`networkd`、`ocspd`、`trustd.agent`、`SystemConfiguration.DNSConfiguration`、`SystemConfiguration.configd`；末尾统一追加 `(deny mach-lookup (xpc-service-name-prefix ""))`                             | [C-base] L89–105；[C-net] L13–27；[C-seatbelt] L1065         |
| 6   | 其他放行：`ipc-posix-sem`、OpenMP 命名的 shm、`pseudo-tty`、`/dev/ptmx`、`/dev/ttys*`、`/dev/null` 写                                                                                                                                                                                                                                                                                               | [C-base] L18–21、L94–116                                     |
| 7   | **file-read**：策略为全盘可读时直接 `(allow file-read*)`（有 deny-read 根时改为 `/` 子路径减去排除项）；否则按 readable roots 逐个 `subpath` 放行                                                                                                                                                                                                                                                   | [C-seatbelt] L980–1030                                       |
| 8   | `workspace-write` 的读写根：Root 只读（即全盘可读）＋项目根（cwd）可写＋`/tmp`（除非 `exclude_slash_tmp`）＋`$TMPDIR`（除非 `exclude_tmpdir_env_var`）＋显式 `writable_roots`；源码与 profile 中**未见** `~/.cache` 或其他 HOME 子目录的默认写权限                                                                                                                                                  | [C-perm] L819–870；[C-proto] L1260–1278                      |
| 9   | Process profile 还隐式加入 `/private/tmp`、`/private/var/tmp` 作为 scratch 读写根，但扣除项目元数据和显式只读项                                                                                                                                                                                                                                                                                     | [C-scratch] L35–59                                           |
| 10  | **`.git` 禁写**：`PROTECTED_METADATA_PATH_NAMES = [".git", ".agents", ".codex", ".aws"]`；`workspace_write` 对项目根追加这四项的默认只读子路径；profile 中以 `(require-not (literal …))`、`(require-not (subpath …))` 及 `(require-not (regex #"^<root>/.git(/.*)?$"))` 排除，并对可写根本身和只读子路径的祖先目录加 `(deny file-write-unlink … (vnode-type DIRECTORY))` 防重命名绕过               | [C-perm] L40–51、L860–863；[C-seatbelt] L520–590、L1066–1076 |
| 11  | 受限写时还加 `(deny system-fcntl (fcntl-command 80 110))`（注释：这两个 fcntl 可经只读 fd 改文件）；并对 app-server daemon socket 目录加保护段                                                                                                                                                                                                                                                      | [C-seatbelt] L1056–1063、L1078–1083                          |
| 12  | **网络**：`network_access=false` 且无代理配置时网络段为空串（deny default 生效，全禁）；`network_access=true` 且无代理时为 `(allow network-outbound)\n(allow network-inbound)` 加 network／TLS 段——**不区分公网与本机／内网**；有代理环境变量或 managed network 时改为只放行 `(allow network-outbound (remote ip "localhost:{port}"))` 到 loopback 代理端口，代理配置无法解析时 fail closed（空串） | [C-seatbelt] L319–380                                        |
| 13  | Unix socket：默认 `Restricted { allowed: [] }`；放行时用 `(allow network-outbound (remote unix-socket (subpath (param …))))`                                                                                                                                                                                                                                                                        | [C-seatbelt] L114–130、L270–305                              |

### 1b. 启动方式与嵌套

| #   | 事实                                                                                                                                                                     | 来源                                                           |
| --- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------ | -------------------------------------------------------------- |
| 1   | 用 **`/usr/bin/sandbox-exec` 命令行**，不用 `sandbox_init` API；常量注释：只认 `/usr/bin` 下的 sandbox-exec 以防 PATH 注入                                               | [C-seatbelt] L58–62；[C-manager] L437–471                      |
| 2   | 参数形如 `sandbox-exec -p <full_policy> -DREADABLE_ROOT_0=… -DWRITABLE_ROOT_0=… -- <command>`，路径通过 `-D` 参数传入、profile 中 `(param "…")` 引用                     | [C-seatbelt] L1095–1106                                        |
| 3   | 官方文档：“macOS uses Seatbelt policies and runs commands using `sandbox-exec` with a profile (`-p`)”                                                                    | [C-doc-sec] L428                                               |
| 4   | 嵌套：仓库 Bazel 文档写 “the test itself uses Seatbelt (the sandbox does as well, and it cannot be nested)”；子进程环境注入 `CODEX_SANDBOX=seatbelt`，测试见到该值即跳过 | [C-bazel] L168–170；[C-sbx-mod] L178–181；[C-test-exec] L19–20 |
| 5   | 运行时**未找到**“检测到已在 sandbox 内就降级／报错”的专门处理；文档对容器场景的建议是外层已是边界时用 `danger-full-access`，避免第二层沙箱                               | [C-doc-sec] L451–469                                           |

### 1c. SandboxPolicy 变体与 app-server 入口

| #   | 事实                                                                                                                                                                                                        | 来源                                               |
| --- | ----------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | -------------------------------------------------- |
| 1   | `DangerFullAccess`：“No restrictions whatsoever. Use with caution.”                                                                                                                                         | [C-proto] L1232–1234                               |
| 2   | `ExternalSandbox { network_access }`：“Indicates the process is already in an external sandbox. Allows full disk access while honoring the provided network setting.” app-server v2 有同名变体（camelCase） | [C-proto] L1245–1252；[C-v2perm] L541–566          |
| 3   | `ExternalSandbox` 不启用平台沙箱：`should_require_platform_sandbox` 对 `FileSystemSandboxKind::ExternalSandbox` 返回 false（仅 managed network requirements 存在时例外）；网络受限时也返回 false            | [C-transform] L646–666                             |
| 4   | `command/exec`：“Execute a standalone command (argv vector) under the server's sandbox.”；参数可带 `sandboxPolicy` 或（实验）`permissionProfile`，二者不可同用                                              | [C-common] L1428–1429；[C-cmdexec] L21–22、L95–108 |
| 5   | `process/spawn`（experimental）：“Spawn a standalone process (argv vector) without a Codex sandbox”，类型注释补充 “on the host where the app server is running”                                             | [C-common] L1453–1455；[C-process] L19–20          |
| 6   | `thread/shellCommand`：“This runs unsandboxed with full access rather than inheriting the thread sandbox policy.”                                                                                           | [C-common] L761；[C-thread] L1197–1203             |

### 1d. shell_environment_policy 默认值

| #   | 事实                                                                                                                                                                                        | 来源                                                  |
| --- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | ----------------------------------------------------- |
| 1   | 未配置时 `inherit = All`、`ignore_default_excludes = true`——即**默认继承全部环境变量，且不过滤** `*KEY*`／`*SECRET*`／`*TOKEN*`                                                             | [C-sep-config] L135–136；[C-types] L207–218、L261–270 |
| 2   | 默认排除模式只在 `ignore_default_excludes=false` 时生效，大小写不敏感：`*KEY*`、`*SECRET*`、`*TOKEN*`                                                                                       | [C-shellenv] L138–145                                 |
| 3   | 与上述无关、总会剔除的少量内部变量 `NON_INHERITABLE_ENV_VARS`（如 `CODEX_EXEC_SERVER_NOISE_AUTH_TOKEN`、`OPENAI_IDENTITY_TOKEN_FILE`）；用户 `set` 也不能恢复                               | [C-shellenv] L13–28、L166–169                         |
| 4   | 官方配置参考：`ignore_default_excludes` “Keep variables containing KEY, SECRET, or TOKEN before other filters run (default: true). Set to false to apply automatic secret-name exclusions.” | [C-doc-cfg] L1232–1236                                |
| 5   | `Core` 模式在 Unix 上只保留 HOME、LOGNAME、PATH、SHELL、USER 等                                                                                                                             | [C-types] L208–210                                    |

### 1e. 自定义 provider 与登录态

| #   | 事实                                                                                                                                                                                                                               | 来源                                                                 |
| --- | ---------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | -------------------------------------------------------------------- |
| 1   | `ModelProviderInfo` 字段含 `base_url`（“Base URL for the provider's OpenAI-compatible API”）、`env_key`、`experimental_bearer_token`、命令式 `auth`、`http_headers`／`env_http_headers`、`requires_openai_auth` 等                 | [C-mpi] L147–243                                                     |
| 2   | `wire_api` 只有 `Responses` 一个变体（默认）；配置 `"chat"` 会报错 “`wire_api = "chat"` is no longer supported”                                                                                                                    | [C-mpi] L108–143；[C-doc-cfg] L1101–1104                             |
| 3   | http over Unix socket 作为 provider 传输：在 `model-provider-info`、`model-provider`、`codex-client`、`codex-api`、`http-client` 源码与配置参考中**未找到**；配置参考中的 `unix_sockets` 项都属于沙箱网络 allowlist                | [C-doc-cfg] L934–971、L1784–1816                                     |
| 4   | `CODEX_HOME` 环境变量覆盖配置目录（须已存在且为目录），否则默认 `~/.codex`                                                                                                                                                         | [C-config] L5247–5257；[C-home] L20–32                               |
| 5   | 凭证存储 `cli_auth_credentials_store`：`file`（默认，`CODEX_HOME/auth.json`）、`keyring`、`auto`、`ephemeral`；文件以 0600 写入                                                                                                    | [C-cfgtypes] L138–148；[C-storage] L162–164、L256–270                |
| 6   | ChatGPT 登录的 token 会在使用中刷新并**重写持久化存储**：`refresh_and_persist_chatgpt_token` → `persist_tokens`（加写锁、重读、校验同一登录后写回）；官方文档 “Codex refreshes tokens automatically during use before they expire” | [C-manager-auth] L1657–1690、L3415–3450；[C-doc-auth] L242–244、L376 |

### 1f. 沙箱拒绝后的行为

| #   | 事实                                                                                                                                                                                                                                                             | 来源                                                         |
| --- | ---------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | ------------------------------------------------------------ |
| 1   | 判定是启发式：非零退出，且输出含 `operation not permitted`、`permission denied`、`read-only file system`、`sandbox` 等关键词；`sandbox_type == None` 时永远不判为沙箱拒绝                                                                                        | [C-denial] L5–19、L45–70                                     |
| 2   | 在 `on-request` 与 `never` 下**不**做“失败后无沙箱重试”：`wants_no_sandbox_approval` 对两者返回 false，编排器注释 “Under `Never` or `OnRequest`, do not retry without sandbox; surface a concise sandbox denial”（受管网络拦截在 on-request 下可单独弹网络审批） | [C-sandboxing] L346–354；[C-orch] L439–461                   |
| 3   | `UnlessTrusted` 或 granular `sandbox_approval=true` 时：向用户发审批，理由固定为 “command failed; retry without sandbox?”，批准后以无沙箱重试                                                                                                                    | [C-orch] L474–580、L641–645                                  |
| 4   | `on-request` 的升级路径是模型主动在工具调用里带 `sandbox_permissions: "require_escalated"`（“for unsandboxed execution”）并附理由，走预先审批                                                                                                                    | [C-shellspec] L232–256；[C-doc-sec-concepts] L252–253        |
| 5   | `ExternalSandbox`：平台沙箱为 None（1c-3），因此不会产生 `SandboxErr::Denied`，也就不会触发上述重试／升级流程；外部沙箱造成的 EPERM 作为普通命令失败返回                                                                                                         | [C-transform] L646–666；[C-denial] L17–19；[C-exec] L828–832 |

### 对 durio 的推论

- **推论：** Codex 的 `workspace-write` 默认全盘可读，`~/.codex/auth.json`、`~/.ssh` 等在 profile 中可读；默认构造未见 deny-read 项。这与“宿主凭证是项目脚本禁区”不一致，若借用其 profile 思路必须补 deny-read。
- **推论：** Seatbelt 的 `network-outbound` 只能表达 `localhost`／`*` 级别的主机（srt 注释同样确认，见 2b），Codex 也只有“全开／全关／只连本机代理”三态。要实现“公网开、本机／内网／链路本地拒”，两家参考实现都把判定放在 profile 外的代理里。
- **推论：** 默认 `inherit=All` 且不过滤 KEY／TOKEN，意味着若 durio 托管 Codex 而不显式设置 `shell_environment_policy`，Provider 宿主环境里的密钥会进入命令环境。
- **推论：** 如果 durio 自己提供外层边界，再让 Codex 用 `externalSandbox`：Codex 不再做 Seatbelt，也不会把拒绝转成审批；拒绝的可见性和审批流程须由 durio 提供。`process/spawn` 与 `thread/shellCommand` 本身就无 Codex 沙箱，durio 须禁止或包到同一边界内。
- **待验证：** 在 durio 已用 Seatbelt 包住 Codex app-server 时，Codex 内部再 `sandbox-exec` 的实际结果（Apple 头文件说已在沙箱中时 `sandbox_init` 返回错误，见 5；Codex 文档说不能嵌套）。`externalSandbox` 下 `apply_patch` 等原生文件工具的写入路径是否全部经过 durio 边界，本次未核实。

---

## 2. Claude Code 沙箱（@anthropic-ai/sandbox-runtime v0.0.81＋官方文档）

### 2a. macOS 机制与 profile

| #   | 事实                                                                                                                                                                                                                                                                                                                                                                                 | 来源                                                                                                                                                          |
| --- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------ | ------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| 1   | macOS 用 `/usr/bin/sandbox-exec -p <profile>` 启动，profile 动态生成                                                                                                                                                                                                                                                                                                                 | [S-mac] L1596–1597；[S-readme] L105–107                                                                                                                       |
| 2   | **默认 deny**：`(deny default (with message "<logTag>"))`；随后 `process-exec`、`process-fork`、`process-info* (target same-sandbox)`、`signal (target same-sandbox)`、`mach-priv-task-port (target same-sandbox)`、`user-preference-read`                                                                                                                                           | [S-mac] L1081–1096                                                                                                                                            |
| 3   | mach-lookup 白名单（无通配）：systemsoundserver、distributed_notifications、fonts、logd、lsd.mapdb、PowerManagement.control、system.logger、notification_center、opendirectoryd.libinfo／membership、bsd.dirhelper、securityd.xpc、coreservices.launchservicesd；`trustd.agent` 仅 `enableWeakerNetworkIsolation`；AppleEvents 相关仅 `allowAppleEvents`；用户可加 `allowMachLookup` | [S-mac] L1098–1143                                                                                                                                            |
| 4   | **读**：默认全允许（deny-then-allow），`denyRead` 再拒、`allowRead` 再放；**写**：默认全拒（allow-only），`denyWrite` 优先于 `allowWrite`                                                                                                                                                                                                                                            | [S-readme] L117–120、L1104–1114；[S-mac] L869–1035                                                                                                            |
| 5   | Claude Code 默认：写＝工作目录＋每用户临时目录（并把 `$TMPDIR` 指向它）＋附加目录；读＝“Most of the machine, including credential files such as `~/.ssh` and `~/.aws/credentials`”；环境变量＝“Inherited from Claude Code, including any secrets in its environment”                                                                                                                 | [CC] L27–32、L243–247、L526–533                                                                                                                               |
| 6   | 强制禁写（mandatory deny）：shell 启动文件、`.gitconfig`、`.gitmodules`、`.vscode/`、`.idea/`、`.claude/commands                                                                                                                                                                                                                                                                     | agents/`、`.git/hooks/`、`.git/config`等；Claude Code 还保护`~/.claude`、`.credentials.json`，以及会把工作目录变成 bare repo 的顶层 `HEAD`／`objects`／`refs` | [S-readme] L1142–1166；[CC] L537–562 |
| 7   | Unix socket：默认全禁；`allowUnixSockets` 按路径 `(allow network-outbound (remote unix-socket (subpath …)))`，`allowAllUnixSockets` 用 `path-regex #"^/"`                                                                                                                                                                                                                            | [S-mac] L1286–1316                                                                                                                                            |
| 8   | HOME 未作特殊处理：读规则对 HOME 无默认拒绝；`permissions.blockReadsOutsideWorkingDirectories` 打开后才去掉 home 等目录的读权限                                                                                                                                                                                                                                                      | [CC] L529–531                                                                                                                                                 |

### 2b. 网络限制

| #   | 事实                                                                                                                                                                                                              | 来源                                                  |
| --- | ----------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | ----------------------------------------------------- |
| 1   | 受限时 profile 不写 `(allow network*)`，只放行到代理端口的 loopback：`(allow network-outbound (remote ip "localhost:${httpProxyPort}"))`（SOCKS 同理）；不受限时 `(allow network*)`                               | [S-mac] L1256–1342                                    |
| 2   | macOS 上 HTTP（CONNECT）代理与 SOCKS5 代理跑在宿主侧，监听 **loopback TCP**（`listen(p, '127.0.0.1')`）；Linux 上走 bind-mount 进沙箱的 Unix socket                                                               | [S-mgr] L1070；[S-readme] L1048–1058                  |
| 3   | 域名判定：`allowedDomains` 支持 `*.example.com` 与可选 `:port`；`deniedDomains` 先判、优先；Claude Code 允许列表初始为空，未列主机按权限模式提示／拒绝                                                            | [S-readme] L458–461；[CC] L572–612                    |
| 4   | **DNS 由宿主侧代理解析**（Node `dns.lookup`）；解析后丢弃 loopback、未指定、链路本地、多播、广播、云元数据地址、本机网卡地址，再连接通过检查的那个地址；**私网段默认不拒**，需 `deniedResolvedAddresses` 自行列出 | [S-guard] L9、L26；[S-readme] L464–470；[CC] L613–619 |
| 5   | 不走代理的程序：直连被 Seatbelt 拒绝；“plain `ssh`, most database drivers … can't connect, even to an allowed host”；UDP、QUIC、ICMP 无法出沙箱                                                                   | [CC] L578–588                                         |
| 6   | Seatbelt 的 host 只接受 `localhost` 或 `*`；`allowLocalBinding` 下 `(remote ip "localhost:*")` 不匹配 `::ffff:127.0.0.1`（源码注释）                                                                              | [S-mac] L1262–1284                                    |

### 2c. 违规检测

| #   | 事实                                                                                                                                                                                                                                | 来源               |
| --- | ----------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | ------------------ |
| 1   | macOS 用 `log stream --predicate '(eventMessage ENDSWITH "<sessionSuffix>")' --style compact` 监听内核 sandbox deny 日志，解析 `Sandbox: … deny` 行写入 violation store；固定过滤 `mDNSResponder`、`diagnosticd`、`analyticsd` 噪声 | [S-mac] L1640–1695 |
| 2   | README 自述 “Violation monitoring: On macOS, tap into the system's sandbox violation log store for real-time alerts”                                                                                                                | [S-readme] L48     |
| 3   | Claude Code 文档：网络被拒时 “Claude Code names the denied host in the command's result”                                                                                                                                            | [CC] L210          |
| 4   | **未知：** 文档未就 log stream 的可靠性（丢失、延迟、归因准确度）作出说明；源码对 `log` 启动失败只写调试日志                                                                                                                        | [S-mac] L1705–1716 |

### 2d. 文档自述的限制与绕过

| #   | 事实                                                                                                                                                                                                         | 来源                  |
| --- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------ | --------------------- |
| 1   | “Sandboxing reduces risk but is not a complete isolation boundary.”                                                                                                                                          | [CC] L1062            |
| 2   | 代理按客户端提供的主机名判定，默认不终止 TLS，可能被 domain fronting 绕过；放行 `github.com` 等宽域名可成外泄通道                                                                                            | [CC] L1066–1070       |
| 3   | `allowUnixSockets`（如 `/var/run/docker.sock`）可导致越权；过宽写权限可导致提权；`allowAppleEvents` “removes code-execution isolation”                                                                       | [CC] L1072–1076       |
| 4   | 沙箱只包 shell 命令：Read／Edit／Write／WebFetch 等内置工具、hooks、本地 MCP、LSP、status line、`apiKeyHelper` 都在沙箱外；`dangerouslyDisableSandbox` 重试可在审批后无沙箱执行；`excludedCommands` 也无沙箱 | [CC] L38–51、L208–226 |
| 5   | `allowLocalBinding` 在 macOS 上允许连接本机任意端口，“which includes every other service listening there”                                                                                                    | [CC] L976–980         |

### 2e. Linux

| #   | 事实                                                                                       | 来源                                  |
| --- | ------------------------------------------------------------------------------------------ | ------------------------------------- |
| 1   | Linux／WSL2 用 bubblewrap，网络命名空间被移除，流量经 bind-mount 的 Unix socket 到宿主代理 | [S-readme] L107、L1056；[CC] L646–650 |

### 对 durio 的推论

- **推论：** srt 的模型（Seatbelt 只允许连 loopback 代理端口，主机名判定与 DNS 都在宿主侧代理）是参考项目中唯一能直接对应“公网开、本机／链路本地拒”的 macOS 实现；但它默认不拒私网段，durio 若要拒内网须显式加入 `10/8`、`172.16/12`、`192.168/16`、`100.64/10`、`fc00::/7` 等，还要处理 NAT64 等变体（README 已列限制）。
- **推论：** srt／Claude Code 默认读全盘且继承全部环境变量，和 durio 的凭证禁区不符；需 deny-read 加环境变量清洗。
- **推论：** 不走代理的 TCP、所有 UDP 在 macOS 上被 Seatbelt 拒绝，这比“公网默认开放”更窄；durio 要决定这类流量是放行还是接受兼容性损失。这属于支持矩阵问题，不在本报告中决定。
- **推论：** log stream 只是诊断信号，判定拒绝不能依赖它。
- **待验证：** srt 在已处于 Seatbelt／App Sandbox 的父进程中能否启动（未找到 macOS 侧嵌套处理，`enableWeakerNestedSandbox` 是 Linux 选项）；srt 作为 durio 组件的许可证与分发方式（本次未读 LICENSE）。

---

## 3. OpenCode（v2.2.5）

| #   | 事实                                                                                                                                                                                                                                                                                     | 来源                       |
| --- | ---------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | -------------------------- |
| 1   | **无 OS 级沙箱**。`SECURITY.md`：“OpenCode does **not** sandbox the agent. The permission system exists as a UX feature … it is not designed to provide security isolation. If you need true isolation, run OpenCode inside a Docker container or VM.”；“Sandbox escapes” 列为不受理范围 | [O-sec] L13–17、L25–30     |
| 2   | 在 v2.2.5 全部 `.ts/.tsx/.go/.rs/.md/.mdx` 中检索 `sandbox-exec`、`seatbelt`、`bwrap`、`bubblewrap`、`landlock`、`sandbox_init`：**无命中**（`sandboxes` 字段是项目工作区记录，与 OS 沙箱无关）                                                                                          | 本地检索 [O-tree]          |
| 3   | v2 权限：有序规则 `{action, resource, effect}`，effect ∈ `allow`／`deny`／`ask`；最后匹配者生效；**无规则匹配时为 `ask`**；多资源操作任一 deny 则拒，否则任一 ask 则问                                                                                                                   | [O-perm2] L5–75            |
| 4   | v2 内置 action：`read`、`edit`、`glob`、`grep`、`shell`、`subagent`、`skill`、`question`、`webfetch`、`websearch`、`external_directory`、MCP 的 `<server>_<tool>`、`execute`（Code Mode）等；shell 按扫描出的子命令逐条匹配                                                              | [O-perm2] L80–110          |
| 5   | v2 默认基线：`{"action":"*","resource":"*","effect":"allow"}`，仅 `*.env`／`*.env.*` 读取为 ask；**`external_directory` 默认允许**，工作区外读写不提示                                                                                                                                   | [O-perm2] “Defaults” 节    |
| 6   | v1 文档（同一 tag 内）：键为 `permission`，按工具名 `bash`／`edit`／`webfetch` 等；默认多数 allow，`doom_loop` 与 `external_directory` 为 ask；`--auto` 自动批准非 deny 请求                                                                                                             | [O-perm1] L13–40、L150–185 |

### 对 durio 的推论

- **推论：** OpenCode 只能提供“审批／策略”层，不提供执行边界；若作为 Provider，durio 的边界必须在 OpenCode 进程外（整进程隔离），或替换其工具执行。本次未核查 OpenCode 是否有工具执行委派接缝（插件 `tool.execute` 钩子等），列为**未知**。

---

## 4. Pi（v1.4.0）

### 4a. 委派接缝

| #   | 事实                                                                                                                                                                                                                                                                                       | 来源                                                                                                |
| --- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------ | --------------------------------------------------------------------------------------------------- |
| 1   | `BashOperations.exec(command, cwd, { onData, signal?, timeout?, env? }) => Promise<{ exitCode: number \| null }>`，注释 “Override these to delegate command execution to remote systems (for example SSH)”                                                                                 | [P-bash] L72–94                                                                                     |
| 2   | `createBashTool(cwd, { operations?, commandPrefix?, shellPath?, exposeSessionEnvironment?, spawnHook? })`；默认本地执行 `env ?? getShellEnv()`，`getShellEnv()` 返回 `{...process.env, PATH}`                                                                                              | [P-bash] L97–125、L215–226；[P-shell] L171–183                                                      |
| 3   | 文件工具都有 operations 接口：`ReadOperations{readFile, access, detectImageMimeType?}`、`WriteOperations{writeFile, mkdir}`、`EditOperations{readFile, writeFile, access}`、`LsOperations{exists, stat, readdir}`、`FindOperations{exists, glob}`、`GrepOperations{isDirectory, readFile}` | [P-read] L48–55；[P-write] L27–32；[P-edit] L83–90；[P-ls] L34–41；[P-find] L52–57；[P-grep] L53–58 |
| 4   | **接缝不完整**：grep 无论是否传自定义 operations，都在本地 `ensureTool("rg")` 后 `spawn(rgPath, …)`，operations 只用于判断目录和读取上下文行；find 只有自定义 `glob` 时才不在本地跑 `fd`；`ensureTool` 在非 offline 模式下找不到工具会下载                                                 | [P-grep] L119–126、L170；[P-find] L113–126、L172–216；[P-tools-mgr] L362–375                        |
| 5   | 整体替换：扩展可 `pi.registerTool({...createXxxTool(cwd), execute})` 覆盖同名内置工具；官方 ssh 示例覆盖 read／write／edit／bash，并以 `user_bash` 事件返回 `operations` 接管用户 `!` 命令；Gondolin 示例覆盖 7 个内置工具并重写 grep 实现                                                 | [P-ssh] L115–140、L203–207；[P-gondolin] L239–315、L443–513；[P-ext] L240、L397                     |
| 6   | SDK：`createAgentSession({ tools?, noTools?: "all"\|"builtin", excludeTools?, customTools?, resourceLoader?, … })`；`noTools:"builtin"` 关闭默认内置工具但保留扩展／自定义工具；SDK 会话**不**自动加载 codemode、tool_search、MCP 内置扩展                                                 | [P-sdk] L62–94；[P-sdkdoc] L98–116                                                                  |

### 4b. RPC 模式与扩展

| #   | 事实                                                                                                                                                                                                                                      | 来源                                          |
| --- | ----------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | --------------------------------------------- |
| 1   | RPC＝Pi 作为子进程，通过 stdin/stdout JSONL 控制；“Process boundary: Child process”                                                                                                                                                       | [P-rpc] L1–16                                 |
| 2   | 工具在 Pi 子进程内执行；RPC 命令集合（prompt、steer、bash、compact、session 等）**没有**把工具调用交给客户端执行的命令；`bash` 命令也在 Pi 进程内执行并写入上下文。委派只能通过加载到该进程的扩展（`-e`）实现                             | [P-rpc-cmd] 目录 L1–836、L447–511             |
| 3   | 扩展禁用：`-ne/--no-extensions` 禁用已发现、已配置和内置扩展，但显式 `-e` 仍加载；设置 `extensions` 中 `-builtin:<name>` 可单独禁用；工具选择 `--tools`、`--exclude-tools`、`--no-builtin-tools`、`--no-tools`；`--no-mcp`、`--no-skills` | [P-cli] L119–127、L194–202；[P-settings] L163 |
| 4   | 项目资源（`.pi/extensions` 等）受 project trust 控制；RPC 等非交互模式无提示，默认 `ask`／`never` 时跳过；可用 `--no-approve` 明确拒绝                                                                                                    | [P-security] L25–80                           |

### 4c. security.md／containerization.md 要点

| #   | 事实                                                                                                                                                                                                                                                                                                                         | 来源                                           |
| --- | ---------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | ---------------------------------------------- |
| 1   | “Treat model-generated commands and code as untrusted … it does not ask for approval before every tool call. Extensions … run with those same permissions unless an operating-system or virtualization boundary restricts them.”                                                                                             | [P-security] L3                                |
| 2   | 三种运行方式：直接运行；整体在容器／VM／沙箱内（“usually the strongest practical option”）；“Outside the isolated environment, with only its built-in tools running inside … Pi itself and other extensions remain outside the boundary, so this is a narrower form of isolation.”                                           | [P-security] L11–17                            |
| 3   | “Tool-only isolation does not constrain the host Pi process or extension tools that do not use the isolated backend.”                                                                                                                                                                                                        | [P-container] L26                              |
| 4   | Gondolin（tool-only）：“Commands inside the VM inherit the host process environment. Provider keys supplied through environment variables can therefore be visible inside the VM. Do not use this pattern as a credential boundary unless you remove sensitive variables …”；示例 `sanitizeEnv` 只去掉非字符串值，不过滤密钥 | [P-container] L14、L157；[P-gondolin] L315–322 |
| 5   | “Environment variables passed into a container are available to processes inside it.”；Docker Sandboxes 由代理替换真实 provider 凭证                                                                                                                                                                                         | [P-container] L24、L58–70                      |

### 对 durio 的推论

- **推论：** Pi 是参考项目中委派接缝最直接的：用 SDK（`noTools:"builtin"`＋`customTools`）或覆盖同名工具即可把 read／write／edit／ls／bash 送进 durio 边界；grep／find 不能只传 operations，必须整体替换实现，否则 `rg`／`fd` 会在宿主运行，甚至触发下载。
- **推论：** RPC 模式下工具执行在 Pi 子进程，委派必须靠加载到该进程的扩展；`--no-extensions` 不能阻止显式 `-e`，durio 应同时控制启动参数和工具集。
- **推论：** Pi 官方明确把 tool-only 隔离定位为“较窄”的隔离，且环境变量会把 provider key 带进隔离环境；durio 若采用 tool-only 委派，必须自行清洗 `env`（`BashOperations.exec` 已收到 `env` 参数，可在委派实现中替换）。
- **待验证：** Pi 在 SDK 模式下是否还有其他内置路径在宿主执行进程（如 compaction、图片处理、语言服务、`ensureTool` 下载）；本次只核对了上述 7 个工具。

---

## 5. Apple 第一方

| #   | 事实                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                               | 来源                                                              |
| --- | -------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | ----------------------------------------------------------------- |
| 1   | Virtualization framework 有错误码 `VZErrorVirtualMachineLimitExceeded`（macOS 12+）：“An error that indicates an attempt to start a virtual machine (VM) exceeded the limit of the number of running VMs the framework allows … exceed the system's limit on the number of simultaneously running virtual machines.” 头文件和在线文档**都没有给出数字**                                                                                                                                                                                                                                                                                            | [A-vzerror-h] L42–45；[A-vzerror-doc]                             |
| 2   | 在 Virtualization 文档（`VZError.Code.virtualMachineLimitExceeded`、`VZVirtualMachine`、`VZMacOSBootLoader`、示例 “Running macOS in a virtual machine on Apple silicon”）中**未找到**“最多 2 个 macOS VM”的表述。“2” 这个数出现在 macOS 软件许可协议：本机 macOS 27.2 的 SLA 2B(iii) 允许 “to install, use and run up to two (2) additional copies or instances of the Apple Software … within virtual operating system environments on each Apple-branded computer …”，限于开发、测试、macOS Server 或个人非商业用途；同协议禁止将虚拟实例用于 “service bureau, time-sharing, terminal sharing, relay service or other similar types of services” | [A-sla] 第 53、55 行（HTML 去标签后）                             |
| 3   | 因此：**是否由框架在技术上强制“同时最多 2 个 macOS VM”，Apple 第一方文档未说明＝未知**；可确认的只有“存在系统上限”（无数值）和“许可协议限 2 个额外实例”。                                                                                                                                                                                                                                                                                                                                                                                                                                                                                          | 同上                                                              |
| 4   | Seatbelt profile 语言：Apple **无**公开文档。`sandbox-exec(1)` 标为 DEPRECATED，建议改用 App Sandbox，只描述 `-f/-n/-p/-D` 参数；`sandbox(7)` 只说明继承与既有 fd 规则；SDK `sandbox.h` 头部 “This header is deprecated and may be removed in a future release.” srt README 链接的是第三方逆向文档                                                                                                                                                                                                                                                                                                                                                 | [A-man-sbx-exec]；[A-man-sbx7]；[A-sandbox-h] L7；[S-readme] L105 |
| 5   | 嵌套：`sandbox_init` 注释 “If the process is already in a sandbox, the new profile is ignored and sandbox_init() returns an error.”                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                | [A-sandbox-h] L22–27                                              |

### 对 durio 的推论

- **推论：** 若走“每个执行环境一台 macOS VM”，并发上限同时受未公开的框架上限和 SLA 的 2 个额外实例约束；后者是许可条件而不是 API 契约，是否适用于 durio 的使用方式需要法务判断，本报告不作结论。
- **推论：** Seatbelt profile 依赖无文档、已弃用的接口，规则兼容只能靠逐 macOS 版本实测；`sandbox_init` 不能嵌套这一点，意味着 durio 若自己用 Seatbelt 包住 Provider，Provider 内部的 Seatbelt（Codex、srt）可能失效或报错，需原型确认。

---

## 跨项目汇总（事实摘录，非选型）

| 维度                 | Codex 0.166.0                                                  | Claude Code／srt 0.0.81                             | OpenCode 2.2.5 | Pi 1.4.0                                          |
| -------------------- | -------------------------------------------------------------- | --------------------------------------------------- | -------------- | ------------------------------------------------- |
| macOS OS 级沙箱      | Seatbelt，`/usr/bin/sandbox-exec -p`                           | Seatbelt，`/usr/bin/sandbox-exec -p`                | 无             | 无内置；文档推荐整进程容器／VM，或 tool-only 委派 |
| profile 默认         | `deny default`                                                 | `deny default`                                      | —              | —                                                 |
| 默认读               | `workspace-write` 全盘可读                                     | 全盘可读（含 `~/.ssh`）                             | —              | —                                                 |
| `.git` 写            | `.git`／`.agents`／`.codex`／`.aws` 只读                       | `.git/hooks`、`.git/config` 等禁写                  | —              | —                                                 |
| 网络粒度             | 全开／全关／只连 loopback 代理                                 | 只连 loopback 代理，宿主侧按域名＋解析地址判定      | —              | —                                                 |
| 子进程环境           | 默认继承全部，不过滤 KEY/TOKEN                                 | 继承全部（可配 credentials／scrub）                 | —              | 默认 `process.env`                                |
| 原生工具是否在沙箱内 | `command/exec` 在；`process/spawn`、`thread/shellCommand` 不在 | 仅 shell；Read/Edit/Write/WebFetch、hooks、MCP 在外 | —              | 取决于是否委派；grep 需整体替换                   |

## 无法核实／未知清单

1. Apple 是否在技术上限制 Apple silicon 同时运行的 macOS VM 数量为 2：VZ 文档只说有上限，未给数值；数字 2 只见于 SLA。
2. srt 的 `log stream` 违规监测的可靠性：文档无说明。
3. Codex 与 srt 在已处于 Seatbelt 的进程内再次 `sandbox-exec` 的实际行为：只有 Codex 仓库“不能嵌套”的注释和 Apple `sandbox_init` 头文件注释，未实测。
4. Codex 是否支持 http over Unix socket 的 provider 传输：源码与配置参考中未找到，只能写“未发现支持”，不能断言不可能（例如借助本地代理）。
5. `externalSandbox` 下 Codex 的 `apply_patch`／文件写工具是否全部走进程内写入，以及它们与外部边界的关系：未核查。
6. OpenCode 是否存在工具执行委派接缝（插件钩子替换执行）：未核查。
7. srt 的许可证与作为组件分发的条件：未读 LICENSE。
8. `www.apple.com/legal/sla/` 的在线 SLA PDF：TLS 连接失败，改用本机 macOS 27.2 自带 SLA；在线版本是否一致未核对。

## 来源索引

Codex（tag `rust-v0.166.0`，commit `6ff1e1c`；`C=https://github.com/openai/codex/blob/6ff1e1ca3b30fc8b914720681fcf5fe62e95f856/`）：

| 键                   | 位置                                                                                          |
| -------------------- | --------------------------------------------------------------------------------------------- |
| [C-seatbelt]         | `C` + `codex-rs/sandboxing/src/seatbelt.rs`                                                   |
| [C-base]             | `C` + `codex-rs/sandboxing/src/seatbelt_base_policy.sbpl`                                     |
| [C-net]              | `C` + `codex-rs/sandboxing/src/seatbelt_network_policy.sbpl`                                  |
| [C-scratch]          | `C` + `codex-rs/sandboxing/src/seatbelt_scratch.rs`                                           |
| [C-manager]          | `C` + `codex-rs/sandboxing/src/manager.rs`                                                    |
| [C-transform]        | `C` + `codex-rs/sandboxing/src/policy_transforms.rs`                                          |
| [C-denial]           | `C` + `codex-rs/sandboxing/src/denial.rs`                                                     |
| [C-perm]             | `C` + `codex-rs/protocol/src/permissions.rs`                                                  |
| [C-proto]            | `C` + `codex-rs/protocol/src/protocol.rs`                                                     |
| [C-shellenv]         | `C` + `codex-rs/protocol/src/shell_environment.rs`                                            |
| [C-types]            | `C` + `codex-rs/protocol/src/config_types.rs`                                                 |
| [C-sep-config]       | `C` + `codex-rs/config/src/shell_environment_policy.rs`                                       |
| [C-cfgtypes]         | `C` + `codex-rs/config/src/types.rs`                                                          |
| [C-sbx-mod]          | `C` + `codex-rs/core/src/sandboxing/mod.rs`                                                   |
| [C-exec]             | `C` + `codex-rs/core/src/exec.rs`                                                             |
| [C-orch]             | `C` + `codex-rs/core/src/tools/orchestrator.rs`                                               |
| [C-sandboxing]       | `C` + `codex-rs/core/src/tools/sandboxing.rs`                                                 |
| [C-shellspec]        | `C` + `codex-rs/core/src/tools/handlers/shell_spec.rs`                                        |
| [C-config]           | `C` + `codex-rs/core/src/config/mod.rs`                                                       |
| [C-home]             | `C` + `codex-rs/utils/home-dir/src/lib.rs`                                                    |
| [C-test-exec]        | `C` + `codex-rs/core/tests/suite/exec.rs`                                                     |
| [C-bazel]            | `C` + `codex-rs/docs/bazel.md`                                                                |
| [C-common]           | `C` + `codex-rs/app-server-protocol/src/protocol/common.rs`                                   |
| [C-cmdexec]          | `C` + `codex-rs/app-server-protocol/src/protocol/v2/command_exec.rs`                          |
| [C-process]          | `C` + `codex-rs/app-server-protocol/src/protocol/v2/process.rs`                               |
| [C-thread]           | `C` + `codex-rs/app-server-protocol/src/protocol/v2/thread.rs`                                |
| [C-v2perm]           | `C` + `codex-rs/app-server-protocol/src/protocol/v2/permissions.rs`                           |
| [C-mpi]              | `C` + `codex-rs/model-provider-info/src/lib.rs`                                               |
| [C-storage]          | `C` + `codex-rs/login/src/auth/storage.rs`                                                    |
| [C-manager-auth]     | `C` + `codex-rs/login/src/auth/manager.rs`                                                    |
| [C-doc-sec]          | https://developers.openai.com/codex/agent-approvals-security.md （抓取 2026-10-31 14:50 UTC） |
| [C-doc-sec-concepts] | https://developers.openai.com/codex/concepts/sandboxing.md （同上）                           |
| [C-doc-cfg]          | https://developers.openai.com/codex/config-reference.md （同上）                              |
| [C-doc-auth]         | https://developers.openai.com/codex/auth.md （同上）                                          |

Claude Code／sandbox-runtime（tag `v0.0.81`，commit `c40cf14`；`S=https://github.com/anthropics/sandbox-runtime/blob/c40cf14a65d025e3cd27f071f13a73c12b3b1f92/`）：

| 键         | 位置                                                                                                         |
| ---------- | ------------------------------------------------------------------------------------------------------------ |
| [S-mac]    | `S` + `src/sandbox/macos-sandbox-utils.ts`                                                                   |
| [S-mgr]    | `S` + `src/sandbox/sandbox-manager.ts`                                                                       |
| [S-guard]  | `S` + `src/sandbox/resolved-address-guard.ts`                                                                |
| [S-readme] | `S` + `README.md`                                                                                            |
| [CC]       | https://code.claude.com/docs/en/sandboxing.md （滚动版本，抓取 2026-10-31 14:52 UTC；行号为抓取的 Markdown） |

OpenCode（tag `v2.2.5`，commit `9bbb8ce`；`O=https://github.com/anomalyco/opencode/blob/9bbb8ce18c80f099e0e448775f59d965ead40a21/`）：

| 键        | 位置                                                             |
| --------- | ---------------------------------------------------------------- |
| [O-sec]   | `O` + `SECURITY.md`                                              |
| [O-perm2] | `O` + `services/www/src/docs/content/permissions.mdx`（V2 文档） |
| [O-perm1] | `O` + `packages/web/src/content/docs/permissions.mdx`（V1 文档） |
| [O-tree]  | 同 commit 的 codeload tarball 全量检索                           |

Pi（tag `v1.4.0`，commit `4a08025`；`P=https://github.com/earendil-works/pi/blob/4a080252f06caf63a525d7873c5d94d3c23887e0/packages/coding-agent/`）：

| 键                                                        | 位置                                                     |
| --------------------------------------------------------- | -------------------------------------------------------- |
| [P-bash]                                                  | `P` + `src/core/tools/bash.ts`                           |
| [P-read]／[P-write]／[P-edit]／[P-ls]／[P-find]／[P-grep] | `P` + `src/core/tools/{read,write,edit,ls,find,grep}.ts` |
| [P-shell]                                                 | `P` + `src/utils/shell.ts`                               |
| [P-tools-mgr]                                             | `P` + `src/utils/tools-manager.ts`                       |
| [P-sdk]                                                   | `P` + `src/core/sdk.ts`                                  |
| [P-sdkdoc]                                                | `P` + `docs/sdk.md`                                      |
| [P-rpc]                                                   | `P` + `docs/rpc.md`                                      |
| [P-rpc-cmd]                                               | `P` + `docs/rpc-commands.md`                             |
| [P-cli]                                                   | `P` + `docs/cli.md`                                      |
| [P-settings]                                              | `P` + `docs/settings.md`                                 |
| [P-ext]                                                   | `P` + `docs/extensions.md`                               |
| [P-security]                                              | `P` + `docs/security.md`                                 |
| [P-container]                                             | `P` + `docs/containerization.md`                         |
| [P-ssh]                                                   | `P` + `examples/extensions/ssh.ts`                       |
| [P-gondolin]                                              | `P` + `examples/extensions/gondolin/index.ts`            |

Apple：

| 键               | 位置                                                                                                                                                           |
| ---------------- | -------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| [A-vzerror-h]    | 本机 `/Library/Developer/CommandLineTools/SDKs/MacOSX27.2.sdk/System/Library/Frameworks/Virtualization.framework/Headers/VZError.h`                            |
| [A-vzerror-doc]  | https://developer.apple.com/documentation/virtualization/vzerror/code/virtualmachinelimitexceeded （JSON 抓取 2026-10-31）                                     |
| [A-vz-sample]    | https://developer.apple.com/documentation/virtualization/running-macos-in-a-virtual-machine-on-apple-silicon （同上，未见数量上限）                            |
| [A-sla]          | 本机 macOS 27.2（26B123）`/Library/Documentation/License.lpdf/Contents/Resources/English.lproj/License.html`，“SOFTWARE LICENSE AGREEMENT FOR macOS”，§2B(iii) |
| [A-man-sbx-exec] | 本机 `sandbox-exec(1)`，Mac OS X，March 9, 2017                                                                                                                |
| [A-man-sbx7]     | 本机 `sandbox(7)`，Mac OS X，January 29, 2010                                                                                                                  |
| [A-sandbox-h]    | 本机 `MacOSX27.2.sdk/usr/include/sandbox.h`                                                                                                                    |
