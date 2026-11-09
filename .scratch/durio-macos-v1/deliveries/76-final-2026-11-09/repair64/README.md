# 票 64 原生核验（最终 A，9c8d8c95，2026-11-09）

前提：`defaults read -g NSAutomaticDashSubstitutionEnabled`／`NSAutomaticQuoteSubstitutionEnabled` 均未设置（键不存在 = 系统默认开启），只读未改（`smart-substitution-defaults.txt`）。步骤 4 的对照证实当时替换确实生效。键入全部用 cmux `type_text` 前台逐键（非粘贴）。

| 步 | 结果 | 事实 | 证据 |
| --- | --- | --- | --- |
| 1 | 通过 | 最终 A（含 4ccff6b4／7c6fdd20）、Workspace 76-ws-final、终端面板 | `../real-run/log.md` |
| 2 | 通过 | 「终端命令」逐键 `echo a -- b --port 1`；terminal_session.command hex `6563686F2061202D2D2062202D2D706F72742031`（原样 `--`，无 `E28094`） | `step2-typed.png`、`step2-3-command-hex.txt` |
| 3 | 通过 | 伪终端运行 exit 0，xterm 输出两个连字符（等宽字体下视觉上空格与 `--` 粘连，见下注）；无 `—` | `step3-pty-output.png` |
| 4 | 通过（对照） | 「对 Pi 说一句话」键入同一文字，显示为 `echo a — b —port 1`：系统替换开启，步骤 2/3 有判别力；未发送，已清空 | `step4-pi-input-control.png` |
| 5 | 通过 | 管道模式 `cat`，「标准输入」键入 `x -- y`（type_text AX 回读 verified 为原样）→ 发送一行 → 输出 `x -- y`（两个连字符，无 `—`）；之后停止 cat | `step5-stdin-typed.png`、`step5-cat-output.png` |
| 6 | 通过 | `npm run dev -- --host 127.0.0.1`＋端口 5173：存储 hex 原样，Vite 就绪 127.0.0.1:5173，无 Unused args（即 S8 的 dev server） | `step6-s8-terminal-devserver.txt`、`step6-s8-devserver-terminal.png` |
| 7 | 通过 | App.tsx（S11 恢复后已在磁盘删除）→「另存为…」键入 `it's--a.txt` → 另存：Workspace 文件名字节 `697427732d2d612e747874`（直引号 27、两个 2d）。「文件路径」键入同名 →「打开文件」：标签 `it's--a.txt` 处于打开状态，路径框保留该名字，无错误 | `step7-saveas-typed.png`、`step7-ls-bytes.txt`、`step7-open-by-path.png` |
| 8 | 通过 | Verification「测试」行「改用的命令」键入 `npm test -- --run "a b"`、理由后「调整」：计划 v3（adjusted，item script:test）存储为 `npm test -- --run "a b"`，全文无 `—`、无弯引号 | `step8-typed.png`、`step8-adjusted.png`、`step8-plan-v3.txt` |

注：产品的等宽字体在输入框、xterm、ToolCall 命令里把 ` --` 渲染得像 `--`（空格看似消失），把 `s--` 渲染成类似 `ṡ-`。同一字符串在比例字体（退出对话框、标签、Run 卡片）中显示正常，存储字节和输出字节都是原样。判断为字体连字问题，与智能替换无关；是否需要处理留给协调者。
