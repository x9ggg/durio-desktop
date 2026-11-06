# 52：修正口径 sweep 存活复核

基线：`5caf33bec01c0f15e684ed56124b1edc2d6e8059`，分支 `codex/p1-fix-52-sweep`。本轮只改 `apps/desktop/src-tauri/src/project_files/tests.rs`；产品实现、协议、迁移与父票 47 不变。

来源为 sweep 树 `mutator-sweep-1/summary/52.md`、`summary/notes/52.json` 与 `checks/b3-52/`；原字节及 SHA-256 清单已复制到 `original-sweep-source/`。原始批次绑定 `ff82a86a`；这三个产品实现文件与当前输入的相关位点未变。当前原有 20 个 `ProjectFiles` 测试先 PASS，再对每个原始存活手工变异；10 项都继续 PASS，`checks/old/*-report.json` 全部为 SURVIVED。

## 正常入口与逐点结论

最终基线 `checks/final/baseline/receipt.json` 的 23 个正常用例通过。全局配置用独立进程运行原测试二进制，清空继承环境并设置合成 HOME／XDG／Git config；父测试保持并发环境不变，不访问用户配置、凭证或应用数据。测试只通过 `ProjectFiles::list_directory`、`list_files_up_to` 和 `search` 观察文件名、ignored 标记、截断提示、命中与跳过统计。

| 原始位点                                           | 真实可观察差异／本轮结论                                                                                                                                                                                                                                                              | 最终证据（相对本目录）                                                                          |
| -------------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | ----------------------------------------------------------------------------------------------- |
| `project_files.rs:345`，`unnamed += 1 → 0`         | 新旧测试都存活。`filename-probe.json`：在本机 APFS，非法 UTF-8 的 `ff`／`c080` 两种名字创建均被 errno 92 拒绝；合法 U+FFFD 名字可创建且正常列出。`MacOs::directory_identity` 只接纳 apfs／hfs。此计数作为防御性分支保留：**本机 APFS 正常入口不可构造，HFS 未实测，不声称普遍等价**。 | `checks/final/m1-unnamed-report.json`；`filename-probe.py`／`.json`                             |
| `project_files.rs:398`，`> → >=`                   | KILLED。请求 `src` 时，`src/gen` 被本地规则忽略；同名 `other/gen` 不能让它被错误标成未忽略。扩展既有 `ignored_entries_are_listed_but_marked_and_rules_apply_inside_folders`。                                                                                                         | `checks/final/m2-sibling-visible-report.json`                                                   |
| `project_files.rs:420`，`parents(false) → true`    | KILLED。Workspace 外的上级 `.gitignore` 不能改变树、QuickOpen 和搜索。真实子用例先在树的 ignored 标记处失败；父测试正确报告子检查失败。                                                                                                                                               | `checks/final/m3-parent-ignore-report.json`；`checks/final/m3-parent-ignore/stdout.txt`         |
| `project_files.rs:421`，`git_global(false) → true` | KILLED。合成 Git 全局 exclude 不能改变当前 Workspace 三个入口。使用隔离 HOME 的全局配置，失败来自 `global-only.txt` 被误标 ignored。                                                                                                                                                  | `checks/final/m4-global-ignore-report.json`；`checks/final/m4-global-ignore/stdout.txt`         |
| `project_files.rs:424`，删去 `!`                   | KILLED。QuickOpen 按 `.ignore` 排除 `private/note.txt`；默认搜索排除，勾选 include ignored 后恢复匹配。扩展两个既有忽略规则测试。                                                                                                                                                     | `checks/final/m5-ignore-toggle-report.json`                                                     |
| `project_files.rs:426`，删去 `!`                   | KILLED。`.git/info/exclude` 的 `local-only.txt` 遵循同样开关，`.git` 内容始终不出现。                                                                                                                                                                                                 | `checks/final/m6-exclude-toggle-report.json`                                                    |
| `project_files.rs:449`，`> → >=`                   | KILLED。空清单（上限 0）、恰好两文件上限 2、少于上限均完整；两文件只取一项才报告 truncated。最终回执直接首先命中“两个文件、上限 2”的非零恰满场景；空清单也有独立断言。                                                                                                                | `checks/final/m7-exact-file-limit-report.json`                                                  |
| `project_files.rs:534`，`&& →                      |                                                                                                                                                                                                                                                                                       | `                                                                                               | KILLED。自然排序中 `0.txt` 仍在 `.env`／`.gitignore` 之后；只一侧数字不能误用数值长度比较。扩展原文件树排序用例。 | `checks/final/m8-natural-order-report.json` |
| `search.rs:129`，`elapsed >= limit → >`            | 新旧测试都存活。只在一次 `Instant::elapsed()` 的真实采样值恰等于预算时不同；正常入口不能控制这一纳秒瞬间。原测试已证明零预算停止，并保留 matches／files 的独立停止事实。**不稳定可观察，不声称数学等价**；不为杀变异增设时钟或私有接缝。                                              | `checks/final/m9-time-equality-report.json`；原 `search_stops_at_its_limits_and_says_which_one` |
| `search.rs:166`，`> → >=`                          | KILLED。实际写入 20 MiB UTF-8 文本会命中，20 MiB+1 字节被计为 too_large；读取 1、匹配 1、过大 1。                                                                                                                                                                                     | `checks/final/m10-exact-edit-limit-report.json`                                                 |

