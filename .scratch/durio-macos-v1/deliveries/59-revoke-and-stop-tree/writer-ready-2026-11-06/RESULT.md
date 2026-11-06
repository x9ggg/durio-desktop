# 59 writer 就绪前提修复

当前状态：定向检查已通过；首个最终正常 pre-commit／`pnpm check` 因磁盘空间耗尽未完成，获放行的完整重试在另一项 finite-handshake 测试空 PID 解析处失败，未产生提交。writer 用例在完整重试中通过；没有自动再次重试或扩大修复范围。分支 `codex/p1-fix-59-writer-ready`，起点 `5f48b50fc7c59b00c722a27407930c65f76bc388`。责任票保持 open，不代表整票或 P1 已接受。

## 改动与控制顺序

唯一代码变更为 `apps/desktop/src-tauri/src/run_manager/tests/stop.rs` 中既有用例 `a_background_writer_that_ignores_the_stop_is_killed_after_the_grace_and_writes_no_more`，9 行新增、1 行移动删除。`scripts/fake-upstream/fake-model.mjs` 保持原字节，writer 命令仍为：

```sh
(trap '' TERM; while :; do echo x >> durio-writer.log; sleep 0.02; done) & echo $! > durio-writer.pid; echo $$ > durio-shell.pid; wait
```

PID 文件由父 shell 写出，因此不足以证明子 shell 的 trap 已安装。现有命令中的顺序是子 shell 安装 trap → 首次写日志。修正后的测试先观察 shell 与 writer PID，再以与既有 PID 等待相同的 10s 上限、25ms 轮询等待日志非空；该 await 成功返回后，才顺序调用真实 `RunManager::stop_run`。没有新增可并发提前调用 Stop 的分支。日志可能已存在但尚为空的窗口不会通过就绪等待。

保留 shell 的真实 exit 143／signal 15、`ProcessCollection::Collected { forced: true }`、shell／writer 两个 PID 已退出、200ms 后日志内容不变、Run 最终结束与夹具关停的断言。未扩大等待上限，未改产品收束、模型夹具、端口、内部并发或用例数。

## 原首失败与因果限制

71 只有 TS 改动的首个正常 hook 在本例失败：`forced` 实际为 false、预期 true，desktop 汇总 758 passed／1 failed／18 ignored。原件留在：

`/Users/nineofour/.codex/worktrees/durio-p1-fix-71-usage-metrics/Durio-desktop/.scratch/durio-macos-v1/deliveries/71-history-and-trace/quality-fix-2026-11-06/checks/pre-commit-code/output.txt`

SHA-256：`568faf2ffd233a47b4fb90c021de4de237c5a97abc2231dfe5689127fbbe654a`。本轮只读取和哈希该原件，未修改或重造。PID 与 trap 之间缺少顺序保证是当前源码可查事实；未直接记录首失败当时的 trap 安装状态，因此不能宣称那次失败已被证明由该竞态造成。先保存的本树未改测试也 PASS，不能称为 RED。71 另一轮临时端口 occupied 的失败未归因、未修改，本轮不扩展范围。

## 检查与工具范围

所有计划及原始 stdout／stderr、输入前后哈希、退出状态见 `scripts/` 与 `checks/`；汇总在 `checks/summary.json`。

