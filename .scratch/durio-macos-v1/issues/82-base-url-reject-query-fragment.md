# 82：模型服务地址保存时拒绝带查询串或片段的 base URL

ID: 82
Type: task
Status: ready-for-agent
State: closed
Resolution: completed（2026-11-10 并入集成分支 `codex/p1-followups-77-83` 合并提交 `fbfd9bbf`，`pnpm check` PASS，两项验收有证据，按用户裁定方案 1 本地关闭）
Assignee: none
Blocked by: none
Parent: 47
Stage: P1
GitHub: none
GitHub last known: not-created
Sync: pending（2026-11-10 本地新建，远端恢复后创建真实映射；追加 2026-11-10 用户裁定评论、实施记录、合并记录与 Closeout record：并入集成分支后本地关闭）
Updated: 2026-11-10（并入集成分支 `fbfd9bbf`，本地 closed／completed）

父规格：[47：P1 创建并运行](47-p1-create-and-run.md)。沿用其范围、领域契约、验证规则与授权边界；编号为本地编号。本票是 P1 阶段判定后的跟进小修，不阻塞 47／76 的阶段判定与接受；修复产生新产品候选时，按 74／76 既有流程重新签名并做必要原生复核。

**What to build:** `check_base_url` 在保存设置时拒绝含 `?` 查询串或 `#` 片段的地址并给出可操作原因；`Endpoint::target` 的拼接只对无查询串与片段的地址成立。

**来源：** Spec 复审 #2：`Endpoint::parse` 保留查询串与片段，`target()` 直接拼路径，`?k=1` 会得到 `/v1?k=1/responses`；用途与目标同源，「用途相同⇒目标相同」不变量仍成立，缺口是边界校验（[SPEC](../deliveries/p1-coordinator/review-048ea270-20261110/SPEC.md)、[处置](../deliveries/p1-coordinator/review-048ea270-20261110/README.md)）。票 70:205。

## Acceptance criteria

- [ ] 带查询串或片段的地址在保存时被拒绝，错误落在 BaseUrl 字段并说明原因；已存设置不受影响。
- [ ] 用途与目标仍由同一次解析得出，既有大小写、默认端口、IDN、尾斜杠用例保留。

## Scope and verification

按 ub-mode 与 [docs/agents/testing.md](../../../docs/agents/testing.md)：先取得真实 RED，再做最小实现；复用既有用例，不设测试数量配额。涉及界面的项以 WebKit 布局夹具或签名 A 原生复核为证据，普通浏览器不替代。

## Comments

- 2026-11-10：协调者按用户裁定「都按你建议」新建。来源为候选 048ea270 的两轴复审与原生复核观察（[处置记录](../deliveries/p1-coordinator/review-048ea270-20261110/README.md)）。未认领、未实施；未推送、未写 GitHub。

- 2026-11-10：用户裁定采用方案 1：「已存设置不受影响」指被拒的那次保存不改动已存修订。拒绝留在 `Endpoint::parse`，不迁移旧修订。本票之前存下的带查询串或片段的修订会被报告为地址无效，新 Run 不选用它；设置页仍能读出它，改成合法地址后可用。旧凭证的已存地址是这类地址时，`same_purpose_as` 返回否，属于预期的保守结果：改正地址时须重新提交凭证，不把旧凭证转给新用途。
- 2026-11-10（集成 code-review，协调者裁定）：「既有 IDN 用例保留」——仓库从无 IDN 用例（两名 reviewer 核实），该子句无可保留对象，不新增。
- 2026-11-10（评审修复 F4，分支 `codex/p1-fu-review`）：`GLOSSARY.md`「上游端点」补一句「带查询串（`?`）或片段（`#`）的地址不构成上游端点，保存时拒绝」，与 `model_service.rs` 中 `Endpoint` 的注释及上方用户裁定一致。

## 实施记录（2026-11-10）

分支 `codex/p1-fu-82`（起点 `codex/p1-followups-77-83`）。

**做了什么：** `Endpoint::parse` 遇到查询串或片段（含空的 `?`、`#`）直接报错：「不能带查询串（?）或片段（#）；请求路径会接在地址之后」。这样 `Endpoint` 本身表示不了这类地址，`target()` 的「端点＋路径」拼接对所有能构造出的端点都成立，不另加兜底。`check_base_url` 沿用既有的 `不是有效的地址：{e}` 映射，错误落在 `BaseUrl` 字段；保存在写钥匙串与核心库之前被拒，`nothing_changed` 核对已存设置与凭证不变。

**证据（`.scratch/checks/`）：**

- RED `fu-82-query-red/`：`invalid_settings_are_refused_with_the_field_and_nothing_is_written` 新增 `…/v1?k=1`、`…/v1?`、`…/v1#` 三例，失败原因为 `?k=1` 被保存（`expected the settings to be refused: Saved {…}`）。
- GREEN `fu-82-query-green/`：PASS。
- 变异 `fu-82-query-mutant-and/` + `fu-82-compare-and-report.json`：`||`→`&&` KILLED（该函数唯一的 mutator 变异点；mutator 读不到本次覆盖率、把它报为 uncovered，所以手工施加）。

