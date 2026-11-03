# 票 48：本地交付材料

日期：2026-11-03。分支：`codex/p1-48-upgrade-snapshot`（自 `a2672fa7`）。责任票：[48：升级数据前自动快照](../../issues/48-upgrade-snapshot.md)。实现、验收对应与剩余问题以责任票 Delivery record 为准；本目录归档计划、原始输出、实机截图与夹具脚本。仅本地提交，未推送、未写 GitHub；只用临时数据区与合成 P0 记录，没有读取或改动真实应用数据区、凭证或 Keychain，没有调用模型。

## 目录

| 路径 | 内容 |
| --- | --- |
| `plans/` | `check:evidence` 计划：RED／GREEN（Rust、TS）与 `pnpm check` |
| `checks/red-rust` | Rust RED：12 项 `TEST_FAILED`，失败原因见责任票 |
| `checks/red-rust-misclassified` | 同一 RED 首次保存时被证据工具误判为 `COMPILE_ERROR`（工具缺陷，修复为 `1f54500f`）；保留原样不覆盖 |
| `checks/red-ts` | TS RED：6 项 `TEST_FAILED`（视图为空壳） |
| `checks/green-rust`、`green-rust-2-refactor`、`green-rust-3-reacquire` | Rust GREEN（16 项），依次对应 `92cfd743` 前工作区、`15e0f6a4` 前工作区、`900f8f2b` 前工作区 |
| `checks/green-ts`、`green-ts-2-refactor`、`green-ts-3-dry` | TS GREEN（6、7、7 项） |
| `checks/pnpm-check-1` | `92cfd743` 提交前工作区的完整检查 |
| `checks/pnpm-check-900f8f2b` | 最终代码候选的完整检查：PASS；Rust 160（宿主 144）、前端 33、Gateway 24、脚本 36 |
| `checks/crapper-*`、`dryer-6b29e14c.txt` | crapper／dryer 原始输出（文件名为所测候选） |
| `checks/mutator-rust-6b29e14c.txt`、`mutator-ts-900f8f2b.txt` | mutator 原始输出（隔离 worktree） |
| `checks/manual-mutants/`、`manual-mutants-ts/` | 手工变异：基线、变异运行与 `compare` 报告 |
| `desktop/make-fixture.py` | 桌面观察用的合成数据区生成脚本（从仓库源码取迁移与 `P0_ROWS`） |
| `desktop/home48*-host.log` | 三个隔离数据区的 `logs/host.log` 原样副本 |
| `screenshots/` | 实机截图 |

`0ed428cc` 时 dryer 报出的重复（`readyVersion`／`readyMigration` 1.00）与该候选的 TS crapper 原始输出被一次标错候选的重跑覆盖，已删除标错的文件；发现内容记在提交 `6b29e14c` 的说明中。

## 实机观察（debug 构建 `--features tauri/custom-protocol`，代码 `900f8f2b`）

启动方式：`HOME=<隔离目录> target/debug/durio-desktop`，Tauri 的 `app_data_dir`／`app_cache_dir` 都落在该目录下。会话 scratchpad 路径太长，监督器 socket 超过 `SUN_LEN`（首次尝试 `home48a` 因此在升级完成后启动失败，见下），因此用 `/tmp/d48b`、`/tmp/d48c` 两个短符号链接指向 scratchpad 内的夹具，观察后已删除。vite dev server 被本机 auto mode 拒绝启动，改为先 `pnpm --filter @durio/desktop build`。没有配置模型服务（窗口显示「未配置模型服务」）。

| 文件 | 场景与所见 | SHA-256 |
| --- | --- | --- |
| [48-01-upgraded-v6-to-v7.png](screenshots/48-01-upgraded-v6-to-v7.png) | v6 P0 夹具首次打开，画面所见：「核心库已升级 v6 → v7」；上次退出「正常退出」、完整性核对「上次正常退出，未执行」；快照 `backups/core-v6-01a19dc1-eabe-74cc-8a04-3c2eacdc6e8e.db`（v6，135168 字节，sha256 `2f493667…386f23`，与磁盘文件一致）；迁移「在一个事务内完成」；Gateway 已连接（pid 34918）。画面底部只露出 Workspace 面板标题上沿，未展示其内容（见下方勘误） | `f512b9f780470a0549b810fa9caf04602e878abd3d8b7bfd7aa820b88c3631d8` |
| [48-02-reopen-after-sigkill.png](screenshots/48-02-reopen-after-sigkill.png) | `kill -9` 宿主（pid 34906）后重开：「上次未正常退出（退出标记 34906）」「quick_check 通过」「已是 v7」「无需迁移，不做快照」；`backups/` 仍只有第一份快照 | `a4ba7c798f05e03473e4a49d9469d5f84b26607e0591e451ca5afdf34169ad3b` |
| [48-03-newer-schema-blocked.png](screenshots/48-03-newer-schema-blocked.png) | `user_version = 99` 的夹具：只显示启动诊断（无 Gateway／Workspace／Run 面板）；「核心库为 v99，本构建只支持到 v7：拒绝打开，未写入」，后续步骤「前一步未完成，没有进行」「没有拉起 Gateway 与执行监督器」 | `5bdb3056fca72954e3d5e216ca1290c04f75cabee63fab6b924f641bf32d88a4` |