| 项目 | 结果与证据 |
| --- | --- |
| 未修改的真实入口 writer 单例 | PASS，1 passed／0 failed／0 ignored／781 filtered；`checks/baseline-writer/receipt.json` |
| 修正后的相同单例 | PASS，1 passed／0 failed／0 ignored／781 filtered；`checks/green-writer/receipt.json` |
| `cargo fmt --all --check` | PASS；`checks/format/receipt.json` |
| crapper | 仅改动测试文件、`--no-coverage`；本例 CC=2，覆盖率与 CRAP 为 N/A，不宣称覆盖率或 CRAP 阈值通过；`checks/crapper-no-coverage/` |
| dryer | 相似度阈值 0.8，无重复候选；`checks/dryer/` |
| mutator | 仅扫描改动文件，工具排除测试：`No source files to mutate.`；没有新增产品位点，不重刷产品 mutants，也不将零位点称为 KILLED／覆盖充分；`checks/mutator-scan/` |
| 首个最终正常 hook | 基础设施失败；使用 `RUST_TEST_THREADS=4`，Rust 编译／链接因 `No space left on device (os error 28)` 失败，未进入本轮 Rust 测试；`checks/pre-commit-code/`。协议／格式／文档／类型／clippy 与 Node 检查已通过，不据此将完整检查记为通过 |
| 最终正常 hook 重试 | FAIL；环境 `RUST_TEST_THREADS=4 CARGO_INCREMENTAL=0 CARGO_BUILD_JOBS=2`，保留完整范围与内部并发。writer 通过；desktop 为 763 passed／1 failed／18 ignored、120.18s；唯一失败为 `supervisor::tests::abandoning_a_handshake_ends_only_the_owned_finite_supervisor` 空 PID 解析，`checks/pre-commit-code-retry-1/`；未重复已通过定向用例 |

环境为 macOS 27.2 build 26B123 arm64；Rust／cargo 1.99.1，pnpm 12.16.1，宿主 Node v26.8.2，固定执行 Node v26.13.0。定向只命中原有单例、未设置 `RUST_TEST_THREADS`，保留其内部并发；详情见 `checks/environment.json`。测试后按本树 cwd 核对 PPID=1 的进程，匹配为空，未发送额外清理信号，见 `checks/orphans-after-focused.json`。

首个最终 hook 前后 HEAD 均为上述起点，暂存树均为 `b4c2c177089608d414fc05338281bf8453d6271f`，工作区测试 SHA-256 仍为 `8eb6f191e27df10af5f8dfd7ea99d1b3f0b04b6d08d0af7908700711d787bbc5`。完整 hook 原输出 SHA-256 为 `7fcd7fd89b71d8f3495cb3c0d582dcd79197dd89764c5f675538bb15329d2d05`；`before.json`／`after.json` 保留身份与失败判定。该次编译失败不是 writer 行为 RED，也不追认为产品失败。

磁盘一度仅剩 116 MiB，Git 锁文件与 here-doc 临时文件均无法创建。协调者随后明确授权只删除本树 `target/debug/incremental`：清理前全机无活动 Cargo／rustc、路径及祖先非符号链接、内部无原始证据或覆盖率；删除后 68 个现有可执行文件的 inode／字节数／mtime 均未变。只读条件与删除路径见 `checks/incremental-cleanup.json`，未删除其他工作树、其他缓存、源码、原始证据或测试二进制。清理后未自行重跑完整 hook。

协调者回收其他已整合空闲缓存后，明确放行一次完整重试。开始约有 10 GiB 空间，结束约有 9.2 GiB，未重现 ENOSPC。重试原输出 SHA-256 为 `737bdc71c2d94f36a3c7e8fbfbb59b1b6f93143a0d9264c151af63cd90b54085`；`before.json`／`after.json` 保存环境、HEAD 与同一暂存树。唯一失败在 `apps/desktop/src-tauri/src/supervisor.rs:1245:57`，`pid.trim().parse::<u32>().unwrap()` 得到 `ParseIntError { kind: Empty }`。只读源码可见有限脚本 `echo $$ > started; exec /bin/sleep 3`，等待方在 `read_to_string` 首次返回 Ok 时立即解析；该文件未修改。原 hook 失败已即时通知协调者并释放重型窗口，不以 writer 通过替代完整 hook 通过，不自动重试；后续处理范围和运行窗口交协调者。

无新增迁移、协议、共享接口或产品函数变化。没有 GUI、真实模型、Keychain、签名、TCC、默认数据区、远端或主线操作；没有虚假署名。独立 merger 合入与协调者接受／关闭仍未执行。
