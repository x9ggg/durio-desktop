# b55db383 → 72438546 复审修复候选独立 Spec 复审

**结论：上一轮的 P2（C-1'）和 P3（B-1）都沿原触发链解决了。新窗口 `requested_at <= end AND coalesce(ended_at, requested_at) >= start` 在宿主实际的开批路径上没有漏判，`user_saves` 口径变化也没有破坏 51／53／61 的 Save As 和首次写前保存验收。缺失 0 项，规格外 0 项。实现层面只有 1 项 P3：这条下界依赖墙钟，修复说明称「本次没有改变时钟依赖」，这个说法不准确。**

- 候选 `724385469999bb5ec220681a6f09a7e2465b5c26`，基线 `b55db38350f5a3896438553b697c5119596b0232`。
- 材料：`git diff b55db383 72438546 -- . ':!.scratch'` 中的 `store/review.rs`、`restore/tests/provenance.rs`、`GLOSSARY.md`。另读修复说明 `deliveries/review-fix-b55db383-2026-11-09/README.md`。
- 方法：只读静态因果核对。代码一律经 `git show 72438546:<path>` 读取，没有构建，也没有运行测试。下文 path:line 均以 72438546 为准，路径省略前缀 `apps/desktop/src-tauri/src/`。
- 规格：09:55、09:63、09:69、09:93、09:95、09:96；51:25–29；53:25、53:29；61:28；62:27；63:26。

## 一、上一轮两项的复核

### P2（C-1'：永不结束的文件树记录加整根回退，导致永久暂缓）：已解决

- 原触发链：文件树操作 `CreateFile{parent:"tmp"}` 的结果没能记下，`ended_at` 一直为 NULL。之后 `tmp/` 被删除。旧窗口条件 `ended_at IS NULL OR ended_at >= opened` 会把这条记录放进之后每个批次的窗口。`intended` 回退为整根，该 Workspace 之后的所有改动都被判为 `Mixed{recorded:false}`。
- 修复：`store/review.rs:101` 把窗口改为 `coalesce(ended_at, requested_at) >= ?1`，`user_file_operations`（:238–248）使用这个条件。没有结束时间的记录以登记时刻为界：只有 `requested_at ∈ [opened_at, until]` 的那个批次会读到它。
- 沿原链复核：上面第 1 步的记录登记于 T。之后批次 N 的 `opened_at > T`，下界不成立，记录不进窗口，整根回退也就不会发生。T 所在的批次（如果有）仍按整根暂缓，这是 09:55／09:95 要求的保守处理，范围只限这一个批次。永久暂缓不再成立，满足 09:93、09:96。
- 用例：`restore/tests/provenance.rs:554`（批次前登记）和 `:581`（同一毫秒仍暂缓）。旧条件的变异 m01 被杀死。

### P3（B-1：磁盘未改动的 WriteFailed）：已解决

- 原触发链：`write_in_place` 在 `.open(real)?`（`editor.rs:430–433`）就失败，还没有截断。`write`（`editor.rs:416–425`）读回的 `disk` 与依据版本相同，但旧 SQL 只按 tag 收录，结果被判为 `Mixed{recorded:false}`，整批暂缓。
- 修复：`store/review.rs:225–227` 增加条件 `coalesce(json_extract(outcome,'$.disk.sha256') <> base_sha256, 1)`。
  - 序列化路径：`SaveOutcome` 的 tag 是 `outcome`，字段经 camelCase 变成 `disk.sha256`（`crates/protocol/src/app.rs:398–416`）。
  - `base_sha256` 来自 `begin_save` 的 `base`（`store/buffers.rs:274–291`）。Save 时它是 `request.base`（`editor.rs:132`），也就是 `verified` 写前核对过的版本（:192–197）。
- 分支核对：

  | 情形 | `disk.sha256` | 结果 |
  | --- | --- | --- |
  | open 失败 | 等于 base | 不收录（这次修复的目标） |
  | 截断后半写 | 不等于 base | 收录 |
  | 写完、`sync_all` 失败 | 新内容，不等于 base | 收录 |
  | 读不回磁盘 | NULL | coalesce 为 1，收录 |
  | Save As 的 `WriteFailed` | 无 `disk` 字段，base 为 NULL | coalesce 为 1，收录，与修复前相同 |

  只有一种情况会让「已写入」被判为未变：截断后恰好写出与 base 相同的前缀后失败。这时字节与 base 相同，用户内容没有变化，不构成漏判。
