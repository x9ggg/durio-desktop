# b55db383 受影响 Spec 复审修复（2026-11-09）

分支 `codex/p1-review-fix-b55db383`，起点 `b55db383`（INT 已整合 8b14d6d6）。产品提交 `d530c3b2ea2f1a93fa087005b5722ae7fcbf4c4c`（tree `b4ba93e8c9736a703ab79f97f65d70268c7b5e7e`）。只在本 worktree 本地提交，没有碰 INT。没有新增迁移，协议与持久化格式都没有变化（仍为 M40 / v11）。

复审原文：`/Users/nineofour/Documents/Durio-handoffs/2026-11-09/review-8b14d6d6/SPEC.md`（C-1' P2、B-1 P3、GLOSSARY 评论）。

证据目录：[`.scratch/checks/review-fix-b55db383/`](../../../checks/review-fix-b55db383/)。Rust 检查都在本树独立 `target` 中执行，环境为 `CARGO_INCREMENTAL=0`、`CARGO_BUILD_JOBS=2`、`umask 022`，并经全局重型锁执行。

## 错误前提（P2）

**结果没能记下的用户写入一直在进行。** 代码用 `ended_at IS NULL` 表示窗口没有终点，所以这条记录会落进之后每个批次的窗口。

代码中已有一个事实可以否定它。用户磁盘操作（文件树操作、保存、另存为）在登记意图前取得发布阶段（`Workspace::begin_publication` → `WriteCoordinator::publish`），一直持有到记下结果之后。批次的基线扫描（`protect_baseline`）要先等所有重叠的发布阶段退出，扫描期间新的发布也要等扫描结束。两条开批路径都满足这一点：`open_batch` 在扫描阶段取得之后才登记批次，`begin_file_capture` 在登记批次之后才等扫描。宿主重启时，操作随进程结束。

**所以，登记早于批次打开的用户写入在该批次的基线扫描之前就已结束，它可能写入的内容都在基线里。** 结果未知的记录只影响登记时刻落在窗口内的批次。同一毫秒内分不出先后时，仍按窗口内处理，保持保守。不重叠的 Workspace 不受这一互斥约束，但执行侧（`inside` 和保存的 `strip_prefix`）只写自己的根目录，写不到这个批次的根目录下。

修复点只有一处：常量 `USER_WRITE_WINDOW = "requested_at <= ?2 AND coalesce(ended_at, requested_at) >= ?1"`，`user_saves` 和 `user_file_operations` 共用。`intended` 的整根回退没有改动，也没有加 guard。整根回退现在只作用于真正可能受影响的那个批次，复审的触发链因此不再成立：旧记录不再影响之后的批次，也不会造成永久暂缓。

**超出原清单的一点**：保存记录（`file_save`）和文件树记录有同一个错误前提。如果只改后者，同一个窗口判定就会有两种口径，所以两者一起改了，并为保存补了 RED。保存记录原本只影响单个路径，不会把整个批次判为 Mixed，所以这一点只是减少误判。如果协调者要求只改文件树，回退到旧口径时改 `user_saves` 一处即可。

## P3：写入失败但磁盘未变

`user_saves` 中，`writeFailed` 只在 `disk.sha256` 缺失或不等于 `base_sha256` 时才计入。缺失的情况包括读不回磁盘，以及另存为（没有 `disk` 字段，也没有依据版本），这两种都维持原来的保守处理。读回的版本等于依据版本，说明磁盘字节与写入前核对过的版本相同，用户没有写入，就不计为用户写入。

## 逐项

| # | 项 | RED（`01-red`） | GREEN（`02-green`） |
| --- | --- | --- | --- |
| 1 | P2 文件树记录 | `an_unrecorded_file_tree_operation_before_a_batch_does_not_hold_it`：批次前登记、结果未记下、所在目录不存在。之后的纯 Agent 批次结果为 `Held`／`MixedSource`，期望 `Restored` | PASS |
| 1' | 同一前提下的保存记录 | `an_unrecorded_save_before_a_batch_does_not_hold_it`：批次前保存，结果没能记下（临时触发器）。结果为 `Held`，期望 `Restored` | PASS |
| 2 | P3 | `a_save_that_failed_before_touching_the_disk_does_not_hold_the_restore`：经真实 `Editor::save` 保存只读文件，`open` 返回 EACCES，结果为 `WriteFailed{disk = 依据版本}`。恢复结果为 `Held`，期望 `Restored` | PASS |
| 3 | GLOSSARY「混合来源」 | 只改文档 | `docs:format` PASS |

GLOSSARY 新措辞：结果已记下的用户写入，界面显示「含你的修改」；只有结果未知的用户写入时，显示「归属不确定」。_Avoid_ 中注明「归属不确定」不是混合来源的同义词，它也用于没有任何记录说明来源的改动。

