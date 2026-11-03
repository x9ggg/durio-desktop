# 票 54 交付材料：登记项目工具链

责任票：[54-register-toolchain](../../issues/54-register-toolchain.md)。本目录只放本票的证据与观察原件；结论与逐项验收见责任票的 Delivery record。

## 目录

| 路径 | 内容 |
| --- | --- |
| `plans/` | `pnpm check:evidence run` 的计划（RED／GREEN） |
| `checks/red-platform-account`、`green-platform-account` | 平台接缝 `login_shell`／`user_id`：桩实现下 3 项断言失败 → 实现后通过 |
| `checks/red-toolchain`、`green-toolchain` | 宿主工具链 22 项：`Toolchain` 四个公开方法为桩时全部失败 → 实现后 30 项（含迁移与版本 9 升级用例）通过 |
| `checks/red-ts`、`red-ts-2`、`green-ts` | 前端：首次 RED 有 6 项是测试替身的 TypeError（保留，不算有效 RED）；替身先断言宿主被调用后 15 项均为断言失败 → GREEN |
| `checks/pre-commit-*.txt` | 各次提交时 pre-commit（`pnpm check`）原始输出；`pre-commit-refactor-invalid-no-cargo-env.txt` 是忘记载入 cargo 环境的无效运行，保留 |
| `checks/crapper-*.txt`、`dryer-*.txt`、`mutator-*.txt` | 质量工具原始输出（隔离副本上运行，见各文件首行） |
| `screenshots/` | 原生窗口（debug 构建，隔离 HOME）观察 |
| `desktop/` | 原生观察的启动输出、宿主日志与隔离核心库回读 |

## 原生窗口观察（2026-11-03）

构建：`pnpm --filter @durio/desktop build` 后 `cargo build -p durio-desktop -p durio-supervisor --features tauri/custom-protocol`（debug，ad-hoc，代码 `fda4e8d0` 加未提交的 `toolchainView.ts` 排序删除——只影响所选候选的发送顺序）。以 `HOME=/tmp/d54h`（指向会话 scratchpad 的短符号链接，结束后已删除）直接运行二进制，Tauri 数据区落在隔离 HOME 下；工具链发现按设计使用账户记录中的真实主目录与真实登录 shell（`/bin/zsh -l -c`，环境清空），只读本机工具链元数据，未运行、安装或改动任何工具。界面操作由 cmux-cua 完成；取 GUI 锁后操作，完成后释放。

| 截图 | 观察 |
| --- | --- |
| 54-01 | 新数据区（核心库 v11）：「项目工具链 · 尚未登记」，Command Line Tools 已找到，说明随包 Node 不作项目工具链、durio 不代装 |
| 54-02 | 「发现工具链」：登录 shell `/bin/zsh` 的 PATH 16 项；候选 Homebrew node／npm／pnpm（命令、实际文件、来源、只读目录 `/opt/homebrew`、身份）；随包 Node 不在候选中 |
| 54-03 | 勾选 Node 与 pnpm，「确认登记所选」可用 |
| 54-04 | 登记后：两项「与登记一致 · 尚未在受限环境中运行」，汇总「已登记 · 功能核对尚未执行」，并列出受限执行依据（PATH、只读 `/opt/homebrew` 与 CLT、pnpm 锁目录 `/private/tmp/pnpm-store-operation-locks-501`、trustd／FSEvents、SDKROOT、COREPACK_HOME） |
| 54-05 | ⌘Q 正常退出后重开：登记从核心库读回，仍按现状核对为一致 |
| 54-06 | 退出后**只改隔离核心库**中的登记（node 的大小 +1、pnpm 的实际文件路径改为另一个），重开：汇总「工具链不可用」，node「已变化 · 内容已改变」，pnpm「已变化 · 命令现在指向另一个文件 …/pnpm.js」，受限执行依据不再给出 |

54-06 用改登记模拟“工具变化”，因为不能改动用户真实工具链；真实文件被删除、替换、改写、链接改指与目录被替换由合成目录上的自动测试覆盖。核心库回读与模拟改动见 `desktop/core-db-readback-and-simulated-change.txt`。
