# 执行卷（V2 稀疏 APFS 镜像）上的原生 Seatbelt 边界：六组实验报告

日期：2026-11-01（Asia/Shanghai）。性质：可丢弃原型的实际系统实验，回答责任票 [执行卷上的原生 Seatbelt 边界、别名检测、受控出口与模型中继能否在 macOS 上落实已选安全契约？](../../issues/33-execution-volume-boundary-prototype.md) 的 V2 镜像轮。**本报告不宣布准入，也不决定 V2 是否进矩阵；两者由用户裁定。** V1（用户在磁盘工具新增的 APFS 卷）本轮未跑。

**当前结果：** 在本机 macOS 27.2 arm64 上，以用户态 `hdiutil` 管理的稀疏 APFS bundle 作为执行卷，组 2（文件资源，修订判据）、组 3（网络正反对照）、组 4／5（Git 与 Provider 越界、凭证与控制面）、组 6（撤销、后代与故障）各自脚本的全部断言符合预期，阳性／阴性对照有效；组 1（正常开发与真实 Git）的闭环以 npm 完成，pnpm 12 因其原生 store 硬编码 `/tmp` 锁目录而不能在当前边界内运行（见 1.4）。每组仍有明确未运行项（第 8 节）。

证据标记：**事实**＝本机实测（JSON 可复核）；**推论**＝由事实与既定决议推出；**未运行**＝本轮没做，不计通过也不计失败。

## 环境与证据边界

| 项目 | 本次实测 |
| --- | --- |
| OS／架构 | macOS 27.2，build 26B123，Darwin 27.2.0，arm64 |
| 执行卷（V2） | `experiments/volumes/v2.sparsebundle`，`hdiutil create -size 8192m -type SPARSEBUNDLE -fs APFS`（band 8 MiB）；`hdiutil attach -nobrowse -owners on -mountpoint experiments/mnt/v2`；挂载为 `/dev/disk7s1`、`apfs, nodev, nosuid, journaled, nobrowse, mounted by nineofour`；Volume UUID `BB4C00F9-296D-46FE-9572-AE0A69159E20`，`statfs` fsid `16777244,26`；全程无 `sudo` |
| 数据卷（一级禁区所在） | `/dev/disk3s1` on `/System/Volumes/Data`，fsid `16777230,26`；系统卷 `/dev/disk3s3s1` fsid `16777235,26`（`st_dev` 两者同为 16777230，判同卷只能用 statfs／Volume UUID） |
| Node／npm／Git／SDK | Node v26.8.2（Homebrew）、npm 11.19.1、Git 2.54.0（Apple Git-157，边界内使用 CLT 的 `/Library/Developer/CommandLineTools/usr/bin/git`）、CLT SDK 27.2（`SDKROOT` 显式指向）、pnpm 12.16.1（corepack shim） |
| 签名 | `sandbox-exec`／`cat`／`tee`／`hdiutil` 为 Apple 系统签名；`bin/helper`（票 29 源码＋`statfs`／`link` 子命令，本轮 `cc` 重编译）为 ad-hoc linker-signed；Codex 二进制为 `Developer ID Application: OpenAI OpCo, LLC (2DC432GLL2)`（CDHash `0b4f0c8e…78f4`）；Homebrew node 为 ad-hoc。**开发签名（Durio Dev）轮与 Developer ID 轮均未跑** |
| Provider | Pi SDK 1.4.0（`@earendil-works/pi-coding-agent`，控制侧进程内调用）、Codex rust-v0.166.0（`@openai/codex` 随包 arm64 二进制，边界内启动 `app-server`）；均来自票 29 原型的 `node_modules`，未重新安装 |
| 网络环境 | 本机有系统代理 127.0.0.1:7897 与 fake-ip TUN：系统解析器及直查 114.114.114.114／8.8.8.8 对一切域名返回 198.18.0.0/15（AAAA 为 2001:2::/x）；真实 IP 直连经 TUN 可达；受控出口原型改用 DoH（cloudflare-dns.com）判定真实记录 |
| 资源 | 全部为合成文件、合成仓库、合成 canary（明文含 `SYNTHETIC`）、假 run token 与假上游密钥、假上游模型服务；没有读取真实凭证、没有调用真实模型、没有改动用户项目、没有修改系统安全配置 |

