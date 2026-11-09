# P1 修复候选独立 Spec 复审（a9928e98）

**结论：上一轮四组确定缺陷在候选中均已沿原触发链解决，未发现新的 P1／P2。另有 4 项 P3（3 项实现有误、1 项部分缺失）和若干可选建议，均不阻塞。**

- 候选 `a9928e981c4473bd6d8e49eeab129ea818741d26`，tree `391d6b0e11e154196431e06090119c78d6f6e905`；基线 `1baa4951d3635974d9b87b359541f97ab0001755`。
- 范围：`git diff 1baa4951 a9928e98 -- . ':!.scratch'` 的 52 个产品文件。重点是自上一轮候选 `beab473c` 以来的 24 个产品文件，即 53／62（`7ae6f01b`、`af344cad`、`8cb9509b`）、70（`9c1996fa`）、74（`9d456f76`、`43b1621d`）、69（`5bdf4c00`）。
- 方法：只读静态因果核对，代码一律经 `git show a9928e98:<path>` 读取。没有构建，没有运行测试，也没有改仓库。下文 path:line 均指 a9928e98。
- 规格：票 47 的 18 行映射；票 51、53、61、62、63、69、70、74 的验收；前置票 09（:46–100）与 21（:154）；HANDOFF「最新独立复审及待修队列」及其后两节；续接提示第三节 B；四个 `integrations/*-2026-11-09` 和对应 delivery。

## 一、四组缺陷的复核

### 53／51／61（原 Standards P1）：已解决

原触发链：完整扫描返回后，用户把 B 另存为并清掉源草稿，之后只写 A 的 Pi 继续，结果整批 Restore 删除了 B。

- 批次 `opened_at` 在扫描之前登记（`store/batches.rs:44–51`），所以扫描后发生的 Save As 落在窗口 `[opened_at, captured_at]` 内。
- Agent 的写入范围来自真实的交出记录：`store/review.rs:177–190`（`handed_over_at`／`process_leader`）和 `exact_targets`（`store/review.rs:335–355`）。全部是 Pi 写入步时，范围就是这些写入步的目标，B 不在其中。
- `Writers::origin`（`review.rs:121–137`）因此把 B 判为 `Outside { yours: true }`。`Restore::selected` 用 `partition` 把它排出选定集合（`restore.rs:286–311`），整批恢复不再删除 B；逐文件恢复返回 `NotInBatch`。
- 协调者给的约束逐条核对如下：
  - **不能只过滤 Pi 路径。** 以下情况范围都按整个根目录处理：没有步骤的 shell／dev_server 调用、写入步缺目标或目标在根目录外、与根目录重叠的 Agent 进程实例或 Background Job、找不到任何交出记录（`store/review.rs:194–205, 341–352`）。在整根范围内，用户的写入判为 `Mixed`，预检时成为 `RestoreConflict::MixedSource`（`restore.rs:354–356`），默认整批暂缓，不会覆盖。
  - **不能无声隐藏变化。** 审阅照常列出范围外的项，标「不在 Agent 写入范围」，另加「含你的修改」或「归属不确定」（`review.rs:647–675`）。整批恢复把它们记为 `RestoreItemOutcome::OutsideAgentReach` 保留项（`restore.rs:395–457`），界面逐项显示（`restoreView.ts:86–87, 104–111, 175–180`）。
  - **root 与别名。** Save 改记 `request.target`，即真实路径（`editor.rs:127–134`）；Save As 记解析后的目标（`editor.rs:266–275`）；文件树按 `Done.absolute／previous` 记录，二者都是 canonicalize 后的路径（`project_files.rs:203–222, 262–278`）；Pi 的目标按 `real_location` 记录（`run_manager/files.rs:209–225`）。
  - **目录。** 用户写入按子树匹配（`review.rs:126–129`）；Agent 范围包含 `mkdir -p` 建出的上级目录（`review.rs:140–146`）。
  - **rename 两侧。** `pair_renames` 只在两侧同在或同不在范围内时配对（`review.rs:588–616`）；配对后的 `origin` 按两侧一起计算。
  - **记录失败。** 保存结果没记下的算 `recorded: false`（`store/review.rs:209–224`）；文件树结果没记下的按意图的两侧算（`store/review.rs:371–405`）；写入步缺目标时按整根算。
  - **不锁死用户保存。** `publish` 只等待重叠的基线扫描阶段（`write_lease.rs:132–142`），不与 Run 的租约互斥。
- 票 09:93（「撤销某批次只针对其选定改动……无关用户内容保留」）、53:25（「用户已有内容属于基线」）和 63:27（「逐项报告成功、未动、冲突和未知」）对这条触发链都已满足。

