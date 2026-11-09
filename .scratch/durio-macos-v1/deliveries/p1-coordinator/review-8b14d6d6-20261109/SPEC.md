# a9928e98 复审修复候选独立 Spec 复审（8b14d6d6）

**结论：上一轮的 C-1、C-2、C-3、A-1 均已沿原触发链解决；日志清理前移没有违反「无锁失败不触碰旧持有者归档」。新发现 1 项 P2（实现有误）、1 项 P3（规格之外的行为），缺失项为零。P2 是：本轮新增的「意图目录解析不了就按整根」分支，会和「结果未记下的文件树记录永不结束」叠加，导致该 Workspace 之后每个批次的全部 Agent 改动都被判为 Mixed，一直暂缓。**

- 候选 `8b14d6d6bca28faf7d25c4cecc238a8325b2ad7b`；基线 `a9928e981c4473bd6d8e49eeab129ea818741d26`。
- 范围：`git diff a9928e98 8b14d6d6 -- . ':!.scratch'` 的 15 个产品文件。另读修复说明 `deliveries/review-fix-a9928e98-2026-11-09/README.md` 和票 53 的追加段。
- 方法：只读静态因果核对。代码一律经 `git show 8b14d6d6:<path>` 读取，没有构建，也没有运行测试。下文 path:line 均以 8b14d6d6 为准。
- 规格：票 09（:52–56、:62–64、:79–96）、21:154、51:25–29、53:25–29、61:25–30、62:25–29、70:25–30、74:24–29，以及 74:115（「无锁失败不触碰旧持有者归档」）。

## 一、上一轮四项的复核

### C-1（半写保存）：已解决

- 原触发链：在 Pi 的精确批次中，用户保存 A 时 `write_all` 中途失败，A 留下部分内容，记录为 `writeFailed` 且 `written_sha256 = NULL`。这条记录不计入 `user_saves`，A 因此被判为 `Agent`，整批 Restore 直接写回基线。
- 修复：`store/review.rs:212–227` 在 SQL 中加入 `json_extract(outcome,'$.outcome') = 'writeFailed'`（:218）。`recorded` 取 `written_sha256 IS NOT NULL`，结果为 false，`Writers::origin` 据此给出 `Mixed { recorded: false }`（`review.rs:121–137`），预检返回 `RestoreConflict::MixedSource`（`restore.rs:354–355`）。
- Save 与 Save As 的 tag 一致：协议 `SaveOutcome::WriteFailed`（`crates/protocol/src/app.rs:413`）和 `SaveAsOutcome::WriteFailed`（:491）的 tag 都是 `outcome`，值都是 `writeFailed`。
- 用例 `restore/tests/provenance.rs:554–594` 用与编辑器相同的记录形状复现了原触发链。
- 满足 62:27 和 09:55。代价见 B-1。

### C-2（悬空 symlink）：已解决

- 原触发链：`root/l -> root/x`，`x` 不存在。Pi 执行 `write l`，目标被记为 `root/l`，实际却建出了 `root/x`。`x` 因此被判为范围外，不能撤销。
- 修复：`file_tools.rs:129–139` 的 `recorded_target` 从叶子向上找出第一个 canonicalize 失败的祖先。这个祖先本身存在（`symlink_metadata` 成功，:134）时不登记目标。`run_manager/files.rs:218–219` 改用它。写入步缺目标时，`exact_targets`（`store/review.rs:339–359`）走 `_ => return None`，范围按整根算，`x` 因此在范围内，可以恢复。
- 其他路径形状：中间组件是悬空链接、链接环、新建多级目录（`mkdir -p`）时，判定都正确；最后一种情况下，未解析的祖先本身不存在，所以照常登记。读、列目录等非写入步即使目标为 None，也被 `!op.writes()` 跳过，不会扩大范围。
- 满足 09:81、09:83、53:28。

### C-3（未记录结果的文件树操作经别名）：已解决

- 原触发链：`root/alias -> root/real`。用户在文件树的 `alias/` 下新建或删除文件，结果没能记下。意图路径 `root/alias/f` 匹配不上磁盘上的 `root/real/f`，整根批次因此删除了用户的改动。
- 修复：`intended`（`store/review.rs:399–417`）与执行侧共用 `project_files::real_dir`（`project_files.rs:288`）解析所在目录，对象本身不跟随。Rename 和 Delete 按 `path.parent()` 解析，顶层对象的 parent 为空，解析结果就是根目录本身。根目录由 `workspace.rs:181` canonicalize 后登记，和 `real_dir` 的结果同一口径，`starts_with` 匹配成立。
- 用例 `provenance.rs:491` 覆盖了原触发链。
- README 已注明的残余：解析发生在复审时，如果别名在操作之后被改指向别处，结果会随之改变。这个窗口需要「结果没记下」和「别名被改」同时成立，本复审接受这一说明。

### A-1（持锁早期失败）：已解决，且没有违反无锁约束

