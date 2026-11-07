# Tier A 候选准备与验收对象

本机固定 Tauri CLI 2.12.4 的 `build` 与 `bundle` 均提供 `--no-sign`。候选应从完整产品提交和独占构建窗口产出，命令沿用已实现的生产资源入口。

```sh
pnpm --filter @durio/desktop build
pnpm gateway:build "$tier_a_work/gateway"
cargo build --locked -p durio-supervisor
pnpm tier-a:stage --target aarch64-apple-darwin \
  --gateway "$tier_a_work/gateway" \
  --supervisor "$tier_a_target/debug/durio-supervisor" \
  --output "$tier_a_work/stage"
pnpm tier-a:stage --verify "$tier_a_work/stage"
pnpm --filter @durio/desktop tauri build --debug \
  --bundles app --no-sign --config "$tier_a_work/stage/tauri.tier-a.json"
```

`tier_a_work` 使用本轮私有短路径，两个资源输出开始时均不存在。`tier_a_target` 与本次获准的 `CARGO_TARGET_DIR` 一致。命令采用本机原生 arm64 host target 与 Cargo debug profile，Tauri `.app` 嵌入生产 `frontendDist`。记录 SDK、系统版本、Rust/Cargo/Node/Pi/Tauri 版本、`.app` 绝对位置、commit/tree、`Info.plist` 的 identifier、arm64／最低系统版本、宿主与每个 helper 的 SHA-256、staging 清单与实际资源路径的比对。`externalBin` 的监督器应出现在 `Contents/MacOS/durio-supervisor`，Gateway 的 JS 和 native module 分别从 `Contents/Resources/durio/gateway/dist/main.mjs` 与 `Contents/Frameworks/durio/pi-tui/darwin-platform.node` 加载。

## 签名与合成验收

