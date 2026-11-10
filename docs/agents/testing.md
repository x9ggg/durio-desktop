# 检查、证据与并发回归

## 选择检查

| 场景                         | 入口                                                          |
| ---------------------------- | ------------------------------------------------------------- |
| 相关实现、依赖或共享行为改变 | `pnpm check`，复用仍适用的既有结果                            |
| 修改受维护 Markdown          | `pnpm docs:check`；只选暂存／未暂存／未跟踪的变更文件         |
| 明确检查或格式化指定文档     | `pnpm docs:check path.md`／`pnpm docs:format path.md`         |
| 安装本仓库提交 hook          | `pnpm hooks:install`；保留已有其他 hook，冲突时报告           |
| 回归测试、RED 或变异验证     | `pnpm check:evidence run PLAN.json NEW_DIRECTORY`             |
| 核对一次变异是否被杀死       | `pnpm check:evidence compare COMPARISON.json NEW_REPORT.json` |

文档检查使用 Prettier API 显式检查根 Markdown、`docs/`、本地主题的 README／SYNC／map／issues。原有 `.prettierignore` 继续保护交付归档、原型和原始材料。输出逐项列出 `checked`／`failed`／`excluded`；自动选择无文档时是 `SKIP`，显式选择零份受维护文档则失败。普通 `prettier --check` 的 exit 0 不能证明被忽略的 Markdown 已检查。

pre-commit 读取**暂存区**的文档，检查不修改索引。影响文档的格式配置或依赖声明存在未暂存／未跟踪差异时先报告；实际选中的配置还须属于仓库且与索引原字节一致。纯文档提交只做文档检查；产品、工具或构建配置变化调用现有 `pnpm check`。该命令读取工作区，因此代码存在未暂存修改或未跟踪依赖时先报告，避免工作区的修复掩盖待提交内容；不会自行暂存或 stash。远端恢复前使用本地 hook，未声称 CI 已运行。

单个暂存文件超过 10 MiB 时提交被拒并列出文件名。构建产物与抓取的二进制留在仓库外（例如 `~/Durio-artifacts/`），提交它们的 SHA-256。

暂存文档只接受自包含 JSON 配置（`.prettierrc.json`、JSON 格式的 `.prettierrc` 或 `package.json` 内的对象），拒绝可执行／转引配置和 `plugins`，避免入口相同但导入依赖不同。当前仓库的 `.prettierrc.json` 属于支持范围；普通工作区格式化仍使用原 Prettier 配置能力。临时 Git 测试夹具清除父 hook 的 Git 路由变量，避免继承真实仓库或索引。

## 保存一次实际检查

计划采用参数数组，命令不经过 shell。示例（从仓库根目录运行）：

```json
{
  "argv": [
    "cargo",
    "test",
    "-p",
    "durio-desktop",
    "a_relay_gap_after_dispatch_preserves_the_real_exit_before_the_host_hears_of_it",
    "--",
    "--color",
    "never"
  ],
  "parser": "cargo",
  "phase": "green",
  "inputs": [
    "apps/desktop/src-tauri/src",
    "crates",
    "packages/gateway/src",
    "scripts/fake-upstream",
    "Cargo.toml",
    "Cargo.lock",
    "pnpm-lock.yaml"
  ],
  "expectedTests": [
    "run_manager::tests::a_relay_gap_after_dispatch_preserves_the_real_exit_before_the_host_hears_of_it"
  ],
  "timeoutMs": 180000,
  "environment": "macOS arm64；本机固定 Node/Pi；假上游与合成凭证"
}
```

- `cargo` 解析 Rust 测试输出；Node 用 `parser: "tap"` 和 `--test-reporter=tap`。`expectedTests` 是完整用例名称；未命中／skip／TODO 不算通过。
- 一般检查可用 `parser: "command", phase: "check"`，只记录命令结果，不声称测试数或变异结论。
- 输出目录必须尚不存在，父目录须已建立；推荐放在 `.scratch/checks/`，与 `inputs` 分离。保存计划、开始／结束时间、Git 身份、输入前后哈希、stdout／stderr 原字节、退出／信号与判定；旧目录不覆盖。工具不会保存环境变量值，仅记录计划里的非秘密环境说明及自身 Node 版本。
- `phase: "red"` 要求指定用例确实失败；记录仍是 `TEST_FAILED`，由实现者核对是否命中预期行为。编译失败、超时、启动失败、零命中、运行中源码变化分别保留，不当作有效 RED。最初未保存的失败不能靠后来变异追认。
- 运行器清除 Node 测试进程的 `NODE_TEST_CONTEXT`：继承它会导致子测试被静默跳过。其余环境继承当前进程；环境说明的适用性由调用者核对。