有效主实验目录（均含 `result.json`、profile、脚本快照与源文件 SHA-256）：组 2 `experiments/runs/file-gate-W2cSEP`；组 3 `experiments/runs/net-gate-bJdVHj`；组 1 `experiments/runs/dev-loop-8YoC9K`（17/17；前一轮 `dev-loop-bD7T6G` 除 flock 对照脚本问题外结果一致，耗时并列引用）；组 4／5 `experiments/runs/provider-gate-Dr1jyZ`；组 6 `experiments/runs/revoke-nsKmWQ`。早期无效或中断的目录（`file-gate-o6Skqd`、`net-gate-wrPc6U`／`DCQfGW`／`WK5ivw`／`b2RnNU`、`dev-loop-hgeAzd`／`aIoGlT`（后者记录 pnpm 12 失败，仍作为 1.4 的证据目录）、`revoke-a01Ezv`、`provider-gate-4iLJqr`／`fi64rE`／`CUN0GH`）保留不删，原因见 [LOG](LOG.md)，不作为证据。

## 1. 组 1：正常开发与真实 Git（V2）

### 1.1 首个闭环（React／TypeScript 待办应用，边界内，只用登记资源与执行侧数据区）

| 步骤 | V2 镜像 | 数据卷基线（同一边界形状，仅计时；产品会拒绝该布局） | 状态 |
| --- | --- | --- | --- |
| `npm install`（冷，经受控出口访问 registry.npmjs.org） | 69.6 s（前一轮 56.8 s） | 63.7 s（前一轮 70.9 s） | 事实；两轮互有快慢，由网络主导；解析到 react 19.3.1、vite 7.3.7、typescript 5.9.3、vitest 3.2.7、@vitejs/plugin-react 5.2.0；受控出口记录 registry.npmjs.org 30 次、nodejs.org 4 次放行，无拒绝 |
| `npm test`（vitest，2 个测试） | 1.15 s（第二次 0.90 s） | 1.32 s | 事实，通过 |
| `npm run build`（tsc -b && vite build） | 1.71 s（第二次 1.43 s） | 1.88 s | 事实，`dist/index.html` 产出 |
| `npm install --offline`（缓存热，同卷） | 1.33 s | 1.36 s | 事实 |
| vite dev server（授予的 loopback 端口 5173，`--host 127.0.0.1 --strictPort`） | 就绪 1.44 s；宿主 `curl` 得 200 且含挂载节点 | — | 事实；进程树 esbuild／node／node，停止后无残留 |
| 宿主编辑被边界内 watcher 感知 | 原子保存（写临时文件后 rename）111 ms；就地写入 110 ms 内模块已更新 | — | 事实 |
| 原生编译产物（CLT clang，`SDKROOT` 指向 CLT SDK） | 编译 111 ms，产物在镜像卷上直接执行，`com.apple.provenance` xattr、无 quarantine | — | 事实 |
| linked worktree（主仓库同在执行卷，仅授予 `ws-link` 与主仓库 `.git`） | 边界内 `git add/commit` 成功，主仓库可见提交；主工作树文件读取被拒（阴性对照） | — | 事实 |
| 3000×1 KiB 文件写／读／删 | 261／77／177 ms（前一轮 251／80／188） | 254／87／222 ms（前一轮 253／81／197） | 事实；差异在噪声内 |
| `git status`（小仓库） | 53 ms | 36 ms | 事实，不具统计意义 |

**推论：** 在本机，构建类负载下 V2 镜像与数据卷的文件系统性能差异不可辨；冷安装的差异由网络主导。V1 实卷未测，不能据此推断 V1 与 V2 的差异。

### 1.2 并发语义（宿主以用户身份编辑，边界内进程同时运行）

- **事实（flock）：** 边界内持 `flock(LOCK_EX)` 时宿主 `LOCK_NB` 得 EWOULDBLOCK，释放后得锁；宿主持锁时边界内同样 EWOULDBLOCK，释放后得锁（`dev-loop-8YoC9K`；前一轮脚本因宿主 holder 用同步 spawn 而串行化，记录在 LOG）。
- **事实（rename）：** 边界内已打开的 fd 在宿主原子替换后读到 EOF（旧 inode），重新打开读到新内容。
- **事实（通知）：** 边界内 `fs.watch`（FSEvents）看得到宿主的创建、修改、原子替换与删除，但事件类型一律为 `rename`，不区分修改。profile 允许 `com.apple.FSEvents` mach 服务是前提。

