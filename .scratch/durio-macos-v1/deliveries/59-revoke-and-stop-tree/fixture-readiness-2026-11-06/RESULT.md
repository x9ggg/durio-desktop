# 59 测试就绪前提修复

分支 `codex/p1-fix-59-fixture-readiness`，唯一工作树 `/Users/nineofour/.codex/worktrees/durio-p1-fix-59-fixture-readiness/Durio-desktop`；基线 `fb985336d31d1d58c5407a45da19062d03667212`。代码提交 `34cbbb985d87be4d0ba7aab0673e873bb6fdd50e`，被检查暂存树与实际代码提交树均为 `768d870412f97f1d0524d266173b2aa0904dfa53`。正常 `git commit` 的 pre-commit／`pnpm check` 通过；没有绕过 hook。

只改两个既有测试的就绪条件，共 +14/-3。writer 部分按旧暂存补丁原样搬入：等待子 shell 在安装忽略 TERM 的 trap 后写出的首个非空日志，再顺序调用 `stop_run`；沿用 10s 上限与 25ms 轮询。supervisor 部分沿用同仓 `pid_in` 的 read→trim→parse 成功语义，文件刚创建为空时继续原等待，合法 PID 才进入身份核对与取消；10ms 轮询、5s 握手期限、3s 有限 child 和现有真实身份／drop／退出断言均未变。没有新增 helper、用例、sleep 或放宽断言。supervisor 的 `#[cfg(test)] mod tests` 之前产品字节完全不变。

## 历史来源与 RED

旧 writer 工作树只读保留：`/Users/nineofour/.codex/worktrees/durio-p1-fix-59-writer-ready/Durio-desktop`。原 HEAD `5f48b50fc7c59b00c722a27407930c65f76bc388`、暂存树 `b4c2c177089608d414fc05338281bf8453d6271f`、stop.rs 暂存 blob `99f6b2a2ff1f925be26cd3e93e37d719ffe1c395`、SHA-256 `8eb6f191e27df10af5f8dfd7ea99d1b3f0b04b6d08d0af7908700711d787bbc5`。新树 stop.rs 前像与旧 HEAD 字节相同后，才应用[精确旧暂存补丁](checks/imported-writer.patch)。

[旧 writer-ready 交付目录](../writer-ready-2026-11-06/RESULT.md)的 47 个文件、360152 字节逐字节复制；原件与副本每个 SHA 均在 [source-provenance.json](checks/source-provenance.json)，该 manifest SHA-256 `e745d79c50d2f32866430ca70f10e886bcd4dddc447d145cd1f9798e69223022`。原始绝对路径和身份未改写；原票 Writer readiness repair 章节也按字节复制，[源票与原章节](checks/source-ticket.md)另存。旧 RESULT 中“未提交／hook 失败”等是旧工作树当时事实，不改成当前候选状态。

本轮实际 RED 直接复用旧完整 normal hook：`writer-ready-2026-11-06/checks/pre-commit-code-retry-1/output.txt`，SHA-256 `737bdc71c2d94f36a3c7e8fbfbb59b1b6f93143a0d9264c151af63cd90b54085`，763 passed／1 failed／18 ignored；唯一失败是 supervisor.rs:1245 的 `ParseIntError { kind: Empty }`。本轮修复前 supervisor.rs 与旧 HEAD 全字节一致（SHA-256 `9167a4e342d27ca213799ae13fa80b832085e061429fe0d6a7940e45b1aaec2c`），源码对应同一读取缺口。没有重造、追认或伪造新 RED，也没有新增 timing 夹具。

旧 writer 首次 fullhook 的 `forced:false` 失败只证明当时断言失配；没有直接捕获该次失败的确切原因。缺少 trap 就绪前提有静态顺序证据；本轮没有把它写成首失败因果已证实。旧 baseline／green 单例均 PASS 的记录、首 ENOSPC、116Mi 磁盘及授权 incremental 清理、最新空 PID 失败均原样保留。旧 writer green 的四个当前输入差异列在 [writer-reuse-applicability.json](checks/writer-reuse-applicability.json)；旧结果只作历史局部证据，当前 fullhook 已重新实际执行 writer。

