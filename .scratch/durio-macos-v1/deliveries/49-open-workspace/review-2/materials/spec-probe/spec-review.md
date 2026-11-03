# 票 49 Review-2：独立 Spec 复审

固定范围：`edae5e186b1699a669bb1f708f6d778b87317b44` → `065b043b37c7e63af068e06289a5b0e5f1f55d1c`，最终产品代码 `ff1ca78e9d54daa7a2ba46750f0dcbd728836c6f`。worktree：`/Users/nineofour/.codex/worktrees/durio-p1-49-open-workspace/Durio-desktop`。调用方 source.diff 的 SHA-256 `38eed34d8509ff8cb32fb79e481a9035f1b968a415c01aadb927571d2b1baac4` 已匹配；审前审后 HEAD 一致、status 为空。只读候选；没有改仓库、提交、合并、推送、关票或写 GitHub。未查看本轮另一 reviewer 结论。

## 结论

Spec 有 1 项可证 P2 缺陷；另有 1 项旧记录的 AC2 验收例外需用户明确接受，不把它当作已通过。F2、限定的 F3、F4 已符合本轮修复要求；未发现独立 scope creep。不能据此将 F1 或票 49 判为通过。

## S1 / P2：可变创建时间使同一实际目录被当成另一个目录

位置：`crates/platform/src/macos.rs:105–113`；影响点 `apps/desktop/src-tauri/src/workspace.rs:140–143`、`apps/desktop/src-tauri/src/store.rs:325–334`。

规格：票 49 第 26 行“重复打开同一已登记目录复用既有身份”；父票 47 第 94 行“已登记真实路径切换而不重复创建”。票 22 第 95 行和票 03 第 102 行要求区分真实目录对象与路径占用者，也不授权把任何元数据变化解释成对象替换。

触发：打开正常临时目录 A；对 A 执行 `/usr/bin/touch -t 202001010000 <A>`，只修改时间、没有删除／重命名／复制；查询当前项，再重开 A。

证据：冻结生产模块的真实 `Workbench::open/current` 与临时 SQLite。探针始终持有目录 fd；前后 held-fd 与路径的 inode 都为 `193815816`，设备均为 `16777230`，证明对象未被替换。macOS 将 birthtime 从 `1793694494.112047966` 回拨为 `1577808000.0`。随后 current 返回 `Unavailable/Replaced`；重开返回 `reused=false`、新的 Workspace／Project，登记列表出现两条同路径记录。原 Workspace `01a1a085-edb3-7391-9769-8860928c9f12`，新 Workspace `01a1a085-edb5-719c-afb1-9977eef78a84`。

创建时间是可修改的元数据，不能单凭它变化就断言目录被替换。该流程保住了旧行，却中断同一目录身份并错误提示“另一个文件夹”；Run 的目录受理共用该判断，因此会拒绝旧 Workspace（本探针没有创建真实 Run，只静态核对这一调用链）。需要修订身份判定／不确定性处理，不能简单删去 birthtime 后放任 inode 复用。

原始输出 `birthtime-probe.stdout`、`birthtime-probe.stderr`；探针源 `frozen/reviewprobe/src/main.rs`。退出 101 来自明确 AC2 断言失败，不是编译失败。22 份生产源码字节前后一致，依赖全部匹配候选 Cargo.lock。环境 macOS 27.2 arm64、rustc 1.99.1。仅用本探针创建的临时目录／数据库；不访问真实应用数据、凭证、Keychain、模型、TCC 或现有挂载卷。此探针是复审反例，不冒充实施期 TDD RED。

## A1：旧记录的安全默认正确，但 AC2 例外尚未获接受

位置：`apps/desktop/src-tauri/src/store.rs:274,291–292,325–334`、`workspace.rs:142`；责任票 Review-1 fixes 第 120 行。

用户要求旧记录缺新身份时保留未知，不能用当前路径补造过去身份；父票 47 第 162 行也要求“旧记录没有的新事实标为缺失，不猜造历史”。迁移两列 NULL、旧历史保留、`Unverified` 阻止新 Run 符合这一安全默认。迁移不丢旧行／rowid／外键关系；基础只读历史仍能查询。

但 v7/v8 的目录即使实际上未移动，升级后也永不匹配旧记录，重开自动新建 Workspace／Project。这是对票 49 第 26 行 AC2 的可见例外；新增字段或类型选择权不能自行等同于用户接受这一行为。实施者在第 120 行披露取舍并建议维持现状，不是用户已接受的证据。

本轮建议：保留 NULL 与拒绝的安全默认；将“旧版本登记重开会建立新身份，原历史只读保留、目前无接回路径”作为明确待用户接受的限定例外。用户若不接受，再针对恢复／确认机制确定范围。这里不要求立即扩建管理 UI，不将未知记录直接绑定当前目录，也不把它另计为需要无条件改代码的缺陷。

## F1–F4 核对

- F1：常规 APFS 删除／移动后重建不同 inode 的目录，不再沿用原记录；current／重开／Run 的生产路径已串接同一身份判断。迁移未知不补造、旧 Run 归属不变成立。S1 使同目录稳定性仍不满足。另：`inode + birthtime` 不含卷身份；原材料已披露 exFAT 精度内编号复用的碰撞窗口，披露本身不等于接受。该 exFAT 原日志只显示删除旧目录后编号 6 被后续 x1 使用，未证明同路径、同一时间粒度发生完整误认；本独立报告不把未复现的跨卷／同粒度情形增加为第二项已证缺陷，也不宣称身份在这些情形充分。协调者另作限定探针，结论独立归其报告。
- F2：`main.rs:69–72` 的生产 `list_workspaces` 注册于 invoke handler，走 `Workbench::registrations` 与无文件系统依赖的 SQL。无 current、无 Run、目录不存在仍能查询；无选择、创建或重绑定副作用。不需要管理 UI。
- F3：`workspace.rs:242–248` 取得 CoreStore 锁后、SQL 写入前重新核对同一目录；现有确定性交错用例覆盖 check 完成后移动／替换，拒绝且原 current、记录数不变。本结论只覆盖用户要求的这一已证窗口；最后 metadata 核对与 SQLite commit 之间仍无文件系统原子性，不要求新增锁卷、监听或跨系统事务。身份碰撞的残余由 F1 身份判定承担。
- F4：主题 README 第 149 行已写 49 已认领、修复待复审；旧错误说明保留并在票 49 第 99、124–128 行勘误。票 48 的旧分支状态并非本轮整合内容，未改主仓票 48；父票 47 原字节未改。

## 证据适用性与限制

`pnpm-check-ff1ca78e` 的全部 101 个输入前后哈希匹配固定 HEAD，其中 4 个未跟踪生成 schema 文件与记录摘要相同；plan/stdout/stderr 原字节摘要全部匹配。代码提交至候选 HEAD 只有文档／证据变化。复用 310 项通过（175+1+7+9+3+6+49+24+36），不重跑全套；两项 ignored 没算通过。见 `evidence-audit.json`、`final-audit.json`。

本轮不重开原生应用、不构建 bundle、不更改 TCC。12 张旧图仅属 `1d6897fa`，不转作本轮 Replaced/Unverified 界面的实机证据。未扩验收到票 48 整合、P1 整体、文件监听、P0 旧禁区执行路径或稳定签名支持矩阵。

Spec：1 项可证缺陷，最高 P2；另 1 项 AC2 例外待用户接受。Standards 非本 reviewer 轴，不作结论。
