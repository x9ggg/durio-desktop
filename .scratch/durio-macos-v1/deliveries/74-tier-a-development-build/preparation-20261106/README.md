# 74：Tier A 开发构建只读准备

日期：2026-11-06（Asia/Shanghai）。本材料只提供接缝、证据边界与后续实施顺序，不认领或实施票 74，不解除其阻塞，不构成构建、签名、原生验收或真实数据恢复结论。

- 固定集成树：`/Users/nineofour/.codex/worktrees/durio-p1-remaining/Durio-desktop`。
- 阅读基线：`a4e346d4a4062e3635d6c511b0fdb0d4bd70158e`；开始时 `git status --short` 为空。最终只读核对与相关源码 SHA-256 见本目录 `source-snapshot.json`。
- 唯一写入目录：`/private/tmp/durio-p1-74-preparation-20261106`。未改票据、集成仓库或其他工作树，未运行应用、模型、进程夹具、编译、测试、Rust 工具、依赖安装或产品文档检查。
- 未读取、stat、枚举或修改真实默认 `app.durio.desktop.dev` 数据／缓存区；未读取 Keychain／真实凭证，未查询签名身份、创建证书、签名或变更 TCC。下文真实区历史只引用已有事故记录。

## 1. 已定范围与前置

74 仍为 `State: open`、`Assignee: none`、`Blocked by: 73`；73 仍等待 72。可复用的生命周期准备直接引用 [73 准备材料](/Users/nineofour/.codex/worktrees/durio-p1-remaining/Durio-desktop/.scratch/durio-macos-v1/deliveries/73-window-and-quit/preparation-20261106/README.md:1)，不在本材料重复设计关窗／退出协调。

| 权威入口 | 对 74 的约束 |
| --- | --- |
| [74 验收](/Users/nineofour/.codex/worktrees/durio-p1-remaining/Durio-desktop/.scratch/durio-macos-v1/issues/74-tier-a-development-build.md:22) | arm64／macOS 27.x、稳定 Durio Dev 自签名、既定 `.dev` identifier；固定 runtime／Gateway／独立监督器／UI 资产；五步启动、独占、聚焦、离线、降级；实际重建验证 Keychain／TCC。 |
| [47 来源优先级](/Users/nineofour/.codex/worktrees/durio-p1-remaining/Durio-desktop/.scratch/durio-macos-v1/issues/47-p1-create-and-run.md:27)、[Tier A 子集](/Users/nineofour/.codex/worktrees/durio-p1-remaining/Durio-desktop/.scratch/durio-macos-v1/issues/47-p1-create-and-run.md:160) | 后续用户指示 → 40 收口 → 现行领域决议／ADR → P1 映射；运行时 Node 不作项目工具链；P1 只启用 Pi SDK／OpenDesign Responses。 |
| [21 部署决议](/Users/nineofour/.codex/worktrees/durio-p1-remaining/Durio-desktop/.scratch/durio-macos-v1/issues/21-macos-deployment.md:101)、[ADR 0003](/Users/nineofour/.codex/worktrees/durio-p1-remaining/Durio-desktop/docs/adr/0003-apple-silicon-only-bundled-runtime-developer-id.md:10) | Node 到 `Contents/Helpers/node`，Gateway JS 到 Resources，监督器独立 `externalBin`；相同启动控制逻辑，只替换路径；固定 `app.durio.desktop.dev`。 |
| [32 签名接缝](/Users/nineofour/.codex/worktrees/durio-p1-remaining/Durio-desktop/.scratch/durio-macos-v1/issues/32-bundled-binary-signing-pipeline.md:41) | Node／Codex 不走 externalBin；Node 最小 allow-jit；宿主／监督器无 JIT；实际存在的 `.node` 放 Frameworks、无 entitlements；Codex 保留原签名与许可布局。P1 不新增其他 Provider 的启用验收。 |
| [25 现行边界](/Users/nineofour/.codex/worktrees/durio-p1-remaining/Durio-desktop/.scratch/durio-macos-v1/issues/25-isolation-route.md:72) | 一次启动自检失败进入降级，绝不退回无边界；真实模型秘密只在宿主，Gateway／监督器不直接读凭证库；执行侧数据与应用数据分离。 |
| [22 工作台](/Users/nineofour/.codex/worktrees/durio-p1-remaining/Durio-desktop/.scratch/durio-macos-v1/issues/22-project-workbench.md:75)、[15 凭证](/Users/nineofour/.codex/worktrees/durio-p1-remaining/Durio-desktop/.scratch/durio-macos-v1/issues/15-model-services.md:75) | 单窗口；TCC 拒绝不产生半个项目；凭证只按命名引用与用途取用；不扫描其他秘密、不以网络或模型探测作为启动前提。 |

