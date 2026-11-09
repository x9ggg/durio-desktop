# P1 最终原生核验：观察记录（2026-11-09，checkpoint 1，未完成）

> 适用范围：未签名隔离测试壳 N（`app.durio.tnf1109r`，NoCredentials、空模型来源、私有 HOME／data／log、incognito WebView、宿主 LLVM 插桩）。**不是** Tier A 稳定签名，**不是**真实 Keychain／TCC 证据。普通 A 只构建、冻结，未启动。

## 绑定

| 项 | 值 |
| --- | --- |
| 候选（INT `codex/p1-remaining` HEAD，clean） | `78ce373dc9bddc3c789fa1fdec0e172d06a61e04`，tree `865f09580e99c75a2192b3023bda675fcd724184`（产品字节同 `d530c3b2`） |
| 普通 hook | 同一 commit，本 worktree 独立 `./target`，`pnpm check` 经 `lockf heavy.lock`，exit 0；Desktop 单测 990 passed／22 ignored。原件与绑定：[03-ordinary-hook](../../../checks/native-final-run-20261109/03-ordinary-hook/)，`hook-binding.json` SHA-256 `f4b6925e…a3426f693` |
| hook Desktop 单测二进制 | `/private/tmp/dnfhook1109/desktop-test.bin`（APFS clone）`0880ae3e06cb44ea33e3fd2952a83458814a0b2c48040bad4fc29189546290d9` |
| hook 监督器 | `/private/tmp/dnfhook1109/durio-supervisor`（APFS clone）`d99f7709a02628abe9f8d063968dd3a9eb7b1c8077c0e8c2cda7fee3e09418c2` |
| N 宿主 | `/private/tmp/dnf1109/n/DurioNativeFinal.app/Contents/MacOS/durio-desktop-nf` `ced7fc1052919171bd3395aced18e14f0137f91d0e94949e444c8ad9437afe55`；插桩日志命中 `durio_desktop_nf`；N 监督器 = hook 监督器 |
| A（冻结，未启动） | `/private/tmp/dnf1109/a/durio.app.frozen-unsigned`，`durio-desktop` `34365b86…d7bca6`，`launched:false`、`noSign:true`、`noBinaryPatching:true`（[a-binding.json](run-1/build/bundle-a/a-binding.json)） |
| 参数 | [params.json](params.json)；绑定锁 `/private/tmp/dnf1109/params.lock.json` |

## 逐项结果

