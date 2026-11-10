# 本机环境事实

本机是 macOS 27 arm64。每条都在本机实测过；配置文件和 `--help` 能查到的内容留在原处。

## 工具链与网络

- Rust：shell 找不到 `cargo` 时先 `source "$HOME/.cargo/env"`。
- 到 crates.io、static.rust-lang.org 的 TLS 握手偶发失败（curl exit 35）：下载带重试。
- pnpm 12 默认忽略依赖构建脚本：放行项写在 `pnpm-workspace.yaml` 的 `allowBuilds`。
- 主 checkout 的 `pnpm check` 需要随包运行时：`apps/desktop/sidecars/` 缺 `codex` 或 `node` 时先 `pnpm sidecars:fetch`。
- 系统代理 127.0.0.1:7897 与 fake-ip TUN：系统解析器返回 198.18.0.0/15。需要真实地址时用 DoH（cloudflare-dns.com、dns.google）。
- GitHub REST 未登录很快 403：普查仓库用 `git clone --depth 1 --filter=blob:none --no-checkout` 加 `git ls-tree -r`。

## Shell 与 Git

- zsh 对未加引号的变量不分词：多个路径用数组 `files=(...)` 与 `"${files[@]}"`。
- zsh 对未匹配的通配符报错：`--include='*.rs'` 加引号。
- `read` 以制表符分隔时会合并连续的空列：解析含空列的 TSV 用 `awk -F'\t'`。
- 并行 worktree 共享 stash 引用：试算合并用 `git merge-tree --write-tree A B`，暂存改动用备份文件。
- pre-commit 拒绝存在未暂存或未跟踪产品文件的提交：拆提交时备份其余文件并核对 SHA-256，提交后还原。
- `prettier --write <目录>` 会改写 `.prettierignore` 列出的文件：格式化时点名文件。

## 度量工具（crapper、dryer、mutator）

- mutator 在变异体超时时整体崩溃（`os.killpg` 报 EPERM）：用 `--lines N` 逐行跑并加 `--timeout-factor 3`。结果行带 ANSI 码，grep 前先去掉。
- 测试自建进程组时 stdio 用 `Stdio::null()`，每轮按组清理：残留的组会占住输出管道，mutator 等不到 EOF。
- mutator 并行跑 Rust 变异时负载很高，依赖计时的测试会偶发失败，等价变异会被报成 KILLED：对可疑结果手工施加变异复核。
- 手工变异后用备份文件还原源码并 `touch` 它：保留 mtime 的还原让 cargo 继续使用变异体的产物。
- crapper 把 Rust 的每个 `?` 计入圈复杂度：字段多的行映射按列分组拆函数。
- mutator 找不到 TS 对象字面量里箭头函数的变异点：这些分支手工变异。
- Rust 端到端测试运行 Gateway 源码：对 `packages/gateway/src` 的变异与 Rust 变异分开跑。
- `cargo llvm-cov` 的产物在 `target/llvm-cov-target/`：测试按自身二进制的位置推导目标目录。
- macOS 的 `killpg(pg, 0)` 只有 ESRCH 证明进程组已消失；EPERM 可能是僵尸阶段，也可能是权限拒绝。

## 界面自动化（cmux-cua）

快照参数见 [编排子 agent](orchestration.md#界面快照)。

- Tauri 网页输入框：取输入框的 `element_index`，AX click 聚焦，再 `type_text` 带 `element_index` 与 `delivery_mode: "foreground"`。键入后回读内容，首字符可能被吞。手测输入用 ASCII。
- 原生 `<select>`：用 foreground 像素点击，它才会聚焦并刷新选项。
- 系统打开／保存面板由 `openAndSavePanelService` 进程托管：对该进程发键可以操作面板。依次尝试 AX `element_index`、desktop 坐标点击、置前后发快捷键，都失败再请用户。
- 「前往文件夹」里按 Return 或 Escape 会关闭整个面板：改为双击候选行。
- 打开目录可以绕开面板：`open -a <App> <目录>` 把目录交给运行中的实例。
- 把界面交给用户操作前先 `end_session`，并请用户 ⌘Tab 切到目标 App：agent 光标覆盖窗和 cmux 全屏窗口会挡住点击。
- 断网验收期间会话无法推理：证据由事先启动的本地后台脚本采集，操作由用户完成。

## TCC 与签名身份

- 终端直接运行的二进制由终端承担 TCC 身份：测 App 自己的授权用 `open -n --env HOME=<隔离目录> --stdout … --stderr … X.app`。
- 换一个新的 TCC 身份：复制 bundle，改 `CFBundleVersion`，`codesign --force --sign -`。步骤见 `.scratch/durio-macos-v1/deliveries/49-open-workspace/README.md`。

## 隔离实验（Seatbelt、镜像）

- 沙箱内的 `/usr/bin/git`、`cc` 是 xcrun shim：直接用 `/Library/Developer/CommandLineTools/usr/bin/` 并设 `SDKROOT`。
- pnpm 12 的锁固定在 `/tmp/pnpm-store-operation-locks-<uid>/`，与 `TMPDIR` 无关。
- 沙箱内的 `sandbox-exec` 调用会失败（`sandbox_apply: Operation not permitted`）；`(debug deny)` 的拒绝记录在 unified log 里查不到。
- 同进程托管服务的实验脚本：沙箱子进程用异步 spawn。
- `hdiutil create／attach／detach` 已标 deprecated，用户态 `hdiutil attach -nobrowse -owners on -mountpoint <路径>` 仍可用；`fsck_apfs -n` 对自己挂载的镜像无需 sudo。

## 自动模式分类器

- 回环监听服务、宽泛的 `pkill -f`、在外部克隆目录里运行 `pnpm install` 会被拒：停自己的后台服务用 TaskStop，其余请用户执行。
- 后台服务的 stdin 用 `tail -f /dev/null |` 供给。
