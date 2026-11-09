# P1 Standards 独立复审 · a9928e98

- 仓库：`/Users/nineofour/.codex/worktrees/durio-p1-remaining/Durio-desktop`
- 候选 `a9928e981c4473bd6d8e49eeab129ea818741d26`，基线 `1baa4951d3635974d9b87b359541f97ab0001755`
- 材料：`git diff 1baa4951 a9928e98 -- . ':!.scratch'`，52 个产品文件，+4210／-633。全部按 Git 对象静态阅读，没有运行测试、构建或 crapper，也没有占用重型锁。
- 依据：`AGENTS.md`、`docs/agents/testing.md`／`domain.md`／`issue-tracker.md`、ADR 0001、`GLOSSARY.md`、用户全局偏好、ub-mode。
- 行号以 a9928e98 为准。

## 结论

没有 P1 或 P2。有 6 项确定问题，都是 P3：2 项可证实的缺陷、4 项违背文档或规则。另有 8 项可选的 smell 建议。上一轮 Standards 的 4 项和 HANDOFF 待修队列中的 4 组缺陷，在候选中都已解决。

## 一、旧缺陷核对

| 来源 | 缺陷 | 候选中的状态 |
| --- | --- | --- |
| HANDOFF 53／51／61 P1 | 首次 Pi 捕获之后，用户在 B 完成另存，整批恢复删除 B | **已解决**。Agent 写入范围按真实交出记录得出（`store/review.rs:149-160,335-356`，`review.rs:121-145`）。B 不在 Pi 写入目标中，判为 `Origin::Outside`，整批恢复把它分到 `kept`（`restore.rs:294-302`），作为 `OutsideAgentReach` 保留项记下，不写入（`restore.rs:405-409,456-461`）。真实 Pi 回归用例：`run_manager/tests/files.rs:1283`。 |
| HANDOFF 62 Spec P3／Standards P2 | 重命名 A→B 后，用户重建源 A，来源漏标 | **已解决**。`Settled.writes` 同时读源、目标两侧的写入（`review.rs:287-296`）。`files` 为源一侧构造 `Side`，结果为 `Absent`（`review.rs:186-194`），`after_result` 按源一侧的保存或恢复记录标示来源。接受时同时核对原路径（`review.rs:303-321,486-503`）。 |
| HANDOFF 70 Spec P2 | 认证用途按规范化地址，请求目标按原串拼接 | **已解决**。`endpoint` 只解析一次，用途与目标都由它得出（`model_service.rs:36-54`）。`forward` 改用 `request_target`（`relay.rs:850`）。 |
| HANDOFF 74 双轴 P2 | 用 mtime 代表记录年龄；降级启动不清理；Blocked 只准备 Host 日志 | **已解决**。逐行按 `at`／`ts` 保留（`diagnostics.rs:194-264`）。持有数据区的入口先清理一次，再每小时清理三类日志（`diagnostics.rs:27-44,72-79`，`host.rs:237`）。无锁失败路径不触碰归档，有正控用例（`instance.rs` 测试）。 |
| 上轮 Standards P1 | 51／53 首次写入可能封存过时基线 | **已解决**。`plan_file_handoff` 先取得编辑器交接，再采集基线（`run_manager/files/write.rs:205-231`）。基线扫描与用户磁盘发布经 `DiskPhaseLease` 互斥（`write_lease.rs:132-182`）。 |
| 上轮 Standards P1 | 69 设置可能把已知凭证明文存入 | **已解决**。读取、核对、写入钥匙串和提交都在同名锁 `with_named` 内完成（`model_settings.rs:80-130`）。在途输入单独登记（`redact.rs:102-146`）。 |
| 上轮 Standards P2 | 74 资源核验没有绑定实际入包配置 | **已解决**。`verifyStaged` 把配置与 `tauriConfig(output)` 作深比较（`scripts/tier-a/stage.ts:293-296`），并新增反例用例。 |
| 上轮 Standards P2 | 74 七天保留失效 | **已解决**（同上方 HANDOFF 74 一行）。 |

## 二、确定问题

### 可证实的缺陷

**D1 · P3 · 文件树操作结果没能记下时，按字面路径推断写入目标，经别名目录的用户操作会被当作 Agent 写入**

- 位置：`apps/desktop/src-tauri/src/store/review.rs:394-402`（`intended`）。对照 `project_files.rs:203-215`（`inside` 先 canonicalize 上级目录）和 `review.rs:121-137`（`Writers::origin` 用 `starts_with` 匹配）。
- 触发链：
  1. Workspace 内有目录链接 `linkdir -> realdir`，当前批次是 shell 批次，写入范围是整个根目录。
  2. 用户在文件树中新建 `linkdir/new.txt`，或改名 `linkdir/a.txt` 为 `b.txt`。`perform` 在真实路径 `realdir/...` 上执行。
  3. `end_file_operation` 写入失败（`project_files.rs:251-257` 只打印日志），`outcome` 仍为 NULL。
  4. `intended` 返回字面路径 `root/linkdir/...`，而快照不跟随链接，改动记在 `root/realdir/...`，两者匹配不上。
  5. 改动判为 `Origin::Agent`，不是 `Mixed`。整批恢复会删除用户新建的空文件或目录，或把用户的改名撤回，而且不按冲突暂缓。
