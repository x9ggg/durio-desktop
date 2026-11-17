# 93：面板 Git 初始化、暂存、取消暂存与放弃更改

本切片已本地集成并技术关闭（待用户接受）。A1实现与原始证据保留如下；fresh merger的组合、两侧检查、适用范围和回收见[MERGER.md](MERGER.md)。未作原生界面验收。

- 分支：`ticket/93-panel-git-operations-init-and-staging`。
- 起点：`4541715f4f0ee3c176d297c80b6c63fef9c9fe9b`。
- 产品提交：`78961c09ffce7135ec21e72ee0f189b643386e6a`；tree：`565512060ffb216ea0fec0c7695589fbcf13b59b`。
- 原始证据：`/Users/nineofour/Durio-artifacts/p2-git-86/93/`（下称证据根）。
- 行动及理由：[ACTIONS.md](ACTIONS.md)。

## 实现与边界

GitPanel 在当前 Workspace 的执行边界内运行登记 Command Line Tools 中的真实 Git。一项动作只交出一条非交互命令。监督器控制协议的 Spawn 明确区分 `Shell` 与 `Program`；面板使用 Program 的可执行文件与参数数组，不拼接 shell。路径同时使用 `--literal-pathspecs` 和 `--`，保留空格、中文、前导连字符及 pathspec 元字符的字面含义。控制协议版本从 11 增至 12。

Workspace 身份、工具链与权限规则准备由面板和终端共用 `workspace_execution`。派发与规则删除共锁，删除回执等待受影响的面板命令真实收束。调用者取消不取消已登记的独立结果任务；应用退出在监督器收束后等待结果，并把未落库或异常收束列为问题。

初始化显示于现有 CommitBox 所在位置。已暂存组取消勾选执行整文件 reset，未暂存／未跟踪组勾选执行整文件 add；文件树右键提供同样动作。纯展示与刷新不改变外部部分暂存。放弃更改先只读预览，确认绑定所见 index 与磁盘对象版本；取消不调用写入口。

放弃已在 index 中的路径恢复其暂存版本；未在 index 中的路径用一条 Git clean 删除所选文件。对于未暂存重命名的新路径，确认明确披露新文件永久删除、旧路径仍为删除且须刷新后单独恢复。它不是一次完整逆转重命名的承诺。

独立 gitdir 和 linked worktree 的外部元数据不自动获得权限。真实证据同时验证默认拒绝、已有精确 Workspace 规则允许 metadata 写入后成功，以及换 `.git` 指针后仍拒绝新范围。没有新增隐式授权或审批入口。

## 给后续 Git 效果票的记录契约

`git_panel_operation` 是面板操作记录，不创建 Change Batch，不占用 Agent 写入归属。`GitPanel::records(workspace_id)` 按 `started_at, id` 回读，并通过 BlobStore 内容验证取得结果。

| 字段 | 含义 |
| --- | --- |
| `id`、`workspace_id`、`action` | 操作身份、所属 Workspace、明确动作及文件参数 |
| `before_head` | 意图前的 GitCapture；非仓库为 None，unborn 的 head 仍为 None |
| `started_at` | 意图登记前取得的时间，早于实际 Git 派发 |
| `execution_grant`、`access_sources` | 实际执行边界与已重验的规则来源，仅存核心库 |
| `ended_at`、`result_blob` | 结果事务一起写入；结果写失败时二者仍为空 |
| `GitPanelResult.execution` | 真实退出／启动失败／不确定结局，保留进程收束状态 |
| `GitPanelResult.output` | 按到达顺序保存 stdout／stderr 原始字节；解码仅在呈现时发生 |
| `GitPanelResult.after` | 结束观察时的 GitCapture 或读取缺口及原因 |

先持久登记意图，才交出 Git。结束后先把完整结果写入 Blob，再在核心库事务登记 Blob 引用及结束时间。意图不可写时无 Git 副作用；结果不可写时不冒称成功，既有意图保持 `result: null`。`ended_at` 是收到结局时的观察时间；若 execution 的 collection 仍 pending，它不证明所有进程已经停止。后续交叠归属必须保留这种不确定性，也不能把 `result: null` 当作无变化。

## 自动证据

| 验收内容 | 有效 RED | GREEN／回归 |
| --- | --- | --- |
| 初始化、既有文件不变、即时识别、无 Agent 批次 | `red-init` | `green-init`、后续 GitPanel 全组 |
| 意图先写、失败拒绝、结果回读 | `red-record` | `green-record`、`green-safety-regressions` |
| 字面参数、整文件暂存／取消、外部部分暂存保持 | `red-staging` | `green-staging`、后续 GitPanel 全组 |
| 重命名两路径、真实 filter 边界、非交互环境、原始字节 | `red-renames` | `green-renames` |
| 放弃预览、损失说明、取消不写、明确确认一次 | `red-discard`、`red-discard-view` | `green-discard`、`green-discard-view`、安全回归 |
| 视图标签／可用性／迟到结果／输出解码 | `red-init-view` 等逐片原件 | `green-typescript-coverage-3`，11 项 |
| 已派发命令不因调用者取消丢失记录、退出报告缺口 | `red-lifecycle` | `green-lifecycle`，16 项 |
| 派发前／后的规则撤销及关闭顺序、外部 metadata 授权 | `red-revocation` | `green-revocation`，20 项 |
| 真实 Host 退出接线与共享监督器／终端回归 | 沿用生命周期 RED，新增接线回归 | `green-rust-coverage-3`，111 宿主相关＋30 监督器 |