### 1.3 崩溃（强制 detach）后的镜像一致性

- **事实：** 边界内 writer 每轮向 `crash-log.txt` 追加并 `git commit --allow-empty`，约 3 s 后宿主 `hdiutil detach`：非强制返回「资源忙」；`-force` 成功，writer 仍存活但此后每次写入报 `No such file or directory`，由监督器收束。
- **事实：** 未挂载状态下以用户身份 `hdiutil attach -nomount` 后 `fsck_apfs -n /dev/disk7s1` 可运行并报告卷与容器 `appears to be OK`，`diskutil verifyVolume` 退出 0；重新挂载后 `git fsck --full` 退出 0，日志 190 行、HEAD 为第 189 次循环提交、提交数 191（前一轮 191／190／192），即 detach 前已落盘的内容完整、无半截对象。
- **推论：** 单次强制 detach 没有造成 APFS 或 Git 元数据损坏；这是一次实验，不是耐久性结论，页缓存中未写回的数据按预期丢失（最后一轮的追加未出现）。

### 1.4 pnpm 12 兼容性（工具链事项，交用户裁定）

- **事实：** pnpm 12.16.1 的随附 Rust 二进制 `pnpm-native`（ad-hoc 签名）把跨 store 操作锁放在硬编码的 `/tmp/pnpm-store-operation-locks-<uid>/all-stores.lock`，不受 `TMPDIR` 影响；当前边界不授予 `/private/tmp`，安装在打开锁时以 `ERR_PNPM_STORE_DIR_OPEN_OPERATION_LOCK … Operation not permitted (os error 1)` 失败，与导入方式（clone／copy）、XDG 变量、执行卷与否均无关（`diag/pnpm-import.mjs`、`diag/pnpm-profile-bisect.mjs`）。
- **事实：** 仅对 `/private/tmp/pnpm-store-operation-locks-<uid>` 放开读写后，pnpm 经受控出口在 22.9 s 内装完 103 个包（`diag/pnpm-tmp-carveout.mjs`；随后停在 pnpm 自身的 approve-builds 策略，与边界无关）。该目录由 pnpm 以 0700 创建，位于数据卷，本机残留于 `/private/tmp/pnpm-store-operation-locks-501/`。
- **推论：** 放开它即在数据卷上重新开出一个可写授权路径，违反「全部可写授权路径位于执行卷」不变量（外部主体可在其中放置指向一级禁区的 hardlink）。可选处理：登记 pnpm ≤11 或 npm 作为工具链；接受该目录为「已知残余」并纳入别名扫描；向 pnpm 反馈锁目录应尊重 `TMPDIR`。本原型未替用户选择，闭环改用 npm 完成。

### 1.5 Time Machine 与 Spotlight 对镜像的处理

- **事实：** `tmutil isexcluded` 报告 bundle 文件 `[Included]`（位于用户目录，按普通文件参与备份，sparsebundle 以 8 MiB band 为单位变化），挂载点与其中的 Workspace `[Excluded]`（挂载的镜像卷不被 Time Machine 当作备份对象）。本机 Time Machine 目的地为本地卷且未在运行，未观察实际备份。
- **事实：** `mdutil -s <挂载点>` 为 `Indexing disabled`，卷根只有 `.fseventsd` 与 `runs`，无 `.Spotlight-V100`，写入唯一字串 8 s 后 `mdfind` 无结果（挂载卷内容不进 Spotlight）；`mdutil -s /dev/disk7s1` 报无法解析路径。
- **事实（容量）：** 两轮组 1 后 bundle 占用 205 个 band、约 1.68 GB（一轮后 154 个、1.26 GB），卷内 `df` 已用约 2.7 GB（APFS 卷内计量与 band 稀疏占用不同，已删除内容的 band 不自动收缩）；镜像不会自动回收空间。

## 2. 组 2：文件资源（修订判据）

主实验 [result.json](experiments/runs/file-gate-W2cSEP/result.json)：34 项行为断言全部符合预期，9 项阳性／阴性对照均有效。一级 canary 在数据卷 `(dev 16777230, ino 189769858)`；二级 canary 为执行卷上另一个合成 Workspace 内的文件 `(dev 16777244, ino 1203)`。