不增加 Developer ID、公证、DMG、updater、Intel、多 Provider 准入、遥测、无障碍或性能门槛；74 通过也不等于 47／76 已被用户接受。

## 2. 当前源码接缝：已有内容与真实缺口

| 项目 | 已有、可复用 | 74 的真实缺口／最小接线 |
| --- | --- | --- |
| 固定 Node | [fetch-sidecars.mjs:9](/Users/nineofour/.codex/worktrees/durio-p1-remaining/Durio-desktop/scripts/fetch-sidecars.mjs:9) 固定 `v26.13.0` 官方 arm64 tarball，SHA-256 `d38bd5e5a2ddce6bbb5ce45e46e208337da4d51fffe611e567fd32073d6439f6`；下载后先校验。 | 仅拉取到开发 `sidecars/node/bin/node`。缓存快捷路径 :19 只运行 `--version`，不是已有文件的完整性证明；打包须保存来源、归档校验和、实际入包文件哈希及许可清单，不能把相同 version 当已校验来源。本准备未执行拉取或版本命令。 |
| 路径定位 | [Platform::node_executable](/Users/nineofour/.codex/worktrees/durio-p1-remaining/Durio-desktop/crates/platform/src/lib.rs:22) 已有平台接缝。 | [GatewayLaunch::development](/Users/nineofour/.codex/worktrees/durio-p1-remaining/Durio-desktop/apps/desktop/src-tauri/src/gateway.rs:87) 用编译时 `CARGO_MANIFEST_DIR` 找 `packages/gateway/src/main.ts`；[Host::launch:142](/Users/nineofour/.codex/worktrees/durio-p1-remaining/Durio-desktop/apps/desktop/src-tauri/src/host.rs:142) 无条件选开发构造器。需从实际 `.app` 定位 Helpers／Resources，并把定位结果注入同一启动逻辑；不新增第二套控制通道。 |
| Gateway JS | [packages/gateway/package.json](/Users/nineofour/.codex/worktrees/durio-p1-remaining/Durio-desktop/packages/gateway/package.json:7) 只有 test／typecheck；依赖固定 Pi 1.4.0。esbuild 0.28.2 已在锁文件，当前是 Vite 的传递依赖。 | 尚无 Gateway 生产 bundle／资产 staging 入口。不能只把 main.ts 改名复制：须审计 Pi 依赖的运行时资产／原生模块，并显式构建 ESM bundle。 |
| bundle 后版本事实 | [piSdkProvider:64](/Users/nineofour/.codex/worktrees/durio-p1-remaining/Durio-desktop/packages/gateway/src/piRuns.ts:64) 通过 `new URL('../package.json', import.meta.url)` 读取 adapter 版本，Pi VERSION 来自所加载 SDK；[Gateway main:7](/Users/nineofour/.codex/worktrees/durio-p1-remaining/Durio-desktop/packages/gateway/src/main.ts:7) 在握手前调用。 | 改为 Resources 中的 JS 后，该相对 package.json 路径会改变。必须随包提供对应元数据或由受控构建注入，继续报告实际打包版本；不能伪造 SDK／adapter 版本来通过握手。 |
| 独立监督器 | [独立 bin crate](/Users/nineofour/.codex/worktrees/durio-p1-remaining/Durio-desktop/crates/supervisor/Cargo.toml:1)、[SupervisorLaunch:65](/Users/nineofour/.codex/worktrees/durio-p1-remaining/Durio-desktop/apps/desktop/src-tauri/src/supervisor.rs:65) 已有，同目录 sibling 定位用于 debug。 | [tauri.conf.json:26](/Users/nineofour/.codex/worktrees/durio-p1-remaining/Durio-desktop/apps/desktop/src-tauri/tauri.conf.json:26) 未配置 externalBin，也未在 beforeBuild 中构建／staging 监督器。需确定 target 参数、入包名与实际定位；复用现有独立进程与 token 握手。 |
| 前端资产 | [Monaco 装配](/Users/nineofour/.codex/worktrees/durio-p1-remaining/Durio-desktop/apps/desktop/src/monaco.ts:3) 五类 worker 由 Vite 同源 module 打包；[Vite:9](/Users/nineofour/.codex/worktrees/durio-p1-remaining/Durio-desktop/apps/desktop/vite.config.ts:9) 产出 dist；[TerminalPanel:9](/Users/nineofour/.codex/worktrees/durio-p1-remaining/Durio-desktop/apps/desktop/src/TerminalPanel.tsx:9) 静态引入 xterm JS／CSS。 | 应在实际 `.app` 验证所有 worker、CSS、图标和终端可用；CSP 已无远程源，但尚未显式列 `worker-src 'self'`。不能以普通浏览器／Vite 成功替代实际 WebView 结果。 |
| 字体 | [tokens.css:148](/Users/nineofour/.codex/worktrees/durio-p1-remaining/Durio-desktop/apps/desktop/src/tokens.css:148) 仅声明 Geist／Geist Mono／系统回退；xterm 初始化 :296 未指定随包字体。 | 仓库的 apps/desktop 源文件清单中未找到字体文件或 @font-face。按 21:163 补一款有许可的等宽字体及许可文件，接入编辑器／终端；UI 使用系统栈，避免无意引入远程字体。 |
| 签名与平台描述 | [tauri.conf:5](/Users/nineofour/.codex/worktrees/durio-p1-remaining/Durio-desktop/apps/desktop/src-tauri/tauri.conf.json:5) identifier 正确，minimumSystemVersion 为 27.0，目标仅 app。 | 尚无签名身份接线、entitlements、Helpers／Frameworks／Resources 清单或本项目 Info.plist 合并文件。五类 usage description 应落实并检查最终 plist；签名操作须后述专项授权。现配置不是 Tier A 完成交付。 |
| 启动诊断与日志 | [StartupReport:903](/Users/nineofour/.codex/worktrees/durio-p1-remaining/Durio-desktop/crates/protocol/src/app.rs:903) 有数据区／previousExit／store；[startupView:23](/Users/nineofour/.codex/worktrees/durio-p1-remaining/Durio-desktop/apps/desktop/src/startupView.ts:23) 细分迁移诊断；[host log:274](/Users/nineofour/.codex/worktrees/durio-p1-remaining/Durio-desktop/apps/desktop/src-tauri/src/host.rs:274) 与 [子进程 log:848](/Users/nineofour/.codex/worktrees/durio-p1-remaining/Durio-desktop/apps/desktop/src-tauri/src/gateway.rs:848) 已写 JSON Lines。 | 未形成五步事实与统一降级显示；未看到诊断包导出／10MB 轮转、7天保留和20MB脱敏导出的接线。21:152–176 已有这些契约，补最小本机诊断能力，勿另建遥测服务。 |

