# P1 最终原生核验 RUNBOOK（静态准备，2026-11-09）

> **性质声明（全文适用）：** 本 RUNBOOK 驱动的是**未签名隔离测试壳 N** 的一次原生核验。它**不是** Tier A 稳定签名验收，**不是**真实 Keychain 证据，也**不是** TCC 证据；N 使用 NoCredentials、空模型来源和私有目录，结论只适用于绑定的候选与该隔离壳。普通 A 只构建、冻结，从不启动。

准备分支 `codex/p1-native-final-prep`，基于 INT `6a25861bd3f10db37188458bbc4d2708ba58c046`。本次只写文档和脚本：未构建、未启动 App、未 seed、未跑 Rust 构建或测试、未占重型锁。已执行的只有轻量静态检查，见 [STATIC-AUDIT.md](STATIC-AUDIT.md)。

旧准备 `/private/tmp/durio-p1-native-final-20261108-94g6NN` 已随重启丢失，本目录按 [HANDOFF「原生工作」](/Users/nineofour/Documents/Durio-handoffs/2026-11-08/HANDOFF.md) 列出的边界重建，未复用旧绑定。设计沿用以下已归档做法，具体值全部重新取得：

- q2 壳（`51-buffer-and-external-changes/review-7dfd-20261107/native-q2/`）：包名改名隔离、guard、fail-closed launcher、controller 只认自有 PID。
- 73 `metrics-native-1/`：只给壳宿主插 LLVM，只把字节相同的产品行映射回产品。
- 74 `host-and-assets-20261107/APP-BUNDLE.md`：staging、`appDirectoriesOverride`、incognito、blocked 两例。
- `51-63-editor-handoff-2026-11-07/NATIVE-PLAN.md`：长 IPC Restore 流程。
- 72 原生事件（`p1-coordinator/72-native-incident/`）：CUA 查询自动重开 App 并占用默认开发数据区。

## 1. 参数与绑定

所有候选相关值只来自参数文件，模板为 [scripts/params.example.json](scripts/params.example.json)，脚本内不写死。`guard.py bind` 做以下核对，然后在新建的私有根写入 `params.lock.json`。之后每个脚本都核对参数文件与锁定副本逐字节一致。

- `candidateCommit^{tree}` 等于 `candidateTree`，`hookCommit^{tree}` 等于 `hookTree`。
- 两个 commit 去掉 `.scratch/` 后的完整 `ls-tree` 相同，包括模式、对象和路径。也就是说，普通 hook 实际运行的产品与最终档案 HEAD 产品字节及执行位相同。两个 SHA 分别记录，不把 hook 说成在档案 HEAD 上重跑过。
- hook 绑定 JSON 的 SHA-256 等于参数值，并且其中记录了 `hookCommit`、监督器 SHA 和 Desktop 单测二进制 SHA。
- 两个 hook 产物是自有、可执行的常规文件，实际 SHA 等于参数值。路径应指向 hook 结束时用 APFS clone 保留的副本：共享 target 中的同名产物会被其他树覆盖。

## 2. 隔离边界

| 对象 | A：普通 unsigned 候选 | N：隔离测试壳 |
| --- | --- | --- |
| 源码 | `git archive <candidateCommit>` 原样 | 同一归档，加最小覆盖（见 `test-shell.patch`） |
| 包名／二进制 | `durio-desktop` | `durio-desktop-nf`；平台库与监督器库也改名，不与普通产物同名 |
| bundle ID | `app.durio.desktop.dev` | 参数 `nIdentifier`，正则 `app.durio.t<3-16>`，不可等于默认 ID |
| 前端／Gateway／Node／Codex／Pi | 同一份 staging（`scripts/tier-a/stage.ts`，含 `--verify`） | 与 A 相同；构建后逐文件比对 `Resources/durio`、`Helpers`、`Frameworks` |
| 监督器 | 普通 hook 实际产物（参数 SHA） | 同一产物，未插桩 |
| 构建命令 | `tauri build --debug --bundles app --no-sign --no-binary-patching` | 同左，宿主 crate 经 `RUSTC_WORKSPACE_WRAPPER` 加 `-C instrument-coverage` |
| 启动 | **永不启动**。去掉 `.app` 后缀冻结为 `durio.app.frozen-unsigned`，避免 LaunchServices 当作应用 | 只经 `launcher.py` 启动 |
| 数据 | 无 | 每个 profile 私有 HOME、account、data、config、cache、localData、log、tmp |
| 凭证 | 无 | `NoCredentials`：读一律 Missing，写一律 Denied；不打开钥匙串 |
| 模型 | 无 | 空模型来源（`|_| None`），不读进程环境 |
| WebView | — | normal：主窗口 `incognito=true`；blocked：保持产品原配置，观察产品自身的诊断窗设置 |
| 签名 | 不签名，不执行 `codesign`／`security` | 同左 |

