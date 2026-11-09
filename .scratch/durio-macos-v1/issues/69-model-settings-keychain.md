# 69：持久配置模型服务与 Keychain 凭证

ID: 69
Type: task
Status: ready-for-agent
State: closed
Resolution: completed（2026-11-09 K1 合成 Keychain A／B 完成后，INT `64397ee0` 逐项核对后本地关闭）
Assignee: none
Blocked by: 48, 49
Parent: 47
Stage: P1
GitHub: none
GitHub last known: not-created
Sync: pending（追加 2026-11-09 K1 结果评论与 K1 后关闭记录，保留原关闭、重开、修复、复审与最终记账历史；未同步远端）
Updated: 2026-11-09（K1 已授权并完成，5bdf4c00 当前候选补证 GREEN；逐项核对后本地关闭）
Implementation commits: e0708541, 5ddccae5, 2808c9c9；执行前准备 4f038a86, 7d948865；记录见本票最后一个 docs 提交；真实执行后修复 5fa5da57；修正口径变异修复 54b2a734；凭证用途修复 c1d5e72d

父规格：[47：P1 创建并运行](47-p1-create-and-run.md)。沿用其已确认范围、领域契约、验证规则与授权边界；编号为本地编号。

**What to build:** 完成单路径服务设置和命名凭证引用，支持双击启动后的配置读取，秘密仅由宿主解析。

**Blocked by:** [48：升级数据前自动快照](48-upgrade-snapshot.md)、[49：打开目录进入工作台](49-open-workspace.md)。

## Acceptance criteria

- [ ] 用户配置 OpenDesign Responses 的非秘密地址、model ID 和必要参数／命名凭证引用，保存后重开应用可读取，显示实际选用配置及可用／缺失状态。
- [ ] 凭证通过登录钥匙串平台接缝由宿主解析并注入，界面可查询状态、日志与 Trace 不暴露明文；Gateway、监督器和项目进程不获得真实秘密。
- [ ] 配置缺失、凭证读取拒绝、Keychain 不可用或敏感配置被拒时给出可诊断状态，不回落到别的凭证、账号或服务。
- [ ] 保留 P0 环境引用作为明确开发接缝，但它不能替代双击构建的设置与稳定 Keychain 验收；配置或引用变更不改写历史来源。
- [ ] 通过平台接缝与合成凭证验证保存、读取、缺失和拒绝；实际 Keychain 操作按对应授权进行，签名重建前后稳定性由 74 验证。

## Scope and verification

只交付 P1 单路径模型设置，不扩展多服务目录、账户管理或自动路由。