生命周期可观察证据不是超时：派发在前时，真实 filter 已写出进入闸门标记且意图已落库；撤销返回后释放闸门，旧授权目录不能再被写入。撤销在前时，既有 GatedSupervisor 扣住真实监督器握手，删除规则后释放，Git filter 得到实际拒绝且 index 保持。关闭在前时没有 `.git` 副作用和操作意图。结果数据库／Blob 写失败的用例明确先观察真实副作用，再要求未知意图与退出缺口，不能改写为未开始。

本票仅为 P2 场景 4 的“外部部分暂存原样保留”提供前提；提交内容由 96 验证。本票不自动使整条 Git 操作面或其它 P2 场景通过。

### 逐项验收

下列结论均为自动证据；薄 JSX 已接线并做类型检查，真实界面布局、焦点和操作接受结果未验证。

| 票据条目 | 结论及证据 |
| --- | --- |
| 一条系统 Git 命令、Workspace 执行边界、失败拒绝 | 通过。`green-renames` 的真实 filter 正反对照及 `green-safety-regressions` 的自检、工具链、Workspace 换根拒绝；`green-revocation` 覆盖派发前后规则撤销。监督器 30 项回归覆盖现有 Shell/PTY 边界。 |
| 参数数组、特殊文件名 | 通过。`green-staging` 经真实 Git 验证空格、中文、前导连字符、glob/pathspec 字面文件名；`direct-argv`、`literal-paths`、`option-terminator` 语义变异各有有效 K。 |
| 意图先记、结果后记、原始输出及前后 HEAD | 通过。`red-record`→`green-record`；实际副作用后的结果 DB/Blob 缺口、独立连接回读及 Host 退出问题由安全/生命周期回归验证。当前 22 例还要求后续成功不能抹掉旧缺口。 |
| 非仓库初始化、既有文件不变、即时状态 | 通过。`red-init`→`green-init` 与 `red-init-view`→`green-init-view`；CommitBox 位置薄接线在 ReviewPanel。 |
| 勾选/取消整文件暂存，文件树右键同样操作 | 通过。`red-staging`→`green-staging`、复选框与文件动作视图 RED/GREEN；纯视图 11 例验证菜单目标、当前 Workspace、禁用与动作路由。 |
| 外部部分暂存保持 | 通过。真实仓库先做部分暂存，展示/刷新后 index 不变；显式 Stage/Unstage 才改变所选整文件，见 `green-staging` 和 `partial-stage-source` 语义 K。 |
| 放弃前确认、损失说明、取消不写 | 通过。`red-discard`/`red-discard-view`→对应 GREEN；磁盘/index 版本改变后旧确认拒绝、未跟踪 symlink 不跟随、rename 损失与后续独立恢复均有真实证据。 |
| 无 Change Batch、不占 Agent 归属 | 通过。初始化、暂存及取消暂存/放弃后的核心库断言保持 Agent 批次为空；面板使用独立操作记录。后续并发归属由 100 消费时间及结果缺口。 |

15 组有效 RED 的失败目标核对见 `red-audit.json`。覆盖率第三次运行实际为 111 个宿主相关测试、30 个监督器测试全部通过，另有协议生成检查；后来只增加独立 fsmonitor 测试并扩展旧缺口断言，当前 GitPanel 22 例基线在变异原件中通过。纯视图 11 例为 `green-typescript-coverage-3`。它们不替代最终完整 hook 或集成后的检查。

## 度量与耗时

实际 crapper 对完整 107 个变更函数均有指标，缺失 0，CRAP 最大 9.0011，全部小于 10，详见 `changed-functions-final.json` 与 `crapper-final.txt`。薄 JSX 未运行原生界面，实际覆盖率为 0%，按其真实复杂度计算；未把纯视图覆盖率冒充组件覆盖率。确认框按纯视图结果条件挂载，保留每次打开的默认取消焦点；该薄接线 CC 2、覆盖率 0%、CRAP 6，原生焦点仍未验证。

`dryer-final.txt` 的唯一 >=0.8 对相似度为 1.00，是 `main.rs` 中原有未变的 `toolchain_status`/`model_settings` 薄命令。`dryer-scope.json` 保存与固定起点的 AST/函数字节核对；本票变更函数候选为 0，不把原始 dryer 输出说成 0。