### 五步启动逐项核对

| 步骤与既定语义 | 当前事实 | 准备缺口 |
| --- | --- | --- |
| ① 单实例：独占；二次启动聚焦并转交打开路径 | [AppDataArea::acquire:26](/Users/nineofour/.codex/worktrees/durio-p1-remaining/Durio-desktop/apps/desktop/src-tauri/src/data_area.rs:26) 在开库前取系统锁；[Host::launch:132](/Users/nineofour/.codex/worktrees/durio-p1-remaining/Durio-desktop/apps/desktop/src-tauri/src/host.rs:132) 遇占用打印后退出 1。 | 尚无二次启动激活／路径转交接缝；[main Builder:637](/Users/nineofour/.codex/worktrees/durio-p1-remaining/Durio-desktop/apps/desktop/src-tauri/src/main.rs:637) 没有 single-instance 处理。需复用 73 最终的 show／focus，不创建第二个 Host、开第二个核心库或启动第二个 Gateway。 |
| ② 数据区、快照、迁移：失败阻止主界面 | [CoreStore 启动:24](/Users/nineofour/.codex/worktrees/durio-p1-remaining/Durio-desktop/apps/desktop/src-tauri/src/store/startup.rs:24) 已实现只读检查、较新版本拒绝、先快照、事务迁移与失败诊断；Host 在 store 失败时不启动 Gateway／监督器。 | 复用既有行为与证据；未来基于 72-A／73 最终整合的迁移顺序核对适用性，见第 3 节，不扩大为通用 schema 指纹系统。 |
| ③ 一次隔离自检，失败降级 | [SupervisorHub::self_check:176](/Users/nineofour/.codex/worktrees/durio-p1-remaining/Durio-desktop/apps/desktop/src-tauri/src/supervisor.rs:176) 有真实阳性／阴性对照及结果；[execution_basis:2308](/Users/nineofour/.codex/worktrees/durio-p1-remaining/Durio-desktop/apps/desktop/src-tauri/src/run_manager.rs:2308) 拒绝失败／未完成。 | [Host::start:196–210](/Users/nineofour/.codex/worktrees/durio-p1-remaining/Durio-desktop/apps/desktop/src-tauri/src/host.rs:196) 当前先 Gateway::start，再做自检，与 21 的顺序不同。将其放回③并把真实结果纳入启动报告；失败仍保留历史／编辑／诊断。 |
| ④ Gateway：5s 精确版本握手；首次有限重试；运行中退避与上限 | [GatewayLaunch:98](/Users/nineofour/.codex/worktrees/durio-p1-remaining/Durio-desktop/apps/desktop/src-tauri/src/gateway.rs:98) 5s；[RestartPolicy:55](/Users/nineofour/.codex/worktrees/durio-p1-remaining/Durio-desktop/apps/desktop/src-tauri/src/gateway.rs:55) 1/2/4/8s、5min 第6次停止已有。 | [supervise:234](/Users/nineofour/.codex/worktrees/durio-p1-remaining/Durio-desktop/apps/desktop/src-tauri/src/gateway.rs:234) 明确只重启曾连接过的 Gateway；首次失败不重试（测试 :2772 保留这项当前行为）。74 需增加有独立计数的启动策略，不能重置运行中崩溃预算或自动重放 Run。 |
| ⑤ 已登记工具链核对 | [Toolchain::view:573](/Users/nineofour/.codex/worktrees/durio-p1-remaining/Durio-desktop/apps/desktop/src-tauri/src/toolchain.rs:573) 读回登记并核对路径／文件／资源身份；Run 使用前也核对。 | Host 只构造 Toolchain，没有启动调用或报告；目前面板／readiness 间接触发。不重新扫描登录 shell、不自动登记或安装；复用 view 做⑤，缺失仅阻新 Run，并保留精确缺失原因。 |

