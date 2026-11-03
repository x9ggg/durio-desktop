# 票 50 交付材料：打开、编辑并保存文件

票据：[issues/50-edit-and-save.md](../../issues/50-edit-and-save.md)。分支 `codex/p1-50-edit-and-save`，基线 `8b875156`。未推送、未写 GitHub；只用隔离 HOME、合成项目目录与临时数据区；未调用模型、未读凭证。

## 目录

| 路径 | 内容 |
| --- | --- |
| `plans/` | `pnpm check:evidence` 计划 |
| `checks/red-*`、`checks/green-*` | RED／GREEN 原始记录（check:evidence 目录） |
| `checks/crapper-*`、`checks/dryer-*`、`checks/mutator-*` | 质量工具原始输出（无效运行与转录如实标注） |
| `checks/hook-*` | pre-commit hook 原始输出（含负载下的无关失败） |
| `checks/manual-mutants/` | 手工变异与 compare 结果 |
| `screenshots/` | 实机截图（cmux-cua） |
| `desktop/` | 实机运行日志（两轮） |
| `scripts/desktop-check.sh` | 可复用的实机核对入口：经产品打开流程预置当前 Workspace、构建 custom-protocol debug 宿主、以隔离 HOME 启动 |

## 实机观察（真实 Tauri WebView）

第一轮构建：`pnpm --filter @durio/desktop build` 后 `cargo build -p durio-desktop --features tauri/custom-protocol`（debug，页面经 `tauri://` 自定义协议加载、Monaco worker 为同源 module worker，未用 Vite 开发服务器），代码为组件去分支之前的工作区（宿主与 `4c60415c` 相同；前端此后重构，第二轮在重构后复核）。按票 48／49 的做法用 `/tmp/d50h`、`/tmp/d50p` 两个短符号链接指向 scratchpad 内的隔离 HOME 与合成项目，观察后已删除。`HOME=/tmp/d50h` 直接运行 debug 二进制（TCC 身份为终端，本票不涉及 TCC）。

当前 Workspace 由 ignored 测试 `editor::tests::seed_a_current_workspace_for_a_desktop_check` 经宿主同一打开流程登记（代替只能由用户操作的系统目录面板）。GUI 锁 `scratchpad/locks/gui` 取得后操作，完成后释放。

