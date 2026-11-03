# 票 49：本地交付材料

日期：2026-11-03。分支：`codex/p1-49-open-workspace`（自 `4baa8241`），worktree `/Users/nineofour/.codex/worktrees/durio-p1-49-open-workspace/Durio-desktop`。首轮代码候选 `1d6897fa`；当前代码候选 `70b35333`，review-3 已完成，兼容接受与待验收状态见文末。责任票：[49：打开目录进入工作台](../../issues/49-open-workspace.md)。实现、验收对应与剩余问题以责任票 Delivery record 为准；本目录归档计划、原始输出、实机截图与同场回读。

仅本地提交，未推送、未合并、未写 GitHub。只用临时应用数据区、合成项目目录与合成的不可达模型配置；没有读取或改动真实应用数据区内容（只比较过其目录的修改时间元数据）、凭证或 Keychain，没有 source 服务 env，没有调用模型。

## 目录

| 路径 | 内容 |
| --- | --- |
| `plans/` | `check:evidence` 计划：RED／GREEN（Rust、TS）、最终 `pnpm check`；`plans/manual-mutants/` 为手工变异的计划与比较声明 |
| `checks/red-platform` | 平台接缝 RED：7 项 `TEST_FAILED`（桩返回 None／Other／未实现） |
| `checks/red-workspace` | 宿主打开流程 RED：22 项 `TEST_FAILED`（桩总是 `Cancelled`、目录状态固定） |
| `checks/red-run-refusal` | 目录不可用时宿主仍受理 Run 的 RED：1 项 |
| `checks/red-ts`、`red-ts-2` | 前端视图 RED 12 项。第一次有 6 项是桩不调用宿主时测试替身里的 TypeError；原样保留，第二次让替身先断言宿主被调用，12 项都是断言失败 |
| `checks/red-ts-3-humble` | 组件判断移入纯函数的 RED：3 项（crapper 结果引出） |
| `checks/red-platform-home-field` | 账户记录主目录字段判空的 RED：1 项（mutator 存活引出） |
| `checks/red-ts-4-paths` | 拒绝提示路径前缀的 RED：1 项（mutator 存活引出） |
| `checks/green-platform`、`green-platform-final` | 平台 GREEN：8 项（`4baa8241` 上的工作区）、9 项（最终代码） |
| `checks/green-rust-final`、`green-ts-final` | 最终代码 GREEN：宿主 27 项（workspace／store／host 相关与 Run 拒绝）、前端 34 项 |
| `checks/pnpm-check-1d6897fa` | 最终代码完整检查：PASS；宿主 171（另 1 项 ignored 子进程用例）、平台 1＋7＋8、协议 3、监督器 6、前端 48、Gateway 24、脚本 36 |
| `checks/crapper-*`、`dryer-*` | crapper／dryer 原始输出；文件名为所测候选（`dryer-worktree-after-02e14940.txt` 是 `a69479f1` 提交前的工作区，内容与该提交相同） |
| `checks/mutator-*` | mutator 原始输出（git archive 导出的隔离副本，文件头写明候选与参数） |
| `checks/manual-mutants/` | 手工变异：未变异基线、11 个变异运行与 `compare` 报告 |
| `desktop/` | 实机启动记录、两个隔离数据区的 `logs/host.log` 原样副本与核心库只读回读 |
| `screenshots/` | 实机截图 |
| `review-1/` | 独立复审 F1–F4 的修复材料（2026-11-03）：`materials/` 原样归档的复审报告、候选身份与两位评审的探针（`SOURCES.sha256.txt` 记录来源并核对一致）；`plans/`、`checks/` 本轮 RED／GREEN、质量工具、手工变异、exFAT 探针与最终 `pnpm check`。见下方「Review-1 修复材料」 |
| `review-2/` | review-2 R1–R3 的修复材料（2026-11-03）：`materials/` 原样归档的复审报告、候选身份、探针与跨卷实验（`SOURCES.sha256.txt`／`NOT-COPIED.sha256.txt`）；`plans/`、`checks/` 本轮 RED／GREEN、卷事实实验、质量工具、手工变异与最终 `pnpm check`。见下方「Review-2 修复材料」 |