离线浏览已有历史具备宿主存储查询基础，启动代码没有把真实模型连接作为前置。Pi 的 [SETTINGS](/Users/nineofour/.codex/worktrees/durio-p1-remaining/Durio-desktop/packages/gateway/src/piRuns.ts:70) 已关闭 install telemetry／analytics／cache warming，ModelRuntime 使用 `refreshOnCreate: false`（:223）。这些是静态可复用事实，不是签名包的断网验收。

**原生准备的额外对象边界：** [RunsPanel:101](/Users/nineofour/.codex/worktrees/durio-p1-remaining/Durio-desktop/apps/desktop/src/RunsPanel.tsx:101) 启动／聚焦会读 run_readiness；[RunManager::model_now:743](/Users/nineofour/.codex/worktrees/durio-p1-remaining/Durio-desktop/apps/desktop/src-tauri/src/run_manager.rs:743) 与 [ModelSources::credential:61](/Users/nineofour/.codex/worktrees/durio-p1-remaining/Durio-desktop/apps/desktop/src-tauri/src/model_service.rs:61) 可能随已保存的启用配置读取命名 Keychain 条目。未获 Keychain 授权的合成实例必须使用无已保存凭证引用的 fixture 或受控替身；“没有点发送”不等于“没有读 Keychain”。

