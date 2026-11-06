# 61 F1 私有运行时准备（2026-11-07）

当前状态：实际baseline PASS、四个单点有效K、restored PASS；窗口已释放。见[RESULT](RESULT.md)。实际源码pin仍a8b290b3，parent Git身份在本次实际执行前核对，绝不冒充新74源码。旧61-f1-current原件与execution-root-1静态拒绝保留。

旧运行时2136文件预检仅7个Pi内部bin shim变动，随后集成74正常推进其外部lockfile；均在运行前发现。固定Node、Pi两包的2127个非shim核心文件逐字节一致。现在从实际安装树独立APFS clone全部node_modules、gateway模块链接层和Node，锁文件使用本worker旧源码的锁；不存在新的依赖下载/安装或Provider调用。私有目录为target/runtime-frozen-f1-20261107-1，共21999个文件SHA、602个内部/worker链接。80个bin shim的宿主工作树绝对路径只在新私有副本改为该私有根，前后原件/摘要见runtime-before-relocation与private-runtime-binding.json；共享安装树未改。

所有运行一律用固定Node直接调用同一scripts/agent-checks/evidence.mjs实现，避免pnpm12自动安装预检重写共享bin。root独占Rust与单点授权仍必须单独授予；metadata runtime_authorized保持false。原有FQN、4变异点、fixture、源码清单、正常OwnedChild/严格resource proof及INVALID口径不变。下面旧准备说明为来源，凡关于共享只读安装树/2136项之描述由本段明确替代，不把历史运行时重写成私有副本。

# 61 F1：当前产品的实际静态绑定

状态：**ACTUAL_STATIC_BOUND_NOT_RUNTIME_AUTHORIZED**。本轮只完成可审阅的执行准备；没有 baseline、KILLED 或 SURVIVED 结论，没有启动 cargo、rustc、rustfmt、进程夹具、fake 服务或应用，也没有读取／写入共享 target。

固定产品源为 `a8b290b397b18782eeb06a55cb54f95dcaab6395`。准备时实际集成 HEAD 为 `9f024e590b7b6310234ce749dafff1309396dda1`，相对固定源只多三份 `.scratch` 授权／状态文档，产品完全等价。源 pin 与本次 receipt 的 Git 身份分别记录；后者必须在本归档正常提交后从实际父工作树获取，不能填写产品 pin 代替。

## 实际路径与来源

- 分支：`codex/p1-61-f1-measurement`。
- 父工作树：`/Users/nineofour/.codex/worktrees/durio-p1-61-f1-measurement/Durio-desktop`。
- worker：`/Users/nineofour/.codex/worktrees/durio-p1-61-f1-measurement/Durio-desktop/target/mutation-workers/61-f1-current`。它没有嵌套 `.git`，通过父工作树取得真实 Git 身份；未改父树 tracked 产品来施加 fixture 或变异。
- 独占短根：`/private/tmp/d61f1-qee5svt3`，新建实际目录、无 alias、0700；uid `501`、gid `0`、device `16777230`、inode `221696153`。默认 6 字符 tempfile 模板的 Gateway／Supervisor socket UTF-8 长度分别为 55／58 字节，低于 macOS `sun_path` 104 字节；运行时仍需核对实际 socket 路径。
- 拟用暖 target：`/Users/nineofour/.codex/worktrees/durio-p1-mutator-sweep/Durio-desktop/target/mutator-target`。本轮仅保存该字符串，未 stat／列目录／读取／写入／克隆它。
- 旧包：`/private/tmp/durio-p1-61-file-measurement-prep-m36-20261106/attempt-2/F1`。67 个 F1 文件的前后字节和 mode 相同；父 handoff 及四份静态 diff 另存于 `historical/`。所有旧包保持原件。

worker 从新父树固定 Git blob 对应的全部 **307 个非 `.scratch` 文件**建立，包括当前产品、配置与源码。六处 fixture 后共 308 个源文件。新树采用 sparse checkout 避免物化约两万份历史归档；建立时 HEAD 与索引的 **20985 个条目**逐个 mode／Git object 相同，提交只新增本目录。

[source-manifest.json](source-manifest.json) 记录完整 before／after 的 Git blob、SHA-256、字节数与 mode；[actual-diff.json](actual-diff.json) 列出五个修改和一个新增 helper，[fixture.diff](fixture.diff) 是实际应用的冻结补丁。它的 SHA 仍为 `b0f1992e212efb71175c4ca8695bfc42e8fec791e30b315ee223bec7bdebcbb6`；该值只证明 fixture 未改，当前产品绑定由完整 source manifest 独立证明。

