# 票 50：修正口径存活补测结果（2026-11-06）

起点为 `5e585528231a3370c1f1d8e11fb2e3d473f4ff8e`。只修改 `apps/desktop/src-tauri/src/editor/tests.rs`：新增 5 个正常宿主入口用例，并扩展既有 NUL 分类用例；产品实现、协议、数据库迁移、界面均不变。

未变异产品在新测试上即通过，因此这是覆盖缺口修复，不是新增行为，不追造 RED。首次有效基线为 [baseline/receipt.json](baseline/receipt.json)：同一 `cargo test -p durio-desktop -- editor:: buffers:: file_watch:: --test-threads=4` 范围，显式跳过 3 个默认 ignored 子进程入口，61 个预期用例全部 PASS。其父用例照常执行。

| 原 editor.rs 行 | 原存活变异 | 本轮结果 | 正常入口的观察 |
| --- | --- | --- | --- |
| 354 | `> → >=` | [KILLED](mutant-opening-limit.report.json) | 100 MiB 恰等于打开阈值仍打开 |
| 365 | `false → true` | [KILLED](mutant-save-image.report.json) | 宿主拒绝覆盖按 GIF 头分类的图片 |
| 488 | `&& → ||` | [KILLED](mutant-preview-filter.report.json) | 强制文本请求和超 20 MiB 图片不预览 |
| 526 | `>= → >` | [KILLED](mutant-webp-length.report.json) | 12 字节完整 WebP 头进入图片分类 |
| 526 | `== → !=` | [KILLED](mutant-webp-marker.report.json) | WebP 与其他 RIFF 标记区分 |
| 550 | `0 → 1` | [KILLED](mutant-nul-byte.report.json) | 仅 NUL 的样例为二进制，0x01 文本仍可编辑 |
| 575 | `> → >=` | [KILLED](mutant-editing-limit.report.json) | 20 MiB 文本仍可编辑并实际保存 |

七份回执均为已运行且命中预期用例的真实断言失败，比较只声明 `editor.rs` 变化；没有以编译失败、超时或缺失测试当成 KILLED。逐一诊断与完整用例名见各报告的 `killedBy`、`failureContains` 和相应 `stdout.txt`。原字节恢复与哈希回读在 [restoration-and-comparisons.json](restoration-and-comparisons.json)；恢复后以最终代码提交的 hook `pnpm check` 完成受影响检查，不再另跑一轮同范围。

图片测试有意覆盖宿主按文件头分类的契约：GIF87a/GIF89a 头也是 UTF-8，但文本保存仍须拒绝；12 字节 RIFF…WEBP 头是完整可识别头。这里不验证图片体，也不把这种夹具当作可解码图像或真实 WebView 渲染证据。所有文件字节都是 Editor 入口可接收的输入，因此七处均可测试，不按等价或不可测排除。

## 工具、复用与边界

- 原 sweep 正式批次和 3 个有效 KILLED 抽样复用冻结 `70c82114` 的 `deliveries/p1-coordinator/mutator-sweep-1/summary/resume-1/50-51-manual.md` 及其回执。原自动批次采用共享 target、`--timeout-factor 60 --max-workers 1`；本轮不重复自动批次，也不把旧 25 个工具标签全部升级为逐次手工证明。
- 本轮 `mutator --scan` 的真实候选为 [mutator-scan.txt](mutator-scan.txt)；[sweep-fix-1.py](../../scripts/sweep-fix-1.py) 用 mutator 位点解析器串行施加 7 个原存活变异，在本票专用 APFS clone `target/mutator-target` 上运行。每次均用 `pnpm check:evidence run/compare` 保存实际基线、诊断与源码哈希；恢复原字节后 touch。没有使用自动工具的超时即 KILLED 判定。
- dryer 对测试显式检查，阈值 0.8：[dryer-tests.txt](dryer-tests.txt) 无重复候选。
- crapper：[crapper-tests.txt](crapper-tests.txt) 为复杂度；[crapper-tests-conservative.txt](crapper-tests-conservative.txt) 在无新增 Rust llvm-cov 报告时保守按 0% 覆盖评分。本轮修改的 6 个测试函数 CC 最大 2，CRAP 上界为 6，均 < 10。4 个未修改 helper 在该保守口径为 12；不改无关 helper。未生成新的 Rust 插桩覆盖率，不声称这些 0% 是实测覆盖率；没有产品函数变化或继承其他票指标例外。
- 原 50 的界面、键盘与真实 WebView 证据仍按原 Delivery record 复用。本轮没有打开原生 app，未访问真实应用数据区、真实模型、Keychain、签名或 TCC；未写 README／SYNC、主线或 GitHub，票的关闭由协调者处理。
- 核心库迁移 0 条；协议／共享接口改动 0。可能与票 51 的合并冲突文件仅 `editor/tests.rs`。本轮未发生无效行为检查或失败基线；最早的格式检查只发现断行，已在运行基线前修正。

最终代码提交：`88aeb5e840939cda643dd722d65546d55ba63807`。其 pre-commit 一次运行完整 `pnpm check` 通过，原始输出见 [pre-commit-code.txt](pre-commit-code.txt)。前端 320、Gateway 48、工具夹具 106 全通过；宿主 690 passed／15 默认 ignored，其他 workspace 检查也通过。检查后的自有夹具自然退出，没有向任何进程发信号，最终范围核对见 [orphans-final.json](orphans-final.json)。仅回收本票专属增量编译缓存，释放约 1.2 GiB，原始证据保持完整；见 [cache-cleanup.json](cache-cleanup.json)。
