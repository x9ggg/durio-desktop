# repair64 字面量输入的智能破折号（2026-11-09）

实现者：Claude Code 子 agent。worktree `/Users/nineofour/.codex/worktrees/durio-p1-repair64-smart-dash/Durio-desktop`，分支 `codex/p1-repair64-smart-dash`，基线 INT `fa7a15fb`，修复提交 `4ccff6b4`。没有启动 Tier A，没有改系统偏好，没有动票 64／47 正文。票 64 的重开由 merger 负责。

## 结论

- **命中的是「终端命令」输入框，不是 xterm。** 76 实机日志 10:17Z（S8 准备）记载：在产品「终端」面板键入 `npm run dev -- --host …` 后，vite 报 Unused args 并退出 1。这个命令是在 `TerminalPanel.tsx` 的 `StartForm` 里键入的，那是一个普通 `<input aria-label="终端命令">`，没有设置 `spellcheck`。
- **替换发生在 WebKit 层，前端代码没有改写。** WKWebView 的文本检查（WebCore `Editor`，按 macOS 的「智能引号和破折号」设置，见 `TextCheckerMac.mm` 的 `shouldAutomaticDashSubstitutionBeEnabled`）在用户键入时把 `--` 换成「—」。前端只是把 `value` 原样提交。
- **开关是元素的 `spellcheck`。** WebKit main（`940a2f2e`）中，`Editor::markAllMisspellingsAndBadGrammarInRanges` 先检查 `isSpellCheckingEnabledFor(editableNode)`，为 false 就直接返回。破折号（Dash）、引号（Quote）、自动更正（Correction）和文本替换（Replacement）都在它之后的 `resolveTextCheckingTypeMask`／`markAndReplaceFor` 里执行，所以都会被跳过。对文本控件，`isSpellCheckingEnabledFor` 读的是宿主 `<input>` 的 `spellcheck` 属性（`Element::isSpellCheckingEnabled`）。`autocorrect` 只在 `ENABLE(AUTOCORRECT)`（iOS）下生效，`autocapitalize` 在 macOS 上不影响替换；加上这两个只是为了和 `FilesPanel` 的 `LITERAL` 保持一致，起作用的是 `spellcheck`。
- **修复方式：前端属性，不改宿主默认值。** 选它的原因有三点：一是只影响终端面板；二是仓库里已有相同做法（`FilesPanel` 的 `LITERAL`，当时在实机上解决过「src」被改成「Source」的问题）；三是不用写 App 的 `NSUserDefaults`。宿主方案要对整个 App 注册 `WebAutomaticDashSubstitutionEnabled=NO` 等默认值，这会影响所有输入框，范围超出本单。

## 受影响面一览（只修终端）

| 位置 | 输入 | 是否受影响 | 本单 |
| --- | --- | --- | --- |
| 终端 · 终端命令／开发服务器端口／标准输入（`TerminalPanel.tsx`） | 普通 `<input>`，原本没有 `spellcheck` | **受影响**（76 实际命中） | 已修 |
| 终端 · xterm（PTY 键入） | xterm 6.0.0 的隐藏 textarea 已设置 `spellcheck="false"`、`autocorrect="off"` | 不受影响 | 不改 |
| Monaco 编辑器 | 0.57.0 的 textarea／native EditContext 都设置了 `spellcheck="false"` | 不受影响 | 不改 |
| 审批（`RunsPanel`） | 只有复选框，没有文本输入 | 不受影响 | — |
| 文件树／搜索／快速打开（`FilesPanel`） | 已用 `LITERAL` | 不受影响 | — |
| 模型服务、价格表 | 已设置 `spellCheck={false}` | 不受影响 | — |
| 编辑器「另存为路径」「文件路径」（`EditorPanel.tsx:209/335`） | 没有设置 | **可能受影响**（路径中的 `--`、引号，以及自动更正） | 第二轮已修（见下） |
| 验证面板「改用的命令」（`VerificationPanel.tsx:196`） | 没有设置 | **可能受影响**（命令） | 第二轮已修（见下） |
| Run 输入「对 Pi 说一句话」、验证「理由」、恢复备注 | 没有设置；属于自然语言 | 理论上会被替换，影响较低 | 不建议改 |