N 的覆盖只有以下几处（`prepare.py overlays()`），每个锚点都要求恰好命中一次：

1. `Cargo.lock` 与三个 manifest 改名；`tauri.conf.json` 改 identifier 与 productName。
2. `main()`：`tauri::Builder` 之前调用 `native_final_guard::before_builder`。失败时退出 64。
3. `setup()`：`claim_instance` 之前调用 `before_claim`。
4. `start_application`：模型来源改为空，凭证库改为 `NoCredentials`。
5. `setup_window`：`window.build()?` 包一层 `record_webview`，记录实际 `WKWebsiteDataStore.isPersistent`。这一行不计产品覆盖。
6. `crates/platform/src/macos.rs` 的 `user_home` 只读 launcher 给出的 `DURIO_NF_ACCOUNT_HOME`，缺失即失败。

### 两道 guard 与限时 marker

- **宿主侧**：`guard.py preflight PARAMS LABEL`。构建前跑 `build`，每次真实实例启动前由 controller 自动跑 `<round>-before-claim`。核对：
  - INT HEAD 等于绑定候选且 clean；
  - 可用空间 ≥4 GiB；
  - 两个 profile 的 `activate.sock`、`supervisor.sock`、`gateway.sock` 均 <104 UTF-8 字节；
  - 全部路径不落在真实账户 `~/Library`、默认 `app.durio.desktop.dev` 区或 `Keychains` 下；
  - 私有根下没有残留进程；
  - marker 处于禁用状态。
- **壳内 Builder 前**：`before_builder` 读私有根下的 marker，核对：
  - 自有常规文件，`testMarker`、`identifier` 正确且 `enabled=true`；
  - `notAfter` 未过期；
  - `nonce` 等于 launcher 注入的 `DURIO_NF_NONCE`；
  - `profile` 路径与固定布局逐项相等；
  - `HOME`、`DURIO_NF_ACCOUNT_HOME` 为私有值；
  - 各目录为自有、非 symlink；
  - socket 在预算内。

  通过后才把五个 app 目录覆盖到 profile。LaunchServices 或 CUA 自动重开时没有 nonce 和私有 HOME，在 Builder 之前就以 64 退出，不建锁、不写 marker、不启动 Host。这是对 72 事件的结构性防护。
- **壳内认领前**：`before_claim` 核对 Tauri 实际解析的 data、config、localData、cache、log 和平台账户主目录逐项等于 profile，再进入 `instance::claim`。
- **launcher**：只接受参数文件路径一个参数。核对：
  - marker 与 profile 路径；
  - App 与监督器 SHA 等于 marker；
  - 目录所有权、无 symlink 祖先。

  然后以白名单环境 `execve`，同一 PID，环境只有 `HOME`、`DURIO_NF_ACCOUNT_HOME`、`DURIO_NF_NONCE`、`TMPDIR`、`PATH`、`LLVM_PROFILE_FILE`。拒绝时退出 64。
- **marker 生命周期**：限时 `markerTtlSeconds`，60–3600 秒。controller 在启动前启用，在 `finally` 中禁用，并在退出后验证 launcher 拒绝（64）。

## 3. 执行顺序

前置条件：

- 53／62、70 的修复和受影响复审都已整合；
- 协调者冻结最终 INT，并用独立 target 跑过普通 hook，hook 产物已用 APFS clone 保留；
- 用户或协调者分配原生窗口。

标「锁」的命令一律写成 `lockf /Users/nineofour/Documents/Durio-handoffs/2026-11-09/heavy.lock <command>`。所有命令在 `scripts/` 下用 `python3 -B` 运行，`umask 022`。

