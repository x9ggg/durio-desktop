# 61 十九点最终实测档案本地整合（2026-11-07）

`codex/p1-remaining` 从干净的 `36ea3c89541c29478e8c5d9e31406d8fb9ab0daf` 普通合入来源 `1bb1ac27296fdddb26f6e23f18d294706138245c`，生成双亲提交 `d1a0d4d2648f52e0620ff954b8fc5d942e4bfdcf`。实际合并树为 `54f79c2aa5ff0e2978d7d72c45e22288eb7fbcff`，等于独立预测的旧 INT 与新增档案精确并集。[合并回执](merge-archive.json) · [普通提交回执](merge-commit.json) · [合并后逐项核对](after-merge-incoming-audit.json)

来源的两笔提交均已纳入：`03e330fe5508642eececf34a3b7c36aabe9f96d0` 新增 106 份预检文件，`1bb1ac27` 再新增 481 份最终档案，共 **587 份／16,822,716 bytes**。逐项核对 Git blob／Git mode／实体 SHA；450 份为 `0644`，137 份为 `0600`。Git 对后者只保存 `100644`，INT 新 checkout 副本已恢复其来源 POSIX 权限。旧 INT 的 29,547 个条目在该合并中全部保留，没有用旧来源产品替换现有产品。[合并前清单](before-incoming-audit.json) · [权限恢复明细](merge-archive.json)

## 实测身份与独立核对

全部实际执行 receipt HEAD 始终为 **`03e330fe5508642eececf34a3b7c36aabe9f96d0`**，产品 source pin 为 **`01b4ce0d593543a70d7c121e54b92dca05ebcc98`**。最终归档提交及 INT HEAD 都不是新的实测身份。[原十九点总表](../../deliveries/p1-coordinator/mutator-sweep-1/checks/61-remaining-prep-20261107/bound-extension-01b4ce0d-controller-2-preflight-1/execution-root-1/root-window-final4-20261107-2/ALL-19.md) · [原始来源与 SHA 索引](../../deliveries/p1-coordinator/mutator-sweep-1/checks/61-remaining-prep-20261107/bound-extension-01b4ce0d-controller-2-preflight-1/execution-root-1/root-window-final4-20261107-2/source-applicability-all19.json)

- 核对 30 份 receipt、90 份原始 plan/stdout/stderr、30 份动态租约快照、28 份实际二进制审计、17 份比较和 19 份精确恢复记录。11 份精确 baseline 均 PASS；17 点有效行为 K；rm56／rm57 是实际编译 `E0004`，分别缺 `Some(true)`／`Some(false)`，`tests={}`、fixture 未开始，计 0 K。[独立原件及过程核对](measurements-audit.json)
- 原索引 349 个 path/SHA 引用对应 329 份独有原件，另核对关闭附注与关闭后租约两份原件，共 331 份。每份原始收据的输入前后相同，单点输入变化与固定 variant／comparison 一致；scope 原字节、租约原字节、仅忽略 nonce/时间的语义摘要均吻合，执行在当次有效窗口内完成。最终关闭由 root 在所有执行与释放之后主动进行，没有改写 30 份历史快照。[原关闭附注](../../deliveries/p1-coordinator/mutator-sweep-1/checks/61-remaining-prep-20261107/bound-extension-01b4ce0d-controller-2-preflight-1/execution-root-1/root-window-final4-20261107-2/root-close-after-all19/close-note.json)
- 28 份行为执行的业务及资源快照均可在各自 raw stdout 找到相同 JSON。资源审计经过正常 FIFO／队列释放、产品 stop／Gateway shutdown，检查正 PID 与 start identity 已结束、无在途 Attempt／Terminal、监督器临时目录为空；wrapper 均自然完成，无超时或额外干预信号。`signals_sent=0` 仅指 wrapper 干预，不表示正常夹具／产品停止从未发出内部信号。K 来自具体业务差异，不来自清理或期限失败。[业务含义核对](business-review.json)