## 实机观察

构建：`pnpm --filter @durio/desktop build` 后 `cargo build -p durio-desktop --features tauri/custom-protocol`（debug，代码 `1d6897fa`）；TCC 部分另用 `pnpm tauri build --debug --bundles app` 生成 `durio.app`。会话 scratchpad 路径过长会使监督器 socket 超过 `SUN_LEN`，因此按票 48 的做法用 `/tmp/d49a`、`/tmp/d49p`、`/tmp/d49t` 三个短符号链接指向 scratchpad 内的隔离 HOME 与合成项目目录，观察结束后已删除。Tauri 的 `app_data_dir` 取自 `HOME`，两个隔离数据区分别在 `home49a`（直接运行 debug 二进制）和 `home49t`（`open -n --env HOME=…` 启动的 bundle）。

系统目录面板与 TCC 授权窗是系统托管的跨进程界面，自动化读不到也点不到（发出的 Escape 未到达面板）；面板内的选择、取消与授权窗中的「不允许」均由用户按提示手动完成，其余操作与截图由 cmux-cua 完成。第一次弹出的面板列出了用户真实「文稿」目录的内容，该截图只留在会话 scratchpad，未归档。可见的面板外观：标题「打开文件夹」、有「New Folder」、文件置灰不可选、Cancel／Open。

