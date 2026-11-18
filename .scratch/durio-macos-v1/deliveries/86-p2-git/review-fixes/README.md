# 票 86 集成候选评审修复

修复分支 `fix/86-review-fixes`，起点 INT 候选 `88559eb7a10565ad21b4256ddc685ac0ff276e73`。修复清单与协调者裁定：`/Users/nineofour/Durio-artifacts/p2-git-86/review-20261118/FINDINGS.md`「需修复」。原始证据根：`/Users/nineofour/Durio-artifacts/p2-git-86/review-fixes/`（下称 `EVIDENCE/`）；每个证据目录含计划、Git 身份、输入前后哈希、原始 stdout／stderr 与回执。行动与理由见 [ACTIONS.md](ACTIONS.md)。「不修」一节未做。

## 逐条结论

| 条目 | 结论 | 提交 | 证据（`EVIDENCE/`） |
| --- | --- | --- | --- |
| S-H1 会移动工作区文件的动作两处定义 | 已修（结构收敛）：宿主 `Reach` 一处分类，写入归属、阻塞文件与新字段 `GitPanelResult.movedFiles` 都取自它；视图删去 `MOVES_FILES`。继续不取归属（99 A5） | `ccdf9a807` | 钉住：既有视图与宿主用例＋新增 movedFiles 断言；`sh1-ts`、`sh1-rust-2` |
| S-H2 「仍有未解决冲突」两种来源 | 已修（结构收敛）：`git_read::conflicts::unresolved` 整个 Repository 一处计数，继续与提交共用 | `5baf8ad69` | 钉住：既有提交冲突与子目录继续门控用例；`sh2-rust` |
| S-H3 视图重算可用性 | 已修：分支行 `GitBranch.unavailable` 由宿主与派发前预检同一处判定，视图只呈现；文件动作按宿主分组呈现，删去永不成立的视图冲突过滤 | `87c0e9654` | RED `red-sh3-host`、`red-sh3-view` → GREEN `green-sh3-host-2`、`green-sh3-view` |
| S-H4 游离 HEAD 文案五种写法 | 已修：`gitHeadText`／`detachedHeadText` 唯一写法「游离 HEAD @短 SHA」（41 Q2）；无规格要求 HEAD 位置显示完整 SHA，新提交的完整 SHA 不变 | `3bc06f538` | RED `red-sh4` → GREEN `green-sh4` |
| P-1 子目录 Workspace 的写操作派发后必败 | 已修：`git_read::writes_unavailable` 一处判定；暂存／取消暂存／放弃／提交／创建·切换·跟踪分支／标记已解决／继续／中止在派发前拒绝、不登记，并引导打开仓库根；视图只呈现 | `61ab8bcd3` | RED `red-p1-host-2`、`red-p1-view` → GREEN `green-p1-host`、`green-p1-view` |
| P-2 场景 8 缺接缝 ② 证据 | 已补用例（只加测试）：真实脚本化写入 Run 期间切换与中止被拒并说明原因，写入者收束后两者成功。拒绝部分首跑即通过，记为回归证据，非 RED | `7b5e067ee` | `p2-e2e`（首跑，测试把 Run Completed 当收束而失败）→ `p2-e2e-2` |
| P-4 缺作者身份无记录 | 已修：41 Q9 场景 6 明文覆盖缺身份「记录为失败」；保持派发前拒绝（86 §3），意图照常登记、结果记为未启动并带指引，git 不运行；原断言按 Q9 改 | `c570fbd9f` | RED `red-p4` → GREEN `green-p4` |
| 度量收尾（不改行为） | `dispatch`／`commit_scope` 拆分到 CRAP<10，branches 预检共用仓库查找 | `5265fcd65` | `crapper-3`、`dryer-2` |
| 测试补强（变异） | 继续在 Agent 写入时可用（99 A5）、跟踪被 git 拒绝时列出阻塞文件、身份断言消息 | `2c9986300` | `mutation-rust-results.json`、`mutation-tests-rust` |

自主裁定写在对应子票 Comments：S-H3 → 97，S-H4 → 88，P-1 → 93，P-2 → 99，P-4 → 96。S-H1、S-H2 沿用既有裁定（99 A5、95 全仓库门控），没有新裁定。

## 度量与变异

- CRAP（`coverage-rust-3` 121 passed 与 `coverage-ts-2` 的实测 LCOV；`crapper-3.txt`、`changed-functions-3.json`）：44 个变更函数全部 <10，最高 9.0（`GitPanel::dispatch`、`effectText`、`gitFileActions`、`publishPanel`），0 缺行。
- dryer 0.8（`dryer-2.txt`）：变更代码无候选；余下候选是基线已有、未改的 git_read 测试夹具与 `showPanel`。
- 变异（`mutation-summary.json`）：`mutator --scan` 在变更函数内的 71 个工具点（Rust 19、TS 52）加 40 个语义点（Rust 25、TS 15），全部在 APFS 克隆副本里施加，经 `check:evidence run`（mutant）与 `compare`，只认 compare 的 KILLED。Rust 44：43 KILLED，1 未判定（s04：`start` 的 `supervisor.input(..., true)` 改 false，标准输入不关闭，10 个提交用例挂起直到 300 秒时限；不等价，但证据工具不把超时算 KILLED；该站点是基线已有的代码）。TS 67：65 KILLED，2 等价（`string | null` 上 `?? ''`→`|| ''`）。第一轮的两个存活（继续也取归属、跟踪阻塞文件目标）与一个无诊断的杀死由补测解决，见「测试补强」一行。

## 检查与已知偶发

九个产品／测试提交（`ccdf9a807` → `2c9986300`）每个都正常完整 hook PASS；最后一次（`commit-tests.log`）即本分支产品代码的最终完整 `pnpm check`。每个产品提交都经 heavy.sh 跑正常完整 hook（完整 `pnpm check`），提交 tree 等于 hook 前冻结的暂存 tree（`staged-tree-*.txt`、`commit-*.log`）。S-H1 前两次 hook 失败：一次是新字段触发 Clippy `large_enum_variant`（已修），一次是无关的 94 历史用例 `history_pages_show_real_commit_metadata…` 的夹具 git 报 `fatal: could not parse HEAD`。该偶发本会话另在 `sh3-rust`、`coverage-rust-2` 出现（`object not found`／`could not parse HEAD`），INT 上 99 的覆盖运行也出现过；与本轮改动无关，不在修复范围，未定因、未改，均未改代码重跑通过，原件保留。

## 限制

- 未运行原生 UI、真实模型／Provider、默认应用数据区、真实 Keychain／签名身份／TCC。未推送、未写 INT／main、未写 GitHub。
- 「改动」页签头与 CommitBox 文案显示宿主的子目录原因；没有原生界面走查。