| 组 | 位点及结果 | 实际差异与输入范围 |
| --- | --- | --- |
| wire-first | rm52、rm54：2 K | 真实 Pi step 0 已被 receiver 消费，分别为 `None`／`Some(false)`，ToolCall 未登记 |
| wire-second | rm53、r35：2 K | 原生后续 step 1 在真实首步结果之后被拒绝，不以等待超时作为 K |
| wire-repeat-first | rm55：1 K | 夹具经真实控制 socket **显式重放**首请求，被接纳后实际 tool_step 唯一键失败，原写入停止 |
| wire-total-decision | rm56、rm57：2 INVALID_COMPILE | 两个 match literal 变异实际 `E0004`，0 fixture、0 K；没有行为 comparison |
| wire-output | rm88、rm89：2 K | 实际 marker 已持久化，Pi 经 Gateway socket 获取对应输出仍被宿主拒绝 |
| wire-overlap | r27：1 K | 真实 FIFO read 进行中，夹具经真实 socket **显式注入**重叠 step 1，receiver 错误接纳 |
| F2-choice | r28：1 K | 真实门控来源身份错误，Asked 缺失并出现外键失败；磁盘保留原 marker |
| wire-nonread-edit | r31：1 K | 夹具将真实首步**显式改写为成功 List**；Pi 随后自然计算 edit，磁盘 marker 实际被改写 |
| F4-two-edit-runs | r36–r39：4 K | 两个真实 Pi Run，只暂扣并按各 Run 原序释放原始帧；目标 ToolCall 未结束或另一活跃 Run 的调用被错误结束 |
| F3-pause-result | r40、r41：2 K | 真实公开 Pause 请求生效前后观察边界；继续前已发生第二次上游请求，baseline 为 Paused 且仅一次请求 |
| F5-halted-edit-result | r42：1 K | 真实非最后一步结果的结束回调完成后，RunChanged 混入 ToolCall 标识，未使用来源 Run 身份 |

三个显式重放／改写场景是协议健壮性输入，不能称为普通 Pi 自然产生的请求。其余场景仍使用真实 Manager→Gateway→Pi→Host 工具路径，模型上游、凭证与 Workspace 数据为合成夹具。F4 中 baseline 与变异都观察到正常产品 stop 的 Aborted 回退；K 只取 ToolCall 的归属和状态。

## 当前源码的适用范围

来源非 `.scratch` 产品树仍与 `01b4ce0d` 一致；当前 INT 与该 pin 的产品差异只有 55 的 `supervisor.rs` 和新增 `supervisor/tests/probe.rs`。三个变异目标 `run_manager.rs`、`run_manager/files.rs`、`run_manager/pause.rs` 与产品 pin 的 Git blob 及实体字节完全相同。逐一核对 8 个相关函数、19 处单 token 变异及其固定 SHA：测量中的 `receive_tool` 在已算出决策并释放锁之后增加只读 cfg(test) 观察，`until_result_may_go` 在实际结束回调返回后增加只读 cfg(test) 观察，其余 6 个目标函数体相同。[函数适用性](function-applicability.json)

55 的 Tokio bind／`into_std` 自检构造已有独立 BEFORE／AFTER 与正常 full 证据，按其原范围复用。[55 独立整合](../55-probe-nonblocking-2026-11-07/README.md) 本轮只说明未改相关函数及源码的适用性，**不声称已经对 `a6f4986d` 或整个新 INT 树完成全套变异实测**。

每次变异后保存的恢复记录核对全部 **339 份源文件的精确字节／大小／mode**，并引用该组仍适用的 baseline PASS。没有另跑 restored 测试，也没有新增恢复执行 PASS 收据。本 merger 仅核对已冻结归档，不进入 source-only worker 或私有 runtime 重新哈希、seal、activation。

每次选中二进制的 SHA、compiler-artifact 来源和当时资源审计均留在原始档案。共享 target 之后被其他编译复用，**不是每个中间二进制本体都永久另存**；本轮不访问或重新哈希共享 target，也不以当前缓存冒充历史二进制复验。旧 gzip 仅保留其原有范围。私有 runtime 沿历史安装 lock `2a2d0ad9a0437af284a29e38c4162da8a8ee675237872f2dea49a2870da1b7e1` 冻结，当前 source lock 为 `d36bcb57ae189d113ba6265ea2d4e255d3a32c2ac42c6250bbc3494303f9d5c6`；不声明按当前 lock 全新安装或本轮重验整个依赖闭包。

## 历史与资源边界

协调者交接记录：首次准备写 wire-first root 授权时，`assert not out.exists()` 发现旧 false 占位，在写入之前以 exit 1／AssertionError 结束，没有 write、activation 或 Rust 执行；**当时工具输出未独立归档为 process 回执**。后续 root 读回 false 原字节 SHA `271b47ea869763eaa3dd52d094cb5ed19e2c8abe2309f02c1a419dc35aa3f9c1` 后另存原件并写入有效租约。这是注明来源的协调记录，不补造错误 raw、不计执行／RED／K。[已归档同字节 false 模板](../../deliveries/p1-coordinator/mutator-sweep-1/checks/61-remaining-prep-20261107/bound-extension-01b4ce0d-controller-2-preflight-1/root-authorization.template.json) · [后续有效 wire-first 原租约](../../deliveries/p1-coordinator/mutator-sweep-1/checks/61-remaining-prep-20261107/bound-extension-01b4ce0d-controller-2-preflight-1/execution-root-1/wire-first/window-evidence-1/root-authorization.raw.json)