## 证据（`.scratch/checks/repair64-smart-dash/`）

| 目录 | 阶段 | 内容 |
| --- | --- | --- |
| `01-red` | RED（`TEST_FAILED`） | `terminalPanel.test.ts`：第一个失败是「终端命令」输入框「未关闭 spellcheck，WebKit 会把 -- 替换成破折号」 |
| `02-green` | GREEN（`PASS`） | 三个文本输入都带 `autoCapitalize="off" autoCorrect="off" spellCheck={false}` |
| `quality/` | crapper／dryer | 见下 |
| `mutation/` | mutator＋手工 | 见下 |
| `hook/pre-commit-4ccff6b4.txt` | 普通 hook | 经锁运行，使用本树独立 `./target`，`CARGO_INCREMENTAL=0` |

测试的局限：`TerminalPanel.tsx` 是 TSX，`node --test` 没有 JSX 转换，没法渲染，所以测试按源码检查每个非复选框 `<input>` 的属性，并固定文本输入框的集合（终端命令、端口、标准输入），新增文本输入框时漏加属性也会失败。WebKit 的替换本身无法在单测中复现：它发生在 WKWebView 的 UIProcess／WebContent 文本检查里，依赖系统的「智能破折号」设置，node 和 jsdom 都没有这一层。所以实际效果要靠下面的原生步骤核实。

## 质量

- **hook**：`pnpm check` 全部通过：protocol、format、docs（SKIP，没有 Markdown）、typecheck、lint:rust 和测试。测试计数：desktop 422/422，gateway 48/48，脚本 142/142，Rust 1122 通过、0 失败、26 ignored。
- **CRAP**：改动的函数是 `StartForm`（CC 2）和 `LineInput`（CC 1）。TSX 不在任何测试里加载，覆盖率按 0 计算，最坏 CRAP 分别为 6 和 2，都 <10（`quality/crapper.txt`，`--no-coverage`）。
- **dryer**：阈值 0.8，范围 `apps/desktop/src`。与 `TerminalPanel` 相关的候选只有一个：`RecoveryPanel.tsx:56-63` 和 `TerminalPanel.tsx:245-252`（`KeepButton`），相似度 0.84。这段代码是原有的，本次没改，只是行号顺移了 7 行。
- **mutator**：只有 `spellCheck` 的 `false -> true` 这一类站点，共 3 处。
  - `00-auto-symlink-artifact.txt`：第一次运行 3 个全部 SURVIVED，原因在工具。mutator 的 worker 是符号链接覆盖层，node 解析测试文件时会跟随符号链接到原树，读到的是未变异的 `TerminalPanel.tsx`。同一个变异手工施加时测试失败（exit 1）。
  - `01-auto.txt`：加上 `--preserve-symlinks --preserve-symlinks-main` 重跑，3/3 KILLED。
  - `02-manual.txt`：mutator 看不到 JSX 属性的删除，所以逐一手工删除 9 个属性行，9/9 KILLED，每个都由对应的「未关闭 …」诊断杀死。
  - 所有变异都在 scratchpad 的 APFS 克隆里进行，结束时源码与本树逐字节一致。

## 原生验证步骤（留到最终 76 重跑时一并核验）

前提：系统设置 → 键盘 → 文本输入 →「使用智能引号和破折号」保持用户当前的设置，不要去改它。76 实测时这个开关是开着的，替换才会发生。如果重跑时发现已关闭，这一项记为「未验证（系统设置关闭）」。