## 本轮验证

统一环境 `RUST_TEST_THREADS=4 CARGO_INCREMENTAL=0 CARGO_BUILD_JOBS=2`，保持完整范围和内部并发。

| 检查 | 实际结果与证据 |
| --- | --- |
| 原 supervisor 真实入口定向 | 1 passed／0 failed／786 filtered，测试 3.46s、编译 38.77s；[回执](checks/green-supervisor/receipt.json)，输入前后哈希一致 |
| 正常完整 pre-commit | PASS；desktop 769 passed／0 failed／18 ignored，124.50s；platform lib 32／0，supervisor native 30／0；其余 Rust、desktop 324、gateway 48、scripts 106 均零失败 |
| 两个本轮用例 | writer 与 abandoning finite handshake 在上述完整 hook 中均 PASS；不以旧定向替代当前候选结果 |
| 代码身份 | [before](checks/pre-commit-code/before.json)／[after](checks/pre-commit-code/after.json)绑定 HEAD、stage tree、两源码 SHA／blob；sourceBytesUnchanged=true、commitTreeMatchesCheckedStage=true |
| 格式 | `cargo fmt --all --check` PASS；责任票的维护文档检查另存 |
| crapper | 仅 `--no-coverage`；coverage／CRAP 均 N/A，writer CC=2；嵌套 supervisor tests 未列出该例，不声称其覆盖率或 CRAP 阈值通过，不运行 cold LLVM 全依赖 |
| dryer | threshold 0.8，无重复候选 |
| mutator | 仅 scan；16 个未改产品位点、测试行被排除；无新增产品位点，不称 KILLED 或覆盖充分，不重刷既有产品变异 |

全暂存区 `git diff --cached --check` 有6处原始 stdout、patch 上下文与旧编译输出的空白提示；原始字节按要求保留，没有清洗证据。责任票的同命令限定检查 PASS，代码提交前的源码检查 PASS；[原始提示与范围](checks/staged-whitespace.json)保留。

完整 hook 原输出 SHA-256 `0705751ae98adb0098d5260b97ab34b0ceb6b3254594d7ab5d2cd2d6ba9bb701`，见 [output.txt](checks/pre-commit-code/output.txt)。首 before／after 原件保留；完整逐 target 汇总见 [summary.json](checks/summary.json)。正常 hook 开始约 8.28 GiB 可用，结束约 7.71 GiB，未重现 ENOSPC。

hook 后首只读快照命中一个本树 `crates/platform` cwd 下的 PPID=1 正 PID `88022`，启动时刻 `Fri Nov 6 13:10:21 2026`；定点命令回读是有限 `sleep 60`。保留[首快照](checks/orphans-after-fullhook.json)与[后续同 PID 回读](checks/orphan-88022-identity.json)，没有发任何信号或进行组清理。整理文档期间其自然到期；[最终同范围快照](checks/orphans-after-natural-exit.json)为零。该结论仅针对本树命令路径／cwd 的 PPID=1 范围，不扩为全机无孤儿。

## 边界与交接

59 保持 open，独立 merger／协调者负责整合、接受和关闭。未改产品收束逻辑、50 的 child OUTCOME、71 occupied 端口或其他票；没有新增迁移或协议变化。未开 GUI，未访问默认应用数据区，未调用真实模型、Keychain、签名或 TCC；未推送、未合主线、未写 GitHub、无虚假 coauthor。原 first-failure 因果局限与既有进程组外 setsid 范围限制继续保留。

行动日志见 [LOG.md](LOG.md)。最后归档提交只包含本票与本交付／复制的旧交付目录，不重跑仍适用的产品检查。
