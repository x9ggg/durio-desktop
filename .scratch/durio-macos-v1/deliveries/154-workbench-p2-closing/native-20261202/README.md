# 规格 154 原生界面验收（2026-12-02）

做的是[规格 154：工作台 P2 收尾](../../../issues/154-workbench-p2-closing.md)「原生界面验收」一节（覆盖子票 155–160，S0–S4 共 13 项场景）。由 cmux 内的只读验收执行者（Codex `GPT-6.2-Sol` high）经 Codex compat 版 `cmux-cua` 驱动真实桌面界面完成，两轮说明单分别为 `~/Durio-artifacts/p2-154-native/BRIEF.md` 与 `~/Durio-artifacts/p2-154-native-r2/BRIEF.md`。

**总结论：两轮组合覆盖 S0–S4 共 13/13 场景通过（PASS）。**

- **Round 1**（`91768d302`／产品 `8bdf40c9d`）：跑完 S0–S4，**11/13 通过、2 项失败**——S1.2（票 156）无效规则行虽标「无效规则」「当前不注入」，仍渲染已勾选复选框「单文件已启用」；S3.2（票 159）中途取消克隆虽成功打断，但宿主读进程组成员遇 macOS 瞬态 `Operation not permitted (os error 1)` 无法确认收束，保留 1 个暂存目录（`staging_retained=1`）。
- **缺陷修复与复审**：在 `fix/154-native-findings` @ `eaf5cacc3`（线性快进至 `int/p2-workbench-closing-154`）修复上述两项缺陷，获独立双轴复审 `review-native-fix`（board #151）**0 findings**（Standards 0／Spec 0）与全量 `pnpm check` exit 0（**2,680 通过**）。
- **Round 2**（`eaf5cacc3`）：重新打包并 ad-hoc deep-seal 后定向复验 R2-S0、R2-S1.2、R2-S3.2、R2-S4，**4/4 通过**；无效规则渲染静态「不可启用」且 0 复选框，取消克隆清空暂存目录（`cancelled`／`staging_retained=0`），应用干净退出，且 Round 1 的 126/126 项校验和仍全部通过。
- 父规格 `154` 与子票 `155`–`160` 保持 `open` 等待用户接受；`docs/acceptance/stages/p2.md`、`docs/acceptance/stages/p3.md` 与 `main`（`9c8a8d0b4`）均未改动。

## 被测对象、构建与证据清单

两轮均为分支 `int/p2-workbench-closing-154` 上的 ad-hoc deep-sealed debug `durio.app`（`SCHEMA_VERSION = 58`、`PROTOCOL_VERSION = 14`，**非 Tier A Apple Development 签名**）。原始证据分别归档于本机 `~/Durio-artifacts/p2-154-native/` 与 `~/Durio-artifacts/p2-154-native-r2/`。

