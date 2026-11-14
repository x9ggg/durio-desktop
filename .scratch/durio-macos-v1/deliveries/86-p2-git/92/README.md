# 92：ToolCall 的 Git 效果

分支 `ticket/92-git-effects-on-tool-calls`，起点 `2a239255dd28f86ea0f587d7f4df9097ea38c60c`。自动行为、覆盖率、变异、正常提交完整检查与 INT 独立回归均已通过；已本地技术关闭（待用户接受），集成产品 `17bed633badc6ed1aa1ce361ee83d89a99534ba8`，见 [merger 记录](MERGER.md)。只用临时仓库、合成身份、真实 Pi SDK／Gateway／监督器和假上游；未做原生 UI 或真实 Provider 验收。

## 接口约定（供后续票）

- `git_read` 仍为项目仓库的唯一只读入口；新增 observation 私有模块与观察／比较入口，不启动系统 git。
- 跨进程协议在 `crates/protocol/src/git_effects.rs`。`ToolCallView.git_effects` 是可选历史字段；完成的观察三态为 Changed、Unchanged、NotCollected。Changed 保存效果列表、观察起止时刻与归属不确定标记；NotCollected 保留读取失败原因。非 Git、尚未派发／尚未结束观察与旧数据没有观察结果。
- Git 效果随 ToolCall 结果同一核心库事务写入；既有 ToolCall → ModelRequest 链保持。迁移是现有 MIGRATIONS 的尾项，和并行91的尾项由 merger 统一排序。
- 票95可复用 `durio_protocol::git_effects::GitOperation` 的四种操作类型（Merge、Rebase、CherryPick、Revert）；读取映射在私有 `git_read/observation.rs::operation`，复用时继续由 git_read 暴露业务接口。观察入口为 `git_read::observe` 与 `git_read::effects`，Snapshot 内部结构不进入跨进程协议。95接入新调用时将 `operation` 调整为 `pub(super)` 并与新调用一起验证，保持现有映射及模糊状态错误语义。
- 终端交叠判定在 `store/git_effects.rs`，按 ToolCall 的 Run 所属 Workspace 与完整起止窗口查询所有终端实例；不是只看结束瞬间的活跃列表。文件工具多步共用一次观察，停止在步骤之间仍收束该观察；服务启动与控制同样观察。
- 票100负责面板操作与本票窗口的交叠标记、SHA 反查和合并操作记录，不在本票实现范围。

## 自主裁定

- 新提交指本次观察前后本地分支及 HEAD 的可达提交差集；切换到之前已有分支不会把其历史误标为新提交。中间发生后又撤回、两端看不到的变化不伪造事件。此约定依票41的前后观察定义。
- 分支快进到另一分支已有提交仍属于 HEAD／引用变化，单列 BranchAdvanced（分支前移）；否则会误记为无变化。正常提交可以同时留下新提交与引用前移事实，不把祖先前移误标为历史改写。
- 文案只说明「发生在该 ToolCall 期间」；不以提交作者或命令文本判定造成者。
- GitHead变化包含游离HEAD上继续提交；摘要统一写「HEAD／分支变化」，避免将detached→detached误称为分支切换。`red-view-head-wording` → `green-view-head-wording`保存该窄修正的失败与通过。
- 不读取 index／stash／远端引用／配置的变化，不基于 shell 命令识别决定是否观察。

## 自动验收

原始证据根：`/Users/nineofour/Durio-artifacts/p2-git-86/92/`；下表目录均相对该根。`green-all-3` 的11项初始切片PASS；最终22项宿主／迁移／生命周期基线全部PASS，包含后来补足的真实Gateway断开与停止后记录失败场景。`green-coverage-final` 通过75项相关用例，1个既有探针按原声明ignored；随后Rust产品函数原字节未变。`green-view-head-wording` 的41个纯视图用例PASS。各计划、原始输出、输入哈希及最终基线路径见 [evidence-summary.json](evidence-summary.json)。

| 本票条目                             | 自动证据                                                                                                                                                                                                                                                                       |
| ------------------------------------ | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------ |
| 每次ToolCall前后观察；非Git不观察    | `red-commit`、`red-boundaries-2` → `green-all-3`；bash、完整多步edit、步骤间停止、dev_server启动与status；非Git目录输出无观察；`green-waiting-file-two-runs`覆盖Gateway断开的单Run／双Run场景：等待文件步骤收束观察，同时保留另一Run在途步骤的真实signal退出。                 |
| 提交、分支、历史改写分别记在对应Call | `red-commit` → `green-commit-2`，最终 `green-all-3`；实际Git SHA与每个Call效果逐项比对。另覆盖删除、已有提交快进、unborn与detached。P2场景13记录切片。                                                                                                                         |
| 三态、读取失败不影响工具结果         | `red-states-2`、`red-not-collected` → `green-states`／`green-all-3`；前后HEAD损坏均有原因且真实exit0保留，index／stash／remote／config仅变化为Unchanged；`red-ambiguous-operation` → `green-ambiguous-operation`覆盖无法辨别rebase／git-am时带原因未采集。P2场景14未采集切片。 |
| 终端交叠时归属不确定                 | `red-terminal` → `green-terminal`／`green-all-3`；完全落在窗口内并已结束、派发前已运行、后续不交叠、另一Workspace四种条件。                                                                                                                                                    |
| 持久化、旧库迁移、既有关联           | `red-commit`证明原核心库投影缺失；`git_effects_migrate_without_backfill_and_all_states_survive_reopening` 在 `green-all-3` PASS：旧数据无回填，三态重新取得核心库独占权后读回，ModelRequest未新建且原proposed_by保留。                                                         |
| 时间线摘要、归属、未采集、范围说明   | `red-timeline`、`red-timeline-states`、`red-timeline-operations`、`red-timeline-advance` → `green-view-head-wording`；接入既有ToolCall Facts呈现。                                                                                                                             |
| 不认定造成者                         | 同一纯视图检查核对「发生在该ToolCall期间」及「不跟踪index、stash、远端引用与仓库配置」；没有添加Agent作者认定。                                                                                                                                                                |

