# main.rs CRAP 回归修复（setup）

- 分支 `codex/p1-fix-setup-crap`，基线 `37ea5944`（集成分支）；代码提交 `32a68d47`。
- 范围：只改 `setup` 的结构。命令注册列表、`on_run_event`、`forward_status` 未动。

## 结论

| 函数                                                        | 前：CC／覆盖／CRAP | 后：CC／覆盖／CRAP |
| ----------------------------------------------------------- | ------------------ | ------------------ |
| `durio_desktop::setup`                                      | 4／0%／20.0        | 2／0%／6.0         |
| `durio_desktop::host::Launched::register`（新）             | —                  | 3／100%／3.0       |
| `durio_desktop::App::{startup, host, blocked}`（新，Tauri） | —                  | 各 1／0%／2.0      |
| `durio_desktop::on_run_event`                               | 4／0%／20.0        | 未改动             |
| `durio_desktop::forward_status`                             | 3／0%／12.0        | 未改动             |

原始输出：`metrics-before/crapper.txt`、`metrics-after/crapper.txt`（`*-raw.txt` 含 ANSI）；覆盖由 `cov.sh` 生成，口径沿用协调者 `metrics-sweep-3/cov.sh`，只量 durio-desktop 成员，运行日志在 `metrics-*/cov.txt`（前 562 passed，后 564 passed）。

## on_run_event／forward_status 是否本轮改动

均未改动，因此不处理。`git log d8b8edea..37ea5944 -L` 对两者没有输出（`history/*-since-d8b8edea.txt` 为空文件）。全历史上最后一次改动 `on_run_event` 的是 `92cfd743`（票 48），改动 `forward_status` 的是 `19266db1`（票 43），两者都是 `d8b8edea` 的祖先（`history/forward_status-on_run_event-full-history.txt`）。`setup` 在本轮被 `5ddccae5`（票 69）和合并 `af3ef993` 改动过（`history/setup-since-d8b8edea.txt`）。

## 拆分方式

crapper 对 Rust 的计数：每个 `match` 分支 +1，每个 `?` +1，闭包与 `let … else` 不计。原 `setup` 的 CC 为 1 + `?` + 两个分支 = 4。

- 决策移到 `host.rs`：新增 `Register` trait（`startup`／`host`／`blocked`）和 `Launched::register(self, &impl Register)`。规则：两种结果都登记启动诊断；就绪时登记宿主，被阻止时登记 `BlockedStartup` 以留住数据区。
- `main.rs` 为 `tauri::App` 实现 `Register`，每个方法 CC 1：`startup` 调 `manage(report)`；`host` 拉起 `forward_status` 并 `manage(*host)`；`blocked` 打印原日志行并 `manage(blocked)`。`setup` 只剩构造 `ModelSources`、`block_on(Host::launch(..))?` 和 `launched.register(app)`，CC 2。
- 可观察的顺序差异（不影响行为）：就绪时先登记启动诊断再拉起状态转发；被阻止时日志行改在登记启动诊断之后打印。setup 返回前没有命令能被调用，所以两种顺序 UI 看到的状态一致。
- 钥匙串 service 名 `format!("{}.model-service", identifier)` 留在原处。它不是分支，不影响 CC；按「一次性逻辑写在原地」不抽 helper。

## 证据