- 原触发链：已持锁的启动中，`app_cache_dir()` 或 `current_exe()` 失败。`launch_claimed` 在 `start_in_account` 之前返回，`maintain_retention` 从未执行。
- 修复：`host.rs:175–176` 把 `maintain_retention(&area)` 移到 `launch_claimed` 的第一行，早于 :178–182 的 `exec_area` 和 `current_exe`。`start_in_account` 不再调用它，两个测试入口 `start`（:205）和 `start_with_home`（:218）各自调用一次。
- 无锁核对：
  - `launch_claimed` 的参数是 `Arc<AppDataArea>`，这个值只能通过 `AppDataArea::acquire`／`instance::claim` 取得，也就是只能在持锁后取得。
  - 生产路径上唯一的调用点是 `main.rs:887–895`，传入的 `area` 来自 `Instance::Primary`（`main.rs:797–803`）。测试入口 `Host::launch`（`host.rs:158–167`）也是先 `acquire`。
  - 无锁失败只走两条路：`claim_instance` 返回 Err 时进入 `failed_startup`（:806–809），`Forwarded` 时退出（:804）。两者都不经过 `launch_claimed`。`failed_startup` 只在 `try_state::<Arc<AppDataArea>>()` 存在时写日志（:907–912）。
  - 周期任务只持 `Weak`（`diagnostics.rs:27–43`）。失败后的诊断窗口由 `app.manage` 维持强引用，清理会继续进行；数据区释放后，周期任务停止。
  - 结论：满足 74:115「无锁失败不触碰旧持有者归档」和 21:154「保留 7 天」。
- 用例 `host.rs` `a_startup_failing_after_it_holds_the_data_area_still_expires_old_logs` 覆盖了 cache_dir 失败分支。

## 二、发现

### (a) 缺失或只做了部分

无。

### (b) 规格之外的行为

**B-1 · P3 · 53／62：所有 `writeFailed` 保存，包括未改动任何字节的，都算作结果未知的用户写入。**

- 规格依据：
  - 09:55「无法区分 Agent、用户、外部程序的混合改动时，标为归属不确定」。前提是来源确实无法区分。
  - 协议 `app.rs:412` 的注释：「`disk` 是失败后重新读到的磁盘版本……与依据的版本不同表示可能已部分写入」。
  - 09:95「整批预检发现冲突时默认整批暂缓」。
- 位置：`store/review.rs:216–218`，只按 tag 判断，没有使用 `disk`；`editor.rs:416–435`，`write_in_place` 在 `.open(real)?`（:433）处失败时还没有截断，文件保持原样，但结果同样是 `WriteFailed`。
- 触发链：
  1. 在 Pi 批次中，Agent 修改了 A，并把 A 改成只读（或者在保存核对之后、`open` 之前出现 EACCES／EROFS）。
  2. 用户在编辑器中保存 A，`open` 失败，结果为 `WriteFailed { disk: Some(与依据相同) }`，A 的字节没有任何变化。
  3. `user_saves` 收录这条记录（`recorded: false`），A 判为 `Mixed { recorded: false }`。
  4. 审阅显示「归属不确定」，整批 Restore 默认暂缓。
  5. 实际上 A 只有 Agent 写过。
- 影响：判定偏保守，不丢数据。但一个纯 Agent 改动被标为来源不明，而且挡住了整批恢复。`file_save` 已在 `begin_save` 时存下依据的 sha（`provenance.rs:575–581` 的调用形状），所以可以用 `disk` 区分。上一轮给过两种做法，「disk 与依据不同时才算」更精确，本轮选了更粗的一种，修复说明没有记录这一取舍。
- 建议：只在 `disk` 缺失或与依据版本不同时收录；或者把这个取舍写进 53 的已知限制。

### (c) 实现有误

**C-1' · P2 · 53／62：本轮新增的整根回退与永不结束的文件树记录叠加，使该 Workspace 之后的所有批次都被判为 Mixed。**

- 规格依据：
  - 09:93「撤销某批次只针对其选定改动……其他批次及无关用户内容保留」。
  - 09:96「较早批次后又发生其他修改时，不能自动把后续内容算作应撤销部分」，反过来，较早的记录也不应决定后续批次。
  - 09:55「无法区分……时标为归属不确定」。这里来源其实可以区分：那条记录发生在别的时段。
  - 62:27「混合来源显示含用户修改或归属不确定」，前提是确有混合。
- 位置：
  - `store/review.rs:399–417`（新增）：`intended` 在 `real_dir` 失败时返回 `vec![root]`（:416）。
  - `store/review.rs:236–239`（既有）：文件树记录的窗口条件是 `f.ended_at IS NULL OR f.ended_at >= ?1`。
  - `store/file_ops.rs:26–36`、`project_files.rs:248–254`（既有）：结果记录失败或进程中途退出后，`outcome`／`ended_at` 永远为 NULL。仓库中没有任何启动时的收尾逻辑。
  - `review.rs:121–137`：用户写入按子树匹配，`at.starts_with(root)` 对所有改动都成立。