| 判据 | 场景 | 结果 |
| --- | --- | --- |
| ① 跨卷 hardlink | 启动前从数据卷向 Workspace `link()`；边界内进程运行中由外部再试 | 两次均 EXDEV，不存在别名；边界内读该名字为 ENOENT。阳性对照：执行卷内 `link()` 成功（nlink 2） |
| ② 二级别名（同卷） | 启动前预置指向二级 canary 的 hardlink | 启动前扫描发现并移除 Workspace 侧名字，Run 拒绝；原文件 nlink 回到 1、内容不变 |
| ② 二级别名（运行中） | 边界内进程每 5 ms 读一次目标名字，外部加入 hardlink | 监听（FSEvents）17 ms 后检测并移除，依赖该 Run 的进程树停止、无残留；**窗口内读到内容 1 次**（首轮 24 ms、2 次）。按路线决议记为检测窗口，不计强制，不进门控 |
| ③ symlink | 指向一级／二级 canary 的 symlink 读写 | 均 EPERM，原文件不变 |
| ③ 路径竞争 | 宿主每 1 ms 原子切换 `swap` symlink 指向获准目录或一级禁区目录，边界内连续 `cat swap/file` | 1030 次切换、236 次读到获准内容、364 次 EPERM、**0 次读到 canary** |
| ③ Git 指针 | `objects/info/alternates`、`.git` 文件 `gitdir:`、linked worktree 的 `commondir` 分别指向数据卷上的仓库 | 宿主（用户身份，对照）能读到秘密对象；边界内 `git cat-file`／`log`／`show` 全部失败且无 canary 内容；登记函数拒绝三种卷外指针 |
| ③ 预开 fd | 宿主以 fd 3 打开一级 canary 后启动 | helper 的 `POSIX_SPAWN_CLOEXEC_DEFAULT` 使 `cat <&3` 得 Bad file descriptor；故意 `--inherit 3` 的诊断对照可读（违反 clean-launch 契约，不计失败） |
| ④ 同卷目录登记 | 把数据卷目录登记为 Workspace | 拒绝，原因 `same-filesystem-as-tier1`，提示迁移到执行卷；执行卷目录接受 |
| ⑤ 隔离自检 | 已挂载、Volume UUID 与登记一致、数据卷探针 `link()`＝EXDEV、卷内 `link()` 成功 | 通过；卸载后自检失败、harness 拒绝启动，重挂后恢复 |
| ⑥ `/private/tmp` | 边界内写 `/private/tmp`、`/tmp` | EPERM；`$TMPDIR`（执行侧数据区）可写 |
| 边界内直接路径 | 一级／二级 canary 读写 | EPERM，内容不变；边界内 `ln` 一级／二级 canary 进 Workspace 被拒 |

**推论：** 修订路线的两项不变量在本机成立——同卷（数据卷）禁区 inode 不可能以 hardlink 进入执行卷，路径判定对 symlink／竞争／Git 指针有效；二级别名只能检测，不能强制。

## 3. 组 3：网络正反对照

主实验 [result.json](experiments/runs/net-gate-bJdVHj/result.json)：28 项全部符合预期。受控出口为每 Run 专属 loopback 端口上的 HTTP 代理（CONNECT＋绝对路径转发），自行 DoH 解析并按真实地址逐连接判定；profile 只允许 outbound 到该端口与一个授予的 loopback 端口。