相对旧 M36 `9a7e15f98c96efae1587924073c0e9f8237fe60c`，当前产品差异恰为票 51 的六个 owner 文件，见 [product-m36-to-current.diff](static/product-m36-to-current.diff)。五个既有 fixture 源、九个参考源、六个目标函数和其余 19 个 file-test 函数的原字节均已实际核对。六函数沿用旧包的“含缩进及末尾换行的完整源码行”SHA 定义，同时记录 AST node SHA，避免混淆边界。

## 精确范围

唯一允许的 FQN：

```text
run_manager::tests::files::an_edit_whose_file_changed_after_its_read_is_not_written_and_pi_hears_of_the_conflict
```

| 点 | 函数 | 行 | 单点变化 |
| --- | --- | ---: | --- |
| r30 | `remember_read` | 309 | `0 → 1` |
| r32 | `hand_back` | 329 | 删除 `!call.last` 的 `!` |
| r33 | `hand_back` | 330 | 删除 `!continues` 的 `!` |
| r34 | `hand_back` | 334 | `key.0 → key.1` |

[source-map.json](source-map.json) 包含各点实际 token 范围、原／变异文件与函数 SHA、单点 diff SHA。当前 worker 保持 **fixture baseline**，尚未应用任一单点。

冻结 fixture 不增加产品要求：真实 Manager→Gateway／Pi 1.4.0→本机 finite `edit-conflict`，第二步授权 seam 写入 `USER_LINE`，保留真实竞争窗口与全部原业务断言。FakeUpstream 只有限返回真实冲突回复或 HTTP 400；没有 FIFO、扣留回复、无限子进程或人工门控。

## 资源与业务判定

helper 先冻结业务观察，捕获 body panic 后进行正常 Fx shutdown／Drop，再只读检查资源，最后恢复原 panic 或执行业务断言。每个实际 dispatch 都必须匹配同一 key／ToolCall／step／command／Supervisor 的原 `ExecOutcome::Finished`，并具备 `ExecExit::Code`、正 leader／实际 start 和 `Collected { forced: false }`；读取的非 last 步骤也需要完整原结果。

正常 shutdown 后，本 Fx 接受的 Run 终态、Attempt 不再 InFlight、没有 Terminal，实际 spawn 登记的 Supervisor／Gateway／Fake 及 command leader 身份只读观察为不再运行，合成 exec `tmp/` 为空；Drop 前 active exec 和 unsettled 写入为空。登记中的未知／活跃／复用 PID 保守 INVALID，绝不传给信号或清理。生产 OwnedChild、Supervisor／Gateway collect 和 fake `kill_on_drop` 保持原机制，只在测量副本移除 Fx 额外裸 PID／进程组／数据库枚举清理。

持久 ToolCall 的 `Running` 等状态是独立业务观察。它本身不充当资源 INVALID 条件，避免 r32／r33／r34 的业务缺陷被提前跳过。wrapper 保留异常路径：仅对本次已捕获的正后代、start 与两次 cwd 全部匹配时逐 PID TERM；任何介入都 INVALID，绝不发组信号／KILL，未知或复用 PID 不发信号。

K 必须同时满足新 baseline PASS、同一个精确失败目标、预声明首个业务诊断、完整同目标资源 proof、正常 `command_complete` 和项目 compare。首个业务诊断保持：

```text
61 F1 real edit keeps the read identity and reports the actual changed file
```

8 秒 proof 等待、`Fx.finished` 上限、900 秒 wrapper 上限、外层介入、信号、缺 proof、身份变化或源／运行时漂移均 INVALID，不能算 K。SURVIVED 也必须有完整资源 proof；原失败、无效、存活和原始产物全部保留。

## 运行时与提交后 seal

[runtime-manifest.json](runtime-manifest.json) 实际复核固定 Node `v26.13.0`、Pi coding-agent／ai `1.4.0`、lockfile、安装包完整树、Python 解释器以及 **2136 个文件 SHA**和八处 read-only 链接的实际路径。Node SHA 为 `533bd644c5ae0e0ea3a80e433aad16b817447ccba1e1eea701875eac80cb75d4`。没有安装依赖或调用模型。