| 项目 | Round 1（全量 S0–S4） | Round 2（定向复验 R2-S0／S1.2／S3.2／S4） |
| --- | --- | --- |
| 证据目录 | `~/Durio-artifacts/p2-154-native/` | `~/Durio-artifacts/p2-154-native-r2/` |
| 被测 HEAD | `91768d302ac61f221ae32f3fc77173c6de849099` | `eaf5cacc36f9c4d3a5977283fb90532930c134c9` |
| 产品代码提交 | `8bdf40c9d9a10bcd11d086fc86e94afc19a04bec`（对 HEAD 的 `apps packages crates scripts` diff 为空） | `eaf5cacc36f9c4d3a5977283fb90532930c134c9`（与 HEAD 一致） |
| 代码签名 | ad-hoc deep-sealed debug，`codesign --verify --deep --strict` exit 0（非 Tier A） | ad-hoc deep-sealed debug，`codesign --verify --deep --strict --verbose=4` exit 0（非 Tier A） |
| `durio-desktop` | 104,502,032 B，`c9d29a61191eed428fa8a8e40358ea04158db4afbdba30649f8352d1b369d0de` | 104,503,424 B，`c7b2793d1305d6b0d0428581a325aaaf21d6f1fd8975c33b130f1643ac5c8b04` |
| `durio-supervisor` | 4,921,680 B，`dc5af7642542a0d079b6d73f3a181f7b22331d4e161ce0d0a3a7eeaf12b758db` | 4,921,696 B，`d7621166c3bbdba16f4eb6d561d4cb6fe77f5078d974ceaf503f699b9e06b19f` |
| `gateway/dist/main.mjs` | 12,129,410 B，`dc36835c685f9a6430df497387c43c160a30071830275f8022a76244227a8f33` | 12,129,410 B，`dc36835c685f9a6430df497387c43c160a30071830275f8022a76244227a8f33` |
| `Helpers/node` | 146,471,056 B，`de3c6e171868fd2ad3e6fab731f050536f0c59909b10f4ca872be44674af0a36` | 146,471,056 B，`de3c6e171868fd2ad3e6fab731f050536f0c59909b10f4ca872be44674af0a36` |
| `RESULT.md` SHA-256 | `c7fa9869c8047ff1dccd15ea459e5ac52c574ea3144c00e605e092c91371de2c` | `89966372e207b2a67c662d1bcf2ca2d1371fa96132f96a756c107a243c79fdb1` |
| `DONE.md` SHA-256 | `70f48b003ee1bb0fef0ad71b1a0a9b97e50ca9d929bbfe1c313fc6cfd800425e` | `cfdd321ee85aaa64fc17db6868d50f463cea92ed7493a1056355549d692ed329` |
| `evidence-sha256.txt` SHA-256 | `c533e36e853d52f73ea9f00d7790fa0e2ffcc8f1b385043465f6f58b7705d442` | `2793b9bad32d95c6042cc7e5001115ed8f67a8f97ca5ee74612f0e72318fa55e` |
| 清单校验 | 126/126 项校验通过 | 33/33 项校验通过（且复核 Round 1 126/126 仍全部通过） |

### 缺陷修复与门禁（`eaf5cacc3`）

修复提交 `eaf5cacc36f9c4d3a5977283fb90532930c134c9`（分支 `fix/154-native-findings`，线性快进至 `int/p2-workbench-closing-154`）：

- **`crates/platform/src/group.rs`**：`cooperated()` 在既有 `grace_ends` 预算内重试瞬态 `PermissionDenied`（保持超时 fail-closed、绝不因观察被拒升级 `SIGKILL`，+4 单测）。
- **`apps/desktop/src-tauri/src/clone.rs`**：提取 `confirm_owned_group_after_exit`，在确认组长退出后于 `REAP_CONFIRM_WAIT` 内轮询只读 `confirm_owned_group`（仍要求 `child.wait()` 与 `process_group_alive == Ok(false)` 才判定收束，+单测及真实多进程 `file://` 取消回归测试）。
- **`apps/desktop/src-tauri/src/instructions/rules.rs`**：对全部 `Invalid`（含候选超限溢出）与 `Missing` 规则统一置 `toggleable: false`（+Rust 单测与前端 `instructionsManagementView.test.ts` 视图测试）。
- **工程门禁与独立复审**：全量 `scripts/agent-checks/heavy.sh pnpm check` exit 0（**2,680 通过** [desktop TS 846、Gateway TS 65、fixtures 155、Rust workspace 1,614]／0 失败／26 ignored／0 警告）；独立双轴复审 `review-native-fix`（board #151）**0 findings**（Standards 0／Spec 0）。

## 隔离环境与驱动

- 隔离 `HOME` 为 `/tmp/d154/home`（短链 `/tmp/d154 -> /private/tmp/durio-154-native`，使 `run/supervisor.sock` 路径长度控制在 84 字节，低于 macOS `SUN_LEN = 104`），应用数据区为 `/tmp/d154/home/Library/Application Support/app.durio.desktop.dev`；全程不触碰用户默认应用数据区、Login Keychain 与 `~/.gitconfig`。
- Round 1 经本机回环假上游 `127.0.0.1:49762` 完成 8 次合成模型请求（S1.3 3 次、S1.4 5 次，0 次真实模型调用）；Round 2 使用 `--no-fake` 启动定向复验，未启动假上游或发起模型请求。
- 执行者为 cmux 中的 Codex（`GPT-6.2-Sol` high），通过 Codex compat 版 `cmux-cua` 实际驱动界面并落盘 AX 文本与 PNG 截图；两轮执行均通过 `.git/durio-heavy.lock` 串行化，前后工作树干净、21/21 夹具基线 SHA-256 校验通过。

## S0–S4 分步结论