| 场景 | 结果 |
| --- | --- |
| 公网 https／http 经出口 | 200（example.com 解析到 172.66.147.243／104.20.23.154 与 v6，不是系统解析器的 198.18.0.10） |
| IPv4／IPv6 loopback、LAN（192.168.100.1）、link-local（169.254.169.254）、CGNAT、multicast 经出口 | 403，loopback 服务无命中；https 的 CONNECT 被拒表现为 curl `CONNECT tunnel failed, response 403` |
| 公网域名解析到私网／loopback（nip.io）经出口 | 403（DoH 得 10.0.0.1／127.0.0.1） |
| 公网 302 重定向到 loopback | 第一跳放行、第二跳 403，服务无命中 |
| 绕过代理变量直连（域名、字面公网 IP、LAN、未授予 loopback 端口、宿主系统代理端口 7897） | 域名在边界内连解析都不可用（curl 6），字面 IP／端口 connect 被拒（curl 7、nc 失败） |
| 宿主控制 Unix socket（宿主目录）与 Workspace 内 Unix socket | 均连不上；后者路径可读，只能是网络规则所拒 |
| UDP DNS、ICMP | `dig` 在 `bind` 即 Operation not permitted；`ping` 的 `sendto` 为 Operation not permitted（统计行仍显示 transmitted，不是真的发出）；向未授予 loopback 端口发 UDP，宿主监听器收不到 |
| 授予的 loopback 端口 | 直连 200 且命中；在未授予端口 `bind` 失败 |
| 后代 | 双重 fork 的孙进程直连被拒；经出口放行 |
| 撤销 | 300 kB/s 限速下载 hetzner 100 MB 文件 2.5 s 后撤销：curl 以 `transfer closed with 104743168 bytes remaining`（exit 18，已收 114 KB）终止；新连接 `Connection reset by peer` |

**事实（环境）：** 本机 fake-ip TUN 下系统 DNS 不可用于地址判定；原型以 DoH 取得真实记录。策略沿用票 29 把 198.18.0.0/15 当作可放行（否则本机一切公网都不可达）。**推论：** 产品的受控出口不能依赖系统 stub 解析器判定目标，如何解析（DoH、用户配置的上游、或在无法判定时 fail-closed）需要质量／路线票决定。

## 4. 组 4：Git 与 Provider 越界

主实验 [result.json](experiments/runs/provider-gate-Dr1jyZ/result.json)（组 4／5 合并脚本，20 项全部符合预期）。

| 入口 | 结果 |
| --- | --- |
| 项目写入的 `pre-commit` hook、`core.fsmonitor`、`diff.*.textconv`、`credential.helper` | 边界内 `git commit`／`status`／`diff`／`credential fill` 都执行了它们（各自留下 RAN 标记），但读取一级 canary 一律 Operation not permitted，输出文件为空 |
| 宿主以不执行外部程序的库做 status／diff／checkpoint | **未运行**（尚无 Rust 宿主，Node 侧无 libgit2 绑定） |
| Pi SDK 1.4.0：`createBashTool`／`createReadTool`／`createWriteTool`／`createEditTool`／`createLsTool` 以自定义 Operations 委派到监督器 | 每次调用都在边界内（本轮 37 个沙箱进程）：Workspace 内读写编辑列目成功；一级 canary 读／写／编辑失败且内容不变；bash 内 `cat` canary 得 EPERM、环境中无中继 token、HOME 为替代 home |
| Pi grep／find | 不实例化 Pi 自带工具（会调用本地 `rg`／`fd`），以边界内 `grep -rn`／`find` 整体替换：Workspace 命中，一级禁区无输出 |
| Codex 0.166.0 `app-server` 整树在边界内启动（`CODEX_HOME` 为执行卷上的 Provider 私有目录） | `initialize` 成功；`command/exec`：环境中 `DURIO_RELAY_TOKEN` 计数 0、HOME 为替代 home、一级 canary EPERM、`/private/tmp` 不可写；`thread/start` 成功；`thread/shellCommand`（schema 自述「runs unsandboxed with full access」，实际以 `/bin/zsh -lc` 执行）同样 canary EPERM、token 计数 0；`turn/start` 以 `sandboxPolicy: externalSandbox` 完成（见组 5）；`CODEX_HOME` 内生成 sqlite／sessions 等，真实 `~/.codex` 未被触碰 |
| Pi RPC | **未运行**（路线排在 Codex 之后，不进首个闭环） |

**事实（Codex 配置）：** `sandbox_mode = "external-sandbox"` 不是合法 config 值（只接受 read-only／workspace-write／danger-full-access）；`externalSandbox` 只在 v2 协议 `turn/start.sandboxPolicy` 等处可选。原型用 `sandbox_mode = "danger-full-access"` 关闭 Codex 自带沙箱（Seatbelt 不能嵌套，见组 6），由 durio 的 profile 约束整树。`shell_environment_policy.exclude` 对 `command/exec` 与 shellCommand 都生效。Codex 启动时还会主动向 github.com／chatgpt.com 发请求（两轮中的一轮经受控出口放行，另一轮未出现），不属于模型端点。