同场回读：

- `home48c`：⌘Q 后 `durio.lock` 为 0 字节、`run/` 为空；`host.log` 两行依次为 `clean／notRun／upgraded` 与 `abnormal 34906／passed／current`。核心库只读回读 `user_version = 7`，`tc1` 为 `unknown`、`stop_requested = 1`（旧 cancelled，退出码未补造），`tc2` 为 `exited`；快照只读回读 `user_version = 6`、`tc1` 仍为 `cancelled`。
- `home48b`：启动前后 `core.db` 的 SHA-256 均为 `a8f2bd63…34fc945`，没有新建 `-wal`／`-shm`、`backups/` 或 `run/`；阻止期间宿主没有子进程；⌘Q 后 `durio.lock` 为 0 字节（`exit_blocked` 还原了启动前的「正常」）。
- `home48a`（首次尝试）：升级与快照完成、`host.log` 记下 `upgraded`，随后监督器 socket 路径过长使 `setup` 失败、进程退出；退出标记保留该进程的 pid `34377`。这是环境路径长度问题，不是本票行为；它说明宿主在核心库就绪后的其他启动失败仍按原逻辑中止，标记会在下次启动时报告为异常退出。
- 真实应用数据区 `~/Library/Application Support/app.durio.desktop.dev/` 只在观察前后比较了 `ls -laT` 元数据（未读内容），两次一致。

截图只证明 UI 呈现；写入、回滚、强杀中途迁移与损坏处理的证据见自动测试。

## 勘误（2026-11-03，独立复审 DOC-48-01）

48-01 原图注写有「P0 的 Workspace `/ws` 与 Run `hi → reply` 仍在」，但截图只展示到 Workspace 面板标题上沿，没有这些值。图注已改为画面实际可见的内容。

P0 的 Workspace `/ws` 与 Run `hi → reply` 升级后保持，依据是自动测试 `upgrading_keeps_p0_identities_and_relations_and_leaves_unknown_facts_missing`（`checks/green-rust-3-reacquire`、`checks/pnpm-check-900f8f2b` 均命中并通过）；桌面夹具 `desktop/make-fixture.py` 写入的是同一份 `P0_ROWS`。同场 `home48c` 的只读回读只覆盖 `user_version` 与 `tc1`／`tc2` 状态，没有回读 Workspace／Run 内容，也没有补做。原图、三份 `host.log` 副本及其 SHA-256 不变；未重新实机运行或重拍，旧截图不作为本轮新候选的证据。

## review-1 修复材料

独立复审 review-1 的发现与修复对应见责任票 [Review fixes](../../issues/48-upgrade-snapshot.md)。`review-1/` 下的文件名绑定实际所测候选；无效运行与被取代的运行原样保留。

| 路径 | 内容 |
| --- | --- |
| `review-1/review/` | 评审 `REPORT.md`、`candidate.json`、`source.diff` 原样副本 |
| `review-1/spec-probe/`、`standards-probe/` | 两组评审探针的源码与文本输出原样副本（二进制与合成库未复制） |
| `review-1/SOURCE-SHA256.txt` | 三个临时源目录全部文件的 SHA-256 |
| `review-1/plans/` | 本轮 `check:evidence` 计划 |
| `review-1/checks/r1-red-rust-4baa8241*` | R1 RED：无后缀为 `RUNNER_ERROR`；`-2`／`-3` 损坏落在 schema 页；`-4` 只到 `kill`；`-5` 为最终 RED |
| `review-1/checks/r1-green-rust-worktree-on-4baa8241` | R1 GREEN（21 项） |
| `review-1/checks/hook-r1-first-attempt-excerpt.txt`、`gateway-log-writer-alone-r1-staged`、`pnpm-check-r1-staged` | R1 首次 hook 失败的尾部摘录（非完整输出）、该用例单独运行与暂存树完整检查 |
| `review-1/checks/r2-red-*-on-4a412656`、`r2-green-*-worktree-on-4a412656`、`pnpm-check-r2-staged` | R2 RED／GREEN（Rust 24、TS 9）与暂存树完整检查 |
| `review-1/r2-closure-probe/` | R2 独立探针：源码、真实报告、`viewStartup` 投影、快照回读与源码哈希 |
| `review-1/checks/crapper-*`、`dryer-abdb7001.txt`、`mutator-*` | 质量工具原始输出；`crapper-rust-8142ee9f.txt` 无效（覆盖率退出 101） |
| `review-1/checks/manual-mutants-rust-abdb7001/`、`manual-mutants-ts-abdb7001/` | 手工变异的基线、变异运行与 `compare` 报告 |
| `review-1/checks/pnpm-check-3de03a83` | 最终代码候选的完整检查：PASS，260 项 |