| 文件 | 场景与画面可见内容 | SHA-256 |
| --- | --- | --- |
| [49-01-first-start-no-folder.png](screenshots/49-01-first-start-no-folder.png) | 新数据区首启：「已建立新的核心库 · 新数据区，核心库 v8」，Gateway 已连接，工作台标题与「打开文件夹…」按钮 | `b67a394d9fd4f0972770aaf1c9231a039260d2f6c4d1fa99bcc5b26d7da97801` |
| [49-02-cancelled-nothing-changed.png](screenshots/49-02-cancelled-nothing-changed.png) | 面板中点 Cancel 后：工作台仍为「尚未打开文件夹…」，无提示；发送区「工作目录 · 尚未打开文件夹」、发送不可用 | `da16287c61f10d9ffb6e8dd7f4422530732054a873bfcdf54d302020230fa675` |
| [49-03-opened-empty-folder.png](screenshots/49-03-opened-empty-folder.png) | 经 `⌘⇧G /tmp/d49p/empty-app` 打开：「已打开并新登记」，根目录为解析两层链接后的 `/private/tmp/…/projects/empty-app`，「可用 · 空文件夹」，Workspace／Project／登记时间 | `3b01ad011f9e000c85bf125b2f882166b4be29e3cbc374c89844615c1a447a9f` |
| [49-04-opened-non-empty-folder.png](screenshots/49-04-opened-non-empty-folder.png) | 打开 `existing-app`：「已打开并新登记」，「可用 · 文件夹非空」，Workspace `01a1a01d-b2c2-…-1ac554efe64d` | `1c1a60909eee16cafe8ee0e82b6d41df22fe96d2a25c4ea9bdde31d609ddd9e5` |
| [49-05-link-reuses-identity.png](screenshots/49-05-link-reuses-identity.png) | 经 `link-to-existing` 再次打开：「已切换到已登记的文件夹 …/existing-app」，Workspace／Project 与 49-04 相同 | `df985b2075055d8862cc05c8434daedd453e04ec2042ef41f06ba359eedcc21a` |
| [49-06-home-refused-current-kept.png](screenshots/49-06-home-refused-current-kept.png) | 面板中选主目录：「没有打开 /Users/nineofour：用户主目录或它的上级不能作为工作目录…」（进程 HOME 为隔离目录）；当前 Workspace 仍是 existing-app | `226b888be0613f66ff671e25c4a947b1c1e8008f3c92ab2ce085ce1f3baeb501` |
| [49-07-posix-unreadable-refused.png](screenshots/49-07-posix-unreadable-refused.png) | 选 `chmod 000` 的 `locked`：「没有读取此文件夹的文件权限（Permission denied (os error 13)）」，未出现「macOS 未允许」；当前 Workspace 不变 | `649525dc8f5a362d4afa5533472c33d9808548e60b6f9b4cfac7cbc716dc78d6` |
| [49-08-restart-keeps-current-workspace.png](screenshots/49-08-restart-keeps-current-workspace.png) | ⌘Q 后带合成不可达模型配置重启：当前 Workspace 仍为 existing-app、身份不变；「可派发 · … unreachable synthetic upstream (ticket 49)」 | `e18b2fce97d3804940dc85208caada11cc74d7c329aca20918f21ad64a0df33e` |
| [49-09-moved-folder-run-refused-by-host.png](screenshots/49-09-moved-folder-run-refused-by-host.png) | 终端把 `existing-app` 改名后、界面尚未重新读取时点发送：输入框下「目录不可用，未开始新 Run：…（Missing { … }）」；工作台随即显示「目录不可用 · 目录不存在…（os error 2）。历史仍可查看，新 Run 已阻止」，发送变为不可用 | `d3a1539b8d3f517bd49ecc761e9698d28ca955916129edd2863d185a23a1ab99` |
| [49-10-bundle-a-desktop-folder-opened.png](screenshots/49-10-bundle-a-desktop-folder-opened.png) | bundle A（链接器 ad-hoc 签名，cdhash `90e16dde…`）经面板打开 `~/Desktop/durio-49-tcc-probe`：「已打开并新登记」，「可用 · 空文件夹」；用户未报告授权窗 | `4ac0982fb4046200c41f3d069361c124eadcbe238b752ce06351e94a14d285bf` |
| [49-11-bundle-b-tcc-denied.png](screenshots/49-11-bundle-b-tcc-denied.png) | bundle B（同一 bundle 改 `CFBundleVersion` 后 `codesign --force --sign -` 重签，cdhash `12456de6…`）以同一数据区启动；系统弹出桌面文件夹授权窗，用户点「不允许」后：「权限不足 · macOS 未允许 durio 访问此文件夹（Operation not permitted (os error 1)）…历史仍可查看，新 Run 已阻止」，身份与 49-10 相同 | `dd735a94a7d1044e0fe6a3504edef6e1b17a04f87f05531472eb35fc8a6b725b` |
| [49-12-bundle-b-reselected-after-denial.png](screenshots/49-12-bundle-b-reselected-after-denial.png) | B 中经面板重新选择同一文件夹：「已切换到已登记的文件夹」，「可用 · 空文件夹」；用户未报告新的授权窗 | `ad7aaf5c1271501a8cb647792b61503efa2f6df35d09eaab0b59fe23d3048ec1` |

同场回读：

- `home49a`：两次实例都以 ⌘Q 退出，`durio.lock` 为 0 字节、`run/` 为空；核心库只读回读 2 个 Project／Workspace（`empty-app`、`existing-app`），经链接打开没有新增，主目录与不可读目录的拒绝没有留下记录；当前项为 `existing-app`；`run` 表 0 行（发送被拒后同样为 0，`session`／`task` 也为 0）。
- `home49t`：bundle A、B 均以 ⌘Q 退出；只有桌面探针一个 Workspace 与当前项，`run` 0 行。
- 合成项目目录：观察前后文件 SHA-256 一致，没有新增文件（无 `.git`／`.durio`）；目录自身修改时间的变化来自观察中用终端改名再改回。
- 真实应用数据区 `~/Library/Application Support/app.durio.desktop.dev/` 只在观察前后比较目录修改时间（未读内容），两次一致。
- 桌面临时文件夹 `~/Desktop/durio-49-tcc-probe`（用户同意创建）在观察后以 `rmdir` 删除；未重置 TCC 数据库，系统设置里可能留有这两个临时 ad-hoc 身份的「文件与文件夹」记录。