组间空间检查读到 **3,836,628,992 bytes（约 3.57 GiB）**，低于 4 GiB 门槛，下一组尚未启动即暂停。恢复原 false binding、释放窗口并盘点后，root 重新签发 final4 窗口再继续。盘点没有窗口前的逐目录分配快照，卷自由空间波动不能归因于 shared target 净增长。[暂停与只读盘点](../../deliveries/p1-coordinator/mutator-sweep-1/checks/61-remaining-prep-20261107/bound-extension-01b4ce0d-controller-2-preflight-1/execution-root-1/root-window-remaining7-20261107-1/PAUSE-1.md)

原 F1、017b／751、有效 F2 业务 RED、旧失败／INVALID、r29 retired、4 个旧 compile INVALID 和 m11 历史 timeout 全部保留。共享 `not_started_for_gap` 为同一 **1 site／3 scopes**，独立位点增量 0。此次归档只在旧树上新增文件，47／76、55 责任票与既有 18 行正文保持原字节；后续维护只更新 README、SYNC 和 61 的当前说明。

## 当前台账与验证

原 62 点累计为 **51 个原位点有效 K／4 retired／6 实际 compile INVALID／1 个 m11 历史 timeout／0 待测**，合计 62。51 为前 34 加本次 17；6 为旧 4 加本次 2。四个 retired 是 57 两 caller、61 r29 和 55 probe；共享 helper 的 1 site／3 scopes 另计，不加入 62。[责任票 61](../../issues/61-pi-coding-tools.md)

61 保持本地 `closed/completed`，本轮没有新产品修复或重开；55 状态不变。73／74 继续 partial/open，父 47 与 76 仍开放，最终 18 行接受和关闭交用户。README／SYNC／61 的 Sync 仍 pending，未写 GitHub。

合并使用正常 Git hook，归档提交实际为 **SKIP／exit 0**（无受维护文档、无产品检查），不是新 full PASS。[hook 原 stdout](merge-commit.stdout.txt) · [hook 原 stderr](merge-commit.stderr.txt) 本轮维护文档直接调用 `package.json` 同入口的固定 Node／`documents.mjs`，避免 pnpm 自动准备依赖；普通提交保持 `PNPM_CONFIG_VERIFY_DEPS_BEFORE_RUN=error`，不跳 hook，不用 check:evidence 包裹 Git。[文档检查](documents-check.json)

本轮不运行 Cargo／full／fixtures／native；复用适用的来源检查。INT 三份 ignored 依赖 metadata 仅作提交前后读回，不能替代完整依赖闭包证明。未复制 runtime、改依赖、访问共享 target/cache、清理来源、push、合 main、写 GitHub，也未执行真实 Provider／Keychain／签名／TCC／默认数据操作。

另按 root 提供的协调状态新增[项目内接续入口](../../deliveries/p1-coordinator/coordination-20261107.md)，单列为协调维护文件，不改变来源 587 incoming 计数。它记录授权、分支和资源归属，不是验收结果；184 为 73 上一轮 GREEN，当前为 185 输入正在修 Tool 结果消费者／Job watcher，仍由 73 持续独占 Rust/native。归档合并身份已改为实际 `d1a0d4d2`，后续维护 HEAD 通过实际回读取得，不在文档中预知自身提交。[复制来源及修改范围](coordination-copy.json)

维护提交实际为 `50ac96d225b4d2da277dbb56e9d19ee4f6d1f67e`，tree `26b34805aba1d6255d9a14d5e6c69efc77269724`，正常 hook **PASS／exit 0，仅检查三个受维护 Markdown**，INT 三份 ignored 依赖 metadata 前后相同。提交后工作区及来源均 clean；该实际回读在归档自身回执之前取得，不预知后续归档提交 HEAD。[维护提交回执](maintenance-commit.json) · [hook stdout](maintenance-commit.stdout.txt) · [hook stderr](maintenance-commit.stderr.txt) · [实际回读与原件保留](final-incoming-audit.json)