- 用例：`provenance.rs:639` 走真实的 `Editor::save` 和只读文件，`:674` 覆盖 disk 缺失。变异 m04、m05、m06 都被杀死。满足 62:27、09:55，也不再因纯 Agent 改动触发 63:26 的整批暂缓。

## 二、窗口判定是否漏判

新下界成立的前提是：登记早于 `opened_at` 的用户写入，在该批次的基线扫描之前已经结束。逐条核对如下。

1. **用户写入都在发布阶段内登记并结束。** 有三个入口：`editor.rs:122–147`（Save）、`:260–297`（Save As）和 `project_files.rs:121–131`（文件树）。它们都先 `begin_publication`（`workspace.rs:318–330` → `write_lease.rs:133–142`）取得 `_publication`，持有到函数返回。`begin_save`／`end_save` 和 `begin_file_operation`／`end_file_operation` 都在这段时间内执行（`editor.rs:151–170`、`project_files.rs:226–256`）。全仓库 `begin_save` 和 `begin_file_operation` 的生产调用点只有这两处。
2. **扫描与发布互斥。** `protect_baseline`（`write_lease.rs:145–160`）先把扫描登记进 `capturing`，从这一刻起，新的重叠 `publish` 都要等它退出（:135–140）。然后它等所有在途的重叠发布退出（:152–158）。两步都在同一把 `queue` 锁下判断，中间没有竞态窗口。扫描租约由 `capture_baseline` 一直持有到捕获结束（`run_manager.rs:2636–2637`）。
3. **路径一：`open_batch`（`run_manager.rs:2578–2585`）。** 先完成扫描等待，再 `begin_change_batch` 写入 `opened_at`。凡是 `requested_at < opened_at` 的发布，都在扫描登记前就已进入，并在扫描开始前退出，它写入的内容全部在基线里。被排除的记录不会漏判。
4. **路径二：`begin_file_capture`（`run_manager/files/write.rs:263–288`，扫描在 :290–303）。** 先登记批次 O，再进行扫描。
   - 登记在 O 之前、到 O 时仍在途的发布：扫描会等它退出，内容在基线里。排除它是正确的。
   - 登记在 O 之后、扫描之前的发布：`requested_at ≥ O`，收录进窗口。它的内容其实也进了基线，所以这里的收录偏保守，会多暂缓，不会漏判。这一行为在修复前已经存在，本轮没有改动。
   - Agent 写入在捕获和交出之后才开始（`files/write.rs:199–216`、:328–345），不存在 Agent 写早于扫描的情况。
5. **基线扫描与发布交错：** 不可能发生，理由见第 2 条。
6. **宿主崩溃：** 未结束记录的登记时刻固定。崩溃时已经打开的批次，其窗口 `[opened_at, captured_at]` 包含这条记录，该批次暂缓。之后的批次重新扫描，会把半写内容纳入基线。
7. **不重叠的 Workspace：** 两者不受互斥约束。但 Save 要求 `strip_prefix(root)`（`editor.rs:187`），文件树操作要求 `real.starts_with(root)`（`project_files.rs:217`），写不进另一个根目录。`intended` 的整根回退只回退到本记录所属的根，不会以其他 Workspace 的路径为前缀。嵌套或别名属于重叠，`overlaps` 会按路径前缀或目录身份把它们纳入互斥（`write_lease.rs:41–45`）。
8. **每个批次都重新扫描：** 全仓库只有上面两条开批路径调用 `begin_change_batch`，后续批次不会复用旧检查点作为基线。

结论：在宿主可协调的写入范围内，新窗口没有漏判。剩余的唯一缺口是墙钟，见 C-1。

## 三、`user_saves` 口径变化的回归核对

修复对 `user_saves` 的影响只有两处：
1. `requested_at < opened_at` 且没有结束时间的保存，不再收录；
2. `WriteFailed` 且 `disk` 等于 base 的保存，不再收录。

已记下结果的保存，判定条件 `ended_at >= opened` 不变。

