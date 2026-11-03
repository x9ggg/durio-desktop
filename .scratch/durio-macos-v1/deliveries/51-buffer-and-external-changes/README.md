# 票 51 交付材料：保护脏缓冲与外部修改

票据：[issues/51-buffer-and-external-changes.md](../../issues/51-buffer-and-external-changes.md)。分支 `codex/p1-51-buffer-and-external-changes`，基线 `a14d164f`。未推送、未写 GitHub；只用隔离 HOME、合成项目目录与临时数据区；未调用真实模型（实机发送用不可达的合成上游 `http://127.0.0.1:9/v1` 与合成凭证名），未读写 Keychain。

## 目录

| 路径 | 内容 |
| --- | --- |
| `plans/` | `pnpm check:evidence` 计划（`host-red.json`／`host-green.json` 的 `expectedTests` 被 zsh 拼成一项，作废，见下） |
| `checks/red-*`、`checks/green-*` | RED／GREEN 原始记录 |
| `checks/crapper-*`、`checks/dryer-1.txt`、`checks/mutator-*` | 质量工具原始输出 |
| `checks/manual-mutants/` | 两个手工变异与 compare 结果 |
| `checks/hook-*` | pre-commit hook 原始输出（含无关计时失败） |
| `screenshots/` | 实机截图 51-01～19，哈希见 `SHA256SUMS` |
| `desktop/` | 三轮实机的应用日志、强杀后与退出后的核心库记录、磁盘哈希 |

## RED→GREEN

- 宿主：`checks/red-host` 无效——计划的 `expectedTests` 在 zsh 下拼成一个字符串，桩上的 `answers_that_do_not_belong…` 用例在无界循环中挂起，运行被手动停止（`RUNNER_ERROR`），原样保留。修正用例等待上限与计划后 `checks/red-host-2`：32 项中 29 项失败（桩返回空值、无事件、空记录），3 项在桩上即通过，作反例不计 RED（`a_host_write_over_clean_files_proceeds…`、`drafts_of_another_workspace…`、`without_a_usable_workspace_nothing_is_watched`）→ `checks/green-host` 32 项通过。
- 前端控制器：`checks/red-ts` 27 项中 25 项失败（`followEditor` 新方法为空实现），2 项在桩上即通过（`when the disk is back at the base version…`、`without unsaved buffers a task is sent without asking`，反例）→ `checks/green-ts` 通过。
- 实现中改动的既有用例：票 50 的 `a_write_cut_short…` 子进程把 `RLIMIT_FSIZE` 设为 0，使核心库也无法登记保存意图（按新规则正确拒绝写入），改为 6 MiB 上限＋8 MiB 缓冲；票 53 的 `upgrading_the_previous_core_store…` 写死「票 53 是最后一条迁移」，改为定位自身迁移并删掉其后各迁移新建的表（本票及并行票追加迁移后都会遇到）。
- 补测（无 RED，靠变异证明）：拆分 `saveAsAt`、组件去分支后的覆盖用例 6 项，以及 TS 变异存活引出的 6 项（见提交 `d511238f`）。

## 质量工具

- crapper：TS 首轮 `Compare`／`useWorkspaceWatch`／`saveAsAt`／`Composer`／`SendGate` 等超标（`crapper-ts-1.txt`）→ 判断移入 `editorView.ts` 的纯函数与控制器方法（`compareView`、`workspaceKey`、`send`／`workspaceChanged`、`sendSaveAs`／`moveTab`、`prepareHostWrite`）→ 本票函数最高 `moveTab` 9.7（`crapper-ts-2.txt`、`-3.txt`）；唯一 >10 的 `GatewayPanel` 非本票改动。Rust 首轮覆盖率无效（票 53 升级用例失败使 llvm-cov 退出，`crapper-rust-1-invalid-coverage.txt`）；`Editor::create` CC 11 → 拆出 `new_target`；`watch_workspace` 去掉一层 `?`；最终本票函数最高 `classify`／`draft_content` 9.0（`crapper-rust-3.txt`）。仍超标的 `on_run_event`／`setup`／`forward_status` 非本票改动。
- dryer（0.8）：无候选（`dryer-1.txt`）。
- mutator：TS `editorView.ts`（`5a57ba8f` 隔离副本）首轮 230/281，补测后 255/281（`mutator-ts-1..3.txt`）；剩余 26 个为等价变异：`?? → ||`（左值只会是非空字符串、对象或 undefined）、可达路径上值必定存在的 `?. → .`、恢复标签初始代数 `1 → 0`（代数只作身份）。Rust（`--no-coverage --timeout-factor 3`，测试 `buffers:: file_watch:: editor::`）：`buffers.rs` 3/3、`store/buffers.rs` 12/12、`file_watch.rs` 4/4、`editor.rs` 新增行 7/7（`mutator-rust-*.txt`）。Rust 变异器只产生运算符变异，故另做手工变异：① 先写入再登记保存意图 → `a_save_whose_intent_cannot_be_recorded_writes_nothing` KILLED（`compare-1b-report.json`；`compare-1` 因诊断串写错为 INVALID，保留）；② 宿主写入门控等一小时后替用户选「放弃」→ `a_host_write_over_an_unsaved_buffer_waits_for_the_user_without_a_timeout` KILLED（`compare-2-report.json`）。副本还原后与工作区逐字节一致。