- 违背的规定：模块自述的契约（`review.rs:15-19`，「用户的写入按保存与文件树操作的记录，结果没能记下的也算」），以及协调者对 53 提出的「检查实际 root／别名」。保存记录已改用真实路径（`editor.rs:131,275`），这里的口径不一致。
- 影响面窄：需要别名目录和记录失败两个条件同时成立，丢失的只是空对象，或是一次被撤回的改名。所以定为 P3。

**D2 · P3 · Agent 写入范围依赖脱敏后的目标和字面动作名，任何一处不匹配都会把 Agent 的写入判为范围外**

- 位置：`run_manager/files.rs:216-221`（`begin_step` 保存的是 `redactor.redact(real)`）；`store/review.rs:345-352`（只认 `Some("write")`，其余动作 `_ => {}` 忽略）。
- 触发链：Pi 写入的目标路径中含有宿主已知秘密，或含 Run token 的值。登记下的 target 被替换为 `[REDACTED]`，但前缀仍在根目录下。`exact_targets` 接受这个错误路径，真实写入的改动于是判为 `Outside`。整批恢复把它当保留项，不恢复 Agent 写入的内容，界面标为「不在 Agent 写入范围」。
- 同一机制还有一处隐患：`"write"` 是在 `file_tools::op_name`（`file_tools.rs:22-31`）之外重复写下的字面量，未知动作默认判为不写。以后如果新增写入类动作，或改动作名，写入范围会悄悄变窄，而且是往不安全的方向错（fail-open）。
- 违背：ub-mode「One decision lives in one place」「Parse outside data once」。触发条件罕见，定为 P3。

### 违背文档或规则

**S1 · P3 · base_url 一直以字符串传递，多处重新解析，并靠远处的校验来 `expect`**

- 位置：`model_settings.rs:111`（`credential_purpose(...).expect("已核对设置地址")`）、`relay.rs:850`（`request_target(...).expect(...)`），以及 `model_service.rs:36-54` 的三个入口各自再解析一次。
- 规则：ub-mode Type System Discipline（「Parse outside data once, where it comes in」「Make the illegal value impossible to write」）。70 的缺陷正是来自同一地址被解析了两次，而且两次解析的方式不同。本轮统一到 `endpoint`，修正了结果，但没有消除反复解析的结构。目前的 `expect` 成立，依赖的是 `check_base_url` 与 `check_purpose`／`usable` 这些跨模块的前置条件。
- 建议：在设置边界和环境接缝处解析一次，得到 `Endpoint`，再放进 `Upstream`。

**S2 · P3 · 前端对宿主保证的不变量做防御性检查**

- 位置：`apps/desktop/src/reviewView.ts:94`（`renamed && renameSource?.path !== change.from` 时返回 `undefined`）。
- 宿主对每个 `Renamed` 都由 `read_rename_source` 给出 `path == from`（`review.rs:512-520`）。这条分支在宿主的保证之下永远不会走到。用户全局偏好规定，内部调用和框架已保证的地方不加防御性兜底。同一函数里 `current.state !== 'read'` 是真实的业务条件，不在此列。

**S3 · P3 · 日志保留遇到第一个异常文件即中止，之后的归档长期不再清理**

- 位置：`diagnostics.rs:172-182`（`prune` 中的 `prune_file(...)?`）。
- 触发链：某个日志的 `log.N` 是 FIFO 或符号链接，或权限不可读，或 `log.N.retain` 是目录，`prune` 就会返回 Err。每小时的周期都停在同一个文件上，`N+1..9` 中超过七天的记录一直留存，违反票 21:154 的七天保留。单个文件出错时不跟随、不替换，这本身是对的；问题在于没有继续处理其余文件。
- 只有数据区被外部篡改才会出现，所以定为 P3。可以逐个文件记下错误，处理完所有文件后再汇总返回。

**S4 · P3 · 新领域术语没有进入术语表**

- 位置：`crates/protocol/src/app.rs:2303-2305,2600-2601`（`OutsideAgentReach`）、`app.rs:2579-2581`（`MixedSource`），以及界面文案「不在 Agent 写入范围」（`reviewView.ts:77`，`restoreView.ts:87`）。
- 规则：`docs/agents/domain.md`（使用统一名称，遇到术语缺口交给 domain-modeling 梳理），ub-mode「Maintain a glossary of domain terms」。「Agent 写入范围」「混合来源」现在已经决定恢复行为，`GLOSSARY.md` 里仍没有对应条目。「改动批次」条目的 _Avoid_ 只提到「对任意外部改动的确定归属」。

## 三、可选 smell（不阻塞）

