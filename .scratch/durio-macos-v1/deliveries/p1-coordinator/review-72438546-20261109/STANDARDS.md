# Standards 复审：72438546（基线 b55db383）

范围：`git diff b55db383 72438546 -- . ':!.scratch'`，包括 `GLOSSARY.md`、`apps/desktop/src-tauri/src/store/review.rs`、`apps/desktop/src-tauri/src/restore/tests/provenance.rs`。只读评审，没有构建，也没有运行测试。行号均以 72438546 为准。

## 结论

**没有确定的 Standards 缺陷（P1／P2 均为 0）。** 下面只列出可选的 smell，共 6 项，全部为 P3。

修复点集中在常量 `USER_WRITE_WINDOW` 这一处，符合「一个决定只放一处」。按已裁定事项，`user_saves` 与文件树操作共用这个常量。改动没有添加 guard，`intended` 的整根回退也没有改。我逐项核对了代码中的前提：

- `Editor::save`／`save_as`／`ProjectFiles::perform` 先执行 `begin_publication`，再执行 `begin_save`／`begin_file_operation`。`_publication` 一直持有到 `recorded` 返回。
- `WriteCoordinator::protect_baseline` 先进入 Capture 阶段，再等待所有重叠的 publishing 退出。`publish` 在有重叠 capturing 时等待。
- `open_batch` 先执行 `wait_for_baseline_scan`，再执行 `begin_change_batch`。`begin_file_capture` 先执行 `begin_change_batch`，之后才由 `capture_file_baseline` 等待扫描。

两条路径都满足注释中的推论：登记早于 `opened_at` 的用户写入，其字节都落在基线内。

P3 判定依赖 `editor.rs:416-426 write()` 的行为：失败后执行 `std::fs::read(real)` 读回磁盘。`write_in_place` 先截断，再全量写入。因此读回结果等于 base 时，确实没有留下用户字节。SQL 中 `A OR B OR C AND D` 的优先级正确：AND 先结合。另存为没有 `disk`，也没有 base，`coalesce(...,1)` 会保守地把它计入，这一点符合 README 的说明。

GLOSSARY 的新措辞与 `review.rs:120-136 Writers::origin` 和 `review.rs:648-661 sources` 的行为一致。`Mixed{recorded:true}` 时只显示「含你的修改」。只有 `Mixed{recorded:false}` 时才显示「归属不确定」。

## 确定问题

无。

## 可选 smell（均为 P3）

### S1 P3：窗口谓词对已记下与未记下的记录采用两套前提（Divergent premise）

位置：`apps/desktop/src-tauri/src/store/review.rs:96-101`

注释给出的前提是：「登记早于批次打开的操作在基线扫描前已经结束，它可能的写入都在基线里」。这个前提与 `ended_at` 是否为空无关。

谓词 `coalesce(ended_at, requested_at) >= ?1` 只把这个前提用于未记下的记录。已记下且跨越 `opened_at` 的记录仍会入窗，即 `requested_at < opened_at <= ended_at`。这种记录只会出现在 `begin_file_capture` 路径中：先登记批次，后等待扫描。按同一前提，它的写入也已经在基线里。

结果是同一个判定混用了两种口径：未记下的跨界操作被排除，已记下的跨界操作被计入，并可能误判为 Mixed 而暂缓。这是原有的保守行为，不是本次引入的回归，所以不列为缺陷。

按注释的推论，窗口可以统一为只看登记时刻：`requested_at BETWEEN ?1 AND ?2`。如果保留现状，建议在注释中写明，`ended_at` 这一支是刻意保留的保守处理。

### S2 P3：共享 SQL 片段里的列名没有限定，依赖调用方的 FROM 子句（隐性耦合）

位置：`apps/desktop/src-tauri/src/store/review.rs:101`、`:244-247`

改动前，文件树查询写的是 `f.requested_at`／`f.ended_at`。现在改用不带表限定的常量，并 JOIN 了 `workspace w`。目前 `workspace` 表没有同名列（`store.rs:329-338`），所以可以工作。

如果以后 `workspace` 增加 `requested_at`／`ended_at`，例如记录移除时间，查询会在运行时报 `ambiguous column name`，`batch_writers` 会返回 Err。也就是说，这个常量的正确性取决于每个调用点的表结构。

可选的改法有两种：在常量中注明「只能用于单表或无同名列的 JOIN」，或者给 `file_operation` 查询加子查询或别名后再套用常量。

### S3 P3：判断「写入失败但磁盘未变」的规则散落在 SQL 和前端两处，且直接依赖协议 JSON 的形状（Duplicated knowledge／Primitive Obsession）

位置：`apps/desktop/src-tauri/src/store/review.rs:225-227`；`apps/desktop/src/editorView.ts:195-209`

同一领域判断「失败的保存是否留下了用户字节」现在出现在两处：

