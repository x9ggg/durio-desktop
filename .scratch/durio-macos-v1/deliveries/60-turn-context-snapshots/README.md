# 票 60 交付：同一任务多轮对话与上下文快照

责任票：[60](../../issues/60-turn-context-snapshots.md)。分支 `codex/p1-60-turn-context-snapshots`，基线 `af1e6d7a`。

## 目录

| 路径 | 内容 |
| --- | --- |
| `plans/*.json` | `pnpm check:evidence` 的检查计划（RED／green） |
| `checks/red-*`、`checks/green-*` | `check:evidence` 原始记录（计划、stdout／stderr、输入哈希、判定） |
| `checks/pre-commit-*.txt` | 提交时 pre-commit hook（`pnpm check`）的原始输出；`*-failed-*` 为失败运行，原因见责任票 |
| `checks/crapper-*.txt`、`dryer-*.txt`、`mutator-*.txt` | 质量工具原始输出（会话 scratchpad 下的隔离副本上运行，见各文件首行）；`*-invalid-*` 为无效运行 |
| `native/` | 原生 WebView 观察：截图、核心库回读与说明（见其 README） |

## 接口摘要（供 61／71）

- UI → 宿主：`start_run(submission: TurnSubmission)`；`TurnSubmission { workspaceId, taskId: string | null, input, attachments: AttachmentRequest[], gateDecision: string | null, idempotencyKey }`。`AttachmentRequest = { kind: 'file', path } | { kind: 'selection', path, startLine, endLine, text, base }`（路径相对 Workspace 根，`base` 为选区所在缓冲依据的磁盘 SHA-256）。幂等摘要覆盖 Workspace、Task、脱敏输入与附件，不含门控决定。
- `RunSummary` 新增 `taskId`、`sessionId`、`turnId`、`turnSeq`；`RunDetail.turn: TurnView { id, gateChoice, context: ContextItem[] | null }`（`null` = 早于票 60，未记录）。`ContextItem { ordinal, role: instructionFile|projectManifest|projectFacts|attachment, path, lines, version, state: sent{snapshot,bytes,truncated}|read|notLoaded{reason}|absent|missing{reason} }`。快照内容经 `turn_context_content(runId, ordinal)` 读回（Blob 不存在为 `null`，损坏报错）。
- 宿主 → Gateway（协议 v6）：`HostFrame::StartRun.input` 为宿主组成的用户消息（附件块＋输入），新增 `context: RunContext { instructions: InstructionText[], projectFacts: string | null, history: PriorTurn[] }`。Gateway 经 Pi 的 ResourceLoader（`getAgentsFiles`／`getAppendSystemPrompt`）与内存 `SessionManager` 交给 Pi，并在入口核对形状。
- 核心库：迁移（`-- 票 60：`）新增 `turn.prompt_blob`、`buffer_decision.turn_id`、`turn_context` 表。`CoreStore::accept_run_once(new, &TurnInput, receipt)`；`TurnInput { task: Option<Continuation { task_id, last_turn }>, prompt, context, gate_decision }`；`task_turns(task_id)` 给出历史。