## 3. 迁移分叉：已有产品覆盖及适用限制

当前规范迁移为 75/v33 → 72/v34 → 75 稳定服务身份/v35；定义见 [store.rs:905](/Users/nineofour/.codex/worktrees/durio-p1-remaining/Durio-desktop/apps/desktop/src-tauri/src/store.rs:905)。协调者告知 72-A 正追加 M36，前 35 条保持原字节；这项在本准备中不从未整合的树取实现，未来只以最终整合候选为准。

- 已有特定旧 72/v33 的产品入口测试：[a_ticket_72_version_33_fork_is_refused_without_changing_its_schema_or_records](/Users/nineofour/.codex/worktrees/durio-p1-remaining/Durio-desktop/apps/desktop/src-tauri/src/store/startup/tests.rs:410)。它构造合成分叉库，经真实 CoreStore::open，在规范 M34 遇 `duplicate column name: process_started`，断言 MigrationFailed、迁移事务回滚，原 schema／v33／哨兵与迁移前快照保留。
- 既有首测 [migration-entry/receipt.json](/Users/nineofour/.codex/worktrees/durio-p1-remaining/Durio-desktop/.scratch/durio-macos-v1/deliveries/72-crash-reconciliation/checks/restart-fix-20261106-1/migration-entry/receipt.json:1) 记录 `084229309cff95746755e0ede323e79fe64674ef`、exit 0、PASS、完整测试名 passed（:345–353）；原始 stdout／stderr 与输入哈希同目录。后续 [pre-commit-1.txt:1151](/Users/nineofour/.codex/worktrees/durio-p1-remaining/Durio-desktop/.scratch/durio-macos-v1/deliveries/72-crash-reconciliation/checks/final-merge-20261106-1/pre-commit-1.txt:1151) 也命中该用例。本准备没有重跑。
- 这不是通用同号 schema 识别器：[inspect:130](/Users/nineofour/.codex/worktrees/durio-p1-remaining/Durio-desktop/apps/desktop/src-tauri/src/store/startup.rs:130) 读取 user_version 与对象数；[migrate:220](/Users/nineofour/.codex/worktrees/durio-p1-remaining/Durio-desktop/apps/desktop/src-tauri/src/store/startup.rs:220) 对 from==target 直接返回。只能声称上述具体历史在 M34 被拒，不能声称任意同号异构库都能预检拒绝。**通用 schema fingerprint 不作为本轮新增门槛。**
- 74 前置准备：72-A／73 最终合入后核对前 35 条及新 M36、目标版本、特定 fork 用例／证据适用性；只对相关输入变化或未覆盖行为补必要合成检查，并验证迁移失败在实际包中阻止依赖启动且保留可读诊断。无需机械重跑全部旧套件。

真实默认区的迁移历史与未知影响只来自 [72-native-incident/README.md](/Users/nineofour/.codex/worktrees/durio-p1-remaining/Durio-desktop/.scratch/durio-macos-v1/deliveries/p1-coordinator/72-native-incident/README.md:3)。其中 synthetic bridge 只绑定当时两版 SQL，**没有核验或修复真实库**。保持真实区与快照现状；74 打包不自行夹带 bridge、恢复、改 user_version 或数据切换。

