# P1 Standards 受影响复审 · 8b14d6d6

- 仓库：`/Users/nineofour/.codex/worktrees/durio-p1-remaining/Durio-desktop`
- 候选 `8b14d6d6bca28faf7d25c4cecc238a8325b2ad7b`（产品提交 `8b15659e`），基线 `a9928e981c4473bd6d8e49eeab129ea818741d26`
- 材料：`git diff a9928e98 8b14d6d6 -- . ':!.scratch'`，15 个产品文件，+567／-113。全部按 Git 对象静态阅读，没有运行测试、构建或 crapper。CRAP 数值引用交付记录 `.scratch/checks/review-fix-a9928e98/quality/crapper.txt`（8b14d6d6 中）。
- 依据：`AGENTS.md`、`docs/agents/testing.md`／`domain.md`、`GLOSSARY.md`、用户全局偏好、ub-mode、上一轮报告 `review-a9928e98/STANDARDS.md`、修复说明 `deliveries/review-fix-a9928e98-2026-11-09/README.md`。
- 行号以 8b14d6d6 为准。

## 结论

上一轮 6 项确定问题（D1、D2、S1–S4）都已解决。`RollingLog::write` 的 CRAP 从 11 降到 5.0（CC 5，覆盖 100%）。修复没有引入新的确定缺陷或违背，**确定问题为 0**。另有 6 项可选 smell，都是 P3，不阻塞。

## 一、上一轮问题核对

| 项 | 状态 | 依据 |
| --- | --- | --- |
| D1 结果未记下的文件树操作按字面路径推断 | **已解决**（剩余窗口已在交付中声明） | `store/review.rs:398-416` `intended` 改用执行侧同一个 `project_files::real_dir`（`project_files.rs:288`，`inside` 在 `:208` 调用），对象本身不跟随链接，与 `existing`／`place` 的口径一致。所在目录解析不了时回退为整根（`:416`），在 `Writers::origin`（`review.rs:121-137`）的子树匹配下变成 `Mixed`，方向保守。回归用例 `restore/tests/provenance.rs` 的别名新建与目录已消失两项，都测的是恢复行为。剩余窗口：从操作到复审之间别名被改指到另一个**存在**的目录，仍会解析到错误位置。这需要「记录失败」和「别名被改指」两个条件同时成立，交付 README 的「限制与未决」已经写明，不计为缺陷。 |
| D2 写入范围依赖脱敏目标和字面动作名 | **已解决**（按裁定口径） | 动作名收进 `file_tools::StepOp`（`file_tools.rs:25-75`），登记走 `StepOp::of(..).name()`（`run_manager/files.rs:223`），读回走 `StepOp::parse`（`store/review.rs:350`）。认不出的动作和 NULL 动作都落入 `_ => return None`（整根），fail-open 改成了 fail-safe。目标改由 `recorded_target`（`file_tools.rs:129-139`）登记：真实路径含已知秘密时、遇到悬空链接时、真实位置读不到时，都不登记，范围按整根算，与裁定一致。 |
| S1 base_url 反复解析、靠 expect | **已解决** | 新增 `model_service::Endpoint`（`model_service.rs:37-76`），字段私有，只能经 `parse` 构造。解析点都在边界上：设置保存 `check_base_url`（`model_settings.rs:220-236`）、设置读出 `from_settings`（`model_service.rs:561`）、开发接缝 `from_env`（`:616`）／`environment_credential`（`:194`）、已存旧地址 `same_purpose_as`（`:73-75`）。`Upstream.endpoint` 已类型化，原来两处 `expect` 都已删除（`model_settings.rs:113`、`relay.rs:850`）。无法解析的地址在选用时判为不可用，符合裁定。 |
| S2 前端防御性检查 | **已解决** | `reviewView.ts:92-95` 已删除 `renameSource?.path !== change.from` 分支。 |
| S3 日志清理遇错中止 | **已解决** | `diagnostics.rs:183-200` 逐个文件处理，失败后继续，最后返回第一个错误。用例 `a_file_pruning_cannot_handle_does_not_stop_the_other_archives` 用的是符号链接归档，原有「不跟随、不替换」的语义保持不变。 |
| S4 术语缺口 | **已解决**（实质） | `GLOSSARY.md:175-185` 新增「Agent 写入范围」「范围外改动」「混合来源」三条，名称与协议 `OutsideAgentReach`／`MixedSource` 及界面文案对得上，格式与相邻条目一致。流程上没有经过 domain-modeling（`docs/agents/domain.md` 写的是「交由 domain-modeling 梳理」），交付 README 已说明理由。条目内容已经由实现和复审确定，所以只记作流程偏离，不计为缺陷。 |
| CRAP `RollingLog::write` | **已降到 10 以下** | 拆出 `open_with_room`（`diagnostics.rs:144-152`）和 `sync`（`:155-163`）。crapper：`write` 5.0、`open_with_room` 5.0、`sync` 3.0。新增用例 `a_record_that_would_overflow_the_log_rotates_it_first` 覆盖了轮转分支。本次改动的函数最高为 8.0（`exact_targets`、`ModelConfig::persist`），都低于 10。 |

