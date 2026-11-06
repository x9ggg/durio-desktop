# 72：Gateway 观察契约适配

唯一写入票树 `/Users/nineofour/.codex/worktrees/durio-p1-t72/Durio-desktop`，分支 `codex/p1-72-crash-reconciliation`；接续 `dc4d1227b1e6d2e43c4a032a11cb6160d4294531`，按授权以 `--no-ff --no-commit` 合入含 Gateway 修复的候选 `ce9b7fcb4c67d29f9a2abe9935ef225fd44b1710`。只有 `gateway.rs` 发生内容冲突；没有写集成树、FF、主线或远端。

## 适配

- 72 握手前的 `child.wait()` 与通道关闭后的 300 ms `child.wait()` 都改用 59 的非回收 `observe_child_exit`；观察完成后由 `collect_exited_child` 先收束再读真实退出状态，保留 owner guard 与最终只读核实。
- 继续让 `serve_channel` 读完控制通道和写失败后的余帧；没有引入抢在读帧之前结束通道的并行 exit 分支。断开原因、`Ended`、退避、重启上限、新实例与旧帧丢弃均保留。
- 59 的 `finish_collection` 处理最终收束与日志排空；72 的结束原因仍从 `launch_once` 返回，不因提取清理函数丢失。
- 没有改变恢复、写入占用、解除入口或迁移。75=v33、72=v34 原文原位不变，本修复新增迁移 0、协议变化 0。72-A/B 仍待用户，票 72 保持 open。

## 证据

| 契约 | 本次证据 |
| --- | --- |
| 两个调用点都不能提前回收组长 | `exit-ownership-red/` 两条独立用例均有效失败：真实 leader exit 7，收束为 Unconfirmed(NotFound)，有限后代仍活着；后代经文件正常释放。`exit-ownership-green/` 2/2 PASS。 |
| 收束后保留组长真实 exit，而不是后代的收束信号 | 原有限后代循环拆为握手前／握手后两个独立用例，均断言退出码 7；后续联合回归包含强化后的断言。 |
| 正常退出、活着时断开、握手超时、shutdown、有限后代 | 联合 `gateway::tests::` 与 `supervisor::tests::`，复用 59 的 owner guard、PermissionDenied、组不可观测等正反例。 |
| 最后帧生效、退避与原执行不复活 | 同次覆盖写失败余帧、宿主断开前 40 段输出与 finished、实际 Gateway SIGKILL 重启、新实例、退避表／上限／退避中关机。 |
| 真实 exit 与 Pending 分别保留，占用不能自行释放 | 同次 `recovery::` 全范围，包含真实 exit 5 + Pending、连续重启、Run／Background Job／用户终端与确认空组释放正反例。 |

`coverage-contract-green/` 为当前源码的有效联合 LLVM 检查：**77 PASS / 5 ignored**。ignored 是既有子进程 helper／本机人工入口，不计通过；只在合成临时 AppDataArea／Workspace／执行区运行，未启动 GUI。原始 plan、receipt、stdout、stderr 与 `coverage.lcov` 保留。

当前 CRAP：`launch_once` **8.2**，本次触及的共享收束函数最高 **7.0**；dryer threshold 0.8 无重复候选。`crapper.txt`、`crapper.edn`、`dryer.txt`、`dryer.edn` 保留。mutator 扫描适配函数 `launch_once` 无自动变异点；共享函数原有自动／手工证据按 `source-applicability.json` 的逐字节等价关系复用，不把历史无效编译变异算为行为杀死。

两个新 caller 各自回退为提前 `child.wait()` 的独立常规文件副本变异均有效 **KILLED**：`compare-handshake-reaps.json` 只由握手前用例杀死，`compare-channel-close-reaps.json` 只由通道关闭后用例杀死；另一条测试各自通过。没有编译失败、超时或强停冒充杀死。副本恢复后检查与产品源 hash 另见 `manual-summary.json`。

## 适用性与边界

`source-applicability.json` 核对 59 的五个共享观察／收束函数逐字节等于 ce9；72 的 `supervise`／`read_rest`／`serve_channel`、恢复实现与回归、`review.rs`、`store.rs` 逐字节等于原票树 HEAD。因此旧有效恢复 RED／迁移与 Pending 证据继续适用，当前联合检查再核对新的共享观察入口。

README、SYNC 与其他票据只有 merge 导入的内容，逐字节等于 ce9，见 `incoming-tracker-audit.json`；本轮没有额外修改。历史原生默认数据误迁移事故及未知影响保持原记录；不读取、枚举、恢复或触碰其任何内容。本轮没有真实模型／凭证、Keychain、签名、TCC、未隔离 GUI、推送或假 coauthor。

## 正常提交与最终状态

本地产品 merge 提交 **`b153ee689dec0448d45b643dc886a89f5b833810`**，两父分别为 `dc4d1227b1e6d2e43c4a032a11cb6160d4294531`、`ce9b7fcb4c67d29f9a2abe9935ef225fd44b1710`。正常提交 hook 完整 **pnpm check PASS**；desktop Rust **743 PASS / 18 ignored**，其余 workspace 套件零失败，真实登录钥匙串等人工入口仍 ignored。`pre-commit-1.txt` 原始输出保留；`hook-result.json` 证明实际提交树等于接受检查的暂存树、产品源码 hash 未变。

提交前与 hook 后，本票完整路径下 PPID=1 审计均为空，没有额外发清理信号。全量差异空白检查遇到 merge 导入的原始输出尾空行与 patch 上下文空白，原字节保留；产品代码与 72 票据的定向差异检查通过。

真实 exit 原因在收束后读取与发布，可能等待既有有限收束期限；这是共享观察契约的适配结果。真实 leader exit 不解除整组不可核实状态。没有新释放入口或按时释放，72-A/B 与 State=open 保持。

此后仅补本轮证据／72 票据记录，产品源码不变；正常文档提交输出保留在本票 `target/gateway-adaptation-final-record-commit.txt`。仍需 merger 合入最新集成候选核对；本结果不宣称票 72 全部验收、72-A/B 裁定或最新集成候选已经通过。