杀变异时补了两项测试（实现之后加入，不是 RED）：

- `an_unrecorded_file_tree_operation_in_the_millisecond_the_batch_opens_still_holds_it`：同一毫秒的边界。
- `a_failed_save_whose_disk_could_not_be_read_back_holds_the_restore`：`disk` 缺失时维持保守处理。

## 质量

- **CRAP**（[crapper.txt](../../../checks/review-fix-b55db383/quality/crapper.txt)，定向 `cargo llvm-cov`，范围为 restore/review/store/editor/project_files）：变更函数中 `user_file_operations` 为 9.0（CC 9，覆盖 100%，与改动前相同），`user_saves` 为 5.0。`store/review.rs` 中最高的是 `acceptances` 9.0，这个函数没有改动。
- **Dryer**（[dryer.txt](../../../checks/review-fix-b55db383/quality/dryer.txt)，阈值 0.8，范围为 `store/review.rs` 和 `provenance.rs`）：只有一个候选，score 0.84，是 `provenance.rs` 中两条既有的重命名源用例。它们不是本次改动，没有处理。
- **Mutator**（手工变异，在 scratchpad 的 APFS 克隆中执行，克隆不含 `.git`、使用独立 target。每个变异体执行后恢复原字节并 `touch`，结束时克隆源码与本树逐字节一致。目录为 [mutation/](../../../checks/review-fix-b55db383/mutation/)，其中含 `mutants.py`）：6/6 KILLED，结果都经 `check:evidence compare` 判定。
  - m01 窗口改回 `ended_at IS NULL OR …`（复现原缺陷）：被 1 和 1' 杀死。
  - m02 完全不读未结束记录：被 4 项既有的结果未知用例杀死。
  - m03 下界改为严格 `>`：第一次 SURVIVED，报告保留为 `*.run-1-survived.report.json`。补同毫秒用例后 KILLED，基线为 `02-baseline`。
  - m04 忽略 `disk`：被 P3 用例杀死。
  - m05 `disk` 缺失也视为已证明：第一次 SURVIVED，原样保留。补用例后 KILLED。
  - m06 `<>` 改为 `=`：被既有的半写用例杀死。

## 普通 hook

第 1 次即通过（[hook-1.log](../../../checks/review-fix-b55db383/hook-1.log)）：`{"status":"PASS","checks":"pnpm check","exitCode":0}`。协议、格式、文档、类型、Clippy 全部通过；Rust 合计 1122 通过／0 失败／26 ignored（比上一轮 1117 多出本次新增 5 项）；前端 421、Gateway 48、脚本夹具 136 全部通过。

## 限制与未决

- 边界依赖墙钟毫秒：`requested_at` 与 `opened_at` 都来自 `now_millis`。如果两者之间系统时钟回拨，先后关系可能被误判。既有窗口判定都依赖同一时钟，本次没有改变这一点。
- 文件树操作的意图仍在复审时解析（上一轮已说明的残余），本次没有改动。
- P3 的真实失败路径只覆盖了 `open` 失败（只读文件）。磁盘满导致的半写失败仍用合成记录。
- 没有做原生 Tauri 走查。

## 更正（2026-11-09，最终记账追加；原文不改）

交付记录「限制」一节（`deliveries/review-fix-b55db383-2026-11-09/README.md:59`）称既有窗口判定都依赖同一时钟、「本次没有改变这一点」。这个说法不准确。

- 修复前，结果未记下（`ended_at` 为 NULL）的 `file_save`／`file_operation` 只需满足 `requested_at <= until`。时钟回拨只会让它更容易进窗口，因此这类记录原本不受时钟影响。
- 新下界 `coalesce(ended_at, requested_at) >= opened_at`（`store/review.rs:101`）让这类记录也开始依赖墙钟：开批后系统时钟回拨跨过开批时刻，用户保存登记的 `requested_at` 早于 `opened_at`，且该次保存半写后结果没有记下，记录会被排除，文件被判为 Agent 改动，整批恢复可能覆盖用户写了一半的内容。已记下结果的记录本来就受 `ended_at >= opened_at` 约束，这部分风险确属既有。
- 依据：review-72438546 Spec C-1（P3），原文归档于 [`deliveries/p1-coordinator/review-72438546-20261109/SPEC.md`](../p1-coordinator/review-72438546-20261109/SPEC.md) §四。
- 协调者裁定（COORDINATOR-LOG 第 51 步）：记为**已知限制 C-1**，不改代码。理由是需要「开批后时钟回拨」「结果未记下」「半写保存」三个罕见条件同时成立；原有窗口判定本来依赖墙钟；改用单调序号需新增持久化字段，超出 P1。已写入票 53、62 的 Comments。