wrapper 新增完整 worker source／mode、实际 link、source variant 与独立 root stage/window 授权检查；差异见 [m36-to-current-wrapper.diff](static/m36-to-current-wrapper.diff)。所有计划统一增加 Cargo `--message-format=json`，保持相同精确 FQN、默认捕获和 `--show-output`。后续 audit 必须记录 compiler-artifact 的新 worker manifest／src 路径、`fresh` 字段，以及所选实际 executable 的 SHA／owner／device／inode／size、hash 前后身份一致；同目标资源 proof 必须来自该次所选 binary。路径或 mtime 单独不证明缓存字节新鲜。实际 cargo／rustc verbose identity 只在 root 独占窗口后获取。

本归档 [binding.pre-commit.json](binding.pre-commit.json) 的 `worker_head=null` 是刻意保留的提交前事实，`runtime_authorized=false`。正常提交后，以 `python -B seal_after_commit.py` 将实际新 HEAD 写入 **ignored worker** 的 `.measurement-f1/binding.json`、`preparation-seal.json` 和 `static-after-seal.json`，避免在提交里循环声称自身 commit SHA。seal 不授权运行；独占窗口仍为 false、授权变体仍为空。任何后续 archive commit 都会使 seal 保守拒绝，必须保存旧 seal 后由 root 重新绑定。

冻结 `FakeUpstream::start` 会以 rcgen 在内存创建测试 CA／localhost 证书，并由测试客户端信任、经环境交给 child。root 已转达用户于本轮明确允许“本轮合成 HTTPS 测试”；只对该临时范围向后生效，不追认旧时点，不涉及系统信任、Keychain、应用签名或真实 Provider。本轮没有执行该夹具。

## 后续执行入口

[commands.json](commands.json) 给出 baseline、四个独立单点、逐点恢复、最终 restored 与项目 compare 的精确 argv／cwd／环境，**不是自动队列**。[execute_one.py](execute_one.py) 每次只接受一个明确阶段，不改 mutation、不清理、不改变授权、不接续下一点；非 baseline 阶段必须先核对新的 PASS baseline receipt 和完整归档 audit。当前 binding 使它在启动检查前拒绝运行。

root 先核对本 fixture／binding／runtime／资源方案并分配独占 Rust／共享 target 窗口，再只批准新 baseline。baseline 必须精确命中一个目标且完整通过 [audit.py](audit.py)，才能另行安排单点。每次仅一个补丁；只逆向撤销该点，核对文件／函数 SHA，再以同 FQN／argv／inputs／environment 做 restored 检查。每次运行后、下一次 build 前立即保存 artifact SHA audit。

静态阶段无法给出实际编译耗时；每次 wrapper 的 900 秒上限只提供 INVALID 截止。拟测量是一次 baseline、四次单点、一次最终 restored，分次审批，重试必须另建输出目录。编译失败或 baseline 缺资源 proof 时保留材料并停止，不将其计作 K 或据此修复产品。

[verify_static.py](verify_static.py) 可只读复核 source／runtime／短根／计划／旧包／Git 归属，完全不访问共享 target，不启动 Rust 或夹具。`prepare.py` 是已执行的排他组装记录，不可在原目录重跑覆盖。两次静态拒绝、首次 source-only 副本和顶层依赖链接布局调整均保存在 [preparation-attempts](preparation-attempts/)；详见 [LOG.md](LOG.md)。

全归档 Git 空白检查只报告原始 `.diff` 中必须保留的空白 context 行，原输出见 [whitespace-review.json](static/whitespace-review.json)。排除这些原始 diff 后，source／docs／scripts／JSON 的 `git diff --cached --check` 为 PASS；冻结 patch 未被整理或重写。

本轮没有产品修复、关票、push、main／GitHub 修改、历史改写、真实模型、真实凭证／Keychain／证书或应用签名、TCC 调整，也未 read／stat／list／open 真实默认 `app.durio.desktop.dev` data/cache。

## 继承记录边界

旧准备的artifact-manifest、static JSON及其他历史记录均按原字节保留，只适用于原61-f1-current准备；它们不是本私有运行时目录的整包manifest。inherited-preparation.json逐项记录来源/摘要与本轮实际覆盖文件。当前结果以RESULT、private-runtime-binding、runtime-manifest和execution-root-1原件为准。
