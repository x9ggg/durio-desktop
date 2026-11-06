# 54 冻结存活位点补覆盖（2026-11-06）

基线 `a9cc4c5a0def845dbf18bb097f582a064936ebcf`；分支 `codex/p1-fix-54-sweep`；代码提交 `e9ddcdf9abde75a5f18f8c74f3fc5140707e2edc`。责任票保持 open，交协调者整合核对。生产实现、平台、数据库迁移、协议及界面均无改动；三份生产文件与冻结产品 `1d17fb81` 逐字一致，见 [product-inputs.json](checks/product-inputs.json)。

## 两个有效存活

| 冻结位置 | 新增的可观察行为 | 证据与结论 |
| --- | --- | --- |
| `toolchain.rs:167`，控制目录包含 OR→AND | 经真实 `Toolchain::discover/register`，合成应用数据和 Keychains 的祖先、后代安装目录均拒绝；正常 Homebrew 为阳性对照，拒绝确认保留原登记 | `installation_resources_inside_or_containing_control_data_are_refused`；[基线](checks/control-green/receipt.json)、[变异失败](checks/control-mutant/receipt.json)、[canonical KILLED](checks/control-comparison.json) |
| `toolchain.rs:419`，`kill_on_drop(true→false)` | 假登录 shell 写出 PID 后 exec 单个有界 sleep；中止已开始的公开 discover future，按捕获的进程身份观察它退出。变异留下 shell 时先对该 PID TERM 收回夹具，再报告断言 | `cancelling_discovery_reaps_the_single_login_shell_process`；[基线](checks/cancel-green/receipt.json)、[变异失败](checks/cancel-mutant/receipt.json)、[canonical KILLED](checks/cancel-comparison.json) |

原代码均先通过新增用例，随后手工施加冻结变异并取得归属明确的断言失败。这里只补既有正确行为的覆盖，没有新增产品行为或实现前 RED；不追认原票历史 TDD 偏差。手工比较后把测试观察 helper 收为 tokio timeout 循环，最终 mutator 和 LLVM 覆盖均在最终 helper 输入上重验。

419 原有正常路径等待 child，超时路径显式收束；本次证明 future 被丢弃时单个登录 shell 的退出保护。没有新增用户取消入口，未声称任意后代组在取消时也已收束；提前输出 I/O 错误仍未单独注入。

## 修正口径与检查

- 最终工具只选 167/419：`--max-workers 1 --timeout-factor 60`、`CARGO_INCREMENTAL=0`，独占绝对 `CARGO_TARGET_DIR=/Users/nineofour/.codex/worktrees/durio-p1-fix-54-sweep/Durio-desktop/target/mutator-target`。用从冻结复核复用的逐 PID TERM runner，危险 fork 夹具显式 skip。26 项合成 Toolchain 基线通过；两次变异各为 25 PASS、1 个预期用例 FAILED，无超时、信号、监督器 TERM 或 BLOCKED。见 [原始输出](checks/mutator.txt)、[逐次记录](checks/mutator.jsonl)、[归属与哈希复核](checks/mutator-summary.json)。原先已有效 KILLED 的抽样没有重复运行。
- 恢复后用 LLVM 只插桩 desktop 测试 crate，先验证 Cargo `profile.test` 再启动测试，未启动普通宿主。26 项通过；[receipt](checks/coverage/receipt.json)、[LCOV](checks/coverage-raw/lcov.info)、[可复现脚本](scripts/coverage.py)。
- [crapper](checks/crapper-final.txt)：本轮 `fx`=1、控制边界用例=3、取消用例=5、观察 helper=2；所属生产文件所有函数 ≤9。既有危险 fork 用例在这次覆盖中被排除，报告中的 42 属未改测试，不作为生产指标失败或通过。`probe_login_path` 覆盖 98.2%，提前读取错误等未测路径保留。[dryer](checks/dryer-final.txt) ≥0.8 无重复。
- 最终代码提交 `e9ddcdf9abde75a5f18f8c74f3fc5140707e2edc` 的现有 pre-commit 完整 `pnpm check` exit 0；[原始输出](checks/pre-commit-code.txt) 对应当次暂存树，含该提交唯一产品侧差异 `toolchain/tests.rs`。未另行重跑已经适用的确定性全量检查。
- [mutator 后](checks/orphans-after-mutator.json)无本树孤儿；hook 后曾观察到 PID 67109 的 `sleep 60`，cwd 为本树 `crates/platform`，对应既有 `tests/session.rs` 夹具，再核对时已自然退出；[最终快照](checks/orphans-final.json)为空。全程未发清理信号，未动 `durio-probe.sh`。

## 冻结全表的剩余分类

冻结来源为协调者提交 `9f955131` 的 `p1-coordinator/mutator-sweep-1/summary/resume-5/54-total.md`：44 点原有 39 个实际测试失败、4 个工具 SURVIVED、1 个 SIGSEGV INVALID。本次两个有效存活已由最终测试捕获，合并证据后的分类为 **41 个实际测试失败、2 个等价、1 个 INVALID**，不是全部 KILLED。

- `store/toolchain.rs` 的错误列号 `0→1` 保留既有等价判断。
- `macos.rs:599` 缓冲初值 `0→1` 保留既有等价判断：有效字段由 `getpwuid_r` 写入；无记录或错误时不读取该缓冲。
- `macos.rs:623` 的空指针过滤变异仍为 **INVALID（SIGSEGV）**，不计 KILLED。未再施加此崩溃变异，未为 C 无效指针调用故意崩溃宿主；未变异代码的 None／空字段／正常 C 字符串合成断言由既有正常 hook 运行。

新增迁移 0；协议与共享接口变化 0；冲突面仅 `apps/desktop/src-tauri/src/toolchain/tests.rs` 和本票记录。未读取真实 Keychain、使用默认应用数据、调用真实模型、签名或修改 TCC；无新的待授权操作。原生与 Tier A 的原有限制继续沿用责任票历史记录。