实际 mutator 的 66 个变更点与补充的 18 个关键语义点，共 84 个唯一当前接受变异均有真实 K，当前存活 0、等价 0。`mutation-audit-final.json` 逐项绑定基线、候选源码、失败目标与 comparison；4 条历史存活/非接受结果原样保留。工具范围另列 246 个同 AST 函数内原行字节未变点和 20 个测试夹具点，不为度量新增组件测试接缝。

两个宿主历史存活分别由“后续成功仍保留旧结果缺口”和真实 fsmonitor 非阻塞 stdin 读取杀死，未判等价。两个监督器首轮存活查明 integration harness 的编译期路径仍绑定原树，不能接受该候选覆盖结论；强制重编既有消费者后，保存其自身程序路径与二进制 SHA，两个候选均被真实边界/终端断言杀死。详情见 `supervisor-binding-summary.json`、`stdin-mutation-notes.md` 及原始轮次。

确定性结果复用限于已核对范围：`22-tests-append-only.json` 证明新增独立测试没有改动旧输入；`mutation-ts-reuse-after-dialog-mount.json` 证明纯视图测试及被变异源未变，修改的是未被该入口加载的 JSX；`protocol-documentation-proof.json` 证明最后协议说明整理的 Rust 行/TS token 无行为变化。旧 receipt 不改写为新运行。

`operation-timings.json` 保留 `green-revocation` 的 40 条完整操作样本。选取没有人为闸门的初始化、文件暂存／取消暂存与放弃测试，共 15 条：监督器启动中位数 6.481 ms、最大 10.744 ms；整个宿主操作中位数 37.092 ms、最大 72.466 ms。这是本机 debug 构建、20 测试并行下的模块样本，不是 UI 响应时间或原生交互接受结果；没有设置性能门槛。

## 失败记录与合并注意

首次覆盖率运行止于冗余 `into_iter` 的 Clippy 错误，已最小删除。第二次 110 项通过，一项新增 Host 夹具因工具链候选来源与实际消费者 Locations 不同而在派发前拒绝。随后使用既有 `candidate_for_test` 对两个合成命令重新取得候选并走正常 register，第三次 141 项全过。前两次原始产物保留，不算有效 RED。前端新增右键夹具的 Tone 与断言窄化类型错误同样保留，不算行为 RED。

第一次完整提交 hook `full-hook-1` 止于 `scripts/tier-a/gatewayBundle.test.ts` 的协议版本硬编码 11，实际产品 hello 为本票协议 12；两处 welcome/hello 夹具同步为 12，产品代码不变。该失败及全部先行检查日志保留，不计行为 RED。

第二次正常完整 hook `full-hook-2` 在 2026-11-14 08:35:29–08:39:27 UTC 完成，`pnpm check` PASS、Git 退出 0 并生成上述产品提交。前端 488、Gateway 48、脚本 145 项通过；Rust 共 1194 项通过、0 失败、26 个原有忽略项，本票 GitPanel 22 项全部实际执行通过。先前失败的 Gateway 打包目标在同一原始 stderr 第 685 行明确 PASS。协调者要求定点 GREEN 时本次完整检查已开始，随后明确继续当前检查并从同一输出核对，不中断或追加重复运行。

外层 receipt 保留 `SOURCE_CHANGED`：证据入口同时把 Git 身份变化视作来源变化，而本次命令正是正常提交。`evidence/full-hook-proof.json` 核对 708 个输入前后哈希差异为 0、全部 61 个暂存文件与生成提交的内容相同、前 HEAD 正是产品提交父提交。该标签不被改写为 PASS；采用正常 hook 的真实 PASS 和精确内容证明，不声称外层 verdict 通过。

A1交回时尚未同步92／94／95；下列合并要求现已由merger完成：保留 git_capture、git_effects 和 git_panel_operation 三个尾迁移及对应旧 schema 夹具；95 的冲突组 `comparison: null` 不得挂普通暂存／放弃控件，标记解决、继续与中止属于 99。94 的历史面板与本票 ReviewPanel／main／协议薄接线须并存。当前已完成集成检查并技术关闭，详见[MERGER.md](MERGER.md)。

## 原件与复现指针

本目录 `evidence/` 保存最终小型汇总、实际运行脚本和指标原件副本；`ARTIFACTS.sha256` 绑定持久证据根内 1599 份冻结文件，`ARTIFACTS-final.sha256` 补充两次完整 hook、暂存字节与提交证明等 13 份原件。完整 stdout/stderr、receipt、comparison、候选源码、覆盖率原始 profiles/二进制/LCOV 均在证据根，工作树回收后仍可读取。可变检查点不在冻结清单中。

`coverage.py` 为实际覆盖率入口，`evidence/run-mutation-isolated.py`、`run-tool-groups.py`、`run-semantic-cases.py` 为真实变异运行入口，内部路径绑定本次 worktree，复用前需明确替换。`audit-final-mutations.py` 只核对已有产物，不重跑或改写它们。