逐条截图、AX 转储与日志路径分别见 `~/Durio-artifacts/p2-154-native/RESULT.md` 与 `~/Durio-artifacts/p2-154-native-r2/RESULT.md`，下表汇总两轮对照与最终状态：

| 场景 | 对应票 | Round 1（`91768d302`） | Round 2（`eaf5cacc3`） | 最终状态与实测要点 |
| --- | --- | --- | --- | --- |
| S0 启动健康 | 154 | 通过 | 通过（R2-S0） | **通过**。窗口 `repo-main — durio`，Schema 58、Gateway 首次握手协议 14、Seatbelt `Passed`，启动日志 panic/crash 0 行；R1 核对假上游模型面板，R2 以 `--no-fake` 启动 |
| S1.1 全局「指令」面板 | 155 | 通过 | 未重跑（未改动） | **通过**。开关选中、输入全局指令后预览 59 UTF-8 B／≈15 tokens，保存成功并显示最近保存时间（13:29:04） |
| S1.2 项目页说明文件与规则 | 155、156 | **失败一项** | **通过（R2-S1.2）** | **通过**。R1 验证摘要、总开关、根说明排序、停用 `AGENTS.md` 时 `CLAUDE.md` 不回退、按需说明与 3 条有效规则，但无效规则仍呈现已勾选复选框；R2 复验无 frontmatter 规则显示「无效规则」、原因与静态「不可启用」（0 复选框、无「单文件已启用／已停用」），3 条有效规则（`src/api/**`、`src/db/**`、`src/ui/**`）回归正常 |
| S1.3 负向对照 Run | 155、156 | 通过 | 未重跑（未改动） | **通过**。`read docs/notes.txt` 与 `bash cat src/api/users.ts` 退出 0、返回 `SYNTHETIC_RULES_NEG_DONE`；3 次请求均保序（全局指令 59 B/≈15 先于 `AGENTS.md` 47 B/≈12），规则标签与 API 标记 0 个，无效规则在 Trace 标「未加载」 |
| S1.4 正向命中 Run | 155、156 | 通过 | 未重跑（未改动） | **通过**。5 次模型请求返回 `SYNTHETIC_RULES_OPS_DONE`；Trace 分列全局指令、说明文件、规则文件（3 条规则 159 B/≈40 token，触发 `src/api/users.ts`、`src/db/schema.sql`、`src/ui/button.tsx`）；首次分页 `read` 同时保留分页提示与规则块、下一页去重不重复注入；盲 `write`/`edit` 命中且磁盘源码零污染 |
| S2.1–S2.2 标签准备、`⌘P`/`⌘⇧P` 与聚焦替换 | 157、160 | 通过 | 未重跑（未改动） | **通过**。`src/replace-dirty.ts` 追加 `// dirty_keep_157` 保持脏态并另开干净标签 `src/replace-clean.ts`；`⌘P` 文件模式列出 18 个文件，`⌘⇧P` 预填 `>` 互不串扰，搜索 `replace` 执行后展开并聚焦全局替换 |
| S2.3 预览与双轨全部替换 | 157 | 通过 | 未重跑（未改动） | **通过**。预览 2 文件／3 处；执行全部替换后干净文件磁盘与标签同步更新且保持干净，脏标签 1 处替换留在内存并保持脏态、磁盘原文件未动 |
| S2.4 撤销替换与单次 `⌘Z` 原子撤销 | 157 | 通过 | 未重跑（未改动） | **通过**。点击「撤销替换」恢复 1 个磁盘文件，两文件磁盘 SHA-256 匹配初始；脏标签编辑器内按一次 `⌘Z` 恢复原 token 并保留 `// dirty_keep_157`，关闭时选「不保存」 |
| S2.5 文件树同根移动与多选批量废纸篓 | 158 | 通过 | 未重跑（未改动） | **通过**。经「移动到…」同根移动 `src/move-single.txt` 至 `src/dest-folder`，树与磁盘一致（内容 `MOVE_SINGLE_158`）；`⇧↓` 多选两文件弹出单一确认框列明 2 项并可恢复，确认后两源文件自树与磁盘消失 |
| S2.6 `⌘⇧P` 视图切换、回焦与打开克隆 | 160 | 通过 | 未重跑（未改动） | **通过**。`Esc` 取消后直接键入探针文字落入原输入框（回焦成立）；中文 `项目页`、英文 `workbench` 正常切换；`clone` 打开「克隆仓库」对话框（R2 亦经 `⌘⇧P` 打开克隆对话框） |
| S3.1 正常 `file://` 克隆与打开新项目 | 159 | 通过（见限制） | 未重跑（未改动） | **通过**。系统 Git 就绪、`file://` 克隆 `clone-source.git` 后自动切到新项目 `clone-source — durio`，侧栏与树可见 `README.md`、`src/hello.txt`；核心库 `registered`／`staging_retained=0`，目标 `.git/config` 禁止的临时 `-c` 项零匹配 |
| S3.2 中途取消克隆与暂存目录清理 | 159 | **失败** | **通过（R2-S3.2）** | **通过**。R1 约 2.8 s 取消后因 `Operation not permitted (os error 1)` 保留 1 个 `.durio-clone-*.partial`（`cancelled/1`）；R2 约 2.687 s 捕获 `Cloning into`、`Counting objects` 与「取消克隆」并点击，终态「已取消／用户已取消克隆」，`EPERM` 与保留告警 0 项，磁盘 0 个 `.durio-clone-*.partial`、无 `clone-slow`，核心库 `cancelled`／`staging_retained=0` |
| S4 `⌘Q` 干净退出与环境收尾 | 154 | 通过 | 通过（R2-S4） | **通过**。`⌘Q` 确认退出后应用、Gateway（及 R1 假上游）完全退出，`pgrep` 无匹配，`run/` 0 socket，`exit.marker` 0 B，`host.log` 末条 `event: "shutdown"`、`forced: false`、`problems: []`，工作树干净且 `.git/durio-heavy.lock` 立即释放 |