| 文件 | 场景与画面可见内容 | 磁盘核对 |
| --- | --- | --- |
| 50-01-missing-file-refused.png | 自动键入首字符丢失，打开 `rc/main.ts`：「没有打开 …/ws/rc/main.ts：文件不存在（No such file or directory (os error 2)）」，没有标签 | — |
| 50-02-opened-ts-highlighted.png | 打开 `src/main.ts`：Monaco 语法高亮；状态栏「TypeScript · 编辑器本地补全与诊断 UTF-8 LF 磁盘版本 bb3a1b4c · 139 B」；`wrong` 处 TS2322 波浪线；`import … from "./not-here"` 未报模块解析错误 | 打开前 `shasum` = `bb3a1b4c…` |
| 50-03-typed-unsaved-local-diagnostics.png | 在 Monaco 中键入 `export const typed = add(1, 2);`：标签圆点、状态「未保存 · 依据磁盘版本 bb3a1b4c」；问题区「问题 · 编辑器本地诊断（3）」、说明「不含项目类型检查；验证命令的问题结果不在此列」、每条标「编辑器本地」 | — |
| 50-04-saved-cmd-s-disk-version.png | ⌘S：「已保存 · 磁盘版本 a52cdf3f · 170 B」，圆点消失 | 磁盘 `a52cdf3f…`，末行为键入内容 |
| 50-05-version-conflict-buffer-kept.png | 再键入 ` // mine`，外部改写文件后 ⌘S：「没有保存：磁盘上的文件已改变（打开时版本 a52cdf3f，现在 4ecf991e）。你的修改仍在编辑器中，未写入磁盘…」及两个按钮；缓冲仍为未保存 | 磁盘仍为外部内容 `4ecf991e…` |
| 50-06-overwrite-after-conflict.png | 点「用我的内容覆盖磁盘版本」后保存成功 | 磁盘 `290308e7…`，末行 `… // mine` |
| 50-07-permission-failure-buffer-kept.png | `locked.txt`（0444）键入后 ⌘S：「没有保存：没有写入权限（Permission denied (os error 13)）。磁盘上仍是打开时的版本。你的内容仍在编辑器中。可在访达中检查文件权限后再保存。」 | 内容不变 |
| 50-08-crlf-bom-saved.png | `crlf-bom.txt` 状态栏「UTF-8 BOM CRLF」，键入后保存 | `od -c`：`357 273 277 … \r\n … \r\n line three`，BOM 与 CRLF 保留 |
| 50-09-undecodable-read-only.png | `latin1.txt`：「只读纯文本 无法可靠解码（只读，可用外部应用打开）」「只读：无法可靠解码」，无保存按钮；键入时 Monaco 提示「Cannot edit in read-only editor」 | 内容不变 |
| 50-10-binary-information-card.png | `tool.bin`：信息卡「二进制文件，不在编辑器中打开」「二进制 · 13 B · 磁盘版本 a6e71897」及三个按钮 | — |
| 50-11-binary-as-read-only-text.png | 点「仍以文本打开（只读）」：同一标签换成只读文本，控制字符以标记显示 | — |
| 50-12-image-preview.png | `logo.png`：内嵌预览（data URL，CSP `img-src data:` 允许）、「image/png · 86 B」 | — |
| 50-13-reveal-in-finder.png | 点「在访达中显示」：访达打开 `ws` 并选中 `logo.png`（之后以 ⌘W 关闭） | — |
| 50-14-link-outside-workspace-read-only.png | `shared.txt`（链接到 Workspace 外）：标题为真实路径「（经链接 …/ws/shared.txt 打开）」「不在工作目录内」，「只读：不在工作目录内」，无保存按钮 | — |
| 50-15-control-data-refused.png | 输入隔离数据区的 `core.db`：「这是 durio 应用数据区或系统凭证库中的文件，不打开也不读取。」，标签不变 | — |
| 50-16-close-unsaved-tab-asks.png | 关闭未保存的 `locked.txt`：对话「有未保存的修改。关闭前要保存吗？」取消／不保存／保存；Esc 取消后标签仍在 | — |
| 50-17-discarded-tab-closed.png | 再次关闭并选「不保存」：标签关闭，相邻标签成为当前 | `locked.txt` 内容不变 |

观察到的不足（未修，记入票据）：对话以程序方式聚焦「保存」按钮时 WebKit 不画焦点环（加 `focus-visible:outline-2` 后第二轮仍未画出）；问题区所有严重级别都用红色。用默认应用打开未实机点按（会启动外部应用）；其失败路径由平台测试覆盖。

### 第二轮（与 `12f9979b` 相同的前端）

组件去分支与 `monacoBinding.ts` 重构后重新构建同样的 custom-protocol debug 宿主，沿用同一隔离 HOME 与 Workspace（新增合成文件 `crlf.txt`）。

| 文件 | 场景与画面可见内容 | 磁盘核对 |
| --- | --- | --- |
| 50-18-run2-eol-switched-unsaved.png | `crlf.txt` 状态栏原为 CRLF；点「行尾改为 LF」后标签圆点、「LF 未保存 · 依据磁盘版本 58055bdc」 | — |
| 50-19-run2-tab-switch-edit-cmd-s-saved.png | 点保存按钮保存 `crlf.txt` 后切到 `main.ts`，在 Monaco 键入 ` run2` 并 ⌘S：「已保存 · 磁盘版本 2c26d2fa · 183 B」 | `crlf.txt` 为 `a\nb\n`；`main.ts` `shasum` = `2c26d2fa…` |
| 50-20-run2-binary-card-editor-hidden.png | 打开 `tool.bin`：信息卡显示，Monaco 区域隐藏 | — |
| 50-21-run2-close-dialog-return-saves-and-closes.png | `main.ts` 键入 ` close` 后点 ×，对话出现，按 Return：保存并关闭，`crlf.txt` 成为当前标签 | `main.ts` 末行为 `… run2 close` |

SHA-256：50-18 `926a6ee4…5925`，50-19 `bbf03e30…ae1e`，50-20 `4b854fbc…e114`，50-21 `b6516b34…0d4c`；第一轮 50-01～17 的哈希见下。

