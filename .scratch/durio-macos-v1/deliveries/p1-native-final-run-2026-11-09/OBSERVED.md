# P1 最终原生核验：观察记录（2026-11-09，checkpoint 2）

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
| 74 正常诊断导出 | **未验证**：checkpoint 1 后用户在面板中操作并报告已选 `/private/tmp/dnf1109/out-normal/` 保存；回读时目录为空，私有根内无任何 `durio-diagnostics*`，界面无「诊断包」结果提示。LLVM 计数显示该次 `export_diagnostics` 走了 `return Ok(None)`（面板未交回路径）。按协调者指示未再弹面板 | [export-normal.json](run-1/rounds/normal-1/export-normal.json)（files=[]）、`n1-21-after-user-save.json`、[callbacks.json](run-1/coverage/callbacks.json)（第 198 行 Owned 分支 0 次） |
| 73 退出路径（步 6、8） | PASS：前台 ⌘Q → 「退出 durio」审阅（取消／确认退出并停止活动；缓冲已保存故无未保存行）→ 确认 → App 自然退出 0；监督器 15109、Gateway 15118 收束且无残留；禁用 marker 后 launcher 拒绝 64；`activeRuns=0`，`buffer_draft` 清空。步 6 ⌘W 隐藏见二次实例一行。checkpoint 1 时经菜单 AX Quit 未生效，是因为当时保存面板模态在前 | [n1-22-quit-review.txt](run-1/ax/n1-22-quit-review.txt)、`n1-22-quit-review.png`、[exit.json](run-1/rounds/normal-1/exit.json)、[data.after.json](run-1/rounds/normal-1/data.after.json) |
| 53 关闭期间的批次卡片 | **未验证**：退出时批次早已收束、无活动 Run，退出审阅中不出现批次行；合成 seed 无法在关闭期间保留进行中的批次 | `n1-22-quit-review.txt` |
| blocked profile（无锁失败诊断导出） | PASS：合成持锁者取锁并拒绝转交（收到 1 条请求 `[]`，回 0）；N 只出「durio · 启动诊断」窗口，「启动已阻止 · 单实例核对失败（无法转交打开请求：原实例没有接收打开请求）」，无子进程（seenChildren={}），WebView `isPersistent=false`；导出写到 `/private/tmp/dnf1109/out-blocked/durio-diagnostics.jsonl`（SHA `419e758c…84d5`），`logsAvailable=false`，含启动失败与版本，不含持锁者日志；⌘Q → 退出审阅 → 确认 → 自然退出 0；4 个哨兵 unchanged、锁 free，holder 退出 0；launcher 禁用后拒绝 64 | [state-diag.json](run-1/rounds/blocked-1/state-diag.json)、[export-blocked.json](run-1/rounds/blocked-1/export-blocked.json)、[exit.json](run-1/rounds/blocked-1/exit.json)、[data.after.json](run-1/rounds/blocked-1/data.after.json)、[b1-01-diag.txt](run-1/ax/b1-01-diag.txt)、`b1-07-exported.png` |
| 四个回调 LLVM 覆盖（三个 profraw：normal 主实例、二次实例、blocked） | 部分 PASS：`setup` 14/14（Primary 与 Err 两支均命中），`setup_window` 19/19，`claim_instance` 11/12（Primary／Forwarded／Err 均命中；未命中的 845 行是启动打开请求超限分支），`export_diagnostics` 27/28：WithoutDataArea 与 `Ok(None)` 命中，**Owned 分支（198 行）未命中**，因为 normal 导出没有拿到路径 | [callbacks.json](run-1/coverage/callbacks.json)、[main.product.lcov](run-1/coverage/main.product.lcov)；`native.lcov`／`native.profdata` 同目录 |
| readback 残留 | PASS：两个 profile 的私有 home／cfg／ldata／log／tmp 为空；normal cache 只有隔离 shell 的 `exec/{home,tmp}`；acct 只有自建空 `Library/Keychains` | [residue-normal.json](run-1/rounds/residue-normal.json)、[residue-blocked.json](run-1/rounds/residue-blocked.json) |

marker：blocked-1 启动时 controller 按 RUNBOOK 写入新的限时 marker（新 nonce、新 notAfter），结束后禁用；参数绑定 `params.lock.json` 未变，未重新绑定，原绑定记录保留。

## 系统保存面板的自动化尝试（cmux-cua；未改任何 TCC／系统设置）

