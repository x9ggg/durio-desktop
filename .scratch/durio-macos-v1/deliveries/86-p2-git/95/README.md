# 95：合并冲突的检测与呈现

实现分支 `ticket/95-merge-conflict-detection`。起点 `01cb8b5c2ff2da08825d784b15e36d5722e13446`；已保全自有补丁并正常快进同步通过检查的依赖提交 `17bed633badc6ed1aa1ce361ee83d89a99534ba8`（tree `75e5dc673f4fe842716495ef7cd5133dd9ccf305`）。产品提交 `4cf4e8076afef86008ce00e624d22ddf5e1a08b9`（tree `16342d3bbdd9d1cbfef4ac1f76b09a25e6b9cb90`）已通过正常 hook 的完整 `pnpm check`；现已由 fresh merger 合入稳定 INT `34422e317d3a338024f864c9876b60dd5ac3459b`，并入后宿主27／视图22全部通过，本地技术关闭（待用户接受）；见 [MERGER](MERGER.md)。

原始证据根：`/Users/nineofour/Durio-artifacts/p2-git-86/95/`。每个 evidence 目录包含计划、Git 身份、输入前后哈希、原始 stdout／stderr 与回执。行动与理由见 [ACTIONS.md](ACTIONS.md)。

## 实现与契约

- `GitRepository.operation` 直接复用票 92 的 `GitOperation` 和 `git_read::observation::operation`；共享判定函数体未改，只开放 `pub(super)`，不会让面板与 Git 效果记录分别解释操作类型。
- `GitChanges.conflicts` 从主 Repository 的未合并 index 阶段读取。七种阶段组合分别表示双方修改、双方新增、当前侧删除、传入侧删除、双方删除、当前侧新增、传入侧新增；任一阶段 blob 为二进制时另作标记。读取只用既有固定 git2，不运行项目程序、不改 index；缺少冲突对象时返回读取失败。
- 文件路径相对所选 Workspace，排除范围外与嵌套仓库条目。状态头与列表共用同一冲突数量；即使列表已空，只要操作尚未完成仍显示进行中及 0 个未合并文件。只读取已发生的事实，不由分支分歧或冲突标记预测合并结果。
- `gitConflictView` 提供操作摘要与类型／处理提示，两个状态头共用。合并冲突单独分组，二进制及删除／修改等冲突注明需在终端或由 Agent 处理；分组同时说明无标记文件的处理方式。
- 文件树使用独立的 `X`，没有工作文件的冲突路径也保留说明行。冲突分组 `comparison: null`，薄组件静态呈现，不提供不存在的单一 index Diff。

## 逐项自动验收