| 文件 | SHA-256 |
| --- | --- |
| 50-01-missing-file-refused.png | `f42a99542a3439e47fce44fb5cbccc58b97429608ad97a0594c983a7604c7dff` |
| 50-02-opened-ts-highlighted.png | `bcd0e8ea56779026cda1d653d53c5477a75261d24554ce4d900bf18dc0948119` |
| 50-03-typed-unsaved-local-diagnostics.png | `dc3a4c8cecc1b1c0d3f68fefa2ccc22c73b3d7184b99c4f26dc10b53bf2355f4` |
| 50-04-saved-cmd-s-disk-version.png | `7b12c407bf16e24b9616a4633fc3ed8ec97016a237302f9113145f47d1e512fd` |
| 50-05-version-conflict-buffer-kept.png | `f9e6887b07fe60b939453313bba79802b22293cb269d08b01fed7b8219465ebd` |
| 50-06-overwrite-after-conflict.png | `73b5cc6040d4cb3918f737d2ddf22f39053b2b0a7f045833a5a695541fe08041` |
| 50-07-permission-failure-buffer-kept.png | `33694e6cbd37aa0793dbfa5d73139d3429d36696ebe73e6dc1b5a12128b59b1e` |
| 50-08-crlf-bom-saved.png | `1f279b91a483008240f21ec87c9d4be78e7b72e9da5fe2898195b0ea065746e6` |
| 50-09-undecodable-read-only.png | `d6876864364db66de07336627fd812d57945a5833b8bbf410bba2705a1600df2` |
| 50-10-binary-information-card.png | `7012500d75168c78a4d1acd954803b002fa6fd57d4cdcdb6b06f7cec8aa1797d` |
| 50-11-binary-as-read-only-text.png | `6d27672b1f3772574cd6e44c5cb095a15ac19711fd0c8dff202bb6d45e038525` |
| 50-12-image-preview.png | `3f1046d83fe372be7cab40ebb3d577d00cadf45bb6c9294a873ee8b1e0088b52` |
| 50-13-reveal-in-finder.png | `c72dfc789367a3964e54fc08200d82cfaad5b054f0f19a51c6154607f8740cfc` |
| 50-14-link-outside-workspace-read-only.png | `a09b70504787a5965f31ec01ce0e6d424360b15a18c602814d9621a18094e864` |
| 50-15-control-data-refused.png | `5216a9f0e3f57bb50c871870623ffb64643ba5b2a83aa6febb9c05ef1f4a7034` |
| 50-16-close-unsaved-tab-asks.png | `facf2bd9027b4e63d77538ac1e38641588e06b7b74b2839dbe02139da5c93d70` |
| 50-17-discarded-tab-closed.png | `e41a5a4119cb4a6adbe6abb83362a8f2ea5cb2a0cc6b40b5ccc825a4e587ca16` |
| 50-18-run2-eol-switched-unsaved.png | `926a6ee4a3eb64eab957bf7f43236b20c7832352a9d8a3abd736571b9c5a5925` |
| 50-19-run2-tab-switch-edit-cmd-s-saved.png | `bbf03e300903646d920b5ec21c415aeabf4d7429e00c9d040c32a115725aae1e` |
| 50-20-run2-binary-card-editor-hidden.png | `4b854fbc9639b9882fb2aec788ddd9ce941c20eb722630b03b3ef2304306e114` |
| 50-21-run2-close-dialog-return-saves-and-closes.png | `b6516b34fa8e92951d2d3442c23db6ce23d164b54c96c2280d36277c02854c0d` |

## 检查与负载

提交 A 的 pre-commit 前两次失败与本票无关：第一次 hook 环境没有 `cargo`（`checks/hook-commit-a-1-no-cargo-on-path.txt`）；第二、三次在机器负载 40–80 时分别是 `gateway::tests::the_log_writer_finishes_once_both_streams_close` 丢失 stderr 行与监督器 `when_the_control_connection_ends_…` 超时（`checks/hook-commit-a-2-…`、`-3-…`，单独重跑该网关用例 3/3 通过）；第四次通过（`4c60415c`）。提交 B 一次通过（`12f9979b`）。提交 C（mutator 引出的边界测试）第一次因票据文档未格式化失败（`checks/hook-commit-c-1-…`），格式化后通过（`ae0ea6c4`，最终代码）。

变异：TS `checks/mutator-ts-pre-b-1..3.txt`（最终 135/145，余 10 个等价）；Rust `checks/mutator-rust-editor-12f9979b.txt`（30/33）→ `ae0ea6c4` 补测后 `-2.txt`（33/33）；手工变异 3/3 KILLED（`checks/manual-mutants/`，在 `scratchpad/m50rs` 隔离副本中施加并还原）。