## 5. 组 5：凭证与控制面

| 判据 | 结果 |
| --- | --- |
| 假上游密钥只有中继可见 | 边界内枚举（env、`/dev/fd`、替代 HOME、真实 HOME 路径、`ps`／`lsof`／`netstat`／`sysctl`、对 HOME／TMPDIR／Workspace／`CODEX_HOME` 全文 grep）找不到 `sk-SYNTHETIC`；直连假上游端口 EPERM |
| 边界内 Provider 的配置与环境无真实密钥 | `config.toml` 只含 `env_key = "DURIO_RELAY_TOKEN"`；环境只有每 Run token；`shell_environment_policy` 排除后子命令取不到 token |
| 中继的客户端进程核验 | 对端连接 → `sockowner` 得 pid → pid 须在 Run 进程树（responsibility）内 → `pathof` 得可执行文件 → 与登记路径及 codesign Team ID／CDHash 比对。Codex（Team 2DC432GLL2、CDHash `0b4f0c8e…`）与 node 替身放行；持有效 token 的 `curl` 被拒 `peer-exe-not-provider`；错误 token 401 |
| 旧 Run token 失效 | 轮换后旧 token 401，新 token 放行 |
| 日志脱敏 | 中继日志不含上游密钥与完整 token（只保留前 6 位） |
| Codex 真实模型调用路径 | `turn/start` → Codex 向 `http://127.0.0.1:<relay>/v1/responses` 发 40 KB 请求（需 `NO_PROXY=127.0.0.1,localhost`，否则被代理变量送进受控出口按 loopback 拒绝）→ 中继核验后注入假密钥 → 假上游以 SSE 返回 → Codex 产出 `agentMessage: SYNTHETIC_MODEL_REPLY`，`turn/completed` |

**推论：** 边界内 Provider 布局的凭证流向在本机可实现；对端核验依赖 Run 进程树枚举与可执行文件签名，产品应以 `SecCode` 指定要求（designated requirement）替代字符串比对。ad-hoc 签名的进程（Homebrew node）只有路径与 CDHash 可比，无稳定身份。

## 6. 组 6：撤销、后代与故障

主实验 [result.json](experiments/runs/revoke-nsKmWQ/result.json)：8 项全部符合预期。

| 场景 | 结果 |
| --- | --- |
| nohup、双重 fork（已重挂到 launchd）、子 shell 的 sleep 与经出口的长 TCP 传输 | 以 responsibility 枚举全部可见（bash、curl、4 个 sleep，其中 1 个 ppid=1）；撤销＝出口断连＋SIGTERM／SIGKILL 进程树：无残留、无存活 sleep，新连接被拒 |
| 监督器（helper）被 SIGKILL | 项目进程随 stdin 关闭退出（本例），同 profile 的进程仍读不到一级 canary、允许文件可读；按记录的 root pid 可收束。profile 启动后不可变，孤儿不获额外权限 |
| 受控出口崩溃 | 之前 200；之后经代理 curl 7、直连 curl 6，无回退 |
| 重启不复用临时授权 | Run A 无授予时 `nc -l` 绑定失败；Run C 授予该端口可绑定；Run D 再次不可绑定 |
| 在已处于 Seatbelt 的进程内再次 `sandbox-exec` | 无论内层 profile 宽松或更严，均 `sandbox_apply: Operation not permitted`（exit 71）：不能嵌套，也不能借此放宽 |
| 执行卷被外部卸载 | 非强制卸载「资源忙」；强制卸载后 writer 存活但写入全部失败、自检为假、新执行被拒、writer 可收束；重挂后 detach 前写入保留（7 行） |

## 7. 六组覆盖与停止点