| 项 | 结果 | 证据 |
| --- | --- | --- |
| 步 0 static_audit（最终树） | PASS：ok=true，7 个覆盖锚点各命中一次，19 处命中、未许可 0，socket 预算 ≤60 B | [01-static-audit](../../../checks/native-final-run-20261109/01-static-audit/receipt.json)、[static-audit-final-tree.json](static-audit-final-tree.json) |
| 步 0 test_launcher | PASS 3/3 | [02-test-launcher](../../../checks/native-final-run-20261109/02-test-launcher/receipt.json) |
| 种子夹具名／ignored、表名、UI 文案复核 | PASS：两个夹具名与 `#[ignore]` 存在；readback 13 张表在 schema 中各定义一次，core.db user_version=40；四段 UI 文案在最终前端中存在 | 本节命令输出（见 `run-1/seed/after-seed.json`） |
| bind／prepare／preflight／frontend／gateway／stage／guard-tests／bundle-a／bundle-n | PASS（guard 单测 5/5；N 共享资源与 A 逐文件一致；marker 禁用后 launcher 拒绝 64） | [run-1/guard](run-1/guard/)、[run-1/prepare](run-1/prepare/)、[run-1/build](run-1/build/) |
| seed | PASS：`edit.txt` 为批次结果，`activeRuns=1` | [run-1/seed](run-1/seed/) |
| 74 正常启动 | PASS：五步诊断（单实例／数据目录与迁移 v40／隔离自检／Gateway 协议 v11）；`activeRuns=0`（启动 reconcile 收束）、模型设置／请求／attempt／tool call／receipt 均 0；`webview.isPersistent=false` | [state-after-start.json](run-1/rounds/normal-1/state-after-start.json)、[n1-01-start.txt](run-1/ax/n1-01-start.txt)、截图 `n1-01-start.png` |
| 51／63 Monaco 脏标记 | PASS：键入 `NF-M1-0856`，标签「未保存」，`buffer_draft` 含该内容，磁盘仍为批次结果 | [state-dirty.json](run-1/rounds/normal-1/state-dirty.json)、`n1-05-dirty-full.json`、`n1-04-dirty.png` |
| 51／63 Restore 真实门控 | PASS：点 edit.txt「拒绝此文件（恢复）」后出现「durio 要写入你正在编辑的文件…」并列出 edit.txt 与三个选项；此时磁盘未变 | [state-gate.json](run-1/rounds/normal-1/state-gate.json)、`n1-06-gate.json`、`n1-06-gate.png` |
| 51／63 允许写入但缓冲保留 | PASS：选「让 durio 先写，我的缓冲保留待合并」；`buffer_decision.choice=writeFirst`，`checkpoint_restore`／`restore_item` outcome=restored；Monaco 仍为 M1 并提示磁盘已改变 | [state-restored.json](run-1/rounds/normal-1/state-restored.json)、`n1-08-restored.json`、`n1-08-restored-review.png` |
| 51／63 磁盘恢复基线且缓冲可再编辑 | PASS：磁盘 = `line 1\nline 2\nline 3\n`（isSeedBaseline=true）；再键入 `NF-M2-0857`，draft 更新为 M1+M2 | [state-re-edit.json](run-1/rounds/normal-1/state-re-edit.json)、`n1-10-re-edit.json` |
| 50 Monaco 编辑、保存 | PASS：编辑见上；保存先因依据版本过时被拒（「没有保存：磁盘上的文件已改变…」），选「用我的内容覆盖磁盘版本」后状态「已保存 · 磁盘版本 10edabf2 · 77 B」，磁盘内容 = 缓冲 | `n1-11-save.json`、`n1-12-saved.json`、[state-saved.json](run-1/rounds/normal-1/state-saved.json) |
| 62 来源标签与接受 | 部分 PASS：卡片出现「已恢复」（恢复后）与「含你的修改」（保存后）；Diff 内「接受此文件（磁盘现在的版本）」后卡片「已接受 · 10edabf2b379」、批次 3 项待审阅。「归属不确定」「不在 Agent 写入范围」**未验证**：合成批次只有夹具写入与本次用户保存，无法产生这两种来源。Inline Diff 头部不显示来源标签（产品设计只在卡片显示，非缺陷） | `n1-08-restored.json`、`n1-12-saved.json`、`n1-13-diff.json`、`n1-14-accepted.json`、截图 `n1-14-accepted.png`／`n1-15-after-second.png` |
| 74 二次实例转交与聚焦 | PASS（可见性）：⌘W 后窗口 248 `is_on_screen=false`；二次进程 pid 20558 exit 0，主实例同 pid 15084／同 lstart；之后窗口 248 `is_on_screen=true`。是否成为前台 App 未单独断言 | [second-1.json](run-1/rounds/normal-1/second-1.json)、[n1-15-second-windows.txt](run-1/ax/n1-15-second-windows.txt) |
| 74 正常诊断导出 | **未验证（阻塞）**：点「导出诊断包」弹出系统保存面板（窗口 289，默认位置为真实账户 Documents）。面板跨进程托管，AX 树只有菜单栏；按 pid 的前台 ⌘⇧G、窗口内像素点击、桌面级 HID 点击 Cancel 三次均无效果。未保存任何文件 | 截图 `n1-17/18/19-savepanel.png`（三张同 SHA，面板未变） |
| 73 退出路径（步 6、8） | **未验证**：保存面板为模态，经菜单 AX「Quit DurioNativeFinal」后未出现退出审阅，App 仍存活 | `n1-20-after-quit-menu.json`、`n1-20-after-quit-menu.png` |
| 53 关闭期间的批次卡片 | **未验证**：依赖退出流程 | — |
| blocked profile（无锁失败诊断导出） | **未验证**：未开始（normal-1 未结束，且导出同样依赖保存面板） | — |
| 四个回调 LLVM 覆盖 | **未验证**：App 未退出，profraw 未写出；coverage.py 未运行 | — |

## 未发现产品缺陷

本轮观察到的行为均与设计一致：恢复后编辑器提示「来源未知」是 `externalView` 的既定文案（事件不证明写入者）；保存面板阻塞是系统面板对自动化不可达。

## 现场（checkpoint 时）

- N 主实例 pid **15084**（lstart `Mon Nov  9 08:52:39 2026`）存活，系统保存面板（窗口 289）打开等待用户。Gateway pid 15118 为其子进程。
- `controller.py run … normal-1` 在 `lockf heavy.lock` 内前台等待 App 退出，**全局重型锁被本轮占用**；marker 启用中，`notAfter` 为启动后 3600 s。
- 继续条件：用户在保存面板中选择 `/private/tmp/dnf1109/out-normal/` 并保存（可完成步 7），或点 Cancel；之后由执行者继续步 8（⌘Q → 退出审阅）、blocked-1（其导出同样需要用户操作保存面板）、coverage.py、readback。
- 放弃条件：如需立即释放锁，只能向自有精确 PID 15084 发送终止信号（非自然退出，步 8／73 记 FAIL/未验证）。本执行者未这样做。
