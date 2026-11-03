# 票 55 补证：原生 WebView 观察与边界内真实依赖安装（2026-11-03）

## 构建与环境

- 代码：分支 `codex/p1-native-53-55`，提交 `1a4293df3ad01c9edbb40fa760fadb910434877d`（集成分支 tip，含 50、53、54、55、69），本次未改产品代码。
- 构建：`deliveries/50-edit-and-save/scripts/desktop-check.sh build`（`custom-protocol` debug）。
  - `target/debug/durio-desktop` SHA-256 `9044446d5c4666d1812f1572856563a33b7f35207d00e70e9184765a3c992ed0`
  - `target/debug/durio-supervisor` SHA-256 `8e95efef8ae837dab0ffd658a5255f262ce058736353e31ec02939c2875da89a`
- 隔离 HOME：会话 scratchpad 下 `n5355/iso/home`（经 `/tmp/durio-check-<pid>` 短链接启动）；`desktop-check.sh seed` 经产品打开流程预置 Workspace，不经系统面板。第一次启动预置 `n5355/ws53`（票 53 观察），⌘Q 后再预置 `n5355/ws55npm` 并第二次启动。
- 模型：`DURIO_MODEL_*` 开发接缝指向本机假上游 `scripts/fake-upstream/serve.mjs`（`http://127.0.0.1:52746/v1`，合成凭证）。未调用真实模型，未读写 Keychain，未改 TCC、证书或签名。
- 驱动：cmux-cua 像素点击＋前台键入；GUI 锁按简报取得并释放。

## 1. 隔离自检行、工具链门槛与「执行边界」一行

| 步骤 | 观察 | 截图 |
| --- | --- | --- |
| 首次启动（全新隔离数据区，核心库 v14） | 启动面板正常；Gateway 已连接（Node v26.13.0、协议 v4、pi-sdk 1.4.0）；模型服务「开发接缝」；项目工具链「尚未登记」。日志首行 `[durio] 隔离自检：Passed` | `55-n01-startup-unregistered.png`、`app-launch1.log` |
| 「发送一句话」面板 | 「不可派发 Run：项目工具链未登记（需要 Node 与包管理器）」；其下「● 隔离自检通过 · 命令只在 Seatbelt 边界内运行：Workspace 可读写，应用数据区、主目录与 loopback 被拒」；「发送」按钮为禁用色 | `55-n02-unregistered-blocks-send.png` |
| 「发现工具链」→ 勾选 Node、npm、pnpm →「确认登记所选」 | 三项均「与登记一致」（node `/opt/homebrew/Cellar/node/26.8.2/bin/node`、npm `npm-cli.js`、pnpm 为 corepack `pnpm.js`）；「受限执行将使用」：PATH `/opt/homebrew/bin:/Library/Developer/CommandLineTools/usr/bin:/usr/bin:/bin:/usr/sbin:/sbin`，只读执行 `/opt/homebrew`、CLT，另可写 `/private/tmp/pnpm-store-operation-locks-501`，平台服务 trustd／FSEvents，环境 `SDKROOT`、`COREPACK_HOME`（执行侧 home 下） | `55-n03-toolchain-registered.png` |
| 登记后回到「发送一句话」（未重启） | 改为「可派发 · Pi SDK 经宿主中继 · synthetic fake upstream · synthetic-model · openai-responses」，自检行不变；键入后「发送」可用并成功发出 Run | `55-n04-registered-send-enabled.png`，以及票 53 native-2 的 `53-n04-complete-run-list.png` |
| ToolCall「执行边界」一行（票 53 第二次 Run，退出码 0） | 「Seatbelt · 可写 Workspace、执行侧 home、本 Run tmp、`/private/tmp/pnpm-store-operation-locks-501` · 只读执行 `/opt/homebrew`、`/Library/Developer/CommandLineTools` · 禁区 应用数据区、`/Users/nineofour/Library/Keychains`」；实际执行者 executionSupervisor（pid 9957）。对照：基线不完整的那次 ToolCall 显示「执行边界 · 未交给执行监督器」（票 53 `53-n01`） | `55-n05-toolcall-execution-boundary.png`（与票 53 `53-n03-complete-batch.png` 为同一张截图，哈希相同） |

## 2. 第 5 项：产品路径 Seatbelt 边界内的真实依赖安装