| 步 | 命令 | 锁 | 产出／判定 |
| --- | --- | --- | --- |
| 0 | `static_audit.py <evidenceRoot>/static-audit.json`；`test_launcher.py -v` | — | 在最终候选树上重跑：锚点、禁令词、socket 预算、launcher 拒绝 |
| 1 | `guard.py bind PARAMS` | — | 私有根 `params.lock.json`；任一核对失败即停止 |
| 2 | `prepare.py PARAMS` | — | `src`／`src-n`、`source-binding.json`、`test-shell.patch`；不构建 |
| 3 | `guard.py preflight PARAMS build` | — | `guard/build.json` |
| 4 | `pipeline.py PARAMS frontend`、`gateway`、`stage` | 锁 | 共享前端、Gateway、staging 及 `--verify` |
| 5 | `pipeline.py PARAMS guard-tests` | 锁 | 壳内 5 个 guard 单测（含 LaunchServices 式无环境重开的拒绝）；用 `TAURI_CONFIG` 指向 staged 前端 |
| 6 | `pipeline.py PARAMS bundle-a` | 锁 | A 冻结与 `a-binding.json`；`launched:false` |
| 7 | `pipeline.py PARAMS bundle-n` | 锁 | `built-binding.json`；插桩日志必须含 `durio_desktop_nf`；N 与 A 共享资源逐文件一致；marker 已禁用、launcher 拒绝 64 |
| 8 | `seed.py PARAMS` | 锁 | 用 hook 的 Desktop 单测二进制运行既有 ignored 夹具：票 50 登记 Workspace，票 63 留下已收束批次。种子后 `edit.txt` 为批次结果、`activeRuns=1` |
| 9 | `controller.py run PARAMS normal-1`（前台） | 锁（整轮） | 见 §4.1 |
| 10 | `controller.py run PARAMS blocked-1`（前台） | 锁（整轮） | 见 §4.2 |
| 11 | `coverage.py PARAMS` | — | 合并全部 profraw（含二次实例），产出 `callbacks.json` 与产品行 LCOV |
| 12 | `readback.py PARAMS residue normal|blocked OUT` | — | 私有 HOME／cfg／ldata／cache／log 残留清单 |

`seed.py` 记录的边界：两个夹具按账户记录中的主目录计算禁区，只做路径元数据比较，不读取钥匙串内容。初始的 accepted Run 必须由 App 启动时正常 reconcile 收束；Restore 之前读回 `activeRuns=0`，并确认没有模型配置、请求和执行，不手改库来造通过。

## 4. 必需 UI（只在精确 PID 存活时操作）

**CUA 规则：**

- 每次 CUA 查询前先跑 `controller.py alive PARAMS ROUND`，核对 PID、`lstart` 与 image。只有 exit 0 时才能查询；exit 3 时禁止任何 CUA 调用。
- 只用 `get_window_state(pid, …)` 等按 PID 的接口。不用 bundle ID 或路径调用 `launch_app`／`get_app_state`；它们可能自动启动 App。
- 退出后不再用 CUA 核验退出，只读 controller 的 `exit.json`。
- 任何意外的授权、钥匙串、TCC 或系统设置弹窗都不点击，立即停止并记录。

### 4.1 normal-1（51／63 长 IPC、74 正常启动、二次实例、正常导出）

1. **正常启动**：启动诊断五步通过，Workspace 为种子目录。运行 `state … after-start`，要求 `activeRuns=0`、`modelSettings=0`、`modelRequests=0`、`attempts=0`、`toolCalls=0`、`commandReceipts=0`、`webview.isPersistent=false`。
2. **Monaco 脏标记**：打开 `edit.txt`，键入唯一标记 `NF-M1-<时间>`。运行 `state … dirty`，确认 `buffer_draft` 有该内容，磁盘仍为批次结果。
3. **Restore 门控**：在批次审阅中对 `edit.txt` 发起拒绝／恢复。看到门控列出该目标后运行 `state … gate`，此时磁盘未变。门控出现即证明宿主收到了真实 WebView 的 Probe 答复；夹具直接答复不计。
4. **缓冲保留**：选择「让 durio 先写，我的缓冲保留待合并」，然后运行 `state … restored`：
   - `editTxt.isSeedBaseline=true`，即磁盘回到基线 `line 1\nline 2\nline 3\n`；
   - `checkpoint_restore`／`restore_item` 有结果；
   - Monaco 仍显示 M1。
5. **磁盘恢复后可再编辑**：键入第二个标记 M2 并确认编辑成功，证明宿主写入完成后长 IPC 回执释放了界面。运行 `state … re-edit`。
6. **二次实例转交／聚焦**：⌘W 关窗（产品语义为隐藏）。运行 `controller.py second PARAMS normal-1`：二次进程应以 0 退出（Forwarded），主实例仍是同一身份。再跑 `alive`，然后 CUA 确认主窗口重新可见。
7. **正常诊断导出**：点「导出诊断包」，在系统保存面板中选 `<base>/out-normal/`。运行 `readback.py … export normal`，确认文件在数据区外，并带已持锁实例的日志。
8. **正常退出**：⌘Q 进入退出审阅，对 M1／M2 草稿选「不保存」并确认，App 自然退出 0。controller 写入 `exit.json`、`data.after.json`，并做禁用后的 launcher 拒绝检查。