## 二、确定问题

无。

各修复点的边界情况核对如下，都没有形成缺陷：
- `exact_targets`：写入目标在根外、写入缺目标、NULL 动作、未知动作，四种情况都返回整根，与旧语义一致或更保守。
- `intended`：顶层路径的 `parent()` 是 `""`，`real_dir(root, "")` 解析为根本身，结果正确。`relative`／`single_name` 没有校验的非法记录，执行侧根本不会执行，只会多出不匹配的或更宽的用户写入，方向保守。
- `user_saves` 的 `json_extract(outcome,'$.outcome') = 'writeFailed'`：store 层按 JSON tag 字面量过滤是仓库的既有写法（例如 `store/restore.rs:176`、`verification/decisions.rs:178`），不算违背。
- `maintain_retention` 前移到 `launch_claimed`（`host.rs:177`）后，生产入口只有一个调用点，`start_in_account` 中的调用已删除，不会重复。

## 三、可选 smell（不阻塞，均 P3）

| # | Smell | 位置 | 说明与建议 |
| --- | --- | --- | --- |
| N1 | Divergent Change／Feature Envy（层次） | `store/review.rs:22,399-416`；`project_files.rs:288` | 存储层在读查询时调用 `canonicalize` 访问磁盘，还反向依赖 `project_files`。复审时的磁盘状态会改变历史记录的解读，这正是 D1 剩余窗口的来源。上一轮 O4 的建议是：登记意图时记下执行侧已解析的真实路径，读回时不再解析。本轮选择在读回时解析，是一个已知取舍。 |
| N2 | Duplicated Code（编译器不检查的并行列表） | `file_tools.rs:35-42` 的 `StepOp::ALL`，对照 `name`（`:53-62`） | `of`／`name` 的 match 都是穷尽的，`ALL` 不是。新增变体时如果漏加 `ALL`，`parse` 就认不出这个动作。好在后果是整根（安全方向），所以只算 smell。可以改成 `parse` 内直接 match 字符串，或让测试遍历变体。 |
| N3 | 职责混合 | `file_tools.rs:129-139` `recorded_target(path, &Redactor)` | 路径解析模块现在要接收脱敏器，在同一个函数里同时做「真实落点」和「秘密策略」两种判断。可以让调用方 `begin_step`（`run_manager/files.rs:218-219`）做秘密判断，`file_tools` 只回答真实位置。 |
| N4 | Duplicated Code（重复报告） | `diagnostics.rs:195` 与 `:76` | `prune` 对每个失败文件打一次日志，又把第一个错误返回给唯一的调用方 `retain_recent`，后者再打一次。同一个失败会出现两行日志。可以只在一处报告。 |
| N5 | Mysterious Name（同名类型） | `model_service.rs:37` `Endpoint` 与 `instance.rs:36` 私有 `Endpoint`（控制套接字） | crate 内有两个含义不同的 `Endpoint`。`model_service::Endpoint` 是公开类型，可以考虑改成 `UpstreamEndpoint` 这类更具体的名称。 |
| N6 | Data Clumps／注释过期 | `model_settings.rs:194` 返回 `(ModelSettings, Endpoint)`；`store/review.rs:5` | `validate` 的结果同时带着 `settings.base_url` 字符串和由它解析出的 `Endpoint`，同一个事实有两份表示，目前由同一行 trim 保证一致。另外，模块头注释仍写着用户保存「只读实际写入了内容的那些」，与 `user_saves`（`:211-218`，包含结果未知和 `writeFailed`）不符，属于小的文档漂移。 |

上一轮的 O1–O8 按指令没有改动，不再重复列出。测试入口 `Host::start`／`start_with_home`（`host.rs:205,218`，`#[cfg(test)]`）各自补调 `maintain_retention`，属于测试侧的重复，不影响生产路径。

## 四、计数

- 上一轮确定问题：6/6 已解决；CRAP `RollingLog::write` 11 → 5.0
- 新的确定问题：P1 0，P2 0，P3 0
- 可选 smell：6 项（N1–N6，均 P3）