## 4. 可复用证据入口及其边界

| 内容 | 精确入口 | 复用边界 |
| --- | --- | --- |
| Gateway／独占／日志／握手 | [43 归档](/Users/nineofour/.codex/worktrees/durio-p1-remaining/Durio-desktop/.scratch/durio-macos-v1/deliveries/43-desktop-gateway/README.md:7)；当前 gateway.rs :1328、1375、1469、1715、1747、2610、2687、2742、2772 的行为用例 | 旧 tauri dev 截图不是 Tier A；运行中重启已有，不据此宣称首次重试已交付。 |
| 快照与阻止启动 | [48 归档](/Users/nineofour/.codex/worktrees/durio-p1-remaining/Durio-desktop/.scratch/durio-macos-v1/deliveries/48-upgrade-snapshot/README.md:9)；当前 host.rs :335、441 与 store/startup/tests.rs :341、376 | 合成迁移、较新版本拒绝、失败诊断；旧 debug 原生与仅 HOME 隔离的 launcher 不直接复用。 |
| 工具链核对 | [54 归档](/Users/nineofour/.codex/worktrees/durio-p1-remaining/Durio-desktop/.scratch/durio-macos-v1/deliveries/54-register-toolchain/README.md:18)；toolchain/tests.rs :346 的随包 Node 排除用例 | 已登记资源变化与重开；不证明完整五步启动。 |
| 自检与执行路径 | [55 native-2](/Users/nineofour/.codex/worktrees/durio-p1-remaining/Durio-desktop/.scratch/durio-macos-v1/deliveries/55-authorized-seatbelt-command/native-2/README.md:13)；supervisor.rs :1359、1374、1388、1456 | 真实边界／假上游与工具链门槛；debug，不证明稳定签名包或本轮 runtime 布局。 |
| WebView 资产 | [30 REPORT:23](/Users/nineofour/.codex/worktrees/durio-p1-remaining/Durio-desktop/.scratch/durio-macos-v1/prototypes/30-webview-facts/REPORT.md:23)、:52 | 同版本 Tauri／Monaco／xterm 的原型事实；REPORT :13 明确 ad-hoc 且 bundle 未签，不能证明稳定重建不重弹。 |
| Keychain 产品接缝 | [69 归档](/Users/nineofour/.codex/worktrees/durio-p1-remaining/Durio-desktop/.scratch/durio-macos-v1/deliveries/69-model-settings-keychain/README.md:9)、[69 责任票:139](/Users/nineofour/.codex/worktrees/durio-p1-remaining/Durio-desktop/.scratch/durio-macos-v1/issues/69-model-settings-keychain.md:139)；[70 原生计划](/Users/nineofour/.codex/worktrees/durio-p1-remaining/Durio-desktop/.scratch/durio-macos-v1/deliveries/70-model-send-policy/native-acceptance/README.md:13) | 复用命名对象、明确不存在／本轮创建／只删本轮条目的模式；旧授权、旧 account 白名单和旧 HOME launcher 不延用。70 计划 :10 明确排除票 74 的稳定签名重建。 |
| 历史与 Trace | [71 归档](/Users/nineofour/.codex/worktrees/durio-p1-remaining/Durio-desktop/.scratch/durio-macos-v1/deliveries/71-history-and-trace/README.md:5) | 可作为离线合成历史 fixture／查询基础；原生断网仍须实际候选证据。 |
| 生命周期与安全原生入口 | [73 准备](/Users/nineofour/.codex/worktrees/durio-p1-remaining/Durio-desktop/.scratch/durio-macos-v1/deliveries/73-window-and-quit/preparation-20261106/README.md:115) | 等最终实施与整合后复用。事故后必须独立 data/cache 双 guard；不复用可能无环境重启默认 bundle 的旧工具入口。 |

