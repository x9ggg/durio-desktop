# 票 49 Standards 独立复审

候选：`4baa82412797321b0add237dc810fd04f10f364b...edae5e186b1699a669bb1f708f6d778b87317b44`；最终代码 `1d6897fae103cee075132102749bd54f12c26b38`；工作树 `/Users/nineofour/.codex/worktrees/durio-p1-49-open-workspace/Durio-desktop`。提供的 source.diff SHA-256 `c6ebdae475177c97982f9252abe2ebe2efde3c8a6301ad0c876c3aba8102d8c1` 已匹配，审前审后工作区干净。

## 正式发现

### S1 — P2：原路径的新目录自动继承旧 Workspace／Project

位置：`apps/desktop/src-tauri/src/workspace.rs:108-118`（新目录判定）及 `apps/desktop/src-tauri/src/store.rs:296-306`（复用查询）。片段：`if real != Path::new(root)`、`WHERE root_path = ?1`、`Some(found) => found`。

依据：`.scratch/durio-macos-v1/issues/22-project-workbench.md:95` 明确“原路径被其他目录占用时不自动复用旧身份、记忆与权限”；票 03 `03-domain-identities.md:102` 同样规定。票 49 明确沿用票 22 与父 47 的领域契约，且自己要求打开“正确 Workspace”及目录变化验证。该规则对单 Workspace 也适用，不能仅因实现者在剩余问题中写“后续多 Workspace”便自动延后。

具体触发：打开 A → 把 A 改名（此时 current() 正确报告 unavailable/missing）→ 原路径 mkdir 建立不同 inode 的 B → current() 自动报告 available，Workspace／Project 仍是 A；再打开 B，结果为 Opened/reused=true，仍是 A。新 Run 可用性判定也消费这个 available。新路径检查把字符串路径一致当作目录身份一致，继承既有记录时没有核对目录是否还是原对象。

证据：隔离探针 `frozen2/reviewprobe/src/main.rs`，生产 workspace/store/data_area/blob_store/shared 及平台／协议源码来自冻结 HEAD；参与执行的生产模块未修改，字节核对见 `probe-audit.json`。`probe4.stdout` 记录 inode `193477428` → `193477435`，两次 Workspace ID 都是 `01a1a058-8469-767f-8661-fe372f66ddd1`，`sameIdentity=true`、`reused=true`；`probe4.stderr` 为不应继承身份的断言失败，exit 101。只操作合成 HOME 路径、临时项目及临时应用数据区，没有 Gateway／模型／Keychain／TCC 交互。

建议：持久记录足以辨别该目录的身份，在当前状态与再次打开时核对；对象变化时保持不可用或要求明确建立新身份，不能直接恢复为旧身份的可用 Workspace。这里不要求实现完整多 Workspace 管理或重新定位 UI。

### S2 — P3：当前入口仍说票 49 未认领、未实施

位置：`.scratch/durio-macos-v1/README.md:149`（同一修改文件遗留当前状态）；与本票改动的 `README.md:10,14` 相矛盾。尾段仍写“49–76 未认领、未实施”，上表已声明票 49 完成实现与验证、等待复审。

依据：同文件 `README.md:147` 要求“逐票元数据是状态来源，本表随票据更新”；`docs/agents/issue-tracker.md:5,11` 将主题入口作为读取任务的先行来源。该句是“当前活动认领”，不是标记过的历史快照。应同步为票 48、49 当前认领及 50–76 未开始，避免接续者按入口误判责任。非阻塞文档一致性问题。

## 标准、证据与范围

已读 code-review／ub-mode，AGENTS.md、tracker/domain/research/testing、GLOSSARY、ADR 0001／0002，票 49／父 47／票 22／21／08 的相关现行决议，并为身份问题读取票 03。

- 已存 `pnpm check` receipt 为最终代码 `1d6897fa` 的 PASS；101 个当前输入与 receipt 一致、前后哈希一致、plan/stdout/stderr 原字节哈希一致（`evidence-audit.json`）。后续至 HEAD 仅文档变化，因此复用，不重跑全套。
- 已检查 RED／GREEN、crapper／dryer／mutator 摘要及原始关键报告。不把票 43 的 CRAP 例外用于票 49；旧 GatewayPanel 的 12 是本票未改的历史函数，不强行报成此次新增问题。新增／修改工作台逻辑未发现指标外的强制标准违反。
- 未发现需要单列的 baseline smell；没有把测试数量、覆盖率或可选重构当成阻塞。
- TCC 证据限 ad-hoc debug 桌面文件夹，不证明 Tier A 稳定签名与所有保护位置。此审查未操作原生界面或权限。
- 不评审／整合票 48 既有缺陷，不修改源码／票据，不提交／推送／合并／写 GitHub。

## 动作日志与探针限制

1. 读取技能、规范、现行责任票及交付记录，核对 Git 与固定 diff；只做 read-only 查询。
2. 阅读完整产品 diff 及相邻身份、Run 受理、持久化、前端同步逻辑；核对证据适用性。
3. 在独有 `/tmp/durio49-standards-lzv7y7ep` 建立源码副本。第一次完整归档遇到历史实验绝对 symlink，Python 安全解压拒绝；保留 `frozen/` 与 `probe.stderr`，未执行任何产品行为。改用仅 apps/crates/Cargo 的源码归档至 `frozen2/`。
4. 最小 Cargo harness 直接链接未改动生产模块，先有两次模块路径 setup compile failure（`probe2.stderr`、`probe3.stderr` 原样保留）。改正仅 harness 布局后，首次可执行行为运行 `probe4` 复现 S1。没有改产品逻辑来制造失败。
5. 探针是有原始 stdout/stderr 与源码哈希的定向实验，不冒充仓库正式 TDD RED/check:evidence receipt；没有运行完整 Tauri 或实际 Run。S1 的 current/open 返回值来自真实生产实现与真实 SQLite 临时核心库。
6. 回读 Git 仍干净，保存报告、证据审计与源文件校验。

Standards：2 项（1 个已证实 P2 行为缺陷、1 个非阻塞 P3 文档矛盾），最严重 P2；可选 smells 0。Spec 轴由独立 reviewer 报告，本报告不代替其结论。