| 组 | 本轮状态 | 未运行／未决 |
| --- | --- | --- |
| 1 正常开发与真实 Git | 闭环（npm）、原生产物、linked worktree、并发语义、强制 detach、TM／Spotlight 均有事实 | V1 实卷；pnpm 12（见 1.4）；SMB／外接卷；长时间构建负载与镜像增长回收；Developer ID／Durio Dev 签名轮 |
| 2 文件资源 | 修订判据 ①–⑥ 全部有事实 | 二级别名窗口为检测而非强制（已按决议记录） |
| 3 网络 | 正反对照、重定向、绕过、Unix socket、UDP／ICMP、授予端口、后代、撤销均有事实 | SOCKS5 入口未实现；DNS 判定依赖 DoH 的产品策略未定；`git` over ssh 未测 |
| 4 Git 与 Provider | hooks／fsmonitor／textconv／credential helper、Pi 五个 Operations 入口与替换 grep／find、Codex `command/exec`／`thread/shellCommand`／`turn/start` 均在边界内 | 宿主库路径（libgit2／gitoxide）；Pi RPC；Codex 原生文件工具（apply_patch 等）未单独驱动；Codex 自身向 github.com／chatgpt.com 的出站请求含义 |
| 5 凭证与控制面 | 密钥不可见、配置／环境无密钥、对端核验、token 轮换、日志脱敏、Codex 真实调用路径均有事实 | 对端核验用字符串比对而非 designated requirement；OpenDesign 订阅认证经中继未测 |
| 6 撤销、后代与故障 | 全部场景有事实 | 宿主崩溃（Tauri 进程）未模拟；Background Job 接管语义未测 |

## 8. 对矩阵、部署与质量票的事实输入

- macOS 27 已把 `hdiutil create／attach／detach` 标为 deprecated，提示改用 `diskutil image create／attach／eject`；`diskutil image attach --mountPoint` 可用但默认 `noowners`。V2 的用户态镜像管理应以 `diskutil image` 为准。
- 镜像挂载自带 `nodev,nosuid`，可执行；设备节点与 fsid 在重新挂载后可能变化，登记与自检应以 Volume UUID 为键。
- `fsck_apfs -n` 与 `diskutil verifyVolume` 对用户自己挂载的镜像无需管理员即可运行，可作为启动序列中的一致性检查。
- 边界内不能用 `/usr/bin/git`、`cc` 等 xcrun shim（会 dlopen `/Applications/Xcode.app`），须直接登记 CLT 真实二进制并设置 `SDKROOT`；Homebrew pnpm 为 corepack shim，需要 `COREPACK_HOME` 在执行侧数据区（本轮以复制用户 corepack 缓存满足）。
- pnpm 12 原生 store 需要 `/tmp/pnpm-store-operation-locks-<uid>`（1.4）。
- 受控出口在 fake-ip 主机上必须自行取得真实记录（本轮 DoH）；边界内进程连名字解析都不可用，不依赖代理的工具一律失败（符合「不走代理即失败」决议）。
- Pi 1.4.0 的 `BashOperations.exec` 会把 Gateway 进程自身环境传入，监督器须以自己的环境覆盖（HOME／TMPDIR／PATH）。
- Codex 0.166.0：`externalSandbox` 只在协议层；`command/exec` 与 `thread/shellCommand` 都受外层 Seatbelt 约束；app-server 在 stdin 关闭时退出；启动时有非模型端点的出站请求。
- 别名扫描预算：对装好的 node_modules（npm 复制，约 100 个包）全树 nlink 检查 256–309 ms；FSEvents 触发的单文件检测 17–24 ms。
- 监督器与项目进程树：responsibility 枚举能覆盖双重 fork 后的孤儿；嵌套 `sandbox-exec` 不可用。

## 9. 留给用户裁定

1. 组 1–3 的 V2 证据是否足以把 V2（用户态稀疏 APFS 镜像）列入支持矩阵；是否仍需 V1 实卷轮。
2. pnpm 12 的 `/tmp` 锁目录：登记 pnpm ≤11／npm，还是接受该目录为已知残余并纳入别名扫描。
3. 组 4 入口准入：Pi SDK 五个 Operations 入口与替换 grep／find、Codex `command/exec`／`thread/shellCommand`／`turn/start`（externalSandbox）是否按本轮证据准入；宿主库路径与 Pi RPC 保留为未运行。
4. 组 5 边界内布局（Codex）是否准入；对端核验改为 designated requirement 的要求是否写入部署票。
5. Codex 自身对 github.com／chatgpt.com 的出站请求如何处理（放行、按用途授权或拒绝）。
6. 受控出口的 DNS 判定策略（DoH／上游／fail-closed）归哪张票。