1. 用包含 `4ccff6b4` 的产品构建启动 Tier A，打开 Workspace，进入「终端」面板。
2. 在「终端命令」里逐键键入 `echo a -- b --port 1`。不要粘贴：粘贴不会触发替换。cmux 要用 `type_text`，并且用 element_index 加 foreground。
3. 回读输入框的值：AX 的 value，或者截图，必须仍是 `--`，不能出现 `—`。勾选「伪终端」后运行，输出应为 `a -- b --port 1`。
4. 对照：在「对 Pi 说一句话」里键入同样的文字。这个输入框没有改，仍会出现 `—`，说明当时系统开关确实是开着的、步骤 3 的结果有判别力。只观察，不发送。
5. 在管道模式（不勾伪终端）下运行 `cat`，在「标准输入」里键入 `x -- y` 后点「发送一行」，输出应为 `x -- y`。
6. 回归 76 的 S8：键入 `npm run dev -- --host 127.0.0.1`，vite 不应再报 Unused args。
7. 编辑器「另存为」：打开任意文件，点另存为，在「另存为路径」里逐键键入 `it's--a.txt` 并保存。回读输入框的值应为 `it's--a.txt`，不能出现 `’` 或 `—`；Workspace 里应出现名为 `it's--a.txt` 的文件（用 `ls` 核对字节）。在「文件路径」里键入同一个名字打开，应能打开刚才那个文件。
8. Verification「改用的命令」：在某个必需条件行键入 `npm test -- --run "a b"` 后点「调整」。界面和 Verification Plan 里记录的命令应为原样的 `--` 和直引号，不能出现 `—` 或 `“”`。

## 第二轮：所有字面量输入共用一处决定（协调者裁定）

协调者裁定：根因相同（字面量输入框没有关闭 WebKit 文本检查），只在一处做决定。编辑器的两个路径输入和 Verification「改用的命令」在同一分支一起修。自然语言输入（Pi 输入、两处理由、恢复确认说明）不动。

- **共享约束**：`LITERAL` 从 `FilesPanel.tsx` 移到新文件 `apps/desktop/src/literalInput.ts`，值不变。文件树／搜索、终端三处、编辑器两处路径、Verification 改用的命令，都展开这同一份 `{...LITERAL}`。终端在第一轮里写的内联三属性改成了展开 `LITERAL`。
- **一处测试**：`apps/desktop/src/literalInput.test.ts` 取代第一轮的 `terminalPanel.test.ts`（已删除，第一轮的 RED／GREEN 证据保留）。测试扫描 `apps/desktop/src/*.tsx` 中所有非复选框的 `<input>`／`<textarea>`，每个都必须展开 `LITERAL` 或写明 `spellCheck={false}`，否则就要列进 `PROSE` 白名单（共 4 项，每项必须恰好命中一个输入框，防止白名单过期）。展开 `LITERAL` 的文件必须从 `./literalInput.ts` 导入。另有一个用例固定 `LITERAL` 的值。新增的字面量输入默认受约束，不需要逐处追加断言。
- 模型服务和价格表本来就是内联 `spellCheck={false}`，测试接受这种写法，这两个文件没有改。

| 目录 | 阶段 | 内容 |
| --- | --- | --- |
| `03-red` | RED（`TEST_FAILED`） | 未保护的输入正好是 `EditorPanel.tsx` 的「另存为路径」「文件路径」和 `VerificationPanel.tsx` 的改用的命令，共 3 处 |
| `04-green` | GREEN（`PASS`） | 2/2 |
| `quality-2/` | crapper／dryer | 改动的函数 SaveAsForm 和 OpenForm 都是 CC 2，ItemView CC 1，StartForm CC 2，LineInput CC 1；按覆盖率 0 计，最坏 CRAP 为 6，<10。dryer（0.8）：改动没有候选，只有原有的 KeepButton 和 RecoveryPanel 那一对（0.82） |
| `mutation-2/` | mutator＋手工 | mutator 在 `literalInput.ts` 中找到 0 个站点（`as const` 对象字面量）。手工变异 17 个，17/17 KILLED：`LITERAL` 的三个值各改 1 次，删除 10 处 `{...LITERAL}`，删除 4 处导入。结束时源码与本树逐字节一致 |
| `hook/pre-commit-7c6fdd20.txt` | 普通 hook | 经锁，本树 `./target`，`CARGO_INCREMENTAL=0`；pnpm check 全部通过：desktop 423/423，gateway 48/48，脚本 142/142，Rust 1122 通过、0 失败、26 ignored |
