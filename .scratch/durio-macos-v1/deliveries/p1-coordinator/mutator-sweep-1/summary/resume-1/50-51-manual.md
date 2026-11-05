# 50／51：固定候选上的手工复核

- 产品候选：`1d17fb81b577c2037f75a1b58d2f0882b292b362`。不启动原生宿主，不读取默认应用数据区。
- 范围：`cargo test -p durio-desktop -- editor:: buffers:: file_watch:: --test-threads=4 --color never`，显式 `--skip` 三个默认 ignored 入口。其父测试仍正常运行；夹具使用临时主目录和临时应用数据区。共享 `target/mutator-target`；一次只施加一个变异。
- 有效基线：`checks/manual-50-51-resume1-valid/baseline`，56 个预期测试全部 PASS；未命中、ignored、编译错误和超时均不能提供通过证据。
- 每次保存变异 diff、原始 stdout／stderr、输入哈希与回执；恢复原字节后 touch。`checks/freeze-recompare-resume1/` 在冻结前重新回读原始产物、验证哈希并重做比较，不重跑测试。
- `receipt.plan.environment` 沿用了旧手工脚本的通用文字，提到 Gateway／监督器；实际执行范围以上述 argv 与原始输出为准。本轮没有运行 Gateway、原生应用、真实模型、真实 Keychain、签名或 TCC 操作。

## 50：7 个存活再次成立

| 位置 | 变异 | 当前证据 | 行为差异与后续判断 |
| --- | --- | --- | --- |
| `editor.rs:354` | `> → >=` | SURVIVED | 恰等于 `OPEN_BYTES` 的文件由允许读取变为拒绝；边界用例缺失。 |
| `editor.rs:365` | `false → true` | SURVIVED | `editable_encoding` 跳过图片分类；ASCII 图片头可由不可编辑变为可编辑编码，需沿保存入口判断有效输入。 |
| `editor.rs:488` | `&& → \|\|` | SURVIVED | 放宽图片预览的 as-text／字节上限条件；超大图片仍可能被识别为预览。 |
| `editor.rs:526` | `>= → >` | SURVIVED | 恰为 12 字节的 RIFF…WEBP 头识别不同；是否属于有效图片输入域，交修复者判断。 |
| `editor.rs:526` | `== → !=` | SURVIVED | WebP 标记取反；WebP 与其他 RIFF 容器会误分类。 |
| `editor.rs:550` | `0 → 1` | SURVIVED | 二进制分类由 NUL 改为 0x01；现有二进制样例没有区分二者。 |
| `editor.rs:575` | `> → >=` | SURVIVED | 恰等于 `EDIT_BYTES` 的文件由可编辑变为只读；边界用例缺失。 |

原始比较回执均在 `checks/manual-50-51-resume1-valid/`，名称分别为 `editor-354-gt_to_ge-1`、`editor-365-false_to_true-1`、`editor-488-and_to_or-1`、`editor-526-ge_to_gt-1`、`editor-526-eq_to_ne-1`、`editor-550-0_to_1-1`、`editor-575-gt_to_ge-1`，后缀 `.report.json`。

KILLED 抽样 3／3 具有真实断言失败：

| 位置与变异 | 捕获断言的测试 |
| --- | --- |
| `editor.rs:178 != → ==` | `buffers::tests::a_recovered_draft_shows_a_newer_or_deleted_disk_and_never_overwrites_it` 等；这是比旧 editor-only 范围更宽的同候选复核。 |
| `editor.rs:578 > → >=` | `editor::tests::a_file_over_an_editing_limit_opens_as_read_only_plain_text_and_cannot_be_saved` |
| `editor.rs:596 0 → 1`（同描述第 3 个） | `editor::tests::mixed_line_endings_are_reported_with_the_dominant_one` |

## 51：7 个存活再次成立

| 位置 | 变异 | 当前证据 | 行为差异与后续判断 |
| --- | --- | --- | --- |
| `buffers.rs:205` | `false → true` | SURVIVED | 恢复缓冲的 `mixed_eol` 可被篡改而无断言失败。 |
| `editor.rs:289` | `false → true` | SURVIVED | 另存为后重读跳过图片分类；需判断文本保存内容恰带图片头时产品返回值的契约。 |
| `file_watch.rs:50` | `&& → \|\|` | SURVIVED | 相同路径、不同 Workspace id 时可能不重建监听；目录被替换后重新登记新 id 是应进一步验证的具体入口。 |
| `store/buffers.rs:75` | `> → >=` | SURVIVED | 只改变 `drop_draft` 返回布尔值；产品调用者 `.map(\|_\| ())` 丢弃此值，属于冗余返回值／等价候选，不能直接称功能缺陷。 |
| `store/buffers.rs:75` | `0 → 1` | SURVIVED | 同上；数据库删除仍执行。 |
| `store/buffers.rs:88` | `0 → 1` | SURVIVED | 草稿 path 错读为 target；现有样例二者相同，缺 symlink 路径不同的回读覆盖。 |
| `store/buffers.rs:89` | `1 → 0` | SURVIVED | 草稿 target 错读为 path；同样缺二者不同的覆盖。 |

KILLED 抽样 3／3 具有真实断言失败：`buffers.rs:133 delete !` 由等待宿主写入门控测试捕获；`file_watch.rs:50 == → !=`（同描述第 1 个）由切换与重复监听测试捕获；`store/buffers.rs:208 != → ==` 由草稿保存、恢复与异常退出恢复测试捕获。完整测试名和诊断在对应 `.report.json` 的 `killedBy` 与 mutant 的 `stdout.txt`。

## 无效材料与恢复检查

- `checks/manual-50-51-resume1/`：第一次沿用旧脚本的自动名单，把三个 ignored helper 也列作必过。实际测试运行完成，但 baseline／mutant 判为 INCOMPLETE，比较 INVALID。保留原样，不计入 14 个 SURVIVED 或 6 个有效 KILLED。
- 有效批次尾部曾传入不存在的 `buffers.rs:110 delete !` 候选；脚本在写入源码前拒绝，未生成该候选的回执。其前面的 17 个有效比较不受影响。51 的三个有效 KILLED 样本用准确扫描位置另行执行，日志为 `manual-50-51-resume1-valid-samples-51.log`。
- `checks/restored-50-51-resume1/` 保存恢复后的同范围通过记录；最终 `git diff` 确认产品源码与候选相同。
- 协调者收到具体证据后，以 `1d24bb06` 重开 50／51；修复在其他 worktree，本树只保存测量材料。