## review-2 残留修复材料

独立复审 review-2 的发现、修复与闭合证据见责任票 [Review fixes（review-2）](../../issues/48-upgrade-snapshot.md)。`review-2/` 下的文件名绑定实际所测候选；无效运行原样保留。上方 review-1 材料、截图与日志未改动。

| 路径 | 内容 |
| --- | --- |
| `review-2/review/` | 汇总 `REPORT.md`、`standards-REPORT.md`、`spec-REPORT.md`、`candidate.json`、`source.diff`、`evidence-audit.json`、`archive-audit.json`、`final-state.json` 与协调者的 `version-read-probe/`（源码、输出、合成库）原样副本 |
| `review-2/spec-probe/`、`standards-probe/` | 两组评审探针除 cargo `target/` 外的全部文件（源码、原始输出、合成库）原样副本 |
| `review-2/SOURCE-SHA256.txt` | 上述源目录全部已复制文件及未复制的探针可执行文件的 SHA-256 |
| `review-2/plans/` | 本轮 `check:evidence` 计划 |
| `review-2/checks/r2b-red-*-on-b277a814` | RED：Rust 4 项、TS 2 项 `TEST_FAILED` |
| `review-2/checks/r2b-green-*-worktree-on-b277a814` | GREEN：Rust 28 项（data_area／host／store::startup）、TS 11 项 |
| `review-2/closure-probe/` | 闭合探针：源码、真实报告、`viewStartup` 投影、核心库前后哈希（run2 绑定 `cc27fb32`；run1 为提交前工作区） |
| `review-2/checks/crapper-*`、`dryer-*`、`mutator-*` | 质量工具原始输出（文件名为所测候选）；`crapper-rust-059becf6.txt` 无效（llvm-cov 输出目录不存在，全按 0%），`-2` 为有效重跑 |
| `review-2/checks/manual-mutants-*-cc27fb32/` | 手工变异的基线、变异运行与 `compare` 报告（Rust 4、TS 2，均 KILLED；Rust 基线含 `5824968c` 的新用例） |
| `review-2/checks/pnpm-check-5824968c` | 最终代码候选的完整检查：PASS，267 项 |

## review-3 材料

独立复审 review-3（范围 `b277a814`→`176c206e`，代码候选 `5824968c`）的结论、用户对 `059becf6` 的范围接受与验收状态见责任票 [Review-3 收尾](../../issues/48-upgrade-snapshot.md#review-3-收尾2026-11-03)。本轮只归档，没有产品修复、新检查运行或实机观察；上方 review-1、review-2 材料、截图与日志未改动。评审报告中的 P3 原结论保持原样，用户接受只记录在责任票中。

| 路径 | 内容 |
| --- | --- |
| `review-3/review/` | 协调者汇总 `REPORT.md`、`standards-REPORT.md`、`spec-REPORT.md`、`candidate.json`、`source.diff`、`evidence-audit.json`、`closure-audit.json`、`final-state.json` 原样副本 |
| `review-3/standards-review/` | 独立 Standards 复审目录全部文件（`REPORT.md`、`candidate.json`、`source.diff`、`evidence-audit.json`、`final-state.json`）原样副本 |
| `review-3/spec-review/` | 独立 Spec 复审目录全部文件（`REPORT.md`、`evidence-audit.json`）原样副本 |
| `review-3/SOURCE-SHA256.txt` | 三个源目录路径及全部 15 个文件的 SHA-256；复制件逐字节一致，无缺失 |

## 本地接受与关闭（2026-11-03）

用户在候选 `c82c121b` 的收尾核对通过后要求「进行收尾」；票 48 已按本票范围本地接受关闭，代码仍为 `5824968c`。授权、五项验收依据与保留限制见责任票 [Closeout record](../../issues/48-upgrade-snapshot.md#closeout-record2026-11-03本地接受与关闭)。这不宣告 P1 整体通过，不代表 GitHub 已同步；父票 47 与票 49 不改、不合并。

`closeout-review/REPORT.md`、`audit.json` 是 `176c206e → c82c121b` 纯记录提交的协调者核对原件副本；同目录 `SOURCE-SHA256.txt` 记录来源与摘要。核对时票仍 open 的表述保留为历史，本次用户接受与关闭另记于责任票。既有 review-1／review-2／review-3 材料、截图及日志原样保留；本轮不重新运行产品测试或原生观察。