| # | Smell | 位置 | 说明与建议 |
| --- | --- | --- | --- |
| O1 | Duplicated Code | `relay.rs:591-616` 与 `relay.rs:724-760` | 上轮已列出，仍然存在。首发和重试都走「`with_current` → `redactors` → `record` → `decide` → 构造 Attempt」。可以抽成一个接受注册闭包的函数。 |
| O2 | Data Clumps／Primitive Obsession | `store/review.rs:180,194,209,227` 的 `(opened, until): (i64, i64)`；`restore.rs:136` 的 `Selection = (Vec<Change>, Vec<Change>)`；`review.rs:154` 的 `Vec<(Writes, Option<Writes>)>`；`store/review.rs:177-191` 的 `(Option<String>, Option<String>)` | `Selection` 中两个同类型元素只靠位置区分，`partition` 的顺序一旦写反，就会把保留项当成要恢复的项。可以建 `BatchWindow`、`Selected { restore, kept }`、`ChangeWrites { target, source }` 这类小类型。 |
| O3 | Repeated Switches | `restore.rs:297,354-356`、`review.rs:407-418,600`、`restoreView.ts:40` | 「Outside 是否可恢复」「Mixed 是否冲突」这类判断，分散在各处对 `Origin` 的 match 和对来源的过滤里。可以收进 `Origin` 的方法，前端只消费宿主给出的「可恢复」事实。 |
| O4 | Duplicated Code／Feature Envy | `store/review.rs:394-402` 对比 `project_files.rs:141-166` | 存储层另外推导一遍「FileOperation 写到哪些路径」，与执行侧的解析规则不同，D1 就是这样产生的。建议在登记意图时记下执行侧已解析的真实路径，或者复用同一个函数。 |
| O5 | 时序耦合（非法状态可构造） | `model_service.rs:92,96-99`；`host.rs:258` | `ModelSources::new` 先放一个空的 `KnownSecrets`，要等调用方随后 `with_known_secrets` 才和日志共用。漏调用不会报错，只是脱敏集合分成两份。建议在构造时必须传入。 |
| O6 | 阻塞 IO 放在 async 任务中 | `diagnostics.rs:27-44,208-224` | 周期任务直接在 tokio worker 上做同步扫描：最多约 30 个文件、每个 10 MB，逐行 JSON 解析，并且持有各日志的 `writing` std Mutex。没有过期行时会扫完整个文件。仓库的其他磁盘扫描都走 `blocking_work`／`off_main`。另外，日志按追加顺序写入，读到第一条未过期的带时间行即可停止。 |
| O7 | Mysterious Name（拒绝原因） | `restore.rs:298-301` | 整批的改动全部在范围外时，返回 `InvalidRequest`。请求本身合法，只是没有可恢复的内容。界面已隐藏按钮（`restoreView.ts:48-51`），所以不影响用户。 |
| O8 | 非原子写入 | `restore.rs:405-409` | 保留项的结局在 `begin` 事务之外逐条加锁写入。中途失败会留下没有结束的记录（显示为 Interrupted）。这些结局在 `begin` 时已经确定，可以放进同一个事务。 |

上述以外，新增的单次使用小函数，例如 `NoTarget::outcome`、`fail_run_startup`、`open_control_socket`，与用户偏好「一次性逻辑写在原地」略有张力。不过它们是为了满足 ub-mode CRAP<10 而拆出的，按 ub-mode 可以接受，不计为违背。

## 四、已知取舍（不计为违背）

- 70：v1 凭证记录不升级（`integrations/70-url-target-2026-11-09/README.md` 协调者决定 1）。
- 53：保留项写入既有的 `restore_item` 表，`OutsideAgentReach` 是 `outcome` JSON 的一个新 tag，不做迁移。
- 53 的三条已知限制：shell 批次期间的外部写入、按毫秒重叠判定、旧保存记录使用请求路径。D1 不属于其中任何一条：它针对的是**新**的文件树记录，问题在于真实路径口径不一致。

## 五、CRAP

本轮没有运行 crapper。改动函数的最高值沿用交付记录：53／62 为 9.0（`user_file_operations`），70 为 6.0，74 为 9.0（`prune_open`），69 为 8.0（原件已缺失，只能引用当时的回报），75 为 9 以内。没有发现超过 10 的改动函数。

既有函数单独列出：

| 函数 | 已知值 | 核对 |
| --- | --- | --- |
| `RelayTask::join` | 20 | 这是 70 定向过滤的覆盖造成的（0%）。69-70 交付的完整报告（`deliveries/69-70-credential-purpose-2026-11-08/original/quality-crapper.txt:103`）中为 CC 4、覆盖 100%、CRAP 4.0。 |
| `ModelSources::environment_credential` | 12 | 同样是过滤造成的。完整报告第 131 行为 CC 3、覆盖 100%、CRAP 3.0。另外请注意，该函数由 `c1d5e72d` **新增**，在本次 diff 之内，并不是「既有、未改动」的函数。按实测值，它符合 <10。 |
| `RollingLog::write` | 11 | 本轮没有改动，CC 11，覆盖 94.7%，仍然 ≥10，等协调者决定是否派单拆分。 |

## 六、计数

- 确定问题：P1 0，P2 0，P3 6（缺陷 D1、D2；违背 S1–S4）
- 可选 smell：8 项（O1–O8）