截图只证明界面呈现；拒绝规则、原子写入、单面板、迟到读取与宿主拒绝 Run 的依据见自动测试与变异记录。

## Review-1 修复材料（2026-11-03）

独立复审（候选 `edae5e18`，代码 `1d6897fa`）提出 F1–F3（P2）、F4（P3）。修复提交 `0d615c0d`、`882fde21`、`942dc938`、`4417b07c`、`84d2288e`、`ff1ca78e`，最终代码候选 `ff1ca78e`；发现、修复、目录身份方案与勘误以[责任票 Review-1 fixes](../../issues/49-open-workspace.md#review-1-fixes2026-11-03本地提交未推送待复审)为准。上方目录与截图保持原样，属 `1d6897fa`。

| 路径（`review-1/`） | 内容 |
| --- | --- |
| `materials/coordinator/` | 协调者汇总 `REPORT.md`、`candidate.json`、`source.diff`、两份评审报告、证据核对与最终状态 |
| `materials/standards-probe/` | Standards 评审的独立探针：`reviewprobe-main.rs`、`probe4.stdout`／`stderr`（同路径替换复现）、`probe-audit.json`；`probe`～`probe3` 是其归档／编译设置失败的原始输出，原样保留，不算行为复现 |
| `materials/spec-probe/` | Spec 评审的探针：`workspace-tests-with-review-probes.rs`（候选测试文件末尾追加两项评审测试）、`identity-probe.log`、`check-save-probe.log`、`product-hashes.json` |
| `checks/red-platform-identity` | `RUNNER_ERROR`：`cargo` 不在 PATH，未执行，不算 RED |
| `checks/red-platform-identity-2`、`green-platform-identity` | 平台目录身份 RED（桩恒等）→ GREEN |
| `checks/red-f1-identity`、`green-f1-identity` | F1 宿主 3 项 RED（同路径替换、无身份旧记录、Run 受理）→ GREEN |
| `checks/red-ts-identity`、`green-ts-identity` | 「被替换」「无法确认」界面说明 RED → GREEN |
| `checks/red-f2-registrations`、`green-f2-registrations` | F2 只读登记查询 RED（桩返回空）→ GREEN |
| `checks/red-f3-check-to-save`、`green-f3-check-to-save` | F3 核对后、写库前移走／替换目录的确定性交错 RED → GREEN（含回归共 67 项） |
| `checks/crapper-4417b07c.txt`、`dryer-4417b07c.txt`、`mutator-rust-*-4417b07c.txt` | 质量工具原始输出（隔离副本，文件头写明参数） |
| `checks/manual-mutants/` | 手工变异 mm1–mm9：4 个未变异基线、9 个变异运行、`compare` 报告、驱动日志；mm8 SURVIVED 原样保留 |
| `checks/probe-exfat-inode.txt` | 一次性 exFAT 磁盘镜像探针：编号跨重挂稳定；删除后新建的目录复用了被删目录的编号、创建时间不同。镜像已删除 |
| `checks/pnpm-check-84d2288e`、`pnpm-check-ff1ca78e` | 完整检查：两次均 PASS；`ff1ca78e` 是最终代码（与 `84d2288e` 只差协议注释） |

本轮没有新的实机观察：未重新构建 bundle、未重开应用、未改动系统权限或 TCC；上方截图不作为本轮修复的证据。

## Review-2 修复材料（2026-11-03）

review-2（候选 `065b043b`，代码 `ff1ca78e`）提出 R1–R3（P2）。修复提交为 `2b5dbcb4`、`a6698771`、`70b35333`，最终代码候选 `70b35333`。发现、新目录身份方案、用户对弱身份卷的裁定、旧记录兼容与勘误，以[责任票 Review-2 fixes](../../issues/49-open-workspace.md#review-2-fixes2026-11-03本地提交未推送待复审)为准。上方目录与截图保持原样，分属 `1d6897fa` 与 review-1。

| 路径（`review-2/`） | 内容 |
| --- | --- |
| `materials/coordinator/` | 协调者汇总 `REPORT.md`、`candidate.json`、`source.diff`、两份评审报告、证据核对、最终状态与 `cross-volume/` 跨卷实验（含其 `core.db`，不含镜像与 target） |
| `materials/spec-probe/` | Spec 评审探针：`frozen/reviewprobe/src/main.rs`（R1 的 birthtime 探针）、`volume_probe.rs`、`birthtime-probe.stdout`／`stderr` 与审计 |
| `materials/standards-probe/` | Standards 评审探针：`permissions_probe.rs`、`permissions-probe-2.stdout`／`stderr`（R3 复现）、首次编译失败的 `permissions-probe.*`（原样保留，不算复现） |
| `materials/SOURCES.sha256.txt`、`NOT-COPIED.sha256.txt` | 复制文件的来源与哈希；只记哈希、未复制的文件及原因 |
| `checks/volume-facts/` | 实现前的卷事实实验：只读探针源码、镜像矩阵脚本与日志（APFS、HFS+、exFAT 两份评审镜像副本、FAT32）、设备号核对、APFS 文档摘录；镜像只记哈希 |
| `checks/red-r3-unreadable-before-save` | 零命中的无效运行（测试编辑尚未生效），`INCOMPLETE`，原样保留 |
| `checks/red-r3-unreadable-before-save-2`、`green-r3-unreadable-before-save` | R3 RED（2 项）→ GREEN（69 项） |
| `checks/red-r1-times-only`、`red-r1-platform-times-only` | R1 RED：宿主（current、Run 受理）与平台身份 |
| `checks/red-r2-volumes`、`green-r2-volumes` | R2 RED → GREEN：真实 hdiutil 镜像（APFS×2、exFAT、FAT），`#[ignore]` 用例显式运行 |
| `checks/red-ts-unidentifiable-volume`、`green-ts-unidentifiable-volume` | 新拒绝原因的界面说明 RED → GREEN |
| `checks/green-r1-r2-identity`、`green-platform-identity` | 身份模型 GREEN：宿主 72 项、平台 11 项 |
| `checks/crapper-70b35333.txt`、`dryer-70b35333.txt`、`mutator-*-70b35333.txt` | 质量工具原始输出（隔离副本，文件头写明参数） |
| `checks/manual-mutants/` | 手工变异 mr1–mr8：基线、变异运行与 `compare` 报告；驱动与计划在 `plans/manual-mutants/` |
| `checks/pnpm-check-*` | 最终完整检查 |

本轮没有新的实机观察，没有重新构建 bundle、重开应用或改动系统权限、TCC。上方截图不作为本轮修复的证据。

## Review-3 收尾材料（2026-11-03）

独立复审范围 `065b043b → 386451bf`，产品代码 `70b35333`。R1–R3 闭合，无新增产品缺陷；Standards 的已披露 P3 测试顺序偏差非阻塞。用户后续明确接受 v7／v8／v9 的 AC2 兼容例外；旧报告保留待接受的历史结论，以新增记录表达后续决定。票 49 仍 open，待整票用户验收；详细范围、验证与限制见[责任票 Review-3 closeout](../../issues/49-open-workspace.md#review-3-closeout)。

[review-3/README.md](review-3/README.md)索引 16 份原始评审、证据审计与接受材料；[SOURCE-SHA256.json](review-3/SOURCE-SHA256.json)记录逐字节归档核对。复用 317 项检查及 2 项显式镜像 GREEN，没有新的原生 UI／TCC 观察；原有截图、日志、失败与无效运行不变。