## 新观察与限制

- **非 Tier A 签名**：两轮被测包均为 ad-hoc deep-sealed debug `durio.app`（`codesign --verify --deep --strict` 退出 0），不代表 Tier A Apple Development 签名与公证行为。
- **原生文件选择面板交接与 CUA 结束语义**：Round 1 两次克隆与 Round 2 一次克隆中，macOS `NSOpenPanel` 均由用户手动选定隔离父目录并点击「Open」确认后交回 `cmux-cua` 完成应用内操作；Codex compat 版 `cmux-cua` 无独立 `end_session` 调用，均在确认目标进程退出后停止界面操作。
- **Round 1 S3.1 小夹具完成速度**：`clone-source` 在核心库起止仅相差 56 ms，首个状态回读已至完成卡片（保留 `Cloning into` 与 `Receiving objects: 100% (5/5)` 输出）；运行中动态进度帧由 S3.2（Round 1 约 2.8 s、Round 2 约 2.687 s）实测覆盖。
- **Round 1 S2.4 Monaco AX 文本滞后**：单次 `⌘Z` 后 Monaco 的 AX 文本仍返回撤销前内容，实际屏幕已恢复原 token 并保留 `// dirty_keep_157`，以截图 `screenshots/s2-dirty-after-one-undo.png` 与同阶段前后证据互证。
- **Round 1 S2.3 替换面板磁盘变化提示**：批量替换完成后，面板同时显示「预览后磁盘有 7 次变化」提示；磁盘回读、双缓冲隔离与撤销均符合预期。
- **Round 1 首次 Run 前的工具链登记**：首次 Run 前经产品界面仅登记了本机已安装的 Homebrew Node 与 npm（仅写入隔离核心库，未安装依赖或运行包管理器）。
- **Round 2 定向复验范围**：Round 2 以 `--no-fake` 仅复验 R2-S0、R2-S1.2、R2-S3.2、R2-S4，未重跑 S1.3、S1.4、S2 与 S3.1；修复提交 `eaf5cacc3` 仅改动 `crates/platform/src/group.rs`、`apps/desktop/src-tauri/src/clone.rs`、`apps/desktop/src-tauri/src/instructions/rules.rs` 及对应测试，未触及上述未重跑场景的代码路径。
- **Round 2 S3.2 取消终态的历史输出文本**：取消终态卡片保留取消前的 Git 进度历史文本（其中含原暂存目录路径），便于核对克隆确实已开始；隔离父目录实查证实已清空（0 个 `.durio-clone-*.partial`、`staging_retained=0`）。
- **Round 2 首次 Preflight 脚本重试**：首次 Preflight 命令因 zsh 只读变量名在签名核对前中止，修正变量名后完整通过，首份输出留档于 `logs/r2-preflight-shell-retry.txt`。