## 变异结论

先记录未变异的通过基线，再在任务允许的隔离副本中施加变异并用同一参数、测试范围与环境运行 `phase: "mutant"`。执行工具本身不修改或恢复源码。比较文件示例：

```json
{
  "baseline": ".scratch/checks/baseline/receipt.json",
  "mutant": ".scratch/checks/mutant/receipt.json",
  "changedInputs": ["apps/desktop/src-tauri/src/relay.rs"],
  "failureContains": ["refused before dispatch although the host has not handled the relay notice"]
}
```

比较核对原始产物哈希、基线通过、检查参数／输入范围一致、基线先于变异、变更文件与声明相符，以及预期用例和失败诊断。诊断必须来自同一个失败目标：TAP 的 `error` 字段，或 Rust 按用例捕获的 panic 内容；其他测试的打印、文件名和堆栈不能提供匹配。Rust 变异比较使用默认输出捕获，`--nocapture` 的交错 stderr 不作为归属依据。报告的 `killedBy` 指明实际失败用例。

结果为 `KILLED`／`SURVIVED`／`INVALID`；只有 KILLED 退出 0。诊断匹配不能替代对失败原因的判断；外部 mutator 的标签本身不是结论。恢复后核对源码，再执行受影响检查；保留存活、无效运行和修正后的新记录。

## 生命周期测试与评审入口

现有夹具位于 `apps/desktop/src-tauri/src/run_manager/tests.rs`，按需要复用：

| 要证明的条件                   | 夹具／可观察事实                                                                              |
| ------------------------------ | --------------------------------------------------------------------------------------------- |
| ToolCall 已登记，命令尚未交出  | `GatedSupervisor` 扣住握手；`tool_registered` 回读具体调用                                    |
| 命令已经执行                   | `slow_command_running` 同时核对 ToolCall、监督器和命令写出的 PID                              |
| 中继原生记录失败、通知尚未消费 | `RelayGapProbe` 经真实 HTTP 请求触发核心库失败，扣留事件和 Provider 取消                      |
| 停止在派发前                   | `RelayGapOrder::BeforeDispatch`：必须 NotStarted、没有 Workspace 副作用或后续请求             |
| 派发在停止前                   | `RelayGapOrder::AfterDispatch`：命令通过文件闸门自然退出，真实 exit 5／输出保留，没有后续请求 |
| 缺口自身也不能落库             | 同一探针的 `gap_saved = false`；内存失效事实仍生效                                            |
| 最终核对与入队之间的交错       | 既有 `a_stop_racing_the_dispatch`；保留其历史 RED 时限局限，不拿等待超时当新的顺序证明        |

针对停止、撤销、结束或记录缺口的变更，reviewer 核对三点：触发是否经过缺陷的真实来源；最终发送／派发点两种顺序是否各有可观察证据；迟到通知、取消或持久化失败是否会掩盖副作用。直接调用 `on_relay_event` 只覆盖事件消费后的行为，不能代替中继通知前窗口。测试数量、指标和跨模块修改成本不替代这些契约。

## 当前状态与聊天回读

先读取 `.scratch/durio-macos-v1/README.md` 的当前状态段，再按下一步打开责任票或原始证据。历史仍在票据及交付目录；无需每轮重读全部修复记录。

仓库提供 `pnpm --silent thread:summary RESULT.json`（也接受 stdin）。它检查 MCP 成功形状，默认只保留最近两轮的用户要求、最终答复或最新进度、精确 ID／cursor；命令体不进入摘要，序列化结果最多 8000 字符，截断显式标注。需要原始命令或更早轮次时，按具体证据缺口另取。

`pnpm --silent thread:summary --function` 导出同一已测试的纯投影函数，供 `functions.exec` 在输出 MCP 结果前调用；从仓库受信任的工具源码加载，聊天正文始终只作为数据。用法见用户级 `retro` 的 `references/thread-reading.md`。