依据[票 95](../../../issues/95-merge-conflict-detection.md)、[票 41 Answer Q6](../../../issues/41-git-operations-surface.md#answer)、[票 86 的读取模块与 Testing Decisions](../../../issues/86-p2-git-operations.md)。本票只覆盖 P2 场景 10 的自动切片。

| 票 95 条目 | 自动证据 |
| --- | --- |
| merge／rebase／cherry-pick／revert 类型与数量 | `merge_conflicts_report_the_actual_operation_stages_and_markerless_files_then_clear_on_abort`、`rebase_cherry_pick_and_revert_conflicts_use_their_real_operation_and_clear_after_abort` 走 `Workbench::open` 后的公开 `workspace_status`；视图用例逐项验证四种操作及 0 冲突。 |
| 独立分组与冲突类型 | merge 夹具覆盖双方修改／双方新增／当前侧删除；rebase 夹具覆盖传入侧删除；`rename_conflicts_keep_deleted_and_one_sided_paths_visible_until_external_completion` 用真实 rename/rename 得到 AU／UA／DD；视图逐项核对七种类型文案。 |
| merge、rebase 与无标记冲突 | 真实二进制与删除／修改冲突，并核对删除／修改冲突保留的文本没有标记；前端分别显示二进制及终端／Agent 指引。 |
| 文件树独立标记 | 实际宿主条目为 conflict；`merge conflicts have their own typed group and distinct tree letter with honest markerless guidance` 与既有文件树视图用例验证 X／缺失路径说明行，区别于 M／A／U／D／R／C。 |
| 只报告既成事实 | 分歧分支尚未 merge 时宿主条目为空；冲突存在但无进行中操作的纯视图不会虚构操作类型。 |
| 下次刷新清除 | 四种操作均由临时夹具系统 git 中止后回读清除；rename 冲突暂存后仍显示 merge，外部 commit 完成后操作与冲突均消失。 |

附加失败路径：`a_missing_conflict_blob_is_a_read_failure_instead_of_an_invented_text_classification`，以及既有损坏 index、目录身份、读取失败和迟到刷新用例。读取前后 index 原字节相同。真实 merge 夹具还有 `outside` 与主仓库已跟踪、后来位于嵌套仓库的冲突路径；所选 `src` Workspace 的列表明确排除它们。

## 检查与度量

- 有效 RED：`red-host`（公开入口遗漏 operation）与 `red-view`（状态头遗漏操作及冲突数量）。原始失败均命中指定测试和需求断言。
- `green-host` 与重构后的 `coverage-rust-refactored` 均为 27 passed／0 failed；当前布局的27例与LCOV见 `coverage-rust-boxed`。`coverage-protocol-boxed` 是当前布局的真实生成器一致性检查 PASS，TS 生成字节保持不变；先前 `coverage-protocol-2` 同样通过，51 个原始 profile 的哈希核对证明合并覆盖时没有清除已有记录。
- `coverage-ts-final-2`：22 passed／0 failed，附 V8 LCOV；desktop TypeScript 检查通过。纯视图变异使用本机 Node 26.8.2，覆盖率及项目正常测试使用随包 Node 26.13.0；每个变异的基线和候选使用同一命令与环境。
- 实际 crapper：17 个变更产品函数全部 CRAP <10，最高 9.0609。详见 [CRAP 范围](crap-changed-functions.json)；范围按依赖提交与当前 AST 函数字节比较，原始报告保留未修改函数及薄 React 呈现组件的实际覆盖率，不冒称原生界面已经覆盖。
- 实际 dryer：宿主、前端、协议源全扫描，61 个既有候选均不与本票变更函数重叠；没有引入 >=0.8 重复。
- [最终变异](mutation-results.json)：50 个唯一当前候选全部有效 KILLED（24 个工具候选＋26 个语义补点），无存活或漏跑。每项原始 comparison 均核对基线、实际候选字节与同一失败目标；38个候选的基线输入与当前源码逐字相同；另12个源文件和测试均未变的Rust候选，在两行透明Box布局调整后复用，具体差异、新的27例公开JSON回归、生成类型逐字不变及Clippy结果见[布局适用性证明](boxing-proof.json)。发生源文件变化的两个git_read候选已重新执行。历史共75个实际候选保留，25个历史重测不重复计数。
- 首次正常产品hook因新增字段让枚举达到248字节、触发Clippy而拒绝提交；只做两行Box布局修正，当前workspace all-targets Clippy已通过，未抑制lint，正常重试完整hook已通过，见[完整检查绑定](full-check.json)。原始失败见 `product-commit-1.log/json`。
- [正常完整检查](full-check.json)：desktop 483、Gateway 48、fixtures 145 全通过；Rust 1190 passed／0 failed／26 既有 ignored。协议、格式、文档、类型与Clippy同时通过。382个产品输入前后原字节一致，且逐个匹配产品提交；实际提交tree等于hook前冻结的暂存tree。
- 原始无效尝试保留：覆盖率过滤词参数位置错误、`--no-report` 与 `--no-clean` 互斥；为资源公平性取消的一次尚未开始的 lock 等待。它们不计 RED、GREEN 或 K；详见 ACTIONS。

## 合并与下游注意

- Rust 内部的 `GitTreeStatus::Ready.changes` 使用 `Box<GitChanges>` 保持枚举紧凑；按值接收 `GitChanges` 的Rust调用点需解引用，JSON／TS形状不变。本票添加必填协议字段 `GitRepository.operation`（无操作为 null）和 `GitChanges.conflicts`（无冲突为空数组）；后续 Rust／TS 夹具应补齐，合并协议源后重新生成 TS。
- 与[票 93](../../../issues/93-panel-git-operations-init-and-staging.md)双方已对齐：普通暂存动作仅作用既有三组／非 null comparison，冲突组保持静态行。标记已解决、继续、中止交[票 99](../../../issues/99-resolve-continue-and-abort.md)，依[票 41 Q6](../../../issues/41-git-operations-surface.md#answer)处理残留标记警告；票 96 负责提交。
- **Workspace 展示范围不等于 Repository 继续门控。** 依据[票 86 Implementation Decisions §1](../../../issues/86-p2-git-operations.md)与[票 22 Answer 的 Git 识别](../../../issues/22-project-workbench.md#answer)，列表与数量只包含所选子路径，Git 操作类型属于整个 Repository。票 99 必须重新核对整个 Repository 的未合并状态，不能从当前子目录的空列表推出全仓库已经解决。上述真实 `outside` 冲突是这一边界的证据。
- 实现者交回时只写本人 worktree；当前已由 merger 合入 INT，完成技术关闭与共享 README／SYNC，未写主分支。

## 自主裁定与限制

`X` 作为独立冲突字母；子目录冲突数量与其可见列表保持同一范围；没有单一 index 版本的冲突行不提供普通 Diff。以上落实已确认只读范围，解决动作仍由责任票承担。

未运行原生 UI、真实模型／Provider、默认应用数据区、真实凭证、TCC 或签名操作；未推送、未合 main、未写 GitHub。自动切片通过不自动等于 P2 Git 整行通过，也不替代用户接受。

原件哈希见 [RAW-MANIFEST](RAW-MANIFEST.json)，当前15个变更产品文件见[源码绑定](source-sha256.json)。所有必需原件都在持久目录，worktree中的target／.metrics不作为唯一原件。