### 62（原 Spec P3／Standards P2）：已解决

原触发链：A→B 之后，用户另存重建 A，或外部程序重建 A，源 A 一侧的来源被漏标。

- `Settled.writes` 对重命名同时读取 B 与原路径 A 的保存和恢复记录（`review.rs:286–297`）。
- `files()` 为 A 构造一个 `Side`，其结果版本为 `Absent`，当前版本为 A 此刻的磁盘对象（`review.rs:341–388`）。`after_result` 用 A 一侧有记录的保存说明此刻内容，给出「含你的修改」；说明不了的给出「归属不确定」（`review.rs:678–695`）。
- 这满足票 62:27「混合来源显示含用户修改或归属不确定」。旧接受因两侧都核对而失效，这条在 `af5b1966` 已实现，本轮没有改坏。

### 70（原 Spec P2）：已解决

原触发链：`https://h` 与 `https://h\` 的认证用途相同，但实际请求分别发往 `/responses` 和 `//responses`，旧 Run 因此拿到新路由的 Bearer。

- 认证用途和请求目标现在都由 `endpoint()` 的同一次 WHATWG 解析得出（`model_service.rs:36–51`），中继改用 `request_target`（`relay.rs:850`）。
- 用途相同时，`endpoint` 序列化的字符串相同，`request_target` 的字符串也就相同，因此实际路由相同。同源不同路径时用途不同，`check_purpose`／`usable` 拒发，返回 503（`model_service.rs:278–285`、`relay.rs:1028–1052`）。
- 同用途轮换和真正发送判定仍然保留。新用例 `send_boundary.rs:559–620` 覆盖了反斜杠、点段、`%2e`、制表符、主机大小写、多余斜杠（同一路由），以及 `/v2`、`/V1`、`%76`、`/v1/v1`（同源不同路径）。只封一个反斜杠样例的问题不存在。
- 满足票 70:26「凭证轮换在下一实际发送使用有效版本」，以及父规格「目标端点实质变化不属于单纯轮换」。

### 74（原双轴 P2）：已解决

原问题：整文件 mtime 不代表记录年龄；短时隔离降级时首个清理周期要等 1 小时；持锁 Blocked 时只准备了 host 日志。

- **逐行判龄。** `prune_open` 复用 `export::timed_record` 读取 `at`／`ts`（`diagnostics.rs:208–230`）。只有存在过期行时，才在日志锁内经私有 `.retain` 临时文件（`O_NOFOLLOW`、0600、`create_new`）整体替换（`diagnostics.rs:232–253`），并保留原 mtime，作为无法判龄行的上限。整文件 mtime 超过 7 天时整文件删除。特殊文件和 IO 失败都不替换（单测 `diagnostics.rs:439–462`）。
- **入口立即清理。** `maintain_retention` 先同步执行一次 `retain_recent`，再启动只持弱引用的每小时周期（`diagnostics.rs:27–44`）。它在 `start_in_account` 的入口调用（`host.rs:237`），早于核心库打开、隔离自检和 Blocked／Ready 分支。持锁 Blocked（如 SchemaTooNew）和隔离降级因此都在启动时清理，并按周期覆盖 host、gateway、supervisor 三类日志，且不会新建子进程日志。
- **无锁失败不碰旧 owner 的数据。** `RollingLog::prepare` 和 `rotate` 不再清理（`diagnostics.rs:93–101, 185–191`）。`failed_startup` 只在 `AppDataArea` 已登记为 Tauri state，也就是持锁时才追加日志（`main.rs:906–914`）。instance 正控见 `instance.rs:240–268`。
- **其余要求。** append 保持 10 MB 大小轮转，归档最多到 `.9`（`diagnostics.rs:134–151, 185–191`）；三天导出与脱敏没有改动。满足票 21:154「每进程 10 MB 轮转、保留 7 天、每进程 ≤ 10 个文件」。

## 二、发现

### (a) 规格要求但缺失或只做了一部分

**A-1 · P3 · 74：持锁状态下的早期启动失败没有日志保留维护。**

- 规格：21:154「保留 7 天」；续接提示 B4「共同 owned Host 入口先做一次有界清理再启动弱引用周期」。
- 位置：`main.rs:801`（`app.manage(primary.area.clone())`，此时已持锁）、`main.rs:888`、`host.rs:177–181`、`host.rs:237`。
- 触发链：主实例已取得数据区锁，`app_cache_dir()` 返回 Err，或 `current_exe()` 失败。`launch_claimed` 在调用 `start_in_account` 之前就返回 Err，`maintain_retention` 从未执行。`failed_startup` 显示诊断窗，`AppDataArea` 仍作为 Tauri state 持锁。该窗口停留期间，三类日志的过期记录和归档都不会清理，这个持锁所有者没有维护权的执行者。
- 影响：触发条件很少见，只出现在诊断窗口期间，所以定为 P3。
- 可选建议：把 `maintain_retention(&area)` 移到 `launch_claimed` 开头，或移到 `setup` 中 `app.manage` 之后。