每项 `.diff`、原始 stdout／stderr、输入前后哈希、计划和 receipt 都保存在对应 `checks/old/`、`checks/new/` 和 `checks/final/` 中。8 项杀死均来自断言失败，没有编译失败、零命中或超时充当杀死。中间轮 `checks/new/` 的 m3／m4／m7 首次 INVALID 比较与 v2 原样保留。最终轮加强了子测试命中确认和父测试诊断，且先核对非零恰满场景；完整重取基线与各变异，全部有效比较。

## 验证与适用范围

本地测试提交：`b83a2652275723081ef4b18bb60c4dfa7d994928`。该提交的 hook `pnpm check` 首次通过，原始输出为 `checks/pre-commit-code-1.txt`；输入为仅暂存的 `project_files/tests.rs`（其余未跟踪项仅本票证据）。TS desktop 320、Gateway 48、脚本夹具 106 全通过；Rust desktop 688 通过／16 忽略，工作区其余 Rust 测试全部通过。提交 author／committer 均为 Codex，签名关闭。

- 本轮是覆盖修复，没有产品行为修改或产品缺陷；不存在需要“先红后绿”修产品的切片。旧测试存活 → 新测试基线通过 → 同点变异失败的证据完整保留。
- Crapper：`checks/crapper-tests-final.txt`；本轮改动／新增函数最坏分数最高 6.0，低于 10。测试被现有覆盖读取器记为 0% 是保守评分；未改的 fixture 辅助函数 12、原有其他测试 20 保留，不扩大范围重构。没有改 TS／组件或 Rust 产品函数，不重复历史全覆盖测量。
- Dryer：`checks/dryer-tests-final.txt`，阈值 0.8，无重复候选。
- Mutator 工具与手工复核互相独立，原始工具日志、参数与退出状态见 `checks/mutator-*`。共享 `CARGO_TARGET_DIR=target/mutator-target`，timeout factor 60、单 worker。工具实跑 11 个同位点变异：9 KILLED、2 SURVIVED、0 UNCOVERED；其中多选中一处既有 KILLED 的 `visible` OR→AND。最终手工复核也把该抽样项杀死（`checks/final/m11-prior-killed-visible-and-report.json`）；8 个原始有效存活都由断言确认杀死，m1／m9 如实存活。
- 收尾进程清单 `checks/cleanup-1.json`：本树及 mutator 工作副本中可归属的 PPID 1 进程为空；未发送清理信号，未碰 `durio-probe.sh`。
- 本轮不打开原生应用。原文件操作／导航的原生证据按 52 既有交付复用，不宣称 Tier A、HFS、真实模型或钥匙串验证。
- `LOG.md` 记录行动与原因；`manual.py` 是本树的复现脚本，拒绝覆写已有运行目录。应在授权的独立 worktree 中运行。

待协调者核对本机不可观察两项的说明后整合；本票保持 open，不改总览或关闭状态。