- 钉住行为与证明行为不变（真实入口，隔离 HOME，custom-protocol debug 构建，脚本 `native-check.sh`）：
  - 就绪：`native-before/ready/` 与 `native-after/ready/`。截图显示「已建立新的核心库」和「Gateway 连接：已连接，控制通道握手成功」，说明启动诊断与宿主都已登记、状态在转发。`app.log` 两边相同：自检 Passed、Gateway Connected、⌘Q 后收束 Gateway 与监督器进程组；退出后 `exit.marker` 为 0 字节，说明 `on_run_event` 找到了 `Host` 并执行了 `exit_cleanly`。
  - 被阻止（`core.db` 设为 `user_version=99`）：截图在 `native-before/blocked/window-2-front.png` 和 `native-after/blocked-1-watchdog-killed/window.png`，都显示「启动已阻止…核心库为 v99，本构建只支持到 v25」，说明启动诊断已登记；`app.log` 是同一行「核心库未就绪，启动已阻止」。⌘Q 正常退出见 `native-before/blocked-2-quit/`（用保存的基线二进制副本 sha256 `817aaec7…` 运行）和 `native-after/blocked-2-quit/`：`exit.marker` 都是 0 字节，说明 `BlockedStartup` 已托管且 `exit_blocked` 已执行。
  - 无效／中断的运行如实保留：`native-before/blocked/` 的 ⌘Q 没送达，应用由协调者按 PID 结束（`data-area.txt` 末尾有更正）；`native-after/ready-1-watchdog-killed/` 和 `native-after/blocked-1-watchdog-killed/` 的 ⌘Q 没及时送达，被看门狗结束。另外 `native-before/blocked/window.png` 是长时间被遮挡后的空白 WebView，前置后重拍为 `window-2-front.png`。
- 单测（`host.rs`）：`a_ready_launch_registers_its_startup_report_and_the_host`、`a_blocked_launch_registers_its_startup_report_and_keeps_the_data_area_without_a_host`，用记录型替身经 `Host::launch` 驱动 `register`；被阻止的用例另外核对数据区仍被持有（`AppDataArea::acquire` 失败）。
- 变异：`mutator` 在 `register` 所在行找不到变异点（`mutation/mutator-scan-raw.txt`、`mutation/mutator-host-register-lines-raw.txt`：register 0 个）。因此手工做了 3 个变异，用 `check:evidence` 记录：基线 `mutation/baseline/`（PASS）；`m1-ready-no-startup`、`m2-blocked-no-startup`、`m3-blocked-not-kept` 全部 KILLED（`mutation/*-report.json`，`killedBy` 分别是就绪、被阻止、被阻止的用例）。每次变异后用副本还原源码并 `touch`，`cmp` 核对一致。
- dryer（`metrics-after/dryer-raw.txt`，阈值 0.8）：只报 `main.rs:237-240` 与 `262-265`，相似度 1.00。这两段是既有命令，不在本次改动内，未处理。
- 检查：代码提交 `32a68d47` 由 pre-commit 执行 `pnpm check`，结果 PASS。原始输出在 `pre-commit/code-commit-hook.txt`，对应的暂存树记录在 `pre-commit/code-commit-staged-tree.txt`。开发中另跑过 `cargo clippy -p durio-desktop --all-targets -- -D warnings`。

## 未覆盖与说明

- `App::{startup, host, blocked}` 与 `setup` 仍是 0% 覆盖（Tauri 入口结构性不可单测），CRAP 分别为 2 和 6，都低于 10；它们的行为由上面的真实入口前后对照证明。
- 收尾检查本 worktree 下 PPID 为 1 的进程（按 cwd 判断）：没有。系统临时目录下有几个 PPID 1 的 `bash -c` 夹具（PID 44929、62335、84685、86213、86235），启动时间在 03:20–08:11，早于本会话（13:38 起），不属于本 worktree，未结束，交协调者判断。
- 2026-11-04 合入：把集成分支 `codex/p1-remaining`（`ffed8c55`，含票 67）并入本分支，合并提交 `b831d6c0`。只有 `main.rs` 相邻的 `use` 行冲突：保留票 67 的 `durio_protocol::verification` 导入和本分支的 `use host::{BlockedStartup, Host, Register}`；`host.rs` 自动合并（67 的 `verification` 字段与本分支的 `Register`／`Launched::register` 并存）；67 的两个命令注册保留。67 没有改动 `setup`，`setup` 仍为 CC 2。合并树 `cargo test -p durio-desktop` 589 通过／14 忽略，`pnpm -r typecheck` 通过；合并 pre-commit `pnpm check` PASS（desktop 277、gateway 43、fixtures 38），见 [checks/merge-1](checks/merge-1/pre-commit.txt)。集成分支随后快进到包含本行的记录提交。