### (b) 规格没要求的行为

未发现越出规格的新增产品行为。以下两项是有依据的取舍，只作评论：

- 整根批次（shell）中，用户保存了 Agent 没碰过的文件，也会判为 `Mixed`，整批默认暂缓。这符合 09:95「来源不清……不能自动覆盖」和「整批预检发现冲突时默认整批暂缓」，代价是 shell 批次中暂缓比较常见。
- 范围外的项不能逐文件恢复，返回 `NotInBatch`，界面也不给按钮（`restore.rs:305–310`、`restoreView.ts:40–45`）。09:95 写有「再选择合并、明确恢复目标或只恢复无冲突项」。对「归属不确定」的范围外项，用户目前没有任何在 durio 内显式恢复到基线的入口。这不会造成数据丢失，但如果之后要补「明确恢复目标」的入口，这里会受影响。见可选建议 S-1。

### (c) 看似实现了、但实现有误

**C-1 · P3 · 53／62：中途失败的保存不计为用户写入。**

- 规格：62:27「用户保存……改变相关内容时……混合来源显示含用户修改或归属不确定」；09:55「无法区分……时，标为归属不确定，不默认认作 Agent 独占改动」。
- 位置：`editor.rs:416–435`（`write_in_place` 先截断再写，注释写明「中途失败可能留下部分内容」，结果记为 `WriteFailed` 且 `written` 为 None）；`store/review.rs:209–224`（`user_saves` 只取 `written_sha256 IS NOT NULL OR outcome IS NULL`）。
- 触发链：在 Pi 的精确批次中，Pi 写了 A，用户随后在编辑器保存 A；`write_all` 中途失败（例如磁盘满）。A 留下部分内容，记录为 `outcome = WriteFailed`、`written_sha256 = NULL`。结果检查点捕获了这份部分内容。`user_saves` 不收这条记录，所以 `origin = Agent`：审阅不显示「含你的修改／归属不确定」，整批 Restore 不暂缓，直接把 A 写回基线。整根批次的路径相同。
- 影响：用户的完整文本仍留在脏缓冲中，Restore 的编辑器交接会拦住它，所以实际内容损失有限，但来源标示错了。定为 P3。
- 可选建议：`WriteFailed` 且 `disk` 与保存前版本不同时，算 `recorded: false`；或者直接把 `outcome` 为 `WriteFailed` 的保存算作结果未知。Save As 的 `WriteFailed`（`editor.rs:321`，`create_new` 已建出文件）同理。

**C-2 · P3 · 53：Pi 经根目录内悬空 symlink 写入时，被判为范围外。**

- 规格：09:81「无法可靠判断……时保留真实观察结果，不伪造来源」；09:83「symlink：保护链接对象本身」；53:28「恢复依据保持准确」。
- 位置：`run_manager/files.rs:217–221`（目标按 `real_location` 记录）；`file_tools.rs:70–80`（悬空链接 canonicalize 失败，回退到父目录，于是记录链接路径本身）；`file_tools.rs:169–170`（`base64 -D > "$f"` 跟随链接，建出链接指向的文件）；`review.rs:140–146`。
- 触发链：Workspace 中有 `root/l -> root/x`，`x` 不存在。Pi 执行 `write l`，`begin_step` 记下的目标是 `root/l`；shell 重定向随链接建出 `root/x`。快照中 `x` 是 Created，`l` 不变，所以 `reached(root/x)` 为 false，`x` 判为 `Outside { yours: false }`，标「不在 Agent 写入范围／归属不确定」。整批 Restore 把它记为保留，不删除；逐文件恢复也被拒（`NotInBatch`）。结果是 Agent 写入的文件既被错标为范围外，又无法在 durio 内撤销。
- 影响：保守，不丢用户数据，只出现在特定的链接布局下。定为 P3。
- 可选建议：`real_location` 遇到悬空链接时，按 `readlink` 解析最后一段；或者写入步目标是链接时，范围按整根算。

**C-3 · P3 · 53：结果未知的文件树操作按未解析的意图路径匹配。**