验证沿用[父规格的 Testing Decisions](47-p1-create-and-run.md#testing-decisions)与[18 行验收映射](47-p1-create-and-run.md#18-行验收映射)；本票通过只证明本切片，不自动宣告整个 P1 通过。领域依据：[票 15](15-model-services.md)、[票 21](21-macos-deployment.md)、[票 8](08-security-boundaries.md)、[票 19](19-storage.md)。以现行决议为准，原型与旧记录不覆盖父规格的收口顺序。

## Delivery record（2026-11-03，本地提交、未推送；待协调者整合核对）

实施者：Claude Code implementer 子 agent，worktree `/Users/nineofour/.codex/worktrees/durio-p1-t69/Durio-desktop`，分支 `codex/p1-69-model-settings-keychain`，基线 `ba8749dd`。测试只用合成凭证、内存凭证库替身（`FakeCredentials`）、临时数据区、真实 Gateway 与假上游进程；原生观察用隔离 HOME 的数据区，且不经过任何钥匙串读写。**未读写真实 Keychain，未调用任何真实模型**，未推送或写 GitHub；父票 47 未改。交付材料：[deliveries/69-model-settings-keychain](../deliveries/69-model-settings-keychain/README.md)。

**提交：** `e0708541`（④ 凭证库接缝）、`5ddccae5`（宿主：设置修订、启动选用、保存校验、Run 凭证来源、命令与协议）、`2808c9c9`（模型服务面板、Trace 凭证来源）。

### 实现

| 部分         | 内容                                                                                                                                                                                                                                                                                                                                                                                                             |
| ------------ | ---------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| ④ 凭证库接缝 | `durio_platform::CredentialStore`（按 service／账户名 `read`／`write`）与 `CredentialFailure`（`Missing`／`Denied{code}`／`Unavailable{code}`／`Failed{code}`／`NotText`，保留 OSStatus）；`login_keychain()`：file-based 登录钥匙串 generic password（`security-framework`，锁文件中已有，经 native-tls 引入），不设 data protection keychain（票 32）                                                          |
| 核心库       | 新增 **1 条迁移**（`-- 票 69：…`，`MIGRATIONS` 末尾）：`model_settings`（追加式修订：名称、地址、model ID、命名凭证引用、保存时间；无秘密列）与 `run.credential_source`（早于本迁移的 Run 为 NULL＝缺失，不补造）                                                                                                                                                                                                |
| 启动选用     | `model_service::select`：设置了任一 `DURIO_MODEL_*` 即选开发接缝（P0 原逻辑，不读钥匙串）；否则取最新修订，按 service `<identifier>.model-service`（`app.durio.desktop.dev.model-service`）＋引用名经接缝读凭证。缺失／拒绝／不可用／非文本／设置含凭证值／设置读不到分别给出可诊断原因，`ActiveModel::Unusable`，Run 不可派发；不改用另一来源、引用名、账号或服务。启动时选用一次；保存的新修订**下次启动生效** |
| 保存         | `model_settings::ModelConfig::save`：边界校验（名称非空；地址须 https，http 只限 localhost／127/8／::1，拒绝 userinfo；model ID 与凭证为单个记号；引用名 1–64 个 `[A-Za-z0-9._-]`）；新提交的凭证或钥匙串中该引用名下已有的凭证出现在任何非秘密字段即拒绝（`CarriesCredential`）；先写钥匙串再写核心库，钥匙串失败时什么都不变，核心库失败时报告 `credential_written`                                            |
| 查看         | `ModelSettingsView`：最新修订、其命名凭证此刻的状态（读取核对，值不交回）、本次启动实际选用、钥匙串 service 名                                                                                                                                                                                                                                                                                                   |
| Run          | `ProviderBinding.credential_source`：受理时实际使用的凭证来源描述（如「登录钥匙串 opendesign（设置修订 1）」）；设置变更不改写                                                                                                                                                                                                                                                                                   |
| 命令与界面   | Tauri 命令 `model_settings`、`save_model_settings`（`off_main` 阻塞线程池，五个阻塞命令共用）；「模型服务」面板（Gateway 与工具链之间）：实际选用、命名凭证状态、待重启提示、表单（凭证为密码框，空值不提交、保存后清除）；Run Trace 显示凭证来源或「缺失」                                                                                                                                                      |

### 验收逐项

| 验收条目                                                                                                                     | 结论                                               | 证据                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                               |
| ---------------------------------------------------------------------------------------------------------------------------- | -------------------------------------------------- | -------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| 1 配置非秘密地址、model ID、必要参数／命名凭证引用；保存后重开可读取；显示实际选用配置及可用／缺失状态                       | 已证明（合成凭证库）；真实钥匙串下的原生读回待授权 | `store::model_settings::tests::each_save_adds_a_revision_and_the_latest_reads_back_after_reopening`、`host::tests::a_launch_uses_the_saved_settings_with_their_credential_from_the_keychain_seam`（上次启动保存、本次经宿主入口选用修订 1）、`model_settings::tests::saving_puts_the_credential_in_the_keychain_and_only_its_reference_in_the_store`、`…the_view_reports_a_reference_the_keychain_cannot_give`、`…the_view_shows_the_selection_this_launch_made_next_to_a_later_revision`；前端 `checks/green-ts` 8 项；截图 69-01、69-04。「必要参数」：本路径只有协议固定为 openai-responses，未新增采样参数；参数规则与来源属票 70                                                                                                                                                              |
| 2 凭证经登录钥匙串平台接缝由宿主解析并注入；界面可查询状态；日志与 Trace 不暴露明文；Gateway、监督器、项目进程不获得真实秘密 | 已证明（合成凭证库＋真实 Gateway／中继／假上游）   | `run_manager::tests::a_credential_from_the_keychain_reaches_only_the_upstream_and_the_run_records_its_source`（上游 `authOk`、回显为 `[REDACTED]`、Gateway 原始帧与数据区全部文件无该值）；凭证只交给中继（`RelayDeps.upstream_credential`），监督器与项目进程环境不变（沿用 P0 `the_gateway_never_receives_the_upstream_credential_…` 等）；`…saving_puts_the_credential_in_the_keychain…` 核心库字节扫描；`desktop/run1-core-db-readback.txt`、`run2-secret-scan.txt`                                                                                                                                                                                                                                                                                                                            |
| 3 配置缺失、读取拒绝、Keychain 不可用或敏感配置被拒时可诊断，不回落                                                          | 已证明                                             | `model_service::tests::selection::a_credential_the_keychain_cannot_give_is_diagnosed_and_no_other_credential_is_tried`（另一引用名下有可用凭证也不取）、`…a_broken_development_seam_is_reported_and_the_saved_settings_are_not_used_instead`、`…saved_settings_that_carry_the_credential_are_refused_without_showing_it`、`…settings_that_cannot_be_read_leave_the_service_unusable`、`host::tests::a_launch_whose_keychain_credential_is_refused_blocks_runs_and_says_why`、`model_settings::tests::settings_that_carry_the_credential_*`、`…invalid_settings_are_refused_with_the_field_and_nothing_is_written`、`…a_failed_keychain_write_saves_nothing`、`…a_failed_store_write_keeps_the_settings_and_says_the_credential_was_written`；OSStatus 归类 `keychain::tests::*`；截图 69-02、69-03 |
| 4 保留 P0 环境引用作为明确开发接缝，不替代设置与稳定 Keychain 验收；配置或引用变更不改写历史来源                             | 已证明                                             | `…the_development_seam_is_chosen_explicitly_and_the_keychain_is_not_read`、P0 `model_service::tests::*` 原样通过；界面标为「开发接缝」（69-04），设置修订在不设变量的启动中使用；`store::model_settings::tests::a_run_keeps_the_credential_source_it_was_accepted_with_when_the_settings_change`、`…upgrading_a_store_from_before_model_settings_keeps_its_runs_without_a_credential_source`、修订追加不改写（`each_save_adds_a_revision…`）                                                                                                                                                                                                                                                                                                                                                       |
| 5 通过平台接缝与合成凭证验证保存、读取、缺失和拒绝；实际 Keychain 操作按授权进行；签名重建稳定性由 74 验证                   | 合成部分已证明；真实 Keychain **待授权**           | 上列用例；`crates/platform/tests/keychain.rs`（忽略的真实探测，须 `DURIO_KEYCHAIN_PROBE=authorized`）、`scripts/keychain-acceptance/`（A 接缝探测与 B 产品条目辅助脚本）与 `deliveries/69-model-settings-keychain/keychain-acceptance/README.md`（计划：对象、动作、影响、本轮创建标记、清理与停止条件）；未运行                                                                                                                                                                                                                                                                                                                                                                                                                                                                                   |

### RED→GREEN、检查与指标

- 平台归类 3 项 RED（`checks/red-platform-keychain`，桩一律 `Failed`）→ `green-platform-keychain`。
- 设置 23 项 RED（`checks/red-settings`，`select`／`carrying`／`credential_problem`、`ModelConfig::view`／`save`、核心库读写为 `todo!` 桩，失败原因为 `not yet implemented: 票 69`）→ `green-settings`。
- 启动与 e2e 3 项 RED（`checks/red-launch`，断言失败：宿主仍按「未配置」接线、Binding 未记来源）→ `green-launch`。
- 前端 8 项 RED（`checks/red-ts`，替身先断言宿主被调用，均为断言失败）→ `green-ts`。之后新增的拒绝后 `busy` 断言与引用名长度边界用例是杀变异，未另取 RED。
- `pnpm check`：三个产品提交的 pre-commit 均 PASS（`checks/pre-commit-platform.txt`、`-host`、`-ui`；最终 cargo 277 通过／8 忽略，desktop 79、gateway 24、fixtures 36）。最终代码提交 `2808c9c9` 的 hook 即最终一次 `pnpm check`。
- crapper：本票新增函数全部 < 10（`check_base_url` 10.0 → 拆出 `loopback` 后 7；`checks/crapper-rust-1.txt` → `-2.txt`；TS 最高 `pendingText` 8，`crapper-ts-2.txt`）。`LoginKeychain::read`／`write` 0% 覆盖（真实钥匙串未授权，CRAP 6／2）。
- dryer ≥ 0.8：消除 `check_model_id`／`check_secret`（合为 `check_token`）、面板 `Line`（复用 `ToolchainPanel.Line`）、五个阻塞命令（`off_main`）。剩余：`main.rs` 两个三行命令体（各取不同宿主字段，无可再抽）、`notSavedText` 与票 54 `changeText` 的「switch 返回文本」结构相似（不同数据）、`store/runs.rs:102` 与 `tools.rs` 为既有代码（`dryer-3.txt`）。
- mutator：Rust `model_settings.rs`、`store/model_settings.rs` 12 个位点全部报 KILLED；其中 190 行 `> → >=` 为误报（手工施加后测试仍过），补边界用例后 `checks/name-boundary-compare-2.json` KILLED（首次比较因环境说明不一致 INVALID，保留）。mutator 对 `model_service.rs`（match 分支）与 `keychain.rs` 无位点，这些分支由 RED 证据覆盖。TS 首轮 4 个存活（`mutator-ts-1.txt`）：补拒绝后 `busy` 断言、删去 `name ?? ''`；剩 2 个等价（修订号自 1 起 `?? → ||`；保存成功必带修订 `?. → .`，`mutator-ts-2.txt`）。

### 未覆盖、待授权与继续条件

- **待授权（真实 Keychain）**：`keychain-acceptance/README.md` A（接缝探测：`app.durio.desktop.dev.keychain-probe-69`／`durio-probe`，合成值，自建自删）与 B（产品路径：`app.durio.desktop.dev.model-service`／`durio-acceptance-69`，合成值，保存→重开→可用→本机假上游 `http://127.0.0.1:47069/v1` 闭环→删除；拒绝诊断不在本轮）。授权后执行并把结论补入本票；不涉及真实模型调用。执行前对象见下节。
- 签名重建前后 Keychain 不重弹属票 74；本票未使用签名身份。
- 保存的修订在下次启动生效；运行中切换配置、凭证轮换在下一次实际发送生效、停用／撤权、发送边界重验属票 70（见下）。
- 「Keychain 不可用」只由合成状态码覆盖，不锁定用户的登录钥匙串。
- 票 54 的 `store::tests::upgrading_a_store_from_before_the_toolchain_…` 用 `MIGRATIONS.len() - 1` 作「票 54 之前」，本票追加迁移后它实际从「票 69 之前」升级（仍通过、含义漂移）；未改他票用例，交协调者决定。

### 给票 70 的接口

- `model_service::select(&ModelSources, saved) -> Selected { active: ActiveModel, service: Result<Option<ModelService>, String> }`：目前启动时调用一次，`RunManager` 持有固定的 `ModelPath`（服务＋中继，中继持有凭证）。票 70 需把凭证读取移到发送边界（`ModelSources.credentials` 为 `Arc<dyn CredentialStore>`，可在中继里按 Binding 记录的引用名重读），并让新修订对后续 Run 生效。
- `CoreStore::model_settings()`／`save_model_settings()` 为追加式修订，`revision` 可作 Binding 冻结的配置版本；`ProviderBinding.credential_source` 已记受理时的来源描述（文本，未结构化修订号）。
- 新增共享协议类型：`ModelSettings`、`SavedModelSettings`、`CredentialProblem`、`CredentialState`、`ModelSource`、`ActiveModel`、`ModelSettingsView`、`ModelSettingsField`、`SaveModelSettings`、`NotSavedReason`；修改：`ProviderBinding` 增 `credential_source`。

### 执行前固定对象（2026-11-03，真实钥匙串验收 A／B 的执行前准备；未执行任何真实钥匙串读写）

本轮没有运行 `run-seam-probe.sh`、`product-item.sh`、被忽略的钥匙串测试，也没有在 app 中保存凭证。所有 `security` 分支都在假 `security` 上验证，没有对真实钥匙串运行任何查询。计划见 [keychain-acceptance/README.md](../deliveries/69-model-settings-keychain/keychain-acceptance/README.md)；固定对象的原始输出见同目录 `pinned-identities.txt`。

**登录钥匙串目标核对**：改动前，`login_keychain()` 用 `security-framework` 的 `PasswordOptions` 发起查询，只含 class、service、account，没有指定钥匙串。因此读取与覆盖走默认搜索列表，新建落入用户的默认钥匙串。没有设 data protection 标志，所以不会落入 data protection keychain，但目标并不限定于登录钥匙串。提交 `4f038a86` 已改为自建查询字典：

- 打开 `<passwd 主目录>/Library/Keychains/login.keychain-db`，主目录取自 passwd，不受 `HOME` 影响。
- 读取与覆盖只设 `kSecMatchSearchList = [该文件]`。
- 新建只设 `kSecUseKeychain = 该文件`。

测试 `keychain::tests::{a_read_looks_only_in_the_login_keychain_file, an_existing_item_is_updated_only_in_the_login_keychain_file, a_new_item_is_added_to_the_login_keychain_file}` 核对完整的键集合与钥匙串引用，钥匙串引用指向临时目录中不存在的文件。旧查询下这 3 项 RED（`checks/red-login-target`），改后 GREEN（`green-login-target`、`-2`）。另有 `the_login_keychain_is_the_login_file_in_the_account_keychain_folder`、`only_success_is_ok_and_any_other_status_is_classified` 两项。被忽略的探测测试的改动：

- 以独立的 `ItemSearchOptions.keychains([登录钥匙串])` 确认新项在该文件中。
- 只有在「接缝读到 Missing、新建成功、独立确认」之后才会在失败时删除。
- 断言与输出不打印值。

**脚本修正**（提交 `7d948865`）：两个脚本从交付目录移到 `scripts/keychain-acceptance/`。

- 只有「退出码 44＋stderr 恰为 `…The specified item could not be found in the keychain.`」算明确不存在。拒绝、不可用、解锁失败与未知错误都以退出码 6 停止，`security` 的 stdout、stderr 与退出码原样保存。
- `security` 调用显式传入登录钥匙串路径，从不加 `-g`／`-w`。
- A 先核对二进制 SHA-256 才运行；结束后查询，并 grep 合成值。
- B 用本轮目录标记：`precheck-missing`（UTC 时间）、`created-confirmed`（条目在登录钥匙串文件中，且 `cdat` 不早于前置检查）、`cleanup-confirmed`。删除只在确认本轮新建后执行一次，不重试。

合成测试 `scripts/keychain-acceptance/keychain-acceptance.test.mjs` 回放以下结果：44 明确不存在、-25293、-128、-25308、解锁失败、未知、「钥匙串不存在」也报 44、44 但没有 stderr。测试随 `pnpm test:fixtures` 运行；旧脚本下 42 项 RED，修正后 45 项 GREEN（`checks/red-keychain-scripts`、`green-keychain-scripts`）。RED 前只把 `/usr/bin/security` 改为可注入的 `DURIO_SECURITY`（默认不变）；同时用假 `HOME/.cargo/env` 与假 `cargo`，防止旧脚本运行真实探测。其中 B 的 `precheck`／`verify-created` 在旧脚本下以用法错误 64 失败，相当于未实现的桩，不是行为断言失败。

**假上游固定端口**：`serve.mjs` 新增 `DURIO_FAKE_UPSTREAM_PORT`，端口被占用时以 `EADDRINUSE` 退出，不换端口。`scripts/fake-upstream/serve.test.mjs` 的 2 项先 RED，改后 GREEN（`checks/red-fake-port`、`green-fake-port`、`-2`）。B 的端口固定为 **47069**，地址只用 `http://127.0.0.1:47069/v1`；计划中已删去「或任意 https 地址」。

**质量**：

- crapper：`keychain.rs` 各函数 ≤ 6（`checks/crapper-kc-rust-2.txt`）。`read`、`write`、`copy_data`、`add_or_update`、`login_keychain`、`status` 只在真实钥匙串路径上运行，覆盖为 0，因此拆分到 CC 2。`fake-model.mjs` 的 `startFakeModel` 在 HEAD 已是 CRAP 10.0（`crapper-kc-js-baseline.txt`）；拆出 `serve`／`listen` 后降为 8.0（`crapper-kc-js-5.txt`）。
- dryer ≥ 0.8：无候选（`dryer-kc.txt`）。dryer 不分析 shell，两个脚本中约 12 行的查询函数相似；按要求保持为两个独立脚本。
- mutator 对 `keychain.rs` 报 3 个 KILLED，手工逐个施加后，只有 `status` 的 `== → !=` 真被杀死。`add_or_update` 的重复项分支和 `login_keychain` 取不到主目录时的状态码在合成测试中存活，属于误报（`mutator-kc-rust-manual.txt`）：前者由 A 的覆盖步骤在真实钥匙串上验证，后者需要 passwd 失败才能触发。`fake-model.mjs` 的 2 个位点经手工核对，确由 https 中继用例杀死（`mutator-kc-js-manual.txt`）。
- pre-commit `pnpm check`：`4f038a86` PASS。此前一次尝试因后台 shell 未加载 cargo 而失败，提交未生成。`7d948865` PASS。此前一次尝试因临时移出再拷回后脚本丢了可执行位，fixtures 45 项失败，提交未生成。见 `checks/pre-commit-kc/`。两次均未遇到 gateway 偶发失败。

| 对象                                                                    | 路径                                            | SHA-256                                                            | 签名（`codesign -dvvv`）                                                                                             |
| ----------------------------------------------------------------------- | ----------------------------------------------- | ------------------------------------------------------------------ | -------------------------------------------------------------------------------------------------------------------- |
| 构建与脚本所在提交                                                      | `7d948865ae1d61d55d8b181eabbfb698ad08206b`      | —                                                                  | —                                                                                                                    |
| A 测试二进制（`cargo test -p durio-platform --test keychain --no-run`） | `target/debug/deps/keychain-643df1256a011389`   | `7f9d25d464e71f5473df5028a378acac7082fafa0aa4a5fcdf0723423ce0efec` | Identifier `keychain-643df1256a011389`；adhoc、linker-signed；CDHash `812c7dc557a7af09d78d043eb7f57a79561f6ccc`      |
| B debug 宿主（`desktop-check.sh build`，custom-protocol）               | `target/debug/durio-desktop`                    | `c40afcd118eaaa6a9b0d39bbc7143ffd17a7311bf1b18e98b062dfaf2e6b0ec3` | Identifier `durio_desktop-ad7ceba97c41319f`；adhoc、linker-signed；CDHash `53c3c31dd70a1040824bcc3f256fb39bd3943c9c` |
| B 监督器（辅助，不访问钥匙串）                                          | `target/debug/durio-supervisor`                 | `83ca43b3bfe03807d6468a40a827e91b8af11dce6ea09944bd1c05774b33e97e` | —                                                                                                                    |
| 计划                                                                    | `.scratch/…/keychain-acceptance/README.md`      | `f47db8633ebbf2ec73bbbb3bcc89b64f0e5081203233b321d9e9df7cd664d4eb` | —                                                                                                                    |
| A 脚本                                                                  | `scripts/keychain-acceptance/run-seam-probe.sh` | `d13ae0bbd5abae5897de2a8b6cdd0523cf9a842d771a1364497211ceaac60549` | —                                                                                                                    |
| B 脚本                                                                  | `scripts/keychain-acceptance/product-item.sh`   | `2293c2d0bca6022021bb8e5747bbe9f02ca19f1421f068a671b4d369fdc94d44` | —                                                                                                                    |

worktree：`/Users/nineofour/.codex/worktrees/durio-p1-t69/Durio-desktop`。记下本节的 docs 提交只改 `.scratch/`，所以执行时 `HEAD` 为该 docs 提交，其代码树与 `7d948865` 相同。任何重建（包括合并后 `pnpm check` 重编）都会覆盖上面两个二进制，SHA-256 或 CDHash 可能随之改变。不符时 A 脚本自动停止，B 按计划第 1 步停止；须重新固定并更新本节后才能执行。

### 真实执行（2026-11-04，用户授权）

协调者在用户授权下，按[计划](../deliveries/69-model-settings-keychain/keychain-acceptance/README.md)和上节固定对象执行了 A 与 B。本节依据证据目录与协调者告知的事实记入。记录本节的 implementer 没有执行任何真实钥匙串操作。两个证据目录原样入库，未改动任何文件。

**A 接缝探测：通过**。证据：`keychain-acceptance/runs/A-20261104T115055Z/`。用户要求原样记入，不重跑。

- 固定对象：`identity.txt` 记录测试二进制 `target/debug/deps/keychain-643df1256a011389`，SHA-256 为 `7f9d25d4…0efec`，与固定值一致。`security` 为 `/usr/bin/security`，登录钥匙串为 `/Users/nineofour/Library/Keychains/login.keychain-db`。
- 前置与事后查询：`precheck.exit.txt`、`postcheck.exit.txt` 均为 44，stderr 恰为规定文本，stdout 为空。
- 测试二进制：`probe.exit.txt` 为 0，`probe.stderr.txt` 为空。`probe.stdout.txt` 依次有 `LOGIN_KEYCHAIN /Users/nineofour/Library/Keychains/login.keychain-db`、`CREATED …/durio-probe`、`DELETED …/durio-probe`，结果 `1 passed`。
- 清理与脱敏：`cleanup.txt` 为 `confirmed-missing`，`redaction.txt` 为「输出中没有合成值」，脚本退出 0。协调者告知执行中没有出现钥匙串授权或解锁对话框。
- 证明范围（计划 A 表「证明范围」）：④ 接缝在真实 SecItem API 与登录钥匙串文件上的新建、覆盖（含重复项改为 update 的路径）、读回与 `Missing` 归类。不证明产品签名身份下的 ACL 行为，这属于票 74。

**B 产品路径：在第 2 步停止，未完成**。证据：`keychain-acceptance/runs/B-20261104T115536Z/keychain/`。

- 第 1 步核对通过后（协调者告知），执行第 2 步 `product-item.sh precheck`。查询结果为明确不存在：`precheck.exit.txt` 为 44，stderr 为规定文本，stdout 为空。脚本随后写下 `precheck-missing`（`20261104115536`）。
- 脚本接着在第 56 行 `echo "明确不存在：$service / $account（$keychain）"` 以退出码 1 结束。原因是 `/bin/sh`（macOS 的 bash 3.2）在 UTF-8 locale 下，把紧跟 `$account` 的全角「（」的首字节并入了变量名，`set -u` 报 `account�: unbound variable`。退出码 1 不在计划的退出码表中。该 stderr 只出现在执行终端，没有写入本轮目录；`stop()` 没有被调用，所以也没有 `stopped.txt`。按停止规则，没有进入第 3 步。
- 合成测试没有发现这个缺陷，因为测试启动脚本时的环境不含 `LANG`，相当于 C locale。在 C locale 下，多字节字符不会并入变量名。
- 未产生副作用（协调者告知）：没有 seed，没有启动 durio 与假上游，没有建 `/private/tmp/durio-t69-b`。产品条目 `app.durio.desktop.dev.model-service`／`durio-acceptance-69` 事后只读查询，结果为明确不存在；该查询的输出没有存入本轮目录。2026-11-04 implementer 只读复核：`/private/tmp/durio-t69-b` 不存在，127.0.0.1:47069 没有监听，没有 `durio-desktop` 进程。钥匙串中没有本轮新建的条目，无需清理。
- B 的证明范围仍未取得。该本轮目录已有 `precheck-missing`，不得复用。修复、计划附记与重新固定的对象由后续提交记入。

### B 停止后的脚本修复与计划附记（2026-11-04；未执行任何真实钥匙串操作）

- **回归测试先行**：`keychain-acceptance.test.mjs` 新增 17 项。第 1 项断言两个脚本的 shebang 为 `#!/bin/sh`；其余 16 项在 `LANG=C` 与 `LANG=en_US.UTF-8` 两种 locale 下各跑一遍，覆盖每条「全角标点紧邻变量」的输出路径：`product-item.sh` 的 precheck 明确不存在（0）、登录钥匙串文件不存在（5）、`verify-created` 缺标记（9）、确认新建（0）、创建早于前置检查（7）、`delete` 成功（0）及重复删除（9）；`run-seam-probe.sh` 的完整通过（0）与登录钥匙串文件不存在（5）。前置步骤在默认环境下完成，只有被测的那一步换 locale。测试断言计划表中的退出码，以及完整的输出文本。
- **RED**（`checks/red-keychain-scripts-locale`，`TEST_FAILED`）：UTF-8 下 precheck 与 `verify-created` 两项失败，报错分别为 `product-item.sh: line 56: account�: unbound variable` 和 `line 70: …`，与真实执行 B 的报错相同。其余 15 项通过：C locale 下无此问题；`$1：` 是位置参数，不会吸收后续字节；其余变量后面不是非 ASCII 字符。
- **最小修复**（提交 `5fa5da57`）：第 56、70 行改为 `${account}`、`${keychain}`。两个脚本中没有其他命名变量紧跟非 ASCII 字符（`grep -nE '\$[A-Za-z_][A-Za-z_0-9]*[^ -~]'` 无结果）。`run-seam-probe.sh` 未改。判定逻辑、退出码与匹配文本不变。**GREEN**：`checks/green-keychain-scripts-locale`，62 项通过。
- **pre-commit**：`5fa5da57` 的 `pnpm check` PASS（cargo desktop 294 通过／7 忽略；fixtures 100 通过），见 `checks/pre-commit-kc/pre-commit-kc-scripts-locale.txt`。记录提交 `2e30d085` 的文档检查 PASS，见 `pre-commit-real-run-record.txt`。
- **指标**：crapper、mutator 不分析 shell 脚本，测试文件也不在度量范围内，所以本次修复不适用；dryer 不需要。修复只给变量名加花括号，没有新增分支。
- **计划附记**：`keychain-acceptance/README.md` 末尾追加「附记（2026-11-04）」。附记写明 A 已完成、B 的停止与修复，以及原固定值不再适用于 B，新值见 `pinned-identities-2.txt`。B 的下一次执行须使用新的 `runs/B-<UTC>` 目录，旧 B 目录原样保留、不复用。A、B 的步骤、对象与停止规则不变。

### 重新固定的对象（2026-11-04；B 的下一次执行用；未执行任何真实钥匙串操作）

修复后，在工作区干净的构建提交 `9327dc6da2d3ee28b8d7bec8274adbdeee405655` 上，按计划的构建方式重建：先执行 `desktop-check.sh build`（前端 build、`durio-supervisor`、`durio-desktop --features tauri/custom-protocol`），再执行 `cargo test -p durio-platform --test keychain --no-run`。两者均退出 0，日志见 `checks/pre-commit-kc/build-b-2.txt`。原始输出见 [keychain-acceptance/pinned-identities-2.txt](../deliveries/69-model-settings-keychain/keychain-acceptance/pinned-identities-2.txt)；`pinned-identities.txt` 与上文「执行前固定对象」保留不改，但不再适用于 B。

| 对象                                                                    | 路径                                            | SHA-256                                                            | 签名（`codesign -dvvv`）                                                                                             |
| ----------------------------------------------------------------------- | ----------------------------------------------- | ------------------------------------------------------------------ | -------------------------------------------------------------------------------------------------------------------- |
| 构建提交                                                                | `9327dc6da2d3ee28b8d7bec8274adbdeee405655`      | —                                                                  | —                                                                                                                    |
| A 测试二进制（`cargo test -p durio-platform --test keychain --no-run`） | `target/debug/deps/keychain-643df1256a011389`   | `7f9d25d464e71f5473df5028a378acac7082fafa0aa4a5fcdf0723423ce0efec` | Identifier `keychain-643df1256a011389`；adhoc、linker-signed；CDHash `812c7dc557a7af09d78d043eb7f57a79561f6ccc`      |
| B debug 宿主（`desktop-check.sh build`，custom-protocol）               | `target/debug/durio-desktop`                    | `9f98e000d406ff618d47c385cc9fa3627ce28678893ef4dbbc64967e4ed314f6` | Identifier `durio_desktop-ad7ceba97c41319f`；adhoc、linker-signed；CDHash `2ae0802e362d53fe2d20c43c2af2d09826c3fba1` |
| B 监督器（辅助，不访问钥匙串）                                          | `target/debug/durio-supervisor`                 | `83ca43b3bfe03807d6468a40a827e91b8af11dce6ea09944bd1c05774b33e97e` | CDHash `8cf87bd9c6f90af3911f848c1dd05aeceed2c877`                                                                    |
| 计划（含附记）                                                          | `.scratch/…/keychain-acceptance/README.md`      | `40484bf09539639d1c6274591e425f72dc87aaa215f6caeaf153f5079aa2e451` | —                                                                                                                    |
| A 脚本（未改）                                                          | `scripts/keychain-acceptance/run-seam-probe.sh` | `d13ae0bbd5abae5897de2a8b6cdd0523cf9a842d771a1364497211ceaac60549` | —                                                                                                                    |
| B 脚本（`5fa5da57` 修复后）                                             | `scripts/keychain-acceptance/product-item.sh`   | `5c5fdfdfd13dfa00a9bf414680cf1acdfeedef7c62d623f1f4a0bda69e9fd68f` | —                                                                                                                    |

与 2026-11-03 的固定值相比，A 测试二进制与监督器未变；`durio-desktop` 的 SHA-256 与 CDHash 都已改变，B 脚本与计划的 SHA-256 也已改变。记下本节的提交只改 `.scratch/`，因此执行时的 `HEAD` 是该提交，其代码树与构建提交相同。之后任何重建都会覆盖上述二进制，包括 pre-commit 中的 `pnpm check` 与合并后的重编。若哈希不符，A 脚本会自动停止，B 按计划第 1 步停止；须再次重新固定后才能执行。

### B 第二、三轮执行（2026-11-04／05，用户授权；协调者执行）

三轮各用单独的 `runs/B-<UTC>` 目录，前一轮证据原样保留。第二、三轮的执行 HEAD 都是 `60a6a52b`，按 `pinned-identities-2.txt` 与计划 SHA-256 `40484bf0…2e451` 逐项核对，全部一致。

**第二轮：在第 4 步停止，无副作用**。证据：`keychain-acceptance/runs/B-20261104T155620Z/`。

- 第 1–3 步通过：precheck 退出 0（查询退出 44，明确不存在），seed 通过，宿主哈希未变。
- 第 4 步，假上游输出就绪行 `{"port":47069}` 后，读到 stdin EOF 正常退出。原因是协调者把 stdin 接到了 `/dev/null`，属于操作失误，不是脚本或产品缺陷。按「进程退出即停止」处理，没有重试。
- 没有 launch，没有发请求，没有建条目（只读复查为 44）。`/private/tmp/durio-t69-b` 保留。

**第三轮：通过**。证据：`keychain-acceptance/runs/B-20261104T162431Z/`。BASE 为 `/private/tmp/durio-t69-b-3`，执行前确认不存在。

- 第 1–7 步通过：
  - precheck 退出 0，seed 退出 0。
  - 假上游在独立 Terminal 前台运行，stdin 为 tty；确认就绪行后进程仍在。
  - 保存后为设置修订 1，凭证「可用」（`05-saved.png`）。
  - `verify-created` 退出 0，`created-confirmed` 为 `20261104162954`，不早于 `precheck-missing` 的 `20261104162431`。
  - ⌘Q 后重开，读回修订 1 为本次实际选用，凭证「可用」，Run 面板「可派发」（`07-reopened.png`）。
- 第 8 步首次发送：输入框输入的是小写的 `durio-fake:echo-key-stream`，Run 记录的消息却是 `Durio-fake:echo-key-stream`，首字母被改成大写。假上游收到 1 条请求，`authOk: true`，`scenario: ok`，没有命中 echo 场景。按规则停止，现场保留（`stopped.txt`、`08-sent.png`、`fake-upstream-requests.txt`）。
- 第 8 步续发：用户另行授权在原现场续跑。经产品输入框发送 `Check durio-fake:echo-key-stream` 一次，发送前截图为 `08b-typed.png`。
  - 新增的第 2 条请求：`/v1/responses`，`authOk: true`，`scenario: echo-key-stream`（`fake-upstream-requests-2.txt`）。
  - 新 Run `01a1a7b6-ec1e-76b6-a70b-85c764616eca` 已完成，Attempt 1 返回 HTTP 200。界面输出 `echo Bearer [REDACTED]`，Trace「凭证来源」为「登录钥匙串 durio-acceptance-69（设置修订 1）」（`08b-sent-echo.png`）。
  - 本轮模型请求累计 2 条，没有使用完整粘贴补发。
- 第 9–13 步：
  - durio 以 ⌘Q 退出，宿主与 Gateway 均已退出。假上游以 Ctrl-D 退出（`fake-upstream.exit.txt` 为 0），47069 端口无监听。GUI 锁已释放。
  - `app.log` 已归档。
  - 脱敏检查：对 `$BASE` 与 `$RUN` 执行 `grep -rlF`，退出码 1，无输出（`redaction.txt`、`redaction.exit.txt`）。
  - 删除前只读复核条目属性（`predelete-attrs.txt`，不含值）：`cdat` 与 `mdat` 都是 `20261104162954Z`，与 `created-confirmed` 一致。
  - `product-item.sh delete` 退出 0：delete 0，postcheck 44，生成 `cleanup-confirmed`。
  - 删除 `/private/tmp/durio-t69-b-3` 并确认不存在。
- 全程没有出现钥匙串授权或解锁对话框。经过记录见 `resumed.txt`。

**首字母改写**：两次发送都由 cmux-cua 前台逐键输入。消息以 `durio-` 开头时首字母被改为大写；以 `Check ` 开头时原样保留。表现与 macOS「自动将单词首字母大写」作用于 WebView 文本框一致，但原因未查证。这不影响本票结论，作为可选项交最终评审：是否在 Run 输入框关闭自动大写。

**结论更新**：

- 验收第 1 条「真实钥匙串下的原生读回」由第三轮第 5–7 步证明。
- 验收第 5 条的真实 Keychain 部分：A 证明接缝，B 第三轮证明产品路径（保存 → 重开 → 可用 → 假上游闭环 → 脱敏 → 删除）。拒绝诊断不在本轮。签名重建前后的稳定性属票 74。
- 真实证据绑定构建提交 `9327dc6d`（执行 HEAD `60a6a52b`），不是集成分支的构建；集成分支后续改动由 `pnpm check` 中的合成用例覆盖。Tier A 签名身份下的真实凭证属票 74／76。

### 修正口径变异复核与修复（2026-11-05；分支 `codex/p1-fix-69-mutants`，基线 `f6fe8e5c`）

实施者：Claude Code implementer 子 agent，worktree `/Users/nineofour/.codex/worktrees/durio-p1-fix-69-mutants/Durio-desktop`。本轮未访问真实钥匙串：没有运行被忽略的探测，没有设置 `DURIO_KEYCHAIN_PROBE`，也没有调用 `security`。没有调用模型，没有推送。原始输出与总结见 [checks/mutator-69-corrected/summary.md](../deliveries/69-model-settings-keychain/checks/mutator-69-corrected/summary.md)。

**提交：** `54b2a734`。补 URL 用户信息用例；keychain 抽出 `add_else_update`、`open_login_keychain` 两个接缝，补 3 个测试；行为不变。

**口径：** mutator `--timeout-factor 60 --max-workers 1`，共享 `CARGO_TARGET_DIR`（协调者复核 worktree 的 `target/mutator-target`），进程组上限 900 s（本轮未触发）。位点沿用协调者 `attrib-69.json` 的 15 个；keychain.rs 行号随接缝换算为 69→88、91→109、163→181。

**结论：** 在 `54b2a734` 上复跑，15/15 KILLED（`mutator-platform-keychain.txt`、`mutator-store-model_settings.txt`、`mutator-model_settings.txt`）。

**复核时的 3 个真存活：**

- `check_base_url` 149 `|| -> &&`：在拒绝表里补「只带用户名」「只带密码」两条，「两者同时」那条原样保留。先存通过基线，再施加变异，compare 判 KILLED（`userinfo-report.json`）。另做了一个手工变异，删去密码条件，证明只带密码的用例能独立杀死它（`password-only-report.json`）。
- `add_or_update` 69 `!= -> ==`、`login_keychain` 91 `delete -`：原代码没有可注入点，不碰真实钥匙串就写不出诚实的测试。于是先抽接缝：FFI 调用以闭包传入，主目录结果以参数传入。结构改动前后 keychain 单元测试都通过（`keychain-before-seam`、`manual-keychain/baseline`），之后补测试；手工 compare 判 KILLED（`manual-keychain`）。
- 只有真实证据覆盖的部分：查询构造与 FFI 调用本身、`SecKeychain::open` 的成功路径，没有 mutator 位点，自动覆盖率为 0。这部分由 A（`keychain-acceptance/runs/A-20261104T115055Z/`，包含重复项改为 update 的覆盖路径）和 B 第三轮覆盖。没有写伪测试。

**手工抽样：** 按 `pick.py` 对复核结果抽样，model_settings 9+1、store 2、keychain 3，共 15 个，全部 KILLED，没有证伪。

**与原报告的差异：** 原 `mutator-rust-1.txt`（旧口径）把 149 `|| -> &&` 记为 KILLED，这条已被证伪。原 `mutator-kc-rust.txt` 把 69、91 记为 KILLED，与同期手工记录 `mutator-kc-rust-manual.txt` 矛盾，现以修正口径为准。

**检查：**

- pre-commit `pnpm check` PASS，cargo desktop 633 通过、15 忽略（`pre-commit-code/output.txt`）。
- crapper：keychain.rs 全部 ≤ 6.0，`add_else_update` 2.0，`open_login_keychain` 2.1（`crapper-keychain.txt`；第一次无效运行保留为 `-invalid-1`）。
- dryer ≥ 0.8：无候选。

## Closeout record（2026-11-05，本地关闭）

- **整合**：
  - 产品实现经合并 `2924af5c` 进入集成分支，迁移为第 13 条。
  - 真实验收前的准备、脚本修复与真实执行记录经合并 `02dc52d8` 并入，集成分支 `211fa636`。
  - 修正口径下的变异修复（`54b2a734`、`d68fe961`）经合并 `78561ae8` 并入，集成分支 `3e4bd17f`。
  - 合并后两次完整运行 `pnpm check`：第一次因 `toolchain::tests` 两条登录 shell 用例在负载下偶发失败，第二次通过，desktop 633 通过、15 忽略，证据见 `checks/merge-3/`。
- **协调者核对**：
  - 验收 ①：合成用例证明，另有真实钥匙串 B 第三轮第 5–7 步的原生读回。
  - 验收 ②③④：合成用例证明，凭证经中继到假上游、数据区扫描无明文。
  - 验收 ⑤：A（`runs/A-20261104T115055Z/`）证明接缝写入、覆盖、读回与 Missing 判定，在真实登录钥匙串上成立。B 第三轮（`runs/B-20261104T162431Z/`）证明产品路径：保存、重开、可用、假上游闭环、脱敏、删除。用户 2026-11-05 确认 A、B 通过，无需重跑。
  - 签名重建前后 Keychain 不重弹属票 74。
  - Rust 变异按修正口径（共享 `CARGO_TARGET_DIR`、60 倍超时、单 worker）复核：
    - 15 个位点在 `54b2a734` 上 15/15 KILLED。
    - 按 `pick.py` 手工抽样 15 个，`compare` 全部 KILLED，没有证伪。
    - 旧口径报告的 `model_settings.rs:149 || -> &&` 已证伪，现已补测杀死。
    - 证据在 `checks/mutator-69-corrected/`。
  - `keychain.rs` 的改动只增加注入接缝（`add_else_update`、`open_login_keychain`），FFI 调用与调用顺序不变，A、B 证据仍然适用。查询构造、FFI 调用本身、`SecKeychain::open` 成功路径没有变异位点、自动覆盖为 0，只有 A、B 的真实证据。
- **保留**：
  - 先改结构、后补测试，属 TDD 偏差，原因是原代码没有注入点。
  - 多次无效运行与首次失败原样保留。
  - 首字母被改写（B 第三轮第 8 步）交最终评审。
  - 原生观察为 debug 构建，不代表 Tier A。
- **交接**：
  - [票 70](70-model-send-policy.md) 前置满足，沿用本票 Delivery record「给票 70 的接口」。
  - 真实凭证（R2）与签名身份属票 74／76。
- 本次关闭不改父票 47，不代表 P1 阶段或 18 行验收通过；未推送、未写 GitHub。

## Comments

- 2026-11-03：用户确认 29 张纵向切片后，本票作为 47 的子票在本地发布；标题、范围与直接依赖沿用已确认方案。未认领、未实施、未提交、未推送或写 GitHub，父票 47 保持不变。
- 2026-11-03：P1 剩余票 50–76 授权下认领实施；集成分支 `codex/p1-remaining`，本票分支 `codex/p1-69-model-settings-keychain`。真实 Keychain 操作须另行授权，先交付代码、合成测试与验证计划。未推送、未写 GitHub，父票 47 不改。
- 2026-11-03：实施完成（提交 e0708541、5ddccae5、2808c9c9），记录见 Delivery record；真实 Keychain 验收待授权，State 保持 open。未推送、未写 GitHub。
- 2026-11-03：合入集成分支 `codex/p1-remaining`（含票 54、53、50），合并提交 `2924af5c`。票 53 的 Change Batch 迁移保持第 12 条原位原文；本票迁移移到其后，最终为 `MIGRATIONS` 第 13 条（升级后 `user_version` 为 13）。本票升级用例按迁移注释定位，不受影响；票 54 的升级用例已写死 `before = 10`，保持不变（上文「含义漂移」一条随之不再成立）。票 53 的 `store::batches::tests::upgrading_the_previous_core_store_keeps_its_runs_and_makes_up_no_baseline` 原以 `MIGRATIONS.len() - 1` 表示「票 53 之前」，合并后会对已有 `model_settings` 的库重跑本票迁移而失败；改为按「-- 票 53」定位，并一并去掉本票的表与列，升级时依次重做两条迁移。`main.rs` 中票 50 的 `open_file`／`save_file`／`show_file` 与本票 `off_main` 合并前的命令体相同，改用 `off_main`（行为不变）；协议导入与 `App.tsx` 面板导入取并集；`pnpm protocol:gen` 无额外改动。合并 pre-commit `pnpm check` PASS（cargo desktop 294 通过／7 忽略，desktop 113、gateway 24、fixtures 36），见 [checks/merge-1](../deliveries/69-model-settings-keychain/checks/merge-1/pre-commit.txt)；此前两次 hook 只因 `gateway::tests::the_log_writer_finishes_once_both_streams_close` 在高负载下失败（日志缺 `out-line`；与票 50 记录的同一偶发，`gateway.rs` 与集成分支相同），原样保留于同目录。
- 2026-11-03：完成真实登录钥匙串验收的执行前准备（提交 4f038a86、7d948865）：接缝显式指向登录钥匙串文件，辅助脚本只认明确不存在，并加了本轮创建标记，假上游固定端口为 47069。对象已固定，见 Delivery record「执行前固定对象」。未执行任何真实钥匙串读写；State 保持 open。
- 2026-11-03（CRAP 修复，分支 `codex/p1-fix-panel-crap`，基线 `f5f9bd17`；不涉及本票冻结中的钥匙串验收 worktree）：提交 `a054d1e8`。按全部前端测试的 c8 覆盖、组件纳入测量：`ModelServicePanel` CC 10／0% → 110 降为 CC 2 → 6，`Current` CC 5 → 30 降为 CC 2 → 6；判断移入 `modelServiceView.modelServicePanel`／`currentView`（新增 3 个视图测试）与共用的 `workspaceView.noticeView`，表单移入 `SettingsForm`，密码框由 `FIELDS` 的 `type` 决定。改动文件全部函数 CRAP ≤ 9；mutator 新增行仅余 `?? → ||` 等价变异，手工变异全部杀死。可见行为、文案与协议不变；原生冒烟截图 `pc-01`、`pc-05`、`pc-06`（隔离 HOME，校验阶段拒绝，未读写钥匙串）。pre-commit `pnpm check` PASS。证据见 [deliveries/p1-fix-panel-crap](../deliveries/p1-fix-panel-crap/README.md)。
- 2026-11-04：协调者在用户授权下执行真实钥匙串验收。A 通过（`runs/A-20261104T115055Z`）。B 在第 2 步停止：`product-item.sh` 一行输出在 UTF-8 locale 下报 `unbound variable`，未产生副作用（`runs/B-20261104T115536Z`）。证据原样入库，记录见 Delivery record「真实执行」；State 保持 open。
- 2026-11-04：`product-item.sh` 的 locale 缺陷先补 RED 回归测试再修复（`5fa5da57`），计划追加附记（`9327dc6d`），并在构建提交 `9327dc6d` 上重建、重新固定对象（`pinned-identities-2.txt`，Delivery record「重新固定的对象」）。B 的下一次执行使用新的 `runs/B-<UTC>` 目录。未执行任何真实钥匙串操作；State 保持 open。
- 2026-11-04：`setup` CRAP 20→6 的待修项已由 `codex/p1-fix-setup-crap` 完成并合入（合并提交 `b831d6c0`，并入的集成 tip `ffed8c55`；集成分支快进到包含本条的记录提交）。证据见 [deliveries/p1-fix-setup-crap](../deliveries/p1-fix-setup-crap/README.md)。State 保持 open。
- 2026-11-05：协调者在用户授权下完成 B 第二轮（第 4 步因操作失误停止，无副作用）与第三轮（通过，含续发一条与清理），证据入库，见 Delivery record「B 第二、三轮执行」。本票 Rust mutator 结论按旧口径取得，等待全轮复核（`deliveries/p1-coordinator/mutator-sweep-1/`）后再决定关闭；State 保持 open。未推送、未写 GitHub。
- 2026-11-05：修正口径变异复核与修复（分支 `codex/p1-fix-69-mutants`，提交 `54b2a734`）：3 个真存活已补测试杀死，15 个位点全部 KILLED，手工抽样未证伪；见 Delivery record「修正口径变异复核与修复」。未访问真实钥匙串，未推送、未写 GitHub；State 保持 open，由协调者关闭。
- 2026-11-05：协调者整合核对通过，本地 closed／completed，清除认领；见 Closeout record。
- 2026-11-09（K1 结果，merger 登记）：用户在聊天中原话授权「授权 K1，开始合成 Keychain A/B 测试」，时间 2026-11-09，只覆盖 P76-PLAN §5 的 K1（按 B15 约定记录原文与时间）。K1 在基线 `555cabe0`（产品字节与 `d530c3b2` 一致）上执行，证据分支 `codex/p1-k1-keychain-ab` `64397ee0`（只改 `.scratch/`）已快进进入 INT，非 `.scratch/` 与 `d530c3b2` 逐字节一致。[结果](../deliveries/k1-keychain-ab-2026-11-09/RESULT.md) · [计划](../deliveries/k1-keychain-ab-2026-11-09/PLAN.md) · [固定对象](../deliveries/k1-keychain-ab-2026-11-09/pinned-identities.txt)
  - A 接缝探测（`runs/A-20261109T064005Z/`）：precheck 44 → Missing／创建／独立确认／读取／覆盖／读取／删除／Missing（`1 passed`）→ postcheck 44 → 脱敏，每步 PASS。
  - B 产品路径（`runs/B-20261109T064014Z/`）：precheck、seed、假上游、设置面板保存（修订 1，凭证「可用」）、verify-created、⌘Q 重开后仍选用修订 1、Run 经中继到假上游（1 条请求，`authOk: true`，Trace「凭证来源」为登录钥匙串条目、输出 `[REDACTED]`）、脱敏 grep 无命中、删除与 postcheck 44、隔离区清理、默认区 `stat` 前后一致，每步 PASS；`DURIO_MODEL_*` 变量数为 0，走的是设置修订而非开发接缝。
  - 系统提示或授权对话框：无。仅有 durio 自身的「退出 durio」网页模态框，不属系统类提示。偏差两项（重开后需先登记工具链；cmux-cua 首字母丢失，保存前已重输并截图核对）如实记于结果。
  - 清理回验：`final-recheck.txt` 两对 service＋account 精确查询均为 exit 44；协调者另行独立复核两个条目均 exit 44、47069 端口无监听。
  - 5bdf4c00 补证：原件（RED、最终 hook、覆盖、seed binding）缺失不变。在当前候选上补跑受理相关 3 个用例，3/3 GREEN（`../../checks/k1-keychain-ab/02-69-admission-green-current/`，verdict PASS）。这是对当前字节的补证，不是原件，未制造 RED。
  - 证明边界：宿主为 debug、adhoc 签名，不证明 Tier A 稳定签名下 ACL 与重建后不重弹（属 74／K2／R3）；真实凭证 R2、真实模型 R1 未涉及。

## 独立评审后续（2026-11-07，候选 7dfd0a07）

本票保持或重新设为 open；原验收、关闭记录及检查证据按历史保留。当前待修：Spec 7–8；Standards 4：凭证轮换与最终发送顺序、HTTP redirect 重发/采集。来源为[双轴原始评审与修复索引](../deliveries/p1-coordinator/review-7dfd-20261107/README.md)。本轮评审只读、未执行新测试；后续须真实复现、修复、相关检查和受影响复审后再判断关闭，不以既有 full PASS 覆盖这些失效条件。

2026-11-07 本地修复产品 `5b54693f412e68bc4643c8a935c1feb1d80db52b`。同名凭证保存和中继发送登记建立顺序，覆盖成功保存、仅凭证写入和读拒绝。旧 A／B 证据按用户已接受范围保留，新增竞争用例使用合成凭证库。 State 保持 open，等串行整合及受影响独立复审。见[交付与原始证据](../deliveries/70-model-send-policy/review-7dfd-20261107/RESULT.md)。

## 评审修复本地整合（2026-11-07）

产品 `5b54693f` 与来源 `0613960b` 已进入 `codex/p1-remaining`。本票保持 open，待受影响独立复审。[整合记录与复用检查](../integrations/70-review-send-2026-11-07/README.md)

## 凭证用途与设置提交修复本地整合（2026-11-08）

新值在原 Keychain service/account 的同一项内保存规范化 Base URL、Responses／Bearer 和秘密。设置核对、凭证更新和 SQLite 提交与同名凭证的发送登记有序。最终设置提交对新值、当前可读旧值和宿主已知秘密继续保守拒绝。旧纯 token 只可沿同引用最近持久地址兼容，无法追溯修复前的部分写入。

`c1d5e72dc4866004564d4f6d440acc72ffa1acfd` 已本地整合。五项业务 RED 使用合成本机 HTTPS、隔离 SQLite 和内存 CredentialStore。普通 hook 在同轮覆盖率采集中还覆盖真实 Pi 的冻结与续发行为。本轮真实 Keychain／设置面板验收未执行。原有验收和关闭记录保留，本票仍 open，等待受影响独立 Spec／Standards 复审。[整合记录](../integrations/69-70-credential-purpose-2026-11-08/README.md) · [原始交付结果](../deliveries/69-70-credential-purpose-2026-11-08/original/RESULT.md)

2026-11-09：受理残留状态修复产品 `5bdf4c0001d31f3f7a8f9cf9ab1016b8cac7545b` 已快进整合进 INT。非 `.scratch/` 字节和执行位与该提交一致。该修复让被拒绝的输入只在本次设置提交期间参与校验，不再永久进入已知秘密集合。最终检查原件，包括 RED、普通 hook、覆盖和 seed binding，经 `/private/tmp`、源树、Git 可达与不可达对象、Spotlight、Time Machine 本地快照及会话记录搜索，均没有可恢复副本。交接中的计数只是当时执行回报，没有补写原件。后续需要证据时在新目录补证。本票保持 open，待受影响独立复审。[整合记录](../integrations/69-53-admission-2026-11-09/README.md)

## 最终记账（2026-11-09，保持 open）

- 验收 1–4 的合成用例在当前 hook（`d530c3b2` 来源 hook、`78ce373d` 原生核验 hook）中通过；review-a9928e98、review-8b14d6d6 覆盖 69，无未决发现。
- 缺口一：验收 5 的实际 Keychain 操作。`c1d5e72d` 改变了条目内容，11-04 的 A／B 真实运行是旧格式，身份过时；新格式下的真实登录钥匙串路径未验证。本轮原生 N 为 NoCredentials，不构成 Keychain 证据。
- 缺口二：`5bdf4c00` 的 RED、最终 hook、覆盖与 seed binding 原件已确认不可恢复，只能以当前 hook 证明用例在当前字节上通过；原件缺失事实保留，不补写。
- 继续条件：用户授权 P76-PLAN §5 的 K1（唯一合成 service＋account：A 创建／读取 → B 读取 → 清理回验）并完成回读；协调者决定 5bdf4c00 的补证方式（新目录，对当前候选做有效的逆向或变异对照）。关闭后解除 70 的前置。

## Closeout record（2026-11-09，K1 后本地关闭）

候选为 INT `64397ee09cc260c6927bfdd6dbfdf58389a28cba`，产品字节与 `d530c3b2` 一致，较上次记账 `555cabe0` 只增加 K1 的 `.scratch/` 证据。「当前 hook」沿用 59 本日关闭记录所述两份：`d530c3b2` 来源普通 hook（Rust 1122／0／26 ignored）与 `78ce373d` 原生核验的独立 target 普通 hook。

| 验收项                                                                                         | 适用证据                                                                                                                                                                                                                                                                                                                                                                                                                |
| ---------------------------------------------------------------------------------------------- | ----------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| 1 配置地址、model ID、引用名；重开读回；显示实际选用及可用／缺失                               | Delivery record「验收逐项」第 1 行用例；当前 hook；K1 B 第 5–7 步真实登录钥匙串下保存、⌘Q 重开仍选用修订 1、凭证「可用」（`shots/05-saved.png`、`07-reopened.png`、`07b-run-panel.png`）                                                                                                                                                                                                                                |
| 2 宿主经登录钥匙串接缝解析注入；日志／Trace 不露明文；Gateway、监督器、项目进程不得秘密        | 第 2 行用例；当前 hook；K1 B 第 8 步 Trace「凭证来源」与 `echo Bearer [REDACTED]`、假上游 `authOk: true`（`fake-upstream-requests.txt`），第 11 步脱敏 grep 退出码 1                                                                                                                                                                                                                                                    |
| 3 缺失、拒绝、不可用、敏感配置被拒可诊断，不回落                                               | 第 3 行用例；`c1d5e72d` 五项业务 RED→GREEN（[原始交付](../deliveries/69-70-credential-purpose-2026-11-08/original/RESULT.md)）；当前 hook；`5bdf4c00` 受理残留的当前候选补证 3/3 GREEN（`checks/k1-keychain-ab/02-69-admission-green-current/`，补证不是原件）                                                                                                                                                          |
| 4 P0 环境引用保留为明确开发接缝，不替代双击构建的设置与稳定 Keychain 验收；变更不改写历史来源  | 第 4 行用例（显式选择接缝时不读钥匙串、Run 保留受理时的凭证来源、修订追加不改写）；当前 hook；K1 B 在 `DURIO_MODEL_*` 为 0 时经设置修订完成闭环。判定：本项对 69 的要求是「接缝不得冒充」，不要求本票自带双击构建证据；双击构建的首次模型设置与稳定签名 Keychain 验收在[票 74](74-tier-a-development-build.md) 验收 4、5 及 47 的 18 行映射第 17 行（责任 11）中独立承担，74 保持 open，本关闭不把 debug 证据计为该验收 |
| 5 平台接缝与合成凭证验证保存、读取、缺失、拒绝；实际 Keychain 按授权；签名重建稳定性由 74 验证 | 合成部分同上；实际 Keychain：K1 已授权并完成（A、B 每步 PASS，无系统提示，清理回验 44，见本票 Comments 2026-11-09 K1 结果）；签名重建前后稳定性归 74（K2／R3）                                                                                                                                                                                                                                                          |

- 复审：review-a9928e98、review-8b14d6d6 覆盖 69，无未决发现（见本票「最终记账」）；K1 只增加 `.scratch/` 证据，不触发新复审。
- 补证口径：上次记账的继续条件写了「有效的逆向或变异对照」；协调者本次采用当前候选 GREEN 补证，原件 RED、hook、覆盖与 seed binding 缺失事实保留，不补写、不冒充。
- 解除：[票 70](70-model-send-policy.md) 的前置 69 已满足。

本次关闭是 50–75 授权内的技术交付，不代表 Tier A、76 或 P1 整体通过；原关闭、重开、首次失败、INVALID 与最终记账均保留。未推送、未合主线、未写 GitHub。
