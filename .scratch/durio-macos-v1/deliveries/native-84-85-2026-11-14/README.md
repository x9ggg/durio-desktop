# 84／85 集中原生验收（2026-11-14）

集中复核通过，并已由用户于 2026-11-14 接受。#84／#85 已本地 `closed／completed`，实现与验收记录已提交并按用户后续授权快进合入 `main`（`33d58189b`），[合入回读](main-merge.json) 绑定树身份；暂不推送、不写 GitHub。新 A 已构建、签名并完成 #85 布局、任务复选及 Workspace 往返原生观察；#84 的失败阶段、环境地址和受理短窗口沿用已绑定的自动化／WebKit 证据。见 [84 关闭记录](../../issues/84-relay-reason-by-stage-review-followups.md#closeout-record2026-11-14用户接受并本地关闭)、[85 关闭记录](../../issues/85-composer-narrow-buttons.md#closeout-record2026-11-14用户接受并本地关闭)。

## 授权与范围

用户明确要求：「继续完成 #84／#85 的集中原生验收，按验收包构建并签名新的 A，完成复核并保留证据。」

沿用 [集中验收包](../84-85-acceptance-2026-11-14/README.md) 的步骤。构建／签名与原生执行分开，均由 `scripts/agent-checks/heavy.sh` 串行持锁。只构建签名 A；原生复核使用现有历史任务，不为 #84 的短刷新窗口发送真实模型请求。

## 候选与构建

- 当前分支 `codex/84-relay-reason-by-stage`；基点 `7eae4d735e27b43ec97cc4a038e15cd1d487f1a8` 加验收包的 `candidate.patch`，补丁 SHA-256 `73e9acfcbfc8ab55c96ae97fb2b7b3b6829d3a2c31ab5f3e9eef249551b07683`。本轮没有创建临时提交或修改索引。
- [build.py](build.py) 从基点归档构建输入并应用已评审补丁，逐文件与当前工作区核对，得到 [342 个文件的源码绑定](build/source-binding.json)。每个构建步骤前后再次核对原仓库和冻结副本。#84 的六个源码／测试文件未变，产品差异仍只有 #85 的按钮样式。
- 源码副本和独立 `source/target` 在 `/Users/nineofour/Durio-artifacts/2026-11-14/native-84-85/`，依赖与 sidecars 从本地 APFS clone，无网络安装。没有 N 测试壳覆盖或二进制补丁。
- 沿用 [a38eaf6b 的 A 构建流程](../final-a38eaf6b-2026-11-10/README.md) 的前端、Gateway、资源 staging／verify、Tauri unsigned bundle 和签名顺序。本候选含未提交改动，因此以基点＋补丁＋源码逐文件哈希取代旧脚本的 clean-commit 前置；不把它记成已提交候选。
- 原有 `pnpm check` 结果按同一产品源码复用。本轮从冻结源码重新构建监督器并绑定哈希，没有借用未经绑定的旧监督器产物，也没有声称新跑普通 hook。

| 步骤            | 结果                                     | 原始证据                                |
| --------------- | ---------------------------------------- | --------------------------------------- |
| TypeScript 检查 | exit 0                                   | [01](build/01-typecheck/result.json)    |
| 前端 Vite 构建  | exit 0；保留大 chunk 提示                | [02](build/02-frontend/result.json)     |
| Gateway 构建    | exit 0                                   | [03](build/03-gateway/result.json)      |
| 监督器构建      | exit 0                                   | [04](build/04-supervisor/result.json)   |
| Tier A staging  | exit 0                                   | [05](build/05-stage/result.json)        |
| Tier A 资源校验 | exit 0                                   | [06](build/06-verify-stage/result.json) |
| Tauri A 打包    | exit 0，`--no-sign --no-binary-patching` | [07](build/07-bundle-a/result.json)     |

每步同目录保留命令参数、stdout／stderr 和退出结果。未签名冻结件共 204 个文件、1 个 Codex manifest 符号链接；[a-binding.json](build/a-binding.json) 绑定源码、资源清单与监督器。

## 签名与产物