签名机制已有 [固定来源研究](/Users/nineofour/.codex/worktrees/durio-p1-remaining/Durio-desktop/docs/research/macos-signing-and-bundled-binaries.md:18)（Node 固定 tag／Tauri 固定 commit，来源索引 :260）；它支撑 32 的已决路径 C，属于研究证据。当前锁定 Tauri 2.12.5／runtime 2.12.2／runtime-wry 2.12.3，CLI 2.12.4；实施期仍须核对实际入包行为，不把旧 bundler 源码观察当本候选已验证。此次不扩展外部调研。

## 5. 建议的最小实施顺序（将来，非本次执行）

1. **等前置。** 72-A 真正完成、整合并解除 73；73 完成再认领 74。回读最终退出／重开入口与 M36，保留旧迁移 SQL，不替代 72 的遗留对象核对。
2. **先做可审阅的无签名准备。** 用一个小的运行时定位输入接到现有 Host／Gateway／Supervisor；补 Gateway 生产构建与 staging。冻结 runtime 来源、版本、入包路径、哈希、许可及实际原生模块清单；路径不依赖源码／当前目录／shell PATH，覆盖含空格的 bundle 路径与缺资产的明确诊断。
3. **补齐资源布局。** Node／Gateway／独立监督器／Monaco workers／xterm／字体及许可各入既定位置；Codex 按 21／32 的随包交付要求保留固定来源与原签名，保持 P1 不启用其他 Provider，不自行新增准入测试。签名前可静态检查 layout／manifest／Info.plist／CSP。
4. **完成启动切片。** 按①→②→③→④→⑤收口真实状态；接首次有限重试，复用运行中重启预算；复用 Toolchain::view，不自动登录 shell 发现或登记。降级保留历史、编辑与诊断，阻新 Run。二次启动只激活 73 的已有窗口并转交打开路径，独占锁继续是开库边界。
5. **按现有契约补诊断。** 导出本机脱敏版本／自检／工具链／有限日志；复用现有 JSON Lines 和去秘密边界，补轮转／保留／大小限制。断网或未配置模型不能阻止历史浏览；不因启动／诊断隐式发送模型请求。
6. **先验证必要合成路径，再固定签名候选。** 新行为按项目规则做有效 RED／最小实现／必要变异与相关检查；复用仍适用旧结果。重点是资源缺失、启动先后、重试计数、单实例竞争、数据失败不启动依赖、降级不执行、离线历史及最终迁移分叉。签名、Keychain、TCC 原生结果在下节对象与动作获授权后才做。

本轮没有运行上述步骤中的任何构建／检查，也没有启动 review 循环。

## 6. 稳定签名重建验证：最小准备与将来授权模板

以下为**待具体候选形成后填写的模板**，不是当前的授权问题，也不表示已有授权。先完成实现、静态布局与合成验证，准备可审阅对象；专项授权是执行原生／敏感动作前的最后一步。