**度量：** crapper（覆盖率取自 `cargo llvm-cov -p durio-desktop -- model_settings:: model_service::`）：`Endpoint::parse` CC 4／100%／CRAP 4，`check_base_url` 7／100%／7，`validate` 5／100%／5。dryer：这两个文件没有重复候选。

**验收项：**

- 带查询串或片段的地址在保存时被拒、错误落在 BaseUrl 并说明原因、已存设置不受影响：通过（上方 RED／GREEN；同一用例核对未写入）。界面上展示字段错误走的是既有路径，没有改动，未另做原生复核。
- 用途与目标仍由同一次解析得出，既有用例保留：通过。`purpose()`／`target()` 未改；`saving_without_a_credential_keeps_the_one_already_in_the_keychain` 里的大小写、默认端口、尾斜杠用例原样保留并通过（`pnpm check`）。仓库里没有单独的 IDN 用例，本票没有新增。

**附带影响（请协调者知悉）：** 读出路径同样经过 `Endpoint::parse`。如果某个已存修订或 `DURIO_MODEL_BASE_URL` 带查询串或片段，现在会被报告为「地址无效」、服务不可用，不再发往拼错的 `/v1?k=1/responses`。旧凭证的已存地址带查询串时，`same_purpose_as` 判为不同用途。

**补充（用户裁定方案 1 后）：** 读取路径特征测试 `a_revision_saved_with_a_query_is_unusable_but_can_be_read_and_corrected`，证据在 `.scratch/checks/fu-82-legacy-characterization/`。它第一次写好就通过了，所以 RED 不适用。原因是设置读取（`ModelConfig::view`）直接从核心库读出原文，不解析地址；只有选用服务（`select` → `from_settings`）解析，并报「设置修订 N 的地址无效」；保存也只核对新提交的设置。测试的步骤：经 `CoreStore::save_model_settings` 存一条带 `?k=1` 的修订，钥匙串放一条旧格式凭证；设置读出原样，服务不可用且原因含「地址无效」；不带凭证改正地址时被拒在 Credential 字段（即上面说的 `same_purpose_as` 保守结果）；带凭证改正后保存成功，服务就绪。

## 合并记录（2026-11-10）

- 来源：`codex/p1-fu-82` HEAD `1d0c535e7`（含测试提交 `e0320fdcd` 读取路径特征用例、`73d33a9c6` 裁定与特征记录，及并入集成分支的合并）。
- 合并提交：`fbfd9bbf`（`--no-ff` 并入 `codex/p1-followups-77-83`，第一父 `16f3d45a1`），无冲突。
- `pnpm check`：经 `scripts/agent-checks/heavy.sh` 由合并提交的 pre-commit 运行于合并后的树，PASS——Rust 1129 passed／0 failed／26 ignored（较 79 合并后多 1 个，即新增的特征用例），desktop 429／0，gateway 48／0，scripts 145／0，文档 PASS（[日志](../../checks/merge-82-1d0c535/pnpm-check.log)）。

## Closeout record（2026-11-10，并入集成分支后本地关闭）

按用户裁定方案 1：「已存设置不受影响」指被拒的那次保存不改动已存修订；拒绝留在 `Endpoint::parse`，不迁移旧修订；`same_purpose_as` 对带查询串的旧地址返回否是预期的保守结果。

| 验收项                                                                                | 结论 | 证据                                                                                                                                                                                                                                                                                                                                                                                                                                                                                      |
| ------------------------------------------------------------------------------------- | ---- | ----------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| 带查询串或片段的地址在保存时被拒绝，错误落在 BaseUrl 字段并说明原因；已存设置不受影响 | 通过 | RED [`fu-82-query-red`](../../checks/fu-82-query-red/)（`?k=1` 被保存）；GREEN [`fu-82-query-green`](../../checks/fu-82-query-green/)，同一用例以 `nothing_changed` 核对设置与凭证未写入；变异 `\|\|`→`&&` KILLED（[`fu-82-query-mutant-and`](../../checks/fu-82-query-mutant-and/)、`fu-82-compare-and-report.json`）；读取路径特征 [`fu-82-legacy-characterization`](../../checks/fu-82-legacy-characterization/)（旧修订可读出、服务报地址无效、改正后可用）；合并后 `pnpm check` PASS |
| 用途与目标仍由同一次解析得出，既有大小写、默认端口、IDN、尾斜杠用例保留               | 通过 | `purpose()`／`target()` 未改；既有大小写、默认端口、尾斜杠用例原样保留，合并后 `pnpm check` PASS；仓库原本无单独 IDN 用例，本票未新增                                                                                                                                                                                                                                                                                                                                                     |

未推送、未合 main、未写 GitHub。