## 度量与限制

- 36个变更产品函数 CRAP 最大9.0；`crapper-final-v3.txt`／`crap-changed-functions-v3.json`（提交摘要为 `crap-changed-functions.json`），Rust与最终V8 LCOV均保留原件；随后仅新增测试夹具，Rust产品函数原字节未变，沿用已通过覆盖率。未修改的共享文件内函数不混入本票结论。
- `dryer-final-v3.txt`：改动源文件范围内没有≥0.8候选。
- 35个mutator工具候选：34个有效K，1个已证明等价（既有hostStop空值回退的 `??`→`||`，宿主域内值仅null或非空原因）；另10个缺少调用／丢失持久化／错误关联等语义候选全部有效K。每点实际receipt、比较报告、源码及候选哈希、失败用例见 [mutation-final-summary.json](mutation-final-summary.json)。原先存活与缺失receipt的超时运行均保留，未当作有效K。
- 不代表P2 Git整行通过；场景13的历史跳转、14的面板操作交叠仍归票100。薄UI呈现未作原生验收，本票按已确认自动接缝验证。

行动与全部失败记录见 [ACTIONS.md](ACTIONS.md)。产品提交与完整hook结果见下节；证据与原始失败均已保留。

## Merger 注意

- `apps/desktop/src-tauri/src/store.rs::revert_user_process_recovery_for_test` 是共用的合成旧schema夹具。91撤去 `code_checkpoint.git_capture`；92需撤去 `tool_call.git_effects`。合并必须同时保留两条DROP，不能只选一侧。它们只在 `#[cfg(test)]` 路径构造旧库，不属于产品降级或清理。
- 迁移尾部也保留两条ADD，不能覆盖任一列。92自身迁移回读用例按 `ADD COLUMN git_effects` 定位版本，避免合并顺序变动造成硬编码失效。
- 对应旧schema回归至少保留 `store::batches::tests::upgrading_the_previous_core_store_keeps_its_runs_and_makes_up_no_baseline` 与 `store::process_release::tests::upgrading_the_actual_previous_schema_preserves_records_and_does_not_invent_a_user_confirmation`，并核对本票 `git_effects_migrate_without_backfill_and_all_states_survive_reopening`。本票fixture已同步；`red-old-fixture`明确复现重复ADD，`green-store-migrations` 的完整store范围检查PASS。
- 91另有 `store::batches::tests::upgrading_old_checkpoints_keeps_their_contents_and_restores_without_inventing_git`：它撤去git_capture并将版本设到91迁移前。若实际顺序为91→92，还须在这个夹具撤去后续92的git_effects，避免重复ADD；92→91时则保留已属于该旧版本的92列。按实际顺序修正合成旧schema，不能用重排已用迁移来回避验证。此点已与91实现者相互确认。

## 提交与完整检查

产品提交 `e597eb9ec81fed280aa8c11e100b6896cfe47e15`，tree `b0659d49e8e45cde518828846ee33b6eccf0e510`。正常 pre-commit hook 于 `2026-11-14T05:58:06.224931+00:00` 完成 `pnpm check`，退出0；协议生成核对、格式、维护文档、TypeScript、Clippy、前端/Gateway/脚本测试及整个Rust workspace测试全部通过。暂存tree与提交tree一致，提交后工作树干净。没有绕过hook；仅对本次提交禁用签名，未使用真实签名身份。

- [full-check-summary.json](full-check-summary.json)：hook实际PASS、各测试程序原摘要、原日志路径与SHA-256。
- [product-commit.json](product-commit.json)：命令、开始/结束时间、退出码、前后HEAD、暂存/提交tree与工作树状态。
- 原日志：`/Users/nineofour/Durio-artifacts/p2-git-86/92/product-commit.log`，SHA-256 `0d57df09ba5eae98281a866ccfcc641a195407b851cff10c0bdc749d65c78f6e`。文档归档不触发重复产品检查；最终交回HEAD另由文档绑定提交给出。

本票已合入 INT 并完成受影响验证，技术关闭（待用户接受）；未推送、未合 main，未进行原生 UI 或真实 Provider 验收。既有 91 迁移位于 41，92 追加为 42，两列及旧 schema 夹具均保留，详见 [集成验证](MERGER.md#迁移与合并验证)。