- 前端 `writeFailedText` 比较 `disk.sha256 === base.sha256`。
- 核心库查询用 `json_extract(outcome,'$.disk.sha256') <> base_sha256` 再判断一次。

查询直接读取序列化后的 `SaveOutcome` JSON 路径。如果协议字段改名，查询不会报错，只会悄悄退回保守结果（`coalesce(...,1)`）。目前 m04／m06 能杀死对应变异，所以风险是可见的。

文件树操作的同类判定在 Rust 中完成：`file_operation_writes` 先解析 outcome，再匹配。保存记录却在 SQL 中做 JSON 判定，同一类事实因此有两种实现风格。

可选改法：在 `Editor::recorded` 记录结果时，由 Rust 一次性决定「是否可能写入」，例如同时写入一个列。查询只读取这个列。

### S4 P3：新测试与既有半写用例几乎逐行重复（Duplicated Code）

位置：`apps/desktop/src-tauri/src/restore/tests/provenance.rs:670-711`（新增 `a_failed_save_whose_disk_could_not_be_read_back_holds_the_restore`）与 `:716-754`（既有 `a_save_that_failed_halfway_on_a_pi_target_holds_the_restore`）

两个用例只在 `disk` 字段（`None` 和 `Some(version(..))`）、`detail` 文案和断言消息上不同。合成 `begin_save`／`fs::write`／`end_save` 的代码块完全相同。Dryer 没有报出这一对，可能是低于阈值，README 也只提到另一对重命名用例。

可选改法：抽出一个只在本测试文件内使用的合成记录夹具，例如 `failed_save_record(fx, target, disk)`，或者用表驱动写两种情况。本文件已有 `handed_pi_writes`、`save_as` 这类夹具，可以沿用同样的写法。

### S5 P3：用毫秒级墙钟睡眠来制造先后顺序，同一文件中另一个用例却用 SQL 直接设定时间

位置：`apps/desktop/src-tauri/src/restore/tests/provenance.rs:568`、`:626`（`std::thread::sleep(Duration::from_millis(2))`），对比 `:597-599`（用 `UPDATE ... requested_at = opened_at` 设定同一毫秒）

`sleep(2ms)` 依赖墙钟单调前进，README 的「限制」一节也承认存在时钟回拨的风险。同一组边界测试有两种制造时序的方法。改用 `UPDATE file_operation SET requested_at = opened_at - 1` 这类写法，可以去掉对真实时间的依赖，与同毫秒用例的写法一致，也更直接地表达「早于批次打开」。

另外，`crate::store::SaveKind::Save` 用的是行内全路径（`:691`），本文件顶部已经 `use crate::store::{...}`。这是既有用例的写法，新用例照搬了过来，属于很小的风格不一致。

### S6 P3：GLOSSARY 条目写进了实现层的分类细节；「归属不确定」只在 _Avoid_ 中被引用，没有独立定义

位置：`GLOSSARY.md:183-185`

「混合来源」的定义现在包含两类内容：

- 界面文案的映射。
- 结果未知的具体枚举：结果没能记下的保存与文件树操作，或写入失败后磁盘不能证明未变的保存。

后者与 `review.rs:218-227` 的 SQL 判定一一对应。以后判定一旦变化，要同时修改代码和术语表，有 Shotgun Surgery 的倾向。

_Avoid_ 行在解释「归属不确定」的另一种用途，说明它本身是一个领域标示，而术语表没有它的独立条目。按 `docs/agents/domain.md`，发现术语缺口时应交给 domain-modeling 处理。可选改法：把「归属不确定」（以及「含你的修改」）单独立为条目，「混合来源」只保留领域定义并引用这两个条目。

## 已核对、无问题的点

- 两处查询的参数顺序一致：`params![opened, until]` 对应 `?1`／`?2`。
- 测试面向行为：除合成磁盘 I/O 错误的用例外，其余都经真实 `Editor::save`、`fx.r.user_saves` 或 restore 入口，并断言磁盘字节与 `RestoreState`。用 `inject_failure_for_test` 执行任意 SQL 是仓库既有做法（provenance.rs:20、:48 等）。
- RED／GREEN 证据与变异的说明是透明的。杀变异时补的两项测试已明确标注「不是 RED」，没有用后来的变异追认 RED，符合 `docs/agents/testing.md`。
- CRAP：`user_file_operations` 为 9.0，`user_saves` 为 5.0，都低于 10。这里采用 README 的数据，我没有重跑。
- 没有防御性兜底。`coalesce(...,1)` 是记录缺失时的保守语义，属于领域规则，不是掩盖性 guard。
- `batch_writers` 的文档（`review.rs:158-159`）仍写着「含结果没能记下的」，现在只覆盖登记时刻在窗口内的这类记录。措辞略宽但不算错，所以不单独列出。
