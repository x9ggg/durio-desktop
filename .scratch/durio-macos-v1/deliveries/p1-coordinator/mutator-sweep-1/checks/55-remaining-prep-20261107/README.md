# 55 剩余三点的有限静态准备

本轮只准备两个有限真实入口候选，**没有运行 Cargo、rustc、rustfmt、测试二进制或 fixture，也没有 baseline／K／S**。共享 Rust target 只作为未来路径字符串记录；没有 stat、读取或写入它。第三个 `probe` 位点保持未测。

产品固定为 root 审阅的 `7511556b0ad9dca8beea66c043e0fa7a6c8e6989`。自有分支 `codex/p1-55-remaining-measurement`，自有稀疏工作树 `/Users/nineofour/.codex/worktrees/durio-p1-55-remaining-measurement/Durio-desktop`。产品文件没有在该父树修改，测量叠加只进入本树自己的 `.metrics/measurement55/` worker。

当前可审阅候选是 [bound-7511556b-3](bound-7511556b-3/)，其中 [source-manifest](bound-7511556b-3/source-manifest.json)、[runtime-manifest](bound-7511556b-3/runtime-manifest.json)、[source-map](bound-7511556b-3/source-map.json)、[commands](bound-7511556b-3/commands.json) 和 [默认关闭的 binding](bound-7511556b-3/binding.pre-commit.json) 绑定同一实际对象。静态核对为 [STATIC_CHECKS_PASS_NOT_RUNTIME_EVIDENCE](static-verify-7511556b-3.json)。私有 Node 另经清空环境的 `--version` 读取为 [v26.13.0](private-node-version-1.json)，没有启动 fixture。

`bound-7511556b-1` 保留首次 schema 错误：脚本误把 57 full-binding 的 resolved pnpm 目标当成 raw readlink；实际相对链接解析正确，该次在 clone 之前停止。第二次 `bound-7511556b-2` 完成唯一一次 APFS clone，但后验在三个未列入旧 immutable 清单的 pnpm task-state 小文件处停止；原始 stdout/stderr、前后空间记录与部分源包均保留。第三次在新 bound 目录重新核对同一 `worker-7511556b-2`／`runtime-7511556b-2`，将这三个 inert metadata 的 122 字节／0 字节／0 字节分别绑定，并重新完整核对来源前后，未再次 copy 或修改旧输出原件。见 [resume-provenance](bound-7511556b-3/resume-provenance.json)。

## 两个候选的精确范围

FQN 前缀均为 `run_manager::tests::measurement55::`。

| 点 | FQN 后缀 | 真实入口与业务观察 |
| --- | --- | --- |
| `a66`：`authorize_tool` 的 `key.0 → key.1`，旧 ordinal 66 | `one_time_approval_reaches_the_actual_run_grant_and_writes_once` | 复用已审阅 finite real Pi `outside-write`；实际一次性批准，核对下发 grant、Approval 来源、唯一 `wrote\n`／`ran\n` 写入、完整真实工具输出及模型读到 secret 的最终输出 |
| `a79`：`execution_basis` 的 `tool.check != Matches → ==`，旧 ordinal 79 | `an_admitted_run_names_the_missing_registered_node_before_any_dispatch` | 真实 Manager→Gateway/Pi→宿主入口；真实 relay `BeforeDecision` 在该 Run 已受理后移除本夹具登记的 Node 实体，保留 Gateway／Supervisor 所用固定 Node；核对实际拒绝诊断中的登记 Node 路径、`Missing`、不错误归咎仍匹配的 npm，以及零派发／零标记写入 |

不会重跑旧 `approvals57-9a56` 的六个 K。a66 需要新 baseline，因为 57 的真实记录失败产品源已更新；a79 先观察新 baseline 的真实结局，不预称 K，也不以普通“项目工具链”子串代替精确诊断。

## 夹具与资源边界

[measurement55.rs](measurement55.rs) 只使用有限命令，不运行 FIFO、Terminal、服务或全测试列表。沿用 57 永久接缝：合成 account-home 同时用于 Supervisor 自检和 ProtectedDirs，`Fx.extra_cleanup=false` 仅禁用本实例的额外裸 PID 清理，`FakeUpstream::owned_pid` 提供正常 Drop 后的身份观察。

测量叠加只增加只读事实：Owned Supervisor 创建时的正 PID/start、实际派发与真实 `ExecOutcome` 对、写入归属 held/waiting 数；不改目标函数决策、不替换原生 Platform、不延长 Child／Manager／Hub 的所有权。原始 `ProcessCollection::Collected { forced: false }` 与实际命令 leader/start 单独检查。零派发分支保留独立的 ToolCall 无执行身份与无副作用快照。

业务断言之前，先让自然有限命令结束；异常路径只对已记录的本 Run 走正常 `stop_run`，然后执行 `Fx.shutdown` 和原 OwnedChild 策略。再只读审计初始登记的 Gateway／FakeUpstream／Supervisor 身份及命令 outcome、Run／Attempt 终态、无 Terminal、无 holds、临时目录收束。观察等待超时是 `measurement55_fixture_invalid`，不能 K。没有新增 PID／进程组／SQL 枚举清理、额外信号或修改业务终态。

## 参数化准备与固定运行时