- 新 A：`/Users/nineofour/Durio-artifacts/2026-11-14/native-84-85/signed/a/durio.app`。
- 身份：`97D3EFB6F2741CE2124928DD9DF16FD00071FA23`，Apple Development，Team `4WSZ5T33CY`；Identifier `app.durio.desktop.dev`。
- 外层 CDHash：`5dc67827fde5759064901d19ce05a4d10840542a`。
- [签名准备记录](signing-procedure.json) 绑定直接复用的签名脚本和 entitlements；[sign.log](signing/sign.log) 记录全部命令，签名命令正常返回 0，无交互阻塞或看门狗超时。
- [逐对象记录](signing/record.json)：四个 Mach-O 因签名改变，200 个文件不变，新增 `CodeResources`，无删除，`explained=true`。Codex 三个 Mach-O 保留 OpenAI Team `2DC432GLL2` 的签名并逐一通过 strict 校验。
- 全包 `codesign --verify --deep --strict` exit 0。外层 DR 与上一轮 A 逐字相同，[旧 DR 显式校验](signing/cross-dr-literal.json) exit 0。
- [205 个文件的 SHA-256 清单](signing/bundle-sha256.txt) 自身 SHA-256 为 `f7e67710bdac8e0a5422c8357e28c6bfe79c8c133a22ad1d76276ce2eba101ac`；[READY.json](signing/READY.json) 记录交给原生执行者前的身份。其中 `launched:false` 是签名交回时的事实，后续启动记录见原生部分。
- [spctl 观察](signing/spctl-observation.json) exit 3（rejected）：本轮为未公证的 Apple Development Tier A，与前轮相同，不作 Developer ID 发布验收。

### 保留的记录步骤失败

签名本身一次成功，未重签。新归档包装脚本有两处错误，均在签名成功之后：

1. `record.py` 已写入 `record.json`，包装层又以同名独占创建命令回执，触发 `FileExistsError`。现将命令回执名改为 `record-command.json`；[中断说明](signing/recording-interruption.json) 保留事实，只恢复后续记录。
2. 首次显式 DR 检查缺少 `-R` 字面量的 `=` 前缀，codesign 将内容当成文件名，exit 1。[原始错误](signing/cross-dr.json) 保留；按前轮命令补回前缀后得到独立的 [exit 0 记录](signing/cross-dr-literal.json)。

这两项不改变候选源码或已签名包，也未将失败记成通过。

## 原生复核

详细操作、AX 与截图见 [原生报告](native/README.md)。界面由单独的执行者通过 CUA 原生 API 操作；Workspace 切换通过 cmux 专用终端执行 `open -a`，结束后该终端已关闭。

| 验收步骤       | 结果与证据                                                                                                                                                                                         |
| -------------- | -------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| 启动新 A       | PASS：签名身份与交回记录一致，核心库 v40、隔离自检与 Gateway 均正常；[启动 AX](native/s0-launch.ax.txt)                                                                                            |
| 窗口宽度       | 实测 1100×760；[CoreGraphics 原始 bounds](window-bounds.json) 绑定主窗口 PID 57510、windowNumber 4501；不是仅凭默认配置推断                                                                        |
| 长续作说明     | PASS：原生说明换为 3 行，两个按钮各自单行；[s1](native/shots/s1-continuing.jpg)                                                                                                                    |
| 无横向滚动     | PASS（原生观察）：向右滚动探测前后 AX 与布局无位移；[探测后](native/shots/s1b-horizontal-probe.jpg)。精确 `scrollWidth` 测量仍取集中验收包的 WebKit 结果                                           |
| 新任务与复选   | PASS：点击「新任务」后显示新任务说明、按钮禁用且布局正确；重选历史 Run 后恢复原任务第 4 轮和可用按钮；[s2](native/shots/s2-new-task.jpg)、[s3](native/shots/s3-reselected.jpg)                     |
| Workspace 往返 | PASS：ws-card 显示新任务、按钮禁用和本项目 1 张 Run 卡；切回 ws-60014fae 恢复原任务第 4 轮、4 张 Run 卡与正确布局；[s4](native/shots/s4-ws-card.jpg)、[s5](native/shots/s5-workspace-returned.jpg) |
| 正常退出       | PASS：⌘Q 后确认退出；`forced:false`，Gateway 57545／监督器 57534 均 `OnTerminate`，问题列表为空；没有 Durio 残留进程，`run/` 为空，重型锁已释放                                                    |

前后 Run=5、ModelRequest=23、Attempt=25，未新增模型请求。没有修改模型设置、Keychain、TCC 或信任设置。没有将 #84 的短刷新窗口、失败阶段或环境地址拒绝宣称为本轮原生新测；这些证据仍是已通过的自动化／WebKit。460／400 的可选原生观察未扩测，固定宽度回归复用既有 WebKit。

[退出后最终回读](final-readback.json)：342 个源码文件与冻结绑定全部一致，205 个签名包文件与签名清单全部一致，工作区产品差异仍等于已评审补丁。

维护文档、验收报告格式、差异空白与本轮相对链接的最终检查见 [final-checks.log](final-checks.log)。

用户接受后的提交准备包含原先未跟踪的原始证据。[暂存差异检查](closeout-whitespace-check.json) 在完整范围报告 TAP／构建日志及 AX 原文的行尾空格或末尾空行；为保留回执哈希和原字节，不清洗这些 `.txt`／`.log`。产品、脚本与文档范围的暂存空白检查通过。