- **授权：** 协调者判定属于用户授予的「为本项目获取必要依赖」范围；只针对一个合成 Workspace。
- **入口：** 产品路径——UI 发送 `run durio-fake:shell-probe` → Pi（经宿主中继、假上游）提出 bash 调用 `bash durio-probe.sh` → 写入前基线（Change Batch 完整，2 个文件 794 字节）→ 宿主形成授权 → 执行监督器 → `sandbox-exec` Seatbelt。没有另起执行入口，没有改 auto mode 设置。
- **Workspace：** `package.json` 只含 `"is-number": "7.0.0"`（未声明 `packageManager`），`durio-probe.sh` 打印环境、registry 与 cache 后运行 `npm install --no-audit --no-fund --loglevel=http`，再 `require` 校验。两者原样存为 `ws-package.json`、`ws-durio-probe.sh`。
- **结果：** Run `01a1a187-5e09-7202-af6e-ad54448dbafa`，ToolCall `01a1a187-5e7b-75e4-81e3-b38ee8f41961` 退出码 0，监督器 pid 20118；requested 13:09:25.755Z → ended 13:09:28.279Z（约 2.5 s，npm 自报 `added 1 package in 2s`）。Run「已完成 · SYNTHETIC_PROBE_SEEN」。
- **来源与版本：** registry `https://registry.npmjs.org/`（执行侧 home 下无 `.npmrc`，用户 `~/.npmrc` 不可见）；`GET 200 https://registry.npmjs.org/is-number`（1267 ms）、`GET 200 https://registry.npmjs.org/is-number/-/is-number-7.0.0.tgz`（253 ms）；lock 中 integrity `sha512-41Cifkg6e8TylSpdtTpeLVMqvSBEVzTttHvERD741+pnZ8ANv0004MRL43QKPDlK9cGvNp6NZWZUBlbGXYxxng==`；工具 node v26.8.2、npm 11.19.1（Homebrew，登记的只读工具链）。
- **落点：** 包落在 Workspace 的 `node_modules/is-number` 与 `package-lock.json`；npm 缓存与日志在执行侧替代 home `…/Library/Caches/app.durio.desktop.dev/exec/home/.npm`；Run 结束后本 Run tmp 已删。用户 `~/.npm`、`~/.cache/node`、`~/Library/Caches/node` 在安装期间无变化（安装结束时即查为空）；之后出现的 `~/.npm` 条目经核对属于并行实施者 13:10:00Z 起的 `npx c8` 覆盖率运行，与本次安装无关（见 `host-side-after-install.txt`）。`/opt/homebrew` 下无新文件。数据区与执行侧缓存中合成凭证 0 命中。
- **停止条件：** 未触发——无被拒访问（输出中无 EPERM），用时远低于 5 分钟，无越界资源需求。
- **未覆盖：** Workspace 未声明 `packageManager: pnpm`，所以 corepack 首次下载 pnpm 到执行侧 `COREPACK_HOME`、pnpm 锁目录在真实安装中的可用性**未验证**（锁目录的建删已由票 55 手动用例实测）。按「只针对一个合成 Workspace」的约束，本次没有另建 pnpm Workspace。

## 文件与 SHA-256

| 文件 | 内容 | SHA-256 |
| --- | --- | --- |
| `55-n01-startup-unregistered.png` | 启动面板、工具链尚未登记 | `acb7dc6e1a90c3f12f1c5b6e79d87eef85ef6f718c67534049000a49d0459311` |
| `55-n02-unregistered-blocks-send.png` | 未登记阻止发送＋自检通过行 | `1c8cd1918f5edb48bc446a1262fff2f0a3f5eb86371eb0a5729f19dda71c3ae9` |
| `55-n03-toolchain-registered.png` | 登记后工具链与受限执行依据 | `2dc984da0437cfa3a143486efa4e80177d9c41795cc5b55c5c8185395134bcd3` |
| `55-n04-registered-send-enabled.png` | 登记后可派发 | `66280198fadf684c18e9d243b044e27b82721069235b62f370c2d931389cd12b` |
| `55-n05-toolcall-execution-boundary.png` | ToolCall「执行边界」一行 | `e5b6e81d5ea34e1c31123623d9312ad3b7b78fb231a50750b386b415ca08cfa2` |
| `55-n06-npm-install-toolcall.png` | 安装 ToolCall 卡片 | `f0a8eed255a2ceb3493e4985df9ae02a09ed8688fe882ca9dc3b95fed31bcfc3` |
| `55-n07-npm-install-output.png` | 完整输出与交给模型的结果 | `626ab1980663472dd00e90c3a407105cf4b0139e36b68483c26ec9537fc11390` |
| `npm-install-output.txt` | 完整输出（核心库 Blob 原样复制，名即其 SHA-256） | `c3afda5484456e332be15443de66a26e0bfb436c17ac5fdf8067fb857102324e` |
| `npm-install-toolcall-row.txt` | `tool_call` 行（含 `execution_grant` JSON） | `e6a6f3c215ff8189e2887e1c620344992a5e241e80dc84af4ef2df79907cd155` |
| `host-side-after-install.txt` | 宿主侧缓存、工具链、执行侧 home、Workspace 核对及归属说明 | `fbf620e86b720158896945717cb63bf632b09a99c0abcf2e0f46e2a75891a878` |
| `ws-package.json` | 合成 Workspace 的 package.json | `ae81200cecdd8744f6531253b940eebe693678c1e0f7c2ccddbb54fe10c780ab` |
| `ws-durio-probe.sh` | 安装探针脚本 | `d6bd2fd227e28783cd76f5f3e87137a296d80a7a22278aafe4b0e075f87d5ec0` |
| `ws-package-lock-after.json` | 安装后生成的 package-lock.json | `102b3da2a1ffc574619d6ed31c135dc4527de8e5ef57854ee4d8a0d8db17195c` |
| `app-launch1.log` | 第一次启动的宿主日志（自检、两次监督器收束、Gateway 收束） | `0dbe92f07bc54c127e35088d09928de0d8125053bd5f71a67d55db47ee8329f5` |
| `app-launch2.log` | 第二次启动的宿主日志 | `2af7bcf5d0a45fc49f68285360d3babcd6939488843373c7cc39e9988e672079` |

两次 ⌘Q 后日志均有 Gateway 与监督器 `OnTerminate`，`run/` 为空，无残留进程。
