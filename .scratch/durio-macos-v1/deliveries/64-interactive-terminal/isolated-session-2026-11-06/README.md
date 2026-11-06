# 64：受控自身 session 回归与安全 errno 分类

本轮修复继承 POSIX session 的测试假设，并安全覆盖两个真实信号入口共用的 errno 分类。唯一工作树 `/Users/nineofour/.codex/worktrees/durio-p1-fix-64-isolated-session/Durio-desktop`，分支 `codex/p1-fix-64-isolated-session`，干净基线 `fcf0edca41ed2eb68110fc48cdb3251eed3a45ac`。64 保持 open，待独立 merger；不修改前置 59 状态或整票验收结论。

## 首次失败及测试前提

75 正常 hook 的 `pre-commit-2.txt` 中，平台公开测试 `the_callers_session_lists_the_caller_as_a_positive_process` 返回 EPERM。原文件逐字节复制到 [checks/upstream75-pre-commit-2.original.txt](checks/upstream75-pre-commit-2.original.txt)，[来源与 SHA](checks/upstream-failure-origin.json) 留存。具体触发 EPERM 的成员 PID 当时没有保存，本轮不推断其身份。

原测试直接查询 Codex 继承的 ambient session。生产 API 对同一 SID 的任意成员身份查询失败传播原错误，属于既定 fail-closed 语义。该 session 可以包含不可读成员，测试不能假定所有成员均可读。新树修改前的同一用例本次恰好通过，见 [ambient-before](checks/ambient-before/receipt.json)；其 phase 为 red 但 verdict 是 PASS，不算有效 RED，也不推翻此前实际失败。

## 实现与真实证明

- 自查仍通过实际 `Platform::session_members`。父测试显式持有 `Child`，在 fork 后 exec 前只做 `setsid()`；独立子测试断言 `SID == PID`，查询自己的 SID 并要求返回包含自己且所有 PID 为正。
- ignored helper 仅由父测试 `--exact --ignored` 显式执行。断言成功后写入父提供的临时证明文件，父核对实际 Child PID 与 SID，排除零命中假过。它在顶层列表中 ignored 不算通过；实际子运行的成功由父退出码和证明文件支持。
- 子测试没有循环或外部命令，父自然 `wait_with_output`；诊断折为一行，避免 `RUST_TEST_THREADS=1` 时嵌套 libtest 行污染证据解析。当前检查保持内部 4 线程并发。另保留父查询已知有限 sleep2 独立 session 的阳性对照，并自然 wait 后断言。枚举列表只参与断言，不进入信号或清理。
- 生产改动仅提取私有 `signal_error(io::Error) -> io::Result<bool>`，由 `signal_process` 与 `signal_process_group` 共用。两者原成功分支、参数转换和 API 保持；ESRCH 返回 false，EPERM／EINVAL／EIO 和无 errno 错误保留原错误。`process_group_alive` 未改。
- 现有真实单正 PID TERM／Seatbelt 拒绝对照在重构前 [signal-before](checks/signal-before/receipt.json) 通过。重构后补同一有限 Child 独立进程组的 TERM 阳性，共用 PID／启动微秒身份核验，保留真实 SIGTERM 退出；拒绝仍为错误，子进程自然结束，见 [signal-green-with-group](checks/signal-green-with-group/receipt.json)。没有向已回收、可能复用或无归属 PID 发信号。

本轮是测试夹具修正与行为保持 refactor，没有捏造新的产品 RED。原 64 的产品 RED、旧 49 位点矩阵和原 ESRCH 存活记录保留原字节。

## 精确变异与指标

所有手工变异只发生在复制的平台 crate，源树产品文件不改。每个 baseline 与 mutant 用同一参数和环境，保存真实目标诊断；恢复原字节并 touch 后重跑通过。见 [隔离布局](checks/isolation.json) 与 [可审阅脚本](scripts/canonical-isolated.py)。

| 变异 | 真实失败目标与标准结果 |
| --- | --- |
| 精确撤销非正 PID 过滤 | 受控自身 session 的公开父入口失败，错误仍为原 API 的 EPERM；[KILLED](checks/canonical-2/positive-pid-filter/report.json) |
| 共享 ESRCH false→true | 纯分类断言失败；[KILLED](checks/canonical-2/esrch-false-to-true/report.json) |
| 共享 ESRCH ==→!= | 纯分类的 ESRCH 查询返回 Err，断言失败；[KILLED](checks/canonical-2/esrch-guard-equality/report.json) |