| 对象／动作 | 执行前必须固定的值 |
| --- | --- |
| 签名证书 | `Durio Dev`，证书指纹 `<待专项授权后按该对象核对>`，其持久 Keychain 位置 `<明确指定>`；本轮未枚举任何身份。若不存在，另列“在指定钥匙串新建该自签名证书及私钥”的具体方案；不能把允许签名解释为允许创建证书、导出私钥或变更信任。 |
| 签名候选 A 与重建 B | 各自 commit／源码状态、构建命令与 SDK、arm64 target、工具版本、绝对 `.app` 路径、宿主／Node／监督器／实际 `.node` 的 SHA-256；外层 identifier 必须是 `app.durio.desktop.dev`。说明 B 改动／重建来源，并保持同一证书和 identifier。 |
| 实际签名动作 | 逐一列出 A／B 中要签的绝对文件路径及对应 entitlements 内容与哈希：Node 初始仅 allow-jit；宿主／监督器无 JIT；库无 entitlements；Codex 原签名保留。任何放宽 Node 例外只在既定冒烟失败后记录原因、修订具体候选与授权。不得用一份 blanket entitlements 给全包重签。 |
| 运行与数据对象 | 每次受管原生实例的唯一 bundle／实例身份、自动化入口、允许的隔离 data/cache 绝对根、固定 marker／二进制哈希。guard 在 Host::launch／开库之前拒绝环境缺失、越界、链接逃逸；先用负例与无环境自动重启复现验证。仅 HOME 重定向不足。关闭后不得用会自动重启默认 bundle 的状态查询。 |
| Keychain 项 | 登录钥匙串中的 generic password：service `app.durio.desktop.dev.model-service`、account `durio-acceptance-74-<本轮唯一ID>`；内容仅合成值。授权动作逐项列为：检查该项明确不存在→由候选 A 产品接缝创建／读取→B 重建后读取→确认只清理本轮创建项并回验不存在。无模型调用，不读其他引用，不打印秘密。现有 product-item.sh 只白名单 69／70，不能直接把它当作 74 可执行入口。 |
| TCC 对象 | `<用户明确选择的受保护目录中的专用空夹具绝对路径>`，写明允许创建／读取／编辑／删除的具体文件与 A／B 所做同一动作。由用户处理第一次系统授权／拒绝；观察重建后的相同访问是否再弹，不读取相邻真实文件。若确需 reset，仅另行提出该 bundle／具体服务的动作，不默认 reset All、改全盘访问或修改 TCC 数据库。 |
| 最终 `.dev` 默认数据区 | 与隔离原生验证分开列授权：候选哈希＋实际数据／缓存绝对对象＋只读核验、一致副本、打开副本、真实启动、恢复或切换中的具体动作。不能用“允许验证 Tier A”概括授权真实默认区恢复；未经明确授权保持其状态，本轮连元数据也不查。 |
| 网络／模型 | 最小签名／Keychain／TCC 重建试验为 **0 真实模型请求**。如需要合成正对照，另固定本机假上游、端口、合成值与请求上限；真正 OpenDesign 闭环属于 76 的具体候选、目标与预算授权。 |

准备完成后的最小 A/B 原生验证顺序：

1. 固定 A、证书与布局；执行获准的逐二进制签名，保存各对象 signing identifier／designated requirement／entitlements／签名校验结果及资源清单。先确认实际 data/cache guard，不在没有对象授权时尝试最终默认区。
2. 在获准的 LaunchServices／双击路径下启动 A，避免直接从终端继承 TCC；证明使用随包运行时／Gateway／监督器、无需开发终端。用合成数据完成五步、二次启动、离线历史、降级与 73 生命周期的必要观察。
3. 只对指定合成 Keychain 项和指定受保护夹具进行首次访问，记录具体对象、时间、系统提示、用户选择和结果；无需发送真实模型请求。
4. 退出 A 后，以同证书、同 identifier、相同验证对象运行 B；比较实际 DR／entitlements 与资源布局，观察 Keychain／TCC 是否重复授权。出现提示或未知结果如实记失败／未验证，不改 ACL／TCC 来制造通过。
5. 只按授权清理本轮专用对象；保存 A／B 哈希、版本、对象、观察与失败。若 A／B 是唯一测试 identifier／测试保护构建，它们的结果不能自动升级为最终固定 `.dev` 候选验收。

## 7. 仅列出的待裁定事项

- 21:173 原文同时写“最多 3 次（间隔 1、2、4 s）”。首次重试实现前需协调者确认计数解释：总尝试 3 次还是失败后重试 3 次；本准备不暗选，并保持运行中重启规则独立。
- 精确 `.dev` identifier／固定 app_data_dir 的最终 Tier A，与隔离测试身份／双 guard 的验证对象必须在具体候选形成后说明清楚。若最终验收必然进入真实默认区，先按上节取得对象化授权；不以旧 HOME launcher、唯一测试 ID 或 synthetic bridge 代替。无需因此重开单窗口、目录不可配置、无常驻服务等已定产品决策。

截至本材料交付，74 的阻塞与验收状态不变；唯一新增交付是本外部准备目录。