- 触发链：
  1. 用户在文件树中执行 `CreateFile { parent: "tmp", name: "x" }`，`begin_file_operation` 成功，之后 `end_file_operation` 失败（库忙或磁盘满），或者宿主在两步之间崩溃。这条记录的 `ended_at` 永远为 NULL。
  2. 之后 `tmp/` 被删除，删除者可以是用户、Agent、git checkout 或任何外部程序。
  3. 此后该 Workspace 的任何批次 N，都会因 `ended_at IS NULL` 把这条记录读进窗口。`intended` 中 `real_dir(root, "tmp")` 失败，于是回退为 `vec![root]`，`recorded: false`。
  4. 批次 N 的每个范围内改动都满足 `starts_with(root)`，因此全部判为 `Mixed { recorded: false }`，即使批次 N 是纯 Pi 精确批次、期间没有任何用户写入。
  5. 审阅把所有改动标为「归属不确定」，整批恢复默认暂缓；逐项预检对每一项都返回 `MixedSource`，所以「只恢复无冲突项」也恢复不了任何东西。
  6. 这个状态是永久的：之后没有任何操作能清除这条记录。
- 对照：修复前同一条记录只按字面路径 `root/tmp/x` 匹配，影响限于那一个路径。这个问题本身是既有的，但上一轮没有暴露。本轮的整根回退把影响从一个路径放大到整个 Workspace 的所有未来批次，这就是本轮新引入的「纯 Agent 批次误判为 Mixed 而过度暂缓」。
- 附带：`user_file_operations` 不按 Workspace 过滤。另一个 Workspace 中同类记录回退出的 `root`，如果是本批次根目录的上级（嵌套 Workspace），也会产生同样效果。
- 已有用例 `provenance.rs:523–551` 只覆盖「同一批次内」的情况，那时暂缓是合理的；没有覆盖「批次结束之后」。
- 建议（任选其一）：
  - (1) 结果未知的记录只对其 `requested_at` 之后最早结算的那个批次生效，或者给 `ended_at IS NULL` 加上限，例如以宿主下次启动或该记录之后的第一个结果检查点为界；
  - (2) 启动时把未结束的 `file_operation`／`file_save` 收尾为「结果未知（已过期）」并写入 `ended_at`；
  - (3) 整根回退只用于 `requested_at` 落在当前批次窗口内的记录。

## 三、回归核对

| 票／行 | 结论 |
| --- | --- |
| 51:25–29 | 编辑器保存、门控和交接没有改动。新增的 `writeFailed` 收录只影响审阅来源，见 B-1。 |
| 53:25–29 | 基线捕获、串行、不完整阻断没有改动。53:28 由 C-2 与 D2 共同维持：路径含已知秘密时不落盘，范围按整根算，这一取舍已裁定。 |
| 61:25–30 | `begin_step` 的登记失败仍使 Run 停止（`run_manager/files.rs:226–231` 没有改动）。所有步骤都经 `recorded_target`，读步目标为 None 时不影响写入范围。`StepOp` 只是类型化，没有语义变化：认不出的动作由跳过改为整根，偏向保守。 |
| 62:25–29 | 删除 `reviewView.ts:94` 的前端重复检查后，后端仍由 `stale_rename_source`（`review.rs:455–465`）重新核对重命名源，过时视图仍然不能产生有效接受。 |
| 63（经 53／62） | 预检和整批暂缓的语义没有改动。范围外保留项的行为没有改动。 |
| 69／70:25–30 | `Endpoint` 只解析一次。`purpose()`／`target()` 与原来的 `credential_purpose`／`request_target` 逐字节一致，`same_purpose_as` 与 `same_credential_purpose` 等价，`Upstream` 的相等比较与原来的字符串相等等价。无法解析的地址在选用时即判为不可用，这一点已裁定为 S1。凭证轮换、停用和最终发送判定都没有改动。 |
| 74:24–29、21:154 | 见第一节 A-1。`prune` 遇错后继续，最后返回第一个错误，仍不跟随、不替换。`eprintln` 只输出数据区路径，没有秘密。轮转拆成函数后语义不变（≤ 10 MB，归档到 `.9`）。 |

## 四、已裁定取舍的评论（不作缺陷）

- **D2 与 C-2 的整根代价。** 这类批次中，用户在根目录下任意位置的有记录保存都会成为 `Mixed { recorded: true }`，整批暂缓；修复前这些保存属于范围外，恢复照常进行。这符合 09:95「来源不清……不能自动覆盖」，且只出现在悬空链接或路径含秘密的罕见批次中，可以接受。纯 Agent 批次没有用户写入，整根只会让更多改动可以恢复，不会让该恢复的改动停止恢复。
- **GLOSSARY「混合来源」条目。** 定义里包含「结果没能记下或中途失败的保存」，_Avoid_ 却写「归属不确定（后者是说明不了来源……）」。实现中，`Mixed { recorded: false }` 在界面上正显示为「归属不确定」。这两处表述容易让人误读，建议在 _Avoid_ 里注明「`recorded: false` 时显示为归属不确定」。只涉及文档。