[prepare.py](prepare.py) 从明确 Git pin 读取实际 blob/mode，只复制产品源，不复制 Git 历史或归档。普通准备要求全新输出、worker、runtime；`--resume-source-bound` 只允许在全新输出目录中验证已经存在的私有 clone 和原字节完全相同的 worker，保持旧档案，不重做 copy。当前 293 份源码的夹具差异仅在 [fixture.diff](bound-7511556b-3/fixture.diff) 的五个文件。目标 token／function／file SHA、补丁前后原件、单点 patch、精确六个计划与两个比较命令均从实际 worker 绑定。

root 给定 57 的冻结运行时：`fix/private-runtime-1/full-binding.json` SHA `5da88e2c816e34120c3b85c4dd5afcd810987a92060720dd90e3d6aff687035d`；正常 hook 后审计 `fix/normal-code-full-audit-1.json` SHA `e7c6a9a0bf271f01f2c81c8185c665052c46ee26cafb710a16db02e401e3e069`。完整源清单有 22004 immutable 文件与 609 resolved links。

准备脚本在克隆前后逐项核对该冻结清单和 metadata；按 `/bin/cp -cR` 克隆 root `node_modules`、Gateway 依赖和固定 Node 三棵树到自有目录，不复制无关 Codex 资产。最终私有清单有 22000 个文件和 595 个链接；来源的完整 22004 文件／609 resolved links 在本次完成审计前后再次逐项核对，三个额外 task-state metadata 单列，不冒充旧清单已经包含它们。不采用共享可变安装、普通全量 copy 或 hardlink。只改自有 shim 的旧绝对路径与 `@durio/protocol` 指向；逐文件核对新副本 SHA、mode、非共享 inode 和链接闭包。保留已安装 lock（`ef439a9c…`）与当前 source lock（`d36bcb57…`）各自 SHA，不声称本轮 `pnpm install` 或重新安装。

唯一 clone 前后观察的真实可用空间为 `4,850,008,064 → 4,835,172,352` 字节；完成既有 clone 的后验审计为 `4,425,682,944 → 4,411,957,248` 字节。期间 73 在独占 Rust 窗口，差值不能解释为本包的独立物理占用。原记录见 `prepare-2.before/after.json` 与 `prepare-3.before/after.json`；没有清理任何缓存或其他工作树。

实际短 TMP 必须是自有、真实、0700 的 `/private/tmp/d55m-*` 目录，绑定 inode/device/uid/gid/mode/realpath。工具绑定只静态记录本地 Cargo/rustc proxy 文件和私有 Node 的路径/SHA；实际 compiler/toolchain 版本与共享缓存来源必须在获批的 Rust 窗口另行核对，不能把 proxy SHA 当作已编译证明。

## 后续有限执行顺序

执行默认拒绝：`command.py` 在 `runtime_authorized=false`、缺 sole Rust lease 或缺 compiler/cache 前检时以 125 退出，发生在 Cargo 与 target 访问之前。它没有自动执行队列、进程扫描、信号或缓存删除逻辑。

root 另行调度唯一 Rust 使用者后，每个场景分别遵循：

1. 新 baseline，精确唯一 FQN，必须实际 PASS；通过原始 artifact 与资源审计。
2. 只施加该场景的一个记录 token，保持同 argv／inputs／环境／运行时；保存实际 mutant 与审计。
3. 恢复该点的记录原字节并 touch，核对 SHA；同参数 restored 必须 PASS，资源审计通过。
4. 用项目 `check:evidence compare` 比较指定同目标诊断，root 再审实际失败原因。比较前提还包含 baseline 和恢复审计，不只看工具标签。

编译失败、信号、外层 timeout、零／多命中、源码或运行时漂移、缺少资源 proof、baseline 失败均保留为 INVALID 并停本场景。mutant 实际 PASS 则保留 SURVIVED，不改旧断言或旧结果。空间余量只用于新 build 的资源前检；不是用户新增审批条件。共享 target 不整树 clean，不删库／对象，执行前保留原 binary／dep-info／compiler fingerprints，仅使必要 desktop test fingerprint 失效后让正常 Cargo 重编当前 worker。

完成归档提交后，[seal.py](seal.py) 只将 ignored worker 的真实 receipt HEAD 固定到该提交，仍不授权运行。静态核对使用 [verify_static.py](verify_static.py) 的 AST／tree-sitter、原字节往返与默认拒绝验证；它们不代表 Rust 类型检查或产品验收。

[documents-check.json](documents-check.json) 记录项目文档入口为 `SKIP`（3 份归档显式 excluded），不是维护文档格式化 PASS。本包不调用 `pnpm check`，因为 root 本轮明确禁止 Rust，且父工作树只提交归档。提交后的实际 HEAD／普通 hook 原始输出／clean 与 seal 回执位于本树 ignored `.metrics/measurement55/closeout/`。

## 第三点与剩余限制

`SupervisorHub::probe` 的 blocking accept 位点没有执行计划。唤醒连接造成的 Failed 不能独立当 K；[probe-options.md](probe-options.md) 保存原设计的问题，以及锁定 Tokio `bind → into_std → 原立即 accept` 的静态取舍。以后若在独立审阅与真实行为保持证据后采用该结构，旧点只可记 `retired`，本轮仍为未测。

本轮没有真实模型、真实 Keychain、默认应用数据、签名或 TCC 操作；合成 HTTPS 仅沿用已授权的内存 CA／localhost 证书和测试 child 信任。完整动作记录见 [LOG.md](LOG.md)。没有关票、写集成树、push、main 或 GitHub 操作。