| # | 时间 | 方法 | 目标 | 结果 |
| --- | --- | --- | --- | --- |
| 1 | 08:59 | App pid 的 AX 树 | pid 15084 窗口 289 | 只有菜单栏，面板控件不可见 |
| 2 | 08:59 | 前台 ⌘⇧G | pid 15084 窗口 289 | 无效果 |
| 3 | 09:00 | 窗口内像素点击 Save As | pid 15084 窗口 289 | 无效果 |
| 4 | 09:00 | 桌面级点击 Cancel（当时 capture_scope=window，点击实际未生效） | 屏幕坐标 | 无效果 |
| — | 约 14:00 | 用户手动操作 normal 面板 | — | 面板关闭，但 `export_diagnostics` 返回 None，未写文件 |
| 5 | 14:03 | 找到真正宿主 `openAndSavePanelService` pid 24357，AX | 窗口 335 | AX 树为空（degraded，建议像素） |
| 6 | 14:04 | 对服务 pid 前台 ⌘⇧G → type_text 路径 → 前台 Return | pid 24357 窗口 335／338 | ⌘⇧G 打开 Go to Folder，路径正确输入；Return 后**整个保存面板关闭**，返回 None，无文件 |
| 7 | 14:05 | 同上，Return 用后台投递 | pid 25376 窗口 353 | 同 6：整个面板关闭，返回 None |
| 8 | 14:07 | capture_scope=desktop＋get_desktop_state（只裁剪面板区域存档，全屏截图已删）；Go to Folder 中桌面级双击候选行 | pid 26069 窗口 364 | 无效果（面板非前台） |
| 9 | 14:07 | bring_to_front 后 `osascript` System Events `keystroke return` | Go to Folder | 允许执行；整个面板关闭，返回 None |
| 10 | 14:08 | System Events 键入路径 | Go to Folder | 中文输入法把「/」变为「、」，路径错误；Escape 撤销 |
| 11 | 14:09 | 桌面级点击清除钮＋type_text（AX）输入路径＋桌面级双击候选行 | pid 27498 窗口 377 | 清除和输入生效，双击无效果；随后 Escape **同样关闭整个面板**，返回 None |
| 12 | 14:10 | 重新打开面板（Where 已记住 out-blocked）；桌面级点击 Save 两次 | 屏幕坐标 | 无效果 |
| 13 | 14:11 | 对服务 pid 后台 Return（无 Go to Folder sheet） | pid 27498 | **成功**：写出 `/private/tmp/dnf1109/out-blocked/durio-diagnostics.jsonl`，界面显示「已导出到 …」 |

所有尝试只针对 `/private/tmp/dnf1109/out-*`；没有文件写到私有根之外。capture_scope 用后已恢复为 window。

## 疑似产品缺陷（待协调者裁定，未修）

**触发链：** 点「导出诊断包」→ 保存面板（rfd `AsyncFileDialog::save_file`，`set_parent(main)` 以 sheet 方式挂在主窗口）→ 按 ⌘⇧G 打开 Go to Folder → 用 Return（前台、后台、System Events 均试过）或 Escape 结束 Go to Folder → **整个保存面板随之关闭，`choose_path` 得到 None**，`export_diagnostics` 返回 `Ok(None)`。界面没有任何提示，也没有写文件。不经 Go to Folder、直接在面板上按 Return 可以正常保存（第 13 次）。

- 影响：用户用 ⌘⇧G 选目录时导出静默失败。normal 轮用户手动「选择目录并保存」也落在 `Ok(None)` 分支（LLVM 计数：第 185 行共 5 次，第 198 行 0 次），与此一致，但用户当时的具体操作未被观察到。
- 未确认根因：可能是 rfd sheet 回调与嵌套 sheet 的交互，也可能是 macOS 27 面板服务的行为；本轮没有在非 sheet（无 parent）面板或其他 App 上做对照。
- 证据：本节尝试 6、7、9、11、13；截图 `gotocrop3.png`／`gotocrop5.png`（Go to Folder）、`panelcrop.png`／`where2.png`（面板），`b1-07-exported.png`（成功）。

## 其他观察

恢复后编辑器提示「来源未知」，这是 `externalView` 的既定文案（事件不证明写入者），不是缺陷。

## 补跑 normal-2（协调者裁定，14:15–14:17）

同一个已绑定的 N 二进制和 normal profile，没有重建；controller 写了新 marker，`params.lock.json` 未变。整轮在 `lockf heavy.lock` 内。实例 pid 30868（启动时间 14:15:02），子进程监督器 30875、Gateway 30884。

| 项 | 结果 | 证据 |
| --- | --- | --- |
| Go to Folder 对照 | 本机 macOS 27 的 Go to Folder **没有「前往」按钮**，只有路径框和候选列表，所以改为像素点击候选行。前提是 App 已置前（`bring_to_front`）。单击没有效果；双击候选行后 Go to Folder 关闭，**保存面板保留**，Where 变为 `out-normal-2`。结论：之前整面板关闭由 Return／Escape 引起，从候选行进入目录不会关闭面板。根因没有再深挖，也没改代码 | 截图 `n2-goto1.png`～`n2-goto4.png`（只裁剪面板区域） |
| 74 正常诊断导出 | **PASS**：对面板服务 pid 31738 单按 Return，写出 `/private/tmp/dnf1109/out-normal-2/durio-diagnostics.jsonl`，SHA `dcc389b4…51c7`，3507 B。内容 10 行：metadata（`logsAvailable=true`，`startup=finished`，id `app.durio.tnf1109r`）、8 条持锁实例的 host／gateway／supervisor 日志、summary（`invalidLogRecords=0`）。文件在数据区外，未匹配到 bearer／key／secret／password | [export-normal-2.json](run-1/rounds/normal-2/export-normal-2.json) |
| 正常退出 | PASS：前台 ⌘Q → 「退出 durio」→ 确认 → exit 0，无残留子进程，launcher 拒绝 64 | [exit.json](run-1/rounds/normal-2/exit.json) |
| 四个回调覆盖（四份 profraw） | **PASS**：`setup` 14/14，`setup_window` 19/19，`claim_instance` 11/12（845 行是启动打开请求超限分支，不属必需），`export_diagnostics` **28/28**，Owned 分支 main.rs:198 计 1 次。上一版覆盖结果改名保留为 `coverage-checkpoint2/` | [callbacks.json](run-1/coverage/callbacks.json)、[coverage-checkpoint2/callbacks.json](run-1/coverage-checkpoint2/callbacks.json) |

协调者裁定：53 关闭期批次卡片、62「归属不确定」「不在 Agent 写入范围」记为**未验证**，原因是合成数据造不出，不再尝试。checkpoint 2 中「74 正常诊断导出 未验证」由本节 PASS 取代，原记录保留。