- 规格：同 C-1。另有续接提示 B1「要覆盖真实 root／别名……和记录失败」。
- 位置：`store/review.rs:394–405`（`intended` 用 `root.join(parent).join(name)`，没有 canonicalize）；对照 `project_files.rs:203–222`，实际执行时会对上级 canonicalize。
- 触发链：根目录内有 `root/alias -> root/real`。用户在文件树的 `alias/` 下新建或删除文件，而结果写入记录失败（`outcome` 为 NULL）。意图路径是 `root/alias/f`，磁盘变化发生在 `root/real/f`，`origin` 匹配不上。在整根批次中，这一项判为 `Agent`，整批 Restore 会删掉或还原用户刚做的改动，且不暂缓。
- 影响：需要「结果没记下」和「经别名目录」两个条件同时成立。定为 P3。
- 可选建议：`intended` 对上级目录按当时的 `real_location` 解析；如果做不到，就退化为整根都算用户写入（`recorded: false`）。

## 三、对既有验收的回归核对

| 票／行 | 核对结果 |
| --- | --- |
| 51:25–29 | Save／Save As 的门控、保留和交接没有因记录路径改为真实路径而改变语义；`reserve_save_as` 与 `begin_publication` 沿用 `beab473c`。 |
| 53:25–29 | 基线捕获、串行和不完整阻断没有改动。新增的 `batch_writers` 查询失败时按「读不出」报错（`review.rs:327–330`），不默认放行。 |
| 61:26, 28 | 写入步的登记失败仍按缺口停止 Run（`run_manager/files.rs:226–231`）；交出记录只读，没有改动。 |
| 62:25–29 | 整批接受仍要求列出全部改动，包括范围外项（`review.rs:427–454`）；两侧重命名的过时判定保留。 |
| 63:25–29 | 预检、默认整批暂缓、逐项报告和部分恢复不冒充整批成功均保留。保留项不计入整体状态（`store/restore.rs:263–284`），`restored_writes` 只取 `restored`。 |
| 69:25–29 | `5bdf4c00` 只收窄了在途输入的脱敏范围，没有放松拒绝或回落规则。 |
| 70:25–30 | 配置冻结、轮换、停用和重试的边界没有改动，只替换了 URL 的生成方式。 |
| 74:26（经 21:154） | 见第一节。导出、0600、`O_NOFOLLOW` 保持不变。 |
| 47 责任 3、7、11 | 对应的可观察行为没有被破坏。原生和 Tier A 的证据仍按各自适用范围另行补齐，本复审不替代。 |

## 四、对已裁定取舍的评论（不作缺陷）

- **70 的 v1 记录不升级。** 只有修复前用非常规写法保存的地址受影响。真实 Keychain 尚未使用，所以合理。如果以后真实数据先于升级出现，再按 v2 标记失效处理。
- **53 的保留项写入 `restore_item`。** 不新增迁移，只在 `outcome` 的 JSON 中加一个新 tag。旧读者会解析失败。P1 尚未交付，所以可以接受。
- **53 的三条已知限制。** 已核对实现与表述一致。补充一点：限制 1 不只适用于 Terminal／shell，也适用于外部编辑器在批次期间对 Pi 目标的写入，这类写入同样会被视为 Agent 改动并被整批恢复覆盖。这属于 09:64「未经协调的外部写竞争」的范围，建议把它写进限制说明，让说明更完整。

## 五、可选建议（非缺陷）

- **S-1（09:95）**：给「归属不确定」的范围外项提供明确的「恢复到基线」入口（逐文件、需确认），与 `NotInBatch` 区分开。
- **S-2（70）**：`route` 把 Provider 发来的 `rest` 原样拼接（`relay.rs:1099–1108`），reqwest 重新解析时会规范化 `/../` 和 `%2e%2e`，因此最终路径可以越出用途绑定的 base 路径。调用方是受信 Gateway，项目进程的回环访问已被隔离拒绝，所以不是本轮缺陷。建议拒绝含点段的 `rest`，或对拼接结果检查其路径仍以 endpoint 路径为前缀。
- **S-3（70）**：`relay.rs:850` 的 `expect` 依赖上游判定已经能解析地址。现有路径确实都能保证这一点（环境凭证带用途，命名凭证经 `check_purpose`／`usable`），但如果改成拒发而不是 panic，失败可以留在 Trace 里。
- **S-4（74，偏 Standards）**：`maintain_retention` 在异步启动线程上同步扫描，最多 30 个 10 MB 文件，持有 `writing` 锁；周期清理也在 tokio 任务里做阻塞 IO。建议放到 `spawn_blocking`。
- **S-5（53）**：Pi 写入目标经 `redactor.redact` 记录（`run_manager/files.rs:220`）。路径如果恰好含已知秘密，目标会被改写，进而判为范围外（保守处理）。可以在交接说明中注明。