## 实机观察（真实 Tauri WebView）

`custom-protocol` debug 宿主，隔离 HOME（`scratchpad/t51/gui/home`），当前 Workspace 经票 50 的 `desktop-check.sh seed` 走产品打开流程预置；GUI 锁取得后操作、结束后释放。磁盘以 `shasum`／`od -c` 核对。

| 文件 | 场景 | 核对 |
| --- | --- | --- |
| 51-01 | 启动后编辑器显示「外部修改监听中」 | — |
| 51-02／03 | 打开干净的 `a.txt`，外部改写：静默重载并提示「已重新读取 a.txt（外部修改）」，磁盘版本 7f1bb3ff（02 中 Monaco 沿用了原滚动位置，03 回滚后可见新内容） | `shasum` 7f1bb3ff… |
| 51-04 | `b.txt` 键入后外部改写：缓冲保留，标签标「磁盘已改变」，提示依据 3c6303f9／现在 5ae549ab、来源未知，三选 | `shasum` 5ae549ab… |
| 51-05／06 | 「保留我的修改并比较」打开比较；「用我的内容覆盖磁盘版本」后已保存 11bd0967 | `od -c`：`dirty file mine\n` |
| 51-07／08 | `c.txt` 键入后外部删除：标签保留并标「已在磁盘删除」；「在原位置重新创建」写回缓冲 | `od -c` 为缓冲内容，a2bc9b75… |
| 51-09～11 | `a.txt` 未保存时发送：门控列出 a.txt 与三选＋另存为；选「只用磁盘版发送」后 Run 受理（在不可达的合成上游处失败，未调用真实模型），标签持续显示「已发送的任务只用了磁盘版本，未包含你的修改」 | `buffer_decision` 一行 sendTask／diskOnly |
| 51-12 | `a.txt`、`b.txt` 都未保存时 `kill -9` | `desktop/run1-after-kill-records.txt`：两份草稿及依据版本 |
| — | 应用关闭期间外部改写 `b.txt` | 0ae14813… |
| 51-13～15 | 重启：「上次未正常退出（退出标记 84024）」；两个标签恢复并标「未保存的恢复内容」；`b.txt` 立即标出磁盘已变（依据 11bd0967，现在 0ae14813） | `desktop/run2-after-recovery-disk.txt`：磁盘哈希与重启前相同，恢复未写盘 |
| 51-16～19（第三轮，含修正的构建） | 重载提示改为正常语气；比较为左右并排；另存为到已有的 `a.txt` 被拒绝「已存在，没有覆盖」；另存为 `b-mine.txt` 成功，标签换成新文件，`b.txt` 不变 | `desktop/run3-after-quit-records.txt`：file_save 四行（save／saveAs ×3，其中 exists 一行无写入版本），`b.txt` 仍为 0ae14813… |

第一、二轮发现并在 `d511238f` 修正的界面问题：提示行不分语气一律红色；窄窗口下 Monaco 比较退回行内视图而说明写「左／右」。保留未修：重载后 Monaco 沿用原滚动位置（51-02）。

## 未实机覆盖

- 宿主写入前的门控对话：当前构建没有可协调的宿主写入者（票 61 受管写入、票 63 恢复才调用 `Buffers::before_overwrite`），只有宿主测试与控制器测试；对话框未在 WebView 中出现过。
- FSEvents 真实丢事件（MustScanSubDirs）无法在本机可控地触发：对应关系由 `file_watch::tests` 的合成事件证明，重扫行为由控制器测试证明；实机只观察到启动／重新连接时的监听建立。
- ⌘Q 正常退出不询问未保存缓冲（票 73），草稿因此保留并在下次启动恢复（第三轮可见 `a.txt` 再次恢复）。