- 签名批准以前冻结 A 的实际 `.app` 与哈希。候选 B 从同一产品提交及同一固定输入重新构建，分别记录重建输入与哈希。准备现有 `Durio Dev` 身份对应的指纹与 Keychain 位置时，由用户明确指定或授权仅核对该身份。证书缺失、身份不符、任何意外信任提示均停止。证书新建属于独立动作。
- 获准后只签清单中的 Node、Pi `.node`、`durio-supervisor` 与外层 `.app`，外层使用 `entitlements/host.plist`。Node 初始使用 `entitlements/node.plist` 和 identifier `app.durio.desktop.dev.node`，Pi 模块无 entitlements。Codex 与同包 helper 保留来源签名。记录所有实际 entitlements 和 designated requirement，Node 签名前后分别记录哈希。staging 的固定来源校验作用于签名前输入，签名后的 Node 哈希通过候选绑定记录。
- 合成 A/B 可以用构建配置覆盖 `app.appDirectoriesOverride` 的 `config`、`data`、`localData`、`cache`、`log` 为本轮独立绝对路径，并在主窗口配置 `incognito: true` 选用非持久 WKWebView data store。Tauri 2.12.5 和 Wry 0.57.1 的本机源码提供这些接口。使用相同 `app.durio.desktop.dev` 时仍先确认两次构建的实际配置及启动前 data/cache 双 guard，必须覆盖自动重开时环境缺失、路径越界、symlink 换根。正式构建沿用固定 `.dev` 数据区，需另有指定数据对象的授权。该数据区既有 72/v33 分叉史，候选准备阶段不触碰它。
- `0` 次真实模型请求。Keychain 只允许唯一 `app.durio.desktop.dev.model-service` 合成测试 account，按批准动作核对原来不存在、A 创建和读取、B 读取、清理和回验。TCC 仅限用户指定的专用空目录及精确文件，首次提示由用户处理。对 A/B 同一访问动作记录提示、拒绝和实际结果。任何其他凭证、提示、路径或请求都停止。真实固定样本属于票 76 的另一次授权。
- `.app` 双击与二次启动观察先确认收到的是本次候选。退出后使用不会自动重新打开应用的只读观察。验证对象及权限模板沿用 [74 只读准备](../preparation-20261106/README.md#6-稳定签名重建验证最小准备与将来授权模板)。

本页记录可执行步骤，当前未形成具体 `.app` 哈希，也未运行签名、LaunchServices、Keychain、TCC 或默认数据检查。

## 51／63 原生长 IPC 复核的构建条件

使用集成 `5dd165f25845ebce0b5655cfc04203e685e98bb6` 中的
`.scratch/durio-macos-v1/deliveries/51-63-editor-handoff-2026-11-07/NATIVE-PLAN.md`。
该文件 SHA-256 为 `62e149e24e0edb2198c98f7096124ae14a527698e03822cd2ee6611bfd12d7b3`。
实际物化时冻结包含 51／63 与 74 产品提交的最终集成 HEAD、tree 及逐文件摘要。无签名测试壳在独立副本应用最小覆盖，记录产品原字节和壳差异的各自摘要。

1. 复用同一集成中的 `.scratch/durio-macos-v1/deliveries/51-buffer-and-external-changes/review-7dfd-20261107/native-q2/` 作为既有 guard／launcher 参考。采用新测试 identifier、独占短路径、私有账户 home、data、cache、config、localData、log 和非持久 WebView。核对全部实际 Unix socket 路径长度，包括本轮新增的 `activate.sock`。
2. 在 Tauri `setup` 调用 `instance::claim` 前校验批准标记、唯一 identifier、实际配置路径、绝对物理路径与启动环境。缺标记、路径别名／越界及重开环境缺失都停止在建锁和写标记之前。注入 `NoCredentials` 和返回空值的模型环境来源。平台账户 home 由专属测试壳提供，Cargo 包名和实际二进制与普通产品明确区分。保留无标记启动拒绝、路径换根拒绝和凭证库空读／拒写的证据。
3. 复用上面的生产前端、Gateway、staging 和 `--no-sign` 入口。监督器来自候选产品的普通构建，核对实际链接的平台库、Supervisor 及 Node／Gateway／前端清单。构建后绑定 App／宿主／Supervisor 的 SHA-256、测试壳配置和禁用状态的启动标记；保留实际 `.app` 路径。原生窗口由协调者分配。
4. 在禁用状态先运行 guard 与 launcher 的拒绝用例。到执行窗口后，才按 51／63 方案对精确的临时 data 与 Workspace 调用种子夹具。临时库无模型配置，实际长 IPC 只执行 Restore。使用一次有界的受控 App 进程并保存退出回读。证据区分该隔离壳的 WebView 行为和另行验收的稳定签名开发构建。

本段只冻结了来源与构建条件，当前未物化或启动新的测试壳。

### 无数据区独占权时的启动诊断

沿用同一候选绑定和启动 guard，分别使用两套互不共享的临时 data／cache。保存目标由系统面板选在各自数据区外的专用输出目录。每例先核对测试壳 identifier、数据区路径及准确 PID，再观察原生窗口和导出。

1. 首次取得数据区失败。保留合法临时 data 根，在其 `durio.lock` 位置创建普通目录以触发真实打开错误。观察「启动已阻止」与单实例核对的原因，导出诊断包并检查启动失败、版本和 `logsAvailable: false`。回读原锁位置、目录清单和进程，确认此例未创建核心库、日志或 Gateway。
2. 二次转交失败。使用同一隔离协议的合成持锁进程，在确切的 `activate.sock` 接收并拒绝一条打开请求。记录实际请求和拒绝回执。新实例应只显示启动诊断，导出中无持锁者的既有日志。按原字节回读锁持有者的标记、CoreStore 占位和日志占位。两个进程分别按各自入口退出并回读，持锁者仍在时不得从诊断窗进入工作台。

这两例使用独立无凭证测试壳。观察窗口、系统保存面板及保存后的文件，结合 Rust 所核对的真实 Unix socket 和目的路径边界分别留证。