### 4.2 blocked-1（74 无锁失败诊断导出）

controller 先启动 `holder.py`：在空的 blocked 数据区放 4 个哨兵（`durio.lock`、`exit.marker`、`core.db` 占位、`logs/host.log`），对 `durio.lock` 取 flock，在 `run/activate.sock` 收一条转交请求并回 `0` 拒绝。

1. 只出现「启动已阻止」诊断窗，原因是转交被拒。`webview.json` 应为 `isPersistent=false`，即产品自身 `incognito(true)` 的实际效果。N 没有 Gateway 或监督器子进程（看 `exit.json.seenChildren`），也没有进入工作台。
2. 「导出诊断包」→ 保存面板选 `<base>/out-blocked/`。运行 `readback.py … export blocked`：`logsAvailable=false`，包含启动失败与版本，不包含持锁者的日志。
3. ⌘Q 正常退出 0。controller 随后关闭 holder 的 stdin，holder 释放锁并退出 0。`data.after.json` 应显示 4 个哨兵 `unchanged=true`、锁为 `free`，`holderReceipts` 恰有一条转交请求。

## 5. 证据映射

| 要求 | 证据 |
| --- | --- |
| 51／63 长 IPC | normal-1 的 `state-dirty`／`gate`／`restored`／`re-edit` 与 AX 摘录；`buffer_decision`、`checkpoint_restore`、`restore_item` |
| 74 正常启动 | normal-1 `after-start` 与启动诊断 AX |
| 74 二次聚焦 | `second-1.json`（exit 0、主实例同一身份）＋ 之后的 AX |
| 74 正常导出 | `export normal` 报告 |
| 74 无锁失败诊断导出 | blocked-1 `export blocked`（`logsAvailable=false`）、哨兵与锁回读、`webview.json` |
| 四个 Tauri 回调同次覆盖 | `coverage/callbacks.json`：`setup`（Primary／Err）、`setup_window`（false／true）、`claim_instance`（Primary／Forwarded／Err）、`export_diagnostics`（Owned／WithoutDataArea）。guard、NoCredentials 与改写行不计入；更新 crapper 时用 `main.product.lcov` |

结果只记通过／失败／未验证，保留首个失败、INVALID 及原始文件，不清洗。

## 6. 停止条件

任一出现即停止依赖它的后续步骤，保留现场并报告协调者：

- bind、preflight 或 guard 失败；
- 锚点不唯一；
- 共享资源与 A 不一致；
- 插桩未命中；
- 空间 <4 GiB（新 target 时 <8 GiB）；
- 出现非本轮 PID、身份不符或无法 `alive`；
- 出现任何授权、钥匙串或 TCC 弹窗；
- 数据或输出落在私有根之外；
- seed 结果不符；
- App 非自然退出；
- launcher 在禁用后未拒绝；
- 锁未释放或哨兵改变。

不向任何非本控制器启动的 PID 发信号，不使用宽泛的 `pkill`。

## 7. 需最终候选固定后才能补全

- 参数文件中的全部值：最终 INT commit／tree、hook commit／tree、hook 绑定文件、保留的监督器与 Desktop 单测二进制路径及 SHA、sidecars 来源。当前 INT 树缺 `sidecars/codex`，需指定含 node 与 codex 的固定运行时目录，由 `stage.ts` 按 `runtime-lock.json` 校验。
- 在最终树上重跑 `static_audit.py`：53／62、70 修复可能改动 `main.rs`、`macos.rs` 或 Cargo 依赖计数，锚点要重新唯一命中。
- 种子夹具名称和 ignored 状态、`readback.py` 查询的表名（当前 schema M40）、UI 文案（「让 durio 先写，我的缓冲保留待合并」「导出诊断包」「启动已阻止」）都要按最终前端与 schema 复核。
- 执行时确认三项：`TAURI_CONFIG` 对 `cargo test` 的覆盖生效、rustup 已有 `llvm-tools`、独立 target 所需空间。
- 本准备的轻量检查绑定 `6a25861b`，对最终候选不自动适用。