后两项证明实际调用者共用的分类逻辑，**不是 OS 缺 PID 信号调用证据**；历史 S 仍是当时的 S，不改写旧分母或声称全域等价。新分类两个位点都有有效标准 compare，不只依赖 mutator 的累计 KILLED 标签。

- [覆盖率回执](checks/coverage/receipt.json)：10 passed、0 failed、1 helper ignored；只插桩平台库和本轮测试 crate，共用暖依赖，没有 cold 全 Workspace；[LCOV](checks/coverage.lcov.info) 与 [导出对象／命令](checks/coverage-export.json) 留存。独立子探针显式传递本轮 `LLVM_PROFILE_FILE`。
- [crapper](checks/crapper.txt)：改动产品函数 `signal_error` 100%／CRAP 2.0、`signal_process` 5.0、`signal_process_group` 6.6；修改／新增测试函数最高 2.7，均 <10。同文件其他未改函数的完整数值保留，不宣称本轮覆盖所有平台能力。
- [dryer ≥0.8](checks/dryer-final.txt)：无重复候选。
- [mutator](checks/mutator-signal-error.txt)：仅新增分类两个位点，2 K／0 S／0 U；共享本树 `target/mutator-target` 暖 debug，`--timeout-factor 60 --max-workers 1`，`CARGO_INCREMENTAL=0`，内部 4 线程。未发生超时或清理信号；其他 102 个静态位点不在本次运行范围。
- [clippy](checks/clippy/receipt.json) 与 `cargo fmt --all --check` 通过。

首次 canonical 布局把证据 CLI 做成 symlink，命中了工具自身的路径守卫，exit 0 但未实际执行、没有回执。原始计划／空输出／traceback 见 [首次 INVALID](checks/canonical-first-incomplete.json)；复制相同字节的 CLI 后在新目录重做。未把该次计为 PASS 或 K。

归档暂存后的 `git diff --check` 只报告原始 stdout 尾空行、精确 diff 上下文空白和原始 panic 尾空格，见 [范围说明](checks/archive-whitespace-explanation.json)。这些原件保持原字节，64 维护正文的差异检查通过。

## 提交与边界

代码提交 `d5c0920e68a43c66c2a50fd456271460bcb7b9ba` 的正常 pre-commit 完整 `pnpm check` PASS，环境为 `RUST_TEST_THREADS=4 / CARGO_INCREMENTAL=0 / CARGO_BUILD_JOBS=2`。Desktop Rust 769 passed／0 failed／18 ignored，Rust 全 Workspace 合计 898 passed／0 failed／22 ignored；前端 324、Gateway 48、脚本夹具 106 均通过。ignored 不算通过。完整原始输出见 [pre-commit-code.txt](checks/pre-commit-code.txt)，[分类汇总](checks/normal-hook-summary.json) 留存。

放行时的暂存树与代码提交树均为 `8882c015f6d5eb54e04846be78bdbc4d55ebbde3`；检查前后产品输入逐字节相同，见 [正常 hook 绑定](checks/normal-hook-binding.json)、[前](checks/normal-source-before.json)／[后](checks/normal-source-after.json) SHA 清单。覆盖率所用的三份源码与代码提交字节一致，见 [提交来源核对](checks/commit-source-match.json)。正常本地提交无 Co-Authored-By；后续纯文档归档复用该门禁，不重复 Rust 检查。

开始可用空间 4,418,216 KiB，结束 3,579,128 KiB，没有 ENOSPC 或缓存清理；原始 df 输出保留。主体完成后立即通知 root 释放共享窗口。[最终只读 PPID1/cwd 审计](checks/post-hook-process-audit.json) 在可读 cwd／本树 executable 范围未发现本树残留；不可读 cwd 和 tmp 中身份未知对象不在可证明范围，不宣称全机无孤儿。未发任何手工清理信号。工作日志在 [LOG.md](LOG.md)。

无迁移、协议或公共接口改动。未推送、未写 GitHub、未合 main；未运行 GUI、真实模型、Keychain、签名或 TCC，未访问默认宿主数据。没有手工 group／KILL 清理或处理其他进程。本轮只安全补足分类证据，整票接受与原先限定存活范围继续交协调者判断。
