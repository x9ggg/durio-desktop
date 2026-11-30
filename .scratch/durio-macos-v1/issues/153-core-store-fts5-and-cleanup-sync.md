# 153：核心库 FTS5 全文检索与清除联动

ID: 153
Type: task
Status: ready-for-agent
State: closed
Resolution: completed（2026-12-01 用户接受）
Assignee: none
Blocked by: none
Parent: 150
Stage: P2
GitHub: none
GitHub last known: not-created
Sync: pending（2026-12-01 用户接受、本地 closed／completed 并快进合入 main；远端恢复并获授权后创建真实映射并回读）
Implementation baseline: b006bf57d
Updated: 2026-12-01（用户接受并快进合入 main）

父规格：[150：持久化 P2 收尾](150-persistence-p2-closing.md)（Wave 1，与 [151](151-full-backup-restore-and-revocation-ledger.md) 并行；**本票是父规格中唯一推进 `SCHEMA_VERSION` 的票：v54 → v55**）。依据：[票 19 Answer](19-storage.md#answer)（Q14、Q16、Q19、Q22 及默认值）、[CODING_STANDARDS.md](../../../CODING_STANDARDS.md) 及父规格确认默认 D1、D3。

## Goal

在核心库中基于 `rusqlite` `bundled` 内置 FTS5（`tokenize='trigram'`）建立全文索引（Schema v55），覆盖既有核心实体可读文本（单条 ≤ 64 KiB，绝不索引原始大对象 Blob 与凭证），在来源写入、内容清理、追踪彻底清除、项目彻底清除及账本重放的**同一 SQLite 事务**内原子维护，确保已清理／已清除内容与已知秘密零命中，并交付异步 `search_history` 命令与工作台「历史搜索」界面。

## Implementation Design

### 1. Schema 迁移 v55（`apps/desktop/src-tauri/src/store.rs`）

新增第 55 条迁移（单事务原子升级，迁移前自动拍迁移前快照）：

```sql
CREATE TABLE fts_document (
    id INTEGER PRIMARY KEY,
    entity_kind TEXT NOT NULL CHECK (entity_kind IN (
        'projectTitle', 'turnInput', 'runOutput',
        'verificationCheck', 'verificationConfirmation', 'verificationGap'
    )),
    entity_id TEXT NOT NULL,
    project_id TEXT NOT NULL REFERENCES project(id),
    workspace_id TEXT REFERENCES workspace(id),
    task_id TEXT REFERENCES task(id),
    run_id TEXT REFERENCES run(id),
    turn_id TEXT REFERENCES turn(id),
    recorded_at INTEGER NOT NULL,
    body TEXT NOT NULL,
    UNIQUE (entity_kind, entity_id)
) STRICT;
CREATE INDEX fts_document_project ON fts_document(project_id, recorded_at DESC);
CREATE INDEX fts_document_run ON fts_document(run_id) WHERE run_id IS NOT NULL;
CREATE INDEX fts_document_task ON fts_document(task_id) WHERE task_id IS NOT NULL;
CREATE INDEX fts_document_turn ON fts_document(turn_id) WHERE turn_id IS NOT NULL;

CREATE VIRTUAL TABLE fts_index USING fts5(
    body,
    content='fts_document',
    content_rowid='id',
    tokenize='trigram'
);

CREATE TRIGGER fts_document_ai AFTER INSERT ON fts_document BEGIN
    INSERT INTO fts_index(rowid, body) VALUES (new.id, new.body);
END;
CREATE TRIGGER fts_document_ad AFTER DELETE ON fts_document BEGIN
    INSERT INTO fts_index(fts_index, rowid, body) VALUES ('delete', old.id, old.body);
END;
CREATE TRIGGER fts_document_au AFTER UPDATE ON fts_document BEGIN
    INSERT INTO fts_index(fts_index, rowid, body) VALUES ('delete', old.id, old.body);
    INSERT INTO fts_index(rowid, body) VALUES (new.id, new.body);
END;
```

- **迁移内安全回填**（每条 `substr(..., 1, 16384)` 保证 UTF-8 安全且 ≤ 64 KiB，且严格跳过空串与 `content_cleared_at IS NOT NULL` 的 Run）：
  - `projectTitle`：来自 `project`（`name` 非空）。
  - `turnInput`：来自 `turn` 关联其最早未清理 `run`（仅当 `NOT EXISTS (SELECT 1 FROM run r2 WHERE r2.turn_id = turn.id AND r2.content_cleared_at IS NOT NULL)` 且 `input <> ''`；`run_id = NULL` 以兼容共享 Turn）。
  - `runOutput`：来自 `run`（`content_cleared_at IS NULL AND output IS NOT NULL AND output <> ''`）。
  - `verificationCheck`：来自 `verification_check` JOIN `tool_call` JOIN `run`（`r.content_cleared_at IS NULL`），用 `json_extract` 抽取 `item_key`、结论、`outcome.detail` 与 `problems[].path / message`。
  - `verificationConfirmation`：来自 `verification_confirmation` JOIN `task`（`note` 非空）。
  - `verificationGap`：来自 `verification_gap_acceptance` JOIN `task`（`conclusion || ' ' || reason` 非空）。
- 在 `store.rs` 添加 `revert_fts_for_test()`（`DROP TRIGGER ...; DROP TABLE fts_index; DROP TABLE fts_document;`）并挂载到 `revert_turn_context_workspace_for_test()` 顶部，保障全部既有旧库升级测试零回归。

### 2. 核心库 FTS5 同步与检索模块（`apps/desktop/src-tauri/src/store/fts.rs`）

- **截断边界**：`const MAX_FTS_BODY_BYTES: usize = 64 * 1024;`；`truncate_fts_body(text: &str) -> &str` 按 UTF-8 字符边界安全截断，保证每条入库正文 ≤ 64 KiB。
- **写入原语（全部在调用方同一 SQLite 事务内执行，使用 `ON CONFLICT(entity_kind, entity_id) DO UPDATE`，禁止 `INSERT OR REPLACE`）**：
  - `upsert_fts_document(tx, doc)`（正文 trim 后为空则改为删除对应文档）。
  - `store/projects.rs`：`open_workspace` 新建项目、`rename_project` 同步 `projectTitle`。
  - `store/runs.rs`：`accept_in` 同步 `turnInput`；`finish_run` 与 `fail_unfinished_runs`（当存在非空 `output` 且未清理时）同步 `runOutput`。
  - `store/verification.rs`：`record_check` 在 `!cleaned` 时同步 `verificationCheck`（从 `CheckResult` 提取结论、detail 与问题消息）。
  - `store/verification/decisions.rs`：`record_confirmation` 同步 `verificationConfirmation`；`record_gap_acceptance` 同步 `verificationGap`。
- **清除同事务删除原语（零漂移、账本重放自动覆盖）**：
  - `store/cleanup.rs::clear`：同事务 `DELETE FROM fts_document WHERE run_id = ?1 OR turn_id = (SELECT turn_id FROM run WHERE id = ?1)`。
  - `store/erasure.rs::erase`：同事务 `DELETE FROM fts_document WHERE run_id = ?1`；`!shared_turn` 时 `DELETE FROM fts_document WHERE turn_id = ?1`；`erase_task` 内 `DELETE FROM fts_document WHERE task_id = ?1`。
  - `store/project_erasure.rs::delete_project_leaf_to_root`：叶到根删除首步执行 `DELETE FROM fts_document WHERE project_id = ?1`；同步纳入 `count_project_rows()`；`estimate_project_db_bytes()` 跳过 `name LIKE 'fts_index%'` 影子表；`project_erasure/tests.rs` 登记 `fts_document` 于 `PROJECT_TABLES` 并显式豁免 `fts_index*` 虚／影子表。
- **检索方法（只读 WAL 快照，避免阻塞主写锁；D1）**：
  - `CoreStore::search_history(&self, query: &HistorySearchQuery) -> rusqlite::Result<HistorySearchResult>`（或在独立只读连接上执行）：
    - 空查询返回空命中与 `mode: Fts5Trigram`。
    - 字符数 `>= 3`：将查询转为 FTS5 转义短语（`format!("\"{}\"", trimmed.replace('"', "\"\""))`），经 `JOIN fts_index ON fts_index.rowid = d.id WHERE fts_index MATCH ?` 查询，按 `d.recorded_at DESC, d.id DESC`（或相关度＋时间）返回，带安全上下文摘录与匹配区间，`mode: Fts5Trigram`。
    - 字符数 `1–2`：转义 `%`/`_`/`\` 后执行 `d.body LIKE ? ESCAPE '\'` 受控回退（上限 ≤ 50 条），返回 `mode: ShortQueryFallback`（不报错、不误漏中文两字词，同时诚实披露模式）。
    - 支持 `project_id: Option<String>`、`entity_kinds: Option<Vec<HistoryEntityKind>>`、`limit`（默认 50，上限 100）；返回项附带 `project_name`、`workspace_label`、`workspace_removed`、`entity_kind`、`snippet`、`recorded_at` 与跳转 ID。

### 3. Protocol、Tauri 命令与前端「历史搜索」界面（D1、D3）

- `crates/protocol/src/app.rs`（同步 `pnpm protocol:gen`）：新增 `HistoryEntityKind`、`HistorySearchMode`、`HistorySearchQuery`、`HistorySearchHit`、`HistorySearchResult`。
- `apps/desktop/src-tauri/src/main.rs`：新增异步命令 `search_history(host, query)`（经 `off_main` 只读查询）。
- 前端：`apps/desktop/src/historySearchView.ts` + `historySearchView.test.ts` + `HistorySearchPanel.tsx`（在 `App.tsx` 的 `<Workbench />` 页签栏新增「历史搜索」页签）：
  - 搜索输入框（防抖 + 仅采纳最新请求防竞态）、范围切换（「当前项目」/「全部项目」）、类型过滤芯片（项目名 / 用户输入 / 模型回复 / 验证结论）。
  - 命中列表展示实体类型徽标、项目名、来源 Workspace 标签（含「已移除」）、时间与高亮摘录；点击命中可切换到对应项目（及回到工作台查看）。
  - 1–2 字查询时诚实显示短词回退提示，空结果与错误状态清晰呈现。

## File Ownership

- **新增**：`apps/desktop/src-tauri/src/store/fts.rs`、`apps/desktop/src-tauri/src/store/fts/tests.rs`、`apps/desktop/src/HistorySearchPanel.tsx`、`apps/desktop/src/historySearchView.ts`、`apps/desktop/src/historySearchView.test.ts`
- **修改**：`apps/desktop/src-tauri/src/store.rs`（`mod fts;` + 迁移 v55 + `revert_fts_for_test`）、`apps/desktop/src-tauri/src/store/projects.rs`、`apps/desktop/src-tauri/src/store/runs.rs`、`apps/desktop/src-tauri/src/store/verification.rs`、`apps/desktop/src-tauri/src/store/verification/decisions.rs`、`apps/desktop/src-tauri/src/store/cleanup.rs`、`apps/desktop/src-tauri/src/store/erasure.rs`、`apps/desktop/src-tauri/src/store/project_erasure.rs`（`delete_project_leaf_to_root`、`count_project_rows`、`estimate_project_db_bytes`）、`apps/desktop/src-tauri/src/project_erasure/tests.rs`、`apps/desktop/src-tauri/src/main.rs`、`crates/protocol/src/app.rs`（+ 生成 `packages/protocol/`）、`apps/desktop/src/App.tsx`

## Acceptance Criteria

- [x] 迁移 v54 → v55 在单事务内原子建立 `fts_document` 与 FTS5 `trigram` 虚表 `fts_index` 并正确回填既有未清理数据；已做内容清理的 Run 绝不被回填；全部既有旧库升级测试与 `all_core_tables_accounted_for_in_project_erasure` 通过。
- [x] 新写入的项目名、用户 Turn、模型最终回复、Verification 检查结论／人工确认／带缺口结束均在同一事务内进入 FTS；超 64 KiB 文本按 UTF-8 字符边界截断入索引；中英文 ≥ 3 字子串经 `fts5Trigram` 准确命中，1–2 字短词经 `shortQueryFallback` 准确命中且诚实标注，含引号／标点／FTS 保留词（`OR`/`NOT`/`*`/`-`）的查询绝不报错。
- [x] 执行追踪内容清理（`clean_run_content`）、追踪彻底清除（`erase_runs`）、项目彻底清除（`erase_project`）或账本重放（`ledger::replay`）后，被清理／清除对象的原文在 `fts_index` 与 `search_history`（含 1–2 字短词回退）均返回 **0 命中**，且 `rows_holding_for_test` 核对无残余。
- [x] 原始请求体／响应流 Blob、完整工具输出 Blob、附件快照与已知凭证绝不进入 `fts_document`/`fts_index`（含接缝 ② 端到端脱敏回读证明零明文）。
- [x] 完整 `pnpm check` exit 0，含接缝 ①②③ 全部新增测试。

## Comments

- 2026-11-30：从[父规格 150](150-persistence-p2-closing.md)拆出（Wave 1，与 [151](151-full-backup-restore-and-revocation-ledger.md) 并行，本规格唯一 Schema 迁移 v54 → v55，采纳确认默认 D1、D3），`Status: ready-for-agent`，`State: open`，发布于集成分支 `int/p2-persistence-closing-150`（基线 `b006bf57d`）。未实现产品、未推送、未写 GitHub。
- 2026-12-01，实现与核验（分支 `ticket/153-core-store-fts5-cleanup-sync` @ `573cc0631`，Wave 1，合并提交 `ac5b1efbd` ＋ 跨票 FTS 账本重放接缝测试 `77c23b359` 集成于 `int/p2-persistence-closing-150`，唯一 Schema 迁移 v54 → v55，待用户接受）：完成单事务前向迁移 v55（`fts_document` STRICT 表 + 外部内容 FTS5 `trigram` 虚表 `fts_index` + AI／AD／AU 触发器与既有未清理记录回填 + `revert_fts_for_test`）、`store/fts.rs` ≤ 64 KiB UTF-8 截断与同事务来源写入／崩溃恢复（含 `store/recovery.rs::reconcile_last_run`）同步、内容清理／追踪彻底清除（`turnInput` 精准删除且保留共享 Turn 上兄弟 Run 的 `runOutput`／`verificationCheck`）／项目彻底清除（同步纳入 `count_project_rows`、`estimate_project_db_bytes` 影子表过滤与 `all_core_tables_accounted_for_in_project_erasure`）及账本重放同事务零命中删除、异步只读 `search_history` 命令（≥ 3 字 `fts5Trigram` 安全短语转义与 1–2 字 `shortQueryFallback` 受控回退诚实标注），以及工作台「历史搜索」页签 `<HistorySearchPanel />` + `historySearchView.ts`（StrictMode 恢复与 `jumpingRef`／`mountedRef` 防护）。双路独立核验通过：`verifier-ts`（#201，复核 `573cc0631` 全部 #190 修复，typecheck、Biome `lint:ts` 245 文件 0/0、Prettier、desktop TS 775/775 与 Vite `build` 通过）与 `verifier-rust`（#202，复核 `573cc0631` 全部 #191 修复，`cargo fmt`、`protocol:check`、clippy 0 警告、50/50 单元测试与接缝 ② `run_manager::tests::fts::` 1/1 端到端脱敏回读通过）；跨票接缝测试 `77c23b359` 证明完整备份恢复＋账本重放后 FTS5 零命中；Wave 2 完成后集成分支 `409489c04` 通过完整 `pnpm check` exit 0（JS／TS 1,011 通过、Rust 1,540 通过／0 失败／26 ignored）。保持 `State: open（已实现于 int/p2-persistence-closing-150，待用户接受）`；未推送、未写 GitHub。
- 2026-12-01，用户接受并本地合入 `main`：`int/p2-persistence-closing-150` 完成双轴 `code-review` 修复提交 `b6d5634c4`（含 `search_history_observed` 统一至 `ObservedReadOnlyConn` 与 `historySearchView.ts` `effectiveScope` 收口），独立终审通过（`review-150-spec` 0 findings #241、`review-150-std` 0 hard violations #242），完整 `pnpm check` exit 0（1,013 JS／TS [desktop 795、Gateway 63、fixtures 155] ＋ 1,542 Rust／0 失败／26 ignored）。用户接受选项 1，`main` 从 `b006bf57d` 快进至 `b6d5634c4`；本地状态置为 `closed`／`completed`（当前以自动证据为主，尚无专项原生 UI 冒烟）；未推送、未写 GitHub。