| 票／行 | 结论 |
| --- | --- |
| 09:69、53:25「用户已有内容属于基线」 | 加强。批次前的保存，包括结果没记下的，其内容都在基线里。现在恢复到基线就会恢复用户的内容，不会把它当作 Agent 新增内容丢弃。 |
| 51:27 未保存门控、51:29「保存决定和实际落盘结果分别记录」 | 记录的写入没有改动（`editor.rs:151–170`）。门控保存发生在批次登记之后时，`requested_at ≥ O` 仍会收录；发生在批次之前时，已记下结果的部分与修复前一样，不收录。 |
| 51 Save As | `SaveAsOutcome::WriteFailed` 没有 `disk` 字段，`base_sha256` 为 NULL，coalesce 为 1，仍然收录。Saved 按 `written_sha256` 收录。两者都与修复前相同。 |
| 53:29、61:28「必要记录失败」 | 只改变读取侧的窗口。登记失败不写入，结果失败只记日志，这两条行为都没有改动。 |
| 62:27 | GLOSSARY:183–185 新措辞与实现对应：`Mixed{recorded:true}` 显示「含你的修改」，`recorded:false` 显示「归属不确定」。_Avoid_ 已注明「归属不确定」不是混合来源的同义词，上一轮的文档评论已处理。 |
| 63:26 | 预检语义没有改动。只是不再把能证明未写入或早于基线的记录算作冲突。 |

## 四、发现

### (a) 缺失

无。

### (b) 规格外

无。修复说明自报「超出原清单」改动了 `user_saves` 的窗口。它与文件树记录基于同一个前提，同样受第二节第 1–8 条的论证保护，结果只是少报 Mixed、不会漏报。这一改动符合 09:69 和 09:93，不算规格外的行为。

### (c) 实现错误

**C-1 · P3 · 09:63／09:55：新下界把结果未知的记录也纳入了墙钟依赖，修复说明却称「本次没有改变这一点」。**

- 规格依据：
  - 09:63「冲突检测能力和未观测窗口必须如实说明」。
  - 09:55「无法区分……时，标为归属不确定，不默认认作 Agent 独占改动」。
- 位置：
  - `store/review.rs:101` 的 `coalesce(ended_at, requested_at) >= ?1`。
  - `requested_at` 来自 `now_millis()`（`store/buffers.rs:287`、`store/file_ops.rs:20`），`opened_at` 来自 `begin_change_batch`（`store/batches.rs:44–47`），用的是同一个墙钟。
  - 修复说明「限制与未决」第 1 条。
- 触发链：
  1. Pi 批次在墙钟 T 打开，`opened_at = T`。
  2. 系统时钟向回调整，例如 NTP 校时或手动改时间。
  3. 用户在批次期间保存 A，登记的 `requested_at` 小于 T。截断后写到一半，进程崩溃或 `end_save` 失败，`ended_at` 为 NULL。
  4. 新条件中 `requested_at ≥ T` 不成立，记录被排除，A 被判为 `Agent`，整批恢复把 A 写回基线，用户写了一半的内容被覆盖。
- 修复前，同一条记录只需要满足 `requested_at <= until`，向回调时钟只会让它更容易进窗口，所以这条路径原来是安全的。已记下结果的记录本来就受 `ended_at >= opened` 约束，有同样的时钟风险，这一点确实「既有」。新增的风险只在没有结束时间的记录上。
- 影响：需要「时钟回拨跨过开批时刻」和「结果没能记下」同时发生，极罕见，因此定为 P3。实际代价是覆盖用户的半写内容。
- 建议（任选其一）：
  - 把修复说明的这一条改为如实说明：结果未知的记录原来不受时钟影响，现在会受影响；
  - 或者改用单调序号判断先后，例如核心库中统一递增的序列或 SQLite rowid 的全局顺序，不再比较墙钟。

## 五、评论（不作缺陷）

- 新增的 5 个用例经 `fx.r.open_batch()` 开批（`review/tests.rs:206–215`）。这个辅助函数直接登记批次并扫描，不经过 `WriteCoordinator`。所以这些用例证明的是窗口的 SQL 语义；「扫描等待在途发布」这一前提由既有的 `run_manager/tests/files.rs:1195` 一带覆盖（`capture_waiting_for_publication` 钩子）。前提和窗口目前分别有测试，但没有一条端到端用例把二者串起来。
- 第二节第 4 条路径二中，批次登记之后、扫描之前进入的发布会被收录进窗口，虽然它的内容也在基线里。这是修复前就有的保守多报，本轮没有改动，不影响验收。
