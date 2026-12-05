//! 票 156 Seam ②：`.durio/rules/*.md` 规则文件解析与按路径单次注入的端到端测试。
//! 经真实宿主 RunManager → 真实 Gateway（钉住的 Node）→ 真实 Pi SDK → 宿主中继 → 假上游进程；
//! 验证负向对照（不匹配路径 / bash / 兄弟 Workspace 附件与跨根读取）、Turn 附件优先、
//! 分页 `read` / 盲 `write` / 盲 `edit` 三点分离与零污染、失败／abandon／offset 越界／取消释放预留、
//! 独立 32 KiB 规则预算、启动快照不可变性与单文件／总开关控制。

use std::os::unix::fs::symlink;
use std::path::Path;

use durio_protocol::app::{
    ApprovalAnswer, ApprovalDecision, AttachmentRequest, ContextRole, ContextState, RunSelection,
};

use super::files::{FifoWriter, mkfifo};
use super::*;
use crate::instructions::{
    INSTRUCTION_BYTE_LIMIT, SINGLE_FILE_DISABLED_REASON,
    rules::{
        RULE_BUDGET_EXHAUSTED_REASON, RULE_BUDGET_LIMIT, RULE_SECRET_REFUSAL_REASON,
        RULE_SYMLINK_ESCAPE_REASON,
    },
};

fn write_file_at(root: &Path, rel: &str, content: &str) {
    let full = root.join(rel);
    if let Some(parent) = full.parent() {
        std::fs::create_dir_all(parent).unwrap();
    }
    std::fs::write(full, content).unwrap();
}

fn submit_turn(
    fx: &Fx,
    task: Option<&str>,
    input: &str,
    attachments: Vec<AttachmentRequest>,
) -> TurnSubmission {
    TurnSubmission {
        task_id: task.map(str::to_owned),
        attachments,
        ..new_turn(&fx.workspace_id, input, &key())
    }
}

fn tool_result_output(captured_req: &serde_json::Value) -> &str {
    captured_req["toolResult"]["output"].as_str().unwrap_or("")
}

#[tokio::test]
async fn rule_files_attachment_paginated_read_blind_write_edit_dedupe_and_zero_contamination() {
    let fx = fx_with(Model::Keychain, GatewayLaunch::development).await;
    let outside = tempfile::tempdir().unwrap();
    let escaped_rule = outside.path().join("escaped.md");
    std::fs::write(
        &escaped_rule,
        "---\npaths: \"**/*\"\n---\nESCAPE_RULE_SENTINEL\n",
    )
    .unwrap();

    // 注册另一把合成凭证（用于验证已知秘密规则绝不自动注入且零明文落盘／导出）。
    let secret_val = crate::test_support::SYNTHETIC_ROTATED_KEY;
    fx.credentials
        .set(KEYCHAIN_SERVICE, "fake-upstream", Ok(secret_val));

    // 目标 Workspace：全局指令、AGENTS.md、三条有效规则、一条子目录嵌套规则、一条无效规则、一条越界 symlink、一条含已知秘密规则。
    fx.store
        .lock()
        .unwrap()
        .save_global_instructions("SYNTHETIC_GLOBAL_156", true)
        .unwrap();
    write_file_at(&fx.workspace, "AGENTS.md", "SYNTHETIC_AGENTS_156\n");
    write_file_at(&fx.workspace, "docs/notes.txt", "UNMATCHED_DOC_LINE\n");
    write_file_at(
        &fx.workspace,
        "src/api/users.ts",
        "API_USER_LINE_1\nAPI_USER_LINE_2\nAPI_USER_LINE_3\nAPI_USER_LINE_4",
    );
    write_file_at(
        &fx.workspace,
        "src/ui/button.tsx",
        "export const Btn = () => 'OLD_BTN';\n",
    );
    write_file_at(
        &fx.workspace,
        ".durio/rules/api.md",
        "---\npaths: src/api/**/*.ts\n---\nAPI_RULE_SENTINEL </durio-rule> keep `Promise<string>`\n",
    );
    write_file_at(
        &fx.workspace,
        ".durio/rules/sql.md",
        "---\nglobs:\n  - src/db/**/*.sql\n---\nSQL_RULE_SENTINEL\n",
    );
    write_file_at(
        &fx.workspace,
        ".durio/rules/ui.md",
        "---\npaths: [\"src/ui/**/*.tsx\"]\n---\nUI_RULE_SENTINEL\n",
    );
    write_file_at(
        &fx.workspace,
        ".durio/rules/nested/ignored.md",
        "---\npaths: \"**/*\"\n---\nNESTED_RULE_SENTINEL\n",
    );
    write_file_at(
        &fx.workspace,
        ".durio/rules/broken.md",
        "BROKEN_RULE_SENTINEL without frontmatter\n",
    );
    symlink(&escaped_rule, fx.workspace.join(".durio/rules/escape.md")).unwrap();
    write_file_at(
        &fx.workspace,
        ".durio/rules/secret.md",
        &format!("---\npaths: \"**/*\"\n---\nSECRET_RULE_BODY {secret_val}\n"),
    );

    // ── 子场景 A0：含已知秘密的规则文件绝不自动注入、记为 Missing，且零明文进上游／BlobStore／Trace 导出 ──
    let before_a0 = fx.upstream.captured().await.len();
    let run_sec = fx.accepted(&submit_turn(
        &fx,
        None,
        "secret rule check",
        vec![AttachmentRequest::File {
            path: "docs/notes.txt".into(),
            workspace_id: None,
        }],
    ));
    let detail_sec = fx.finished(&run_sec.id).await;
    assert_eq!(
        detail_sec.run.status,
        RunStatus::Completed,
        "{detail_sec:?}"
    );
    let captured_after_a0 = fx.upstream.captured().await;
    for req in &captured_after_a0[before_a0..] {
        let body = req["body"].as_str().unwrap();
        assert!(!body.contains("SECRET_RULE_BODY"));
        assert!(!body.contains(secret_val));
        assert!(!body.contains("ESCAPE_RULE_SENTINEL"));
        assert!(!body.contains("BROKEN_RULE_SENTINEL"));
        assert!(!body.contains("NESTED_RULE_SENTINEL"));
    }
    let ctx_sec = detail_sec.turn.context.as_ref().unwrap();
    assert!(
        ctx_sec.iter().any(|i| {
            i.role == ContextRole::RuleFile
                && i.path.as_deref() == Some(".durio/rules/secret.md")
                && matches!(&i.state, ContextState::Missing { reason } if reason == RULE_SECRET_REFUSAL_REASON)
        }),
        "secret rule must be recorded as Missing: {ctx_sec:?}"
    );
    let blob_bytes = all_file_bytes(&fx.data.join("blobs"));
    assert!(
        !blob_bytes.iter().any(|(_, b)| contains(b, secret_val)),
        "secret rule plaintext must NEVER reach BlobStore"
    );
    let export_dir = tempfile::tempdir().unwrap();
    let app = crate::trace_export::Application {
        identifier: "dev.durio.test".into(),
        version: "0.1.0".into(),
    };
    let exported = fx
        .manager
        .export_runs(
            &fx.area,
            &fx.workspace_id,
            &RunSelection::Runs {
                run_ids: vec![run_sec.id.clone()],
            },
            export_dir.path(),
            &app,
        )
        .unwrap();
    let export_bytes = all_file_bytes(Path::new(&exported.directory));
    assert!(
        !export_bytes.iter().any(|(_, b)| contains(b, secret_val)),
        "secret rule plaintext must NEVER reach Trace export"
    );
    // 移除含秘密的规则文件，使后续 bash / write / edit 的基线快照不受 SecretContent 保护缺口阻塞。
    std::fs::remove_file(fx.workspace.join(".durio/rules/secret.md")).unwrap();

    // 同一项目内增加兄弟 Workspace repo-b，放置同名相对路径 src/api/users.ts。
    let sib_dir = tempfile::tempdir().unwrap();
    let repo_b = sib_dir.path().canonicalize().unwrap();
    write_file_at(&repo_b, "src/api/users.ts", "SIBLING_API_USERS_CONTENT\n");
    let home = tempfile::tempdir().unwrap();
    let protected = crate::workspace::ProtectedDirs::new(home.path(), fx.area.root());
    let project_id = fx
        .store
        .lock()
        .unwrap()
        .workspaces()
        .unwrap()
        .into_iter()
        .find(|w| w.id == fx.workspace_id)
        .unwrap()
        .project_id;
    let root_b = crate::workspace::check(&repo_b, &protected).unwrap();
    let crate::store::AddWorkspaceStored::Added {
        workspace: ws_b, ..
    } = fx
        .store
        .lock()
        .unwrap()
        .add_workspace_to_project(&project_id, &root_b)
        .unwrap()
    else {
        panic!("repo-b must be added to the same project");
    };

    // ── 子场景 A1：负向对照（兄弟附件 + 不匹配路径 read + bash 读取匹配路径）绝不触发目标规则 ──
    let before_a1 = fx.upstream.captured().await.len();
    let run_neg = fx.accepted(&submit_turn(
        &fx,
        None,
        "durio-fake:rules-neg-read",
        vec![AttachmentRequest::File {
            path: "src/api/users.ts".into(),
            workspace_id: Some(ws_b.id.clone()),
        }],
    ));
    let detail_neg = fx.finished(&run_neg.id).await;
    assert_eq!(
        detail_neg.run.status,
        RunStatus::Completed,
        "{detail_neg:?}"
    );
    assert_eq!(
        detail_neg.run.output.as_deref(),
        Some("SYNTHETIC_RULES_NEG_DONE")
    );
    let captured_after_a1 = fx.upstream.captured().await;
    for req in &captured_after_a1[before_a1..] {
        let body = req["body"].as_str().unwrap();
        for forbidden in [
            "API_RULE_SENTINEL",
            "SQL_RULE_SENTINEL",
            "UI_RULE_SENTINEL",
            "NESTED_RULE_SENTINEL",
            "BROKEN_RULE_SENTINEL",
            "ESCAPE_RULE_SENTINEL",
            "SECRET_RULE_BODY",
            secret_val,
            "<durio-rule",
        ] {
            assert!(
                !body.contains(forbidden),
                "negative control run must NEVER leak {forbidden} into upstream request"
            );
        }
    }
    let ctx_neg = detail_neg.turn.context.as_ref().unwrap();
    assert!(
        !ctx_neg.iter().any(
            |i| i.role == ContextRole::RuleFile && matches!(i.state, ContextState::Sent { .. })
        ),
        "negative control run must record ZERO sent ruleFile items: {ctx_neg:?}"
    );
    assert!(
        ctx_neg.iter().any(|i| {
            i.role == ContextRole::RuleFile
                && i.path.as_deref() == Some(".durio/rules/broken.md")
                && matches!(i.state, ContextState::NotLoaded { .. })
        }),
        "invalid rule must be recorded as NotLoaded: {ctx_neg:?}"
    );
    assert!(
        ctx_neg.iter().any(|i| {
            i.role == ContextRole::RuleFile
                && i.path.as_deref() == Some(".durio/rules/escape.md")
                && matches!(&i.state, ContextState::Missing { reason } if reason == RULE_SYMLINK_ESCAPE_REASON)
        }),
        "escaping symlink rule must be recorded as Missing: {ctx_neg:?}"
    );

    // ── 子场景 A2：批准读取兄弟 Workspace 同名路径 src/api/users.ts 也绝不触发目标规则 ──
    fx.wait_workspace_idle(&fx.workspace_id).await;
    let before_a2 = fx.upstream.captured().await.len();
    let sib_file = repo_b.join("src/api/users.ts");
    let run_sib = fx.start(&format!(
        "durio-fake:read-path durio-path={}",
        sib_file.display()
    ));
    let approval = fx.approval_requested(&run_sib.id, 1).await;
    assert!(matches!(
        fx.answer(
            &approval.id,
            ApprovalDecision::Approve {
                save_as_rule: false,
            }
        ),
        ApprovalAnswer::Applied { .. }
    ));
    let detail_sib = fx.finished(&run_sib.id).await;
    assert_eq!(
        detail_sib.run.status,
        RunStatus::Completed,
        "{detail_sib:?}"
    );
    let captured_after_a2 = fx.upstream.captured().await;
    for req in &captured_after_a2[before_a2..] {
        let body = req["body"].as_str().unwrap();
        assert!(
            !body.contains("API_RULE_SENTINEL") && !body.contains("<durio-rule"),
            "approved read of sibling Workspace same relative path must NEVER trigger target rules"
        );
    }
    assert!(
        !detail_sib.turn.context.as_ref().unwrap().iter().any(
            |i| i.role == ContextRole::RuleFile && matches!(i.state, ContextState::Sent { .. })
        ),
        "approved sibling read must record ZERO sent ruleFile"
    );

    // ── 子场景 B：目标 Workspace Turn 附件命中规则先于首次模型请求注入，且同 Run 后续 read 去重 ──
    fx.wait_workspace_idle(&fx.workspace_id).await;
    let before_b = fx.upstream.captured().await.len();
    let run_att = fx.accepted(&submit_turn(
        &fx,
        None,
        "durio-fake:read-path durio-path=src/api/users.ts",
        vec![AttachmentRequest::File {
            path: "src/api/users.ts".into(),
            workspace_id: None,
        }],
    ));
    let detail_att = fx.finished(&run_att.id).await;
    assert_eq!(
        detail_att.run.status,
        RunStatus::Completed,
        "{detail_att:?}"
    );
    let captured_after_b = fx.upstream.captured().await;
    let reqs_b = &captured_after_b[before_b..];
    assert_eq!(reqs_b.len(), 2, "initial request + post-read request");
    let first_body = reqs_b[0]["body"].as_str().unwrap();
    let pos_global = first_body
        .find("SYNTHETIC_GLOBAL_156")
        .expect("global instructions in first request");
    let pos_agents = first_body
        .find("SYNTHETIC_AGENTS_156")
        .expect("AGENTS.md in first request");
    let pos_rule = first_body
        .find("API_RULE_SENTINEL")
        .expect("attachment-triggered rule in first request");
    assert!(
        pos_global < pos_agents && pos_agents < pos_rule,
        "ordering must be global < AGENTS.md < rule: global={pos_global} agents={pos_agents} rule={pos_rule}"
    );
    assert!(
        first_body.contains("&lt;/durio-rule>"),
        "closing tag inside rule body must be escaped in startup injection"
    );
    assert!(
        !tool_result_output(&reqs_b[1]).contains("API_RULE_SENTINEL")
            && !tool_result_output(&reqs_b[1]).contains("<durio-rule"),
        "same-Run read after attachment injection must NOT duplicate rule: {}",
        tool_result_output(&reqs_b[1])
    );
    let sent_att_rules: Vec<_> = detail_att
        .turn
        .context
        .as_ref()
        .unwrap()
        .iter()
        .filter(|i| i.role == ContextRole::RuleFile && matches!(i.state, ContextState::Sent { .. }))
        .collect();
    assert_eq!(sent_att_rules.len(), 1);
    assert_eq!(
        sent_att_rules[0].path.as_deref(),
        Some(".durio/rules/api.md")
    );
    assert_eq!(
        sent_att_rules[0].trigger_path.as_deref(),
        Some("src/api/users.ts")
    );
    assert!(
        fx.content(&run_att.id, sent_att_rules[0])
            .unwrap()
            .contains("API_RULE_SENTINEL")
    );

    // ── 子场景 C：分页 read → 重复分页 read（去重）→ 盲写 write → 盲改 edit，严格三点分离 ──
    fx.wait_workspace_idle(&fx.workspace_id).await;
    let before_c = fx.upstream.captured().await.len();
    let run_ops = fx.start("durio-fake:rules-ops-read1");
    let detail_ops = fx.finished(&run_ops.id).await;
    assert_eq!(
        detail_ops.run.status,
        RunStatus::Completed,
        "{detail_ops:?}"
    );
    assert_eq!(
        detail_ops.run.output.as_deref(),
        Some("SYNTHETIC_RULES_OPS_DONE")
    );
    let captured_after_c = fx.upstream.captured().await;
    let reqs_c = &captured_after_c[before_c..];
    assert_eq!(reqs_c.len(), 5, "initial + read1 + read2 + write + edit");

    // 首次请求（尚无工具调用）：不提前注入未命中规则。
    let req0_body = reqs_c[0]["body"].as_str().unwrap();
    assert!(!req0_body.contains("API_RULE_SENTINEL"));
    assert!(!req0_body.contains("SQL_RULE_SENTINEL"));
    assert!(!req0_body.contains("UI_RULE_SENTINEL"));

    // 第 1 步分页 read：保留精确分页提示，且在后续块附带转义后的 api 规则。
    let read1_out = tool_result_output(&reqs_c[1]);
    assert!(
        read1_out.contains(
            "API_USER_LINE_1\nAPI_USER_LINE_2\n\n[2 more lines in file. Use offset=3 to continue.]"
        ),
        "paginated read output & continuation hint must stay intact: {read1_out}"
    );
    assert!(read1_out.contains("<durio-rule path=\".durio/rules/api.md\">"));
    assert!(read1_out.contains("API_RULE_SENTINEL &lt;/durio-rule> keep `Promise<string>`"));

    // 第 2 步重复分页 read：同 Run 去重，不再注入 api 规则。
    let read2_out = tool_result_output(&reqs_c[2]);
    assert!(read2_out.contains("API_USER_LINE_3\nAPI_USER_LINE_4"));
    assert!(
        !read2_out.contains("API_RULE_SENTINEL") && !read2_out.contains("<durio-rule"),
        "second read in same Run must not duplicate rule: {read2_out}"
    );

    // 第 3 步盲写 write：ToolResult 携带 sql 规则，而磁盘源码绝不含规则文本。
    let write_out = tool_result_output(&reqs_c[3]);
    assert!(write_out.contains("Successfully wrote"));
    assert!(write_out.contains("<durio-rule path=\".durio/rules/sql.md\">"));
    assert!(write_out.contains("SQL_RULE_SENTINEL"));
    assert_eq!(
        std::fs::read_to_string(fx.workspace.join("src/db/schema.sql")).unwrap(),
        "CREATE TABLE users(id INT);\n",
        "written source file must have ZERO rule contamination"
    );

    // 第 4 步盲改 edit：ToolResult 携带 ui 规则，而磁盘源码绝不含规则文本。
    let edit_out = tool_result_output(&reqs_c[4]);
    assert!(edit_out.contains("Successfully replaced"));
    assert!(edit_out.contains("<durio-rule path=\".durio/rules/ui.md\">"));
    assert!(edit_out.contains("UI_RULE_SENTINEL"));
    assert_eq!(
        std::fs::read_to_string(fx.workspace.join("src/ui/button.tsx")).unwrap(),
        "export const Btn = () => 'NEW_BTN';\n",
        "edited source file must have ZERO rule contamination"
    );

    // 严格校验持久化 ToolOutput Blob：全部 4 次工具调用的宿主输出 Blob 均零规则污染。
    assert_eq!(detail_ops.tool_calls.len(), 4);
    for tool in &detail_ops.tool_calls {
        let blob_out = fx.records(&tool.id).output.unwrap_or_default();
        for rule_marker in [
            "<durio-rule",
            "API_RULE_SENTINEL",
            "SQL_RULE_SENTINEL",
            "UI_RULE_SENTINEL",
        ] {
            assert!(
                !blob_out.contains(rule_marker),
                "persisted ToolOutput Blob for {} must NEVER contain rule text ({rule_marker}): {blob_out}",
                tool.tool
            );
        }
    }

    // 校验 Trace turn_context：3 条规则准确记录为 Sent、带真实 trigger_path 与可读快照，且 ordinal 严格递增。
    let ctx_ops = detail_ops.turn.context.as_ref().unwrap();
    let ordinals: Vec<i64> = ctx_ops.iter().map(|i| i.ordinal).collect();
    assert!(
        ordinals.windows(2).all(|w| w[0] < w[1]),
        "turn_context ordinals must strictly increase: {ordinals:?}"
    );
    let sent_ops_rules: Vec<(&str, &str, String)> = ctx_ops
        .iter()
        .filter(|i| i.role == ContextRole::RuleFile && matches!(i.state, ContextState::Sent { .. }))
        .map(|i| {
            (
                i.path.as_deref().unwrap(),
                i.trigger_path.as_deref().unwrap(),
                fx.content(&run_ops.id, i).unwrap(),
            )
        })
        .collect();
    assert_eq!(sent_ops_rules.len(), 3, "{sent_ops_rules:?}");
    assert_eq!(sent_ops_rules[0].0, ".durio/rules/api.md");
    assert_eq!(sent_ops_rules[0].1, "src/api/users.ts");
    assert!(sent_ops_rules[0].2.contains("API_RULE_SENTINEL"));
    assert_eq!(sent_ops_rules[1].0, ".durio/rules/sql.md");
    assert_eq!(sent_ops_rules[1].1, "src/db/schema.sql");
    assert!(sent_ops_rules[1].2.contains("SQL_RULE_SENTINEL"));
    assert_eq!(sent_ops_rules[2].0, ".durio/rules/ui.md");
    assert_eq!(sent_ops_rules[2].1, "src/ui/button.tsx");
    assert!(sent_ops_rules[2].2.contains("UI_RULE_SENTINEL"));

    fx.shutdown().await;
}

#[tokio::test]
async fn rule_files_release_reservation_on_offset_error_abandon_failure_and_cancel() {
    let fx = fx().await;
    write_file_at(
        &fx.workspace,
        "src/api/users.ts",
        "API_USER_LINE_1\nAPI_USER_LINE_2\n",
    );
    write_file_at(
        &fx.workspace,
        "src/ui/button.tsx",
        "export const Btn = () => 'OLD_BTN';\n",
    );
    write_file_at(
        &fx.workspace,
        ".durio/rules/api.md",
        "---\npaths: src/api/**/*.ts\n---\nRETRY_API_RULE\n",
    );
    write_file_at(
        &fx.workspace,
        ".durio/rules/ui.md",
        "---\npaths: src/ui/**/*.tsx\n---\nRETRY_UI_RULE\n",
    );
    write_file_at(
        &fx.workspace,
        ".durio/rules/sql.md",
        "---\npaths: src/db/**/*.sql\n---\nRETRY_SQL_RULE\n",
    );
    write_file_at(
        &fx.workspace,
        ".durio/rules/fifo.md",
        "---\npaths: durio-fifo\n---\nRETRY_FIFO_RULE\n",
    );

    // 1. 同一 Run 依次经历：read offset 越界 → 成功 read；edit abandon → 成功 edit；缺失文件 read 失败 → 成功 write。
    let before = fx.upstream.captured().await.len();
    let run = fx.start("durio-fake:rules-retry-oob");
    let detail = fx.finished(&run.id).await;
    assert_eq!(detail.run.status, RunStatus::Completed, "{detail:?}");
    assert_eq!(
        detail.run.output.as_deref(),
        Some("SYNTHETIC_RULES_RETRY_DONE")
    );

    let captured = fx.upstream.captured().await;
    let reqs = &captured[before..];
    assert_eq!(reqs.len(), 7, "initial + 6 tool turns");

    // 失败 / abandon / 越界步骤均不得注入规则：
    assert!(
        !tool_result_output(&reqs[1]).contains("RETRY_API_RULE"),
        "out-of-bounds offset read must NOT deliver rule: {}",
        tool_result_output(&reqs[1])
    );
    assert!(
        !tool_result_output(&reqs[3]).contains("RETRY_UI_RULE"),
        "abandoned edit must NOT deliver rule: {}",
        tool_result_output(&reqs[3])
    );
    assert!(
        !tool_result_output(&reqs[5]).contains("RETRY_SQL_RULE"),
        "failed read of missing file must NOT deliver rule: {}",
        tool_result_output(&reqs[5])
    );

    // 随后成功的 read / edit / write 均能拿到完整规则：
    assert!(
        tool_result_output(&reqs[2]).contains("RETRY_API_RULE"),
        "valid read after offset error must inject api rule: {}",
        tool_result_output(&reqs[2])
    );
    assert!(
        tool_result_output(&reqs[4]).contains("RETRY_UI_RULE"),
        "valid edit after abandon must inject ui rule: {}",
        tool_result_output(&reqs[4])
    );
    assert!(
        tool_result_output(&reqs[6]).contains("RETRY_SQL_RULE"),
        "valid write after failed read must inject sql rule: {}",
        tool_result_output(&reqs[6])
    );

    let sent_rules: Vec<(&str, &str)> = detail
        .turn
        .context
        .as_ref()
        .unwrap()
        .iter()
        .filter(|i| i.role == ContextRole::RuleFile && matches!(i.state, ContextState::Sent { .. }))
        .map(|i| {
            (
                i.path.as_deref().unwrap(),
                i.trigger_path.as_deref().unwrap(),
            )
        })
        .collect();
    assert_eq!(
        sent_rules,
        vec![
            (".durio/rules/api.md", "src/api/users.ts"),
            (".durio/rules/ui.md", "src/ui/button.tsx"),
            (".durio/rules/sql.md", "src/db/missing.sql"),
        ]
    );

    // 2. 在途 `read`（命名管道）被取消：不记录 `sent` 规则上下文。
    fx.wait_workspace_idle(&fx.workspace_id).await;
    let fifo = fx.workspace.join("durio-fifo");
    mkfifo(&fifo);
    let cancelled = fx.start("durio-fake:fifo-read");
    let writer = FifoWriter::when_read(&fifo).await;
    fx.manager.stop_run(&cancelled.id).unwrap();
    let cancelled_detail = fx.finished(&cancelled.id).await;
    drop(writer);
    assert_ne!(cancelled_detail.run.status, RunStatus::Completed);
    assert!(
        !cancelled_detail
            .turn
            .context
            .as_ref()
            .unwrap()
            .iter()
            .any(
                |i| i.role == ContextRole::RuleFile && matches!(i.state, ContextState::Sent { .. })
            ),
        "cancelled in-flight read must NOT record ruleFile as Sent"
    );

    fx.shutdown().await;
}

#[tokio::test]
async fn rule_files_independent_32k_budget_startup_snapshot_and_toggles() {
    let fx = fx().await;
    write_file_at(&fx.workspace, "src/a/one.ts", "ONE_BODY\n");
    write_file_at(&fx.workspace, "src/b/two.ts", "TWO_BODY\n");
    write_file_at(&fx.workspace, "src/api/users.ts", "API_USER_LINE_1\n");

    // ── 1. 独立 32 KiB 规则预算池：全局 32 KiB + AGENTS.md 32 KiB + 规则 32 KiB 互不挤压 ──
    let global_32k = "G".repeat(INSTRUCTION_BYTE_LIMIT);
    let agents_32k = "A".repeat(INSTRUCTION_BYTE_LIMIT);
    fx.store
        .lock()
        .unwrap()
        .save_global_instructions(&global_32k, true)
        .unwrap();
    write_file_at(&fx.workspace, "AGENTS.md", &agents_32k);
    // 12,000 × 3 字节中文 = 36,000 字节 > 32,768，应按 UTF-8 字符边界截断为 32,766 字节（10,922 个汉字）。
    write_file_at(
        &fx.workspace,
        ".durio/rules/01-huge.md",
        &format!("---\npaths: src/a/**/*.ts\n---\n{}", "规".repeat(12_000)),
    );
    write_file_at(
        &fx.workspace,
        ".durio/rules/02-second.md",
        "---\npaths: src/b/**/*.ts\n---\nSECOND_RULE_SHOULD_NOT_FIT\n",
    );

    let before_budget = fx.upstream.captured().await.len();
    let run_budget = fx.start("durio-fake:rules-budget-one");
    let detail_budget = fx.finished(&run_budget.id).await;
    assert_eq!(
        detail_budget.run.status,
        RunStatus::Completed,
        "{detail_budget:?}"
    );
    assert_eq!(
        detail_budget.run.output.as_deref(),
        Some("SYNTHETIC_RULES_BUDGET_DONE")
    );

    let captured_budget = fx.upstream.captured().await;
    let reqs_budget = &captured_budget[before_budget..];
    assert_eq!(reqs_budget.len(), 3, "initial + read one + read two");
    let req0 = reqs_budget[0]["body"].as_str().unwrap();
    assert!(req0.contains(&global_32k), "global 32 KiB pool un-squeezed");
    assert!(
        req0.contains(&agents_32k),
        "AGENTS.md 32 KiB pool un-squeezed"
    );

    let out_one = tool_result_output(&reqs_budget[1]);
    assert!(out_one.contains("<durio-rule path=\".durio/rules/01-huge.md\">"));
    let expected_truncated = "规".repeat(RULE_BUDGET_LIMIT / 3);
    assert!(
        out_one.contains(&expected_truncated),
        "single oversized rule must be truncated cleanly on UTF-8 char boundary"
    );

    let out_two = tool_result_output(&reqs_budget[2]);
    assert!(
        !out_two.contains("SECOND_RULE_SHOULD_NOT_FIT") && !out_two.contains("<durio-rule"),
        "second rule exceeding remaining 32 KiB budget must NOT inject: {out_two}"
    );

    let ctx_budget = detail_budget.turn.context.as_ref().unwrap();
    let huge_rec = ctx_budget
        .iter()
        .find(|i| {
            i.role == ContextRole::RuleFile && i.path.as_deref() == Some(".durio/rules/01-huge.md")
        })
        .expect("01-huge.md recorded");
    assert_eq!(huge_rec.trigger_path.as_deref(), Some("src/a/one.ts"));
    assert!(
        matches!(
            huge_rec.state,
            ContextState::Sent {
                bytes,
                truncated: true,
                ..
            } if bytes == (RULE_BUDGET_LIMIT / 3 * 3) as i64
        ),
        "unexpected 01-huge.md state: {huge_rec:?}"
    );
    let second_rec = ctx_budget
        .iter()
        .find(|i| {
            i.role == ContextRole::RuleFile
                && i.path.as_deref() == Some(".durio/rules/02-second.md")
        })
        .expect("02-second.md recorded as NotLoaded");
    assert_eq!(second_rec.trigger_path.as_deref(), Some("src/b/two.ts"));
    assert!(
        matches!(
            &second_rec.state,
            ContextState::NotLoaded { reason } if reason == RULE_BUDGET_EXHAUSTED_REASON
        ),
        "unexpected 02-second.md state: {second_rec:?}"
    );

    // ── 2. 启动快照不可变性：在途修改与新增规则不影响当前 Run，仅对下一 Run 生效 ──
    std::fs::remove_file(fx.workspace.join(".durio/rules/01-huge.md")).unwrap();
    std::fs::remove_file(fx.workspace.join(".durio/rules/02-second.md")).unwrap();
    fx.store
        .lock()
        .unwrap()
        .save_global_instructions("GLOBAL_SHORT_156", true)
        .unwrap();
    write_file_at(&fx.workspace, "AGENTS.md", "AGENTS_SHORT_156\n");
    write_file_at(
        &fx.workspace,
        ".durio/rules/api.md",
        "---\npaths: src/api/**/*.ts\n---\nV1_SNAPSHOT_RULE\n",
    );

    let before_held = fx.upstream.captured().await.len();
    let run_held = fx.start("durio-fake:rules-held-read");
    // 等待假上游捕获到首轮请求并挂起在 `hold()`。
    for _ in 0..200 {
        if fx.upstream.captured().await.len() > before_held {
            break;
        }
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    assert!(
        fx.upstream.captured().await.len() > before_held,
        "held request must arrive before disk mutation"
    );

    // 在途改写旧规则并新增规则：当前 Run 仍须只使用启动快照 V1。
    write_file_at(
        &fx.workspace,
        ".durio/rules/api.md",
        "---\npaths: src/api/**/*.ts\n---\nV2_DISK_RULE\n",
    );
    write_file_at(
        &fx.workspace,
        ".durio/rules/new-api.md",
        "---\npaths: src/api/**/*.ts\n---\nNEW_DISK_RULE\n",
    );
    let mut released = 0;
    for _ in 0..50 {
        released = fx.upstream.release().await;
        if released >= 1 {
            break;
        }
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    assert_eq!(released, 1, "held stream must be released");

    let detail_held = fx.finished(&run_held.id).await;
    assert_eq!(
        detail_held.run.status,
        RunStatus::Completed,
        "{detail_held:?}"
    );
    let captured_held = fx.upstream.captured().await;
    let held_out = tool_result_output(&captured_held[before_held + 1]);
    assert!(held_out.contains("V1_SNAPSHOT_RULE"), "{held_out}");
    assert!(!held_out.contains("V2_DISK_RULE"), "{held_out}");
    assert!(!held_out.contains("NEW_DISK_RULE"), "{held_out}");

    // 下一 Run 读取磁盘最新 V2 与新增规则：
    let before_v2 = fx.upstream.captured().await.len();
    let run_v2 = fx.start("durio-fake:read-path durio-path=src/api/users.ts");
    let detail_v2 = fx.finished(&run_v2.id).await;
    assert_eq!(detail_v2.run.status, RunStatus::Completed, "{detail_v2:?}");
    let captured_v2 = fx.upstream.captured().await;
    let v2_out = tool_result_output(&captured_v2[before_v2 + 1]);
    assert!(v2_out.contains("V2_DISK_RULE"), "{v2_out}");
    assert!(v2_out.contains("NEW_DISK_RULE"), "{v2_out}");

    // ── 3. 单文件开关停用 api.md：跳过 api.md（NotLoaded），new-api.md 照常生效 ──
    fx.store
        .lock()
        .unwrap()
        .set_workspace_instruction_override(&fx.workspace_id, ".durio/rules/api.md", false)
        .unwrap();
    let before_single = fx.upstream.captured().await.len();
    let run_single = fx.start("durio-fake:read-path durio-path=src/api/users.ts");
    let detail_single = fx.finished(&run_single.id).await;
    assert_eq!(
        detail_single.run.status,
        RunStatus::Completed,
        "{detail_single:?}"
    );
    let captured_single = fx.upstream.captured().await;
    let single_out = tool_result_output(&captured_single[before_single + 1]);
    assert!(!single_out.contains("V2_DISK_RULE"), "{single_out}");
    assert!(single_out.contains("NEW_DISK_RULE"), "{single_out}");
    assert!(
        detail_single
            .turn
            .context
            .as_ref()
            .unwrap()
            .iter()
            .any(|i| {
                i.role == ContextRole::RuleFile
                    && i.path.as_deref() == Some(".durio/rules/api.md")
                    && matches!(&i.state, ContextState::NotLoaded { reason } if reason == SINGLE_FILE_DISABLED_REASON)
            }),
        "disabled rule must be recorded as NotLoaded"
    );

    // ── 4. Workspace 总开关关闭：全部规则与 AGENTS.md 跳过，全局指令仍照常注入 ──
    fx.store
        .lock()
        .unwrap()
        .set_workspace_instructions_enabled(&fx.workspace_id, false)
        .unwrap();
    let before_master = fx.upstream.captured().await.len();
    let run_master = fx.start("durio-fake:read-path durio-path=src/api/users.ts");
    let detail_master = fx.finished(&run_master.id).await;
    assert_eq!(
        detail_master.run.status,
        RunStatus::Completed,
        "{detail_master:?}"
    );
    let captured_master = fx.upstream.captured().await;
    let master_req0 = captured_master[before_master]["body"].as_str().unwrap();
    assert!(master_req0.contains("GLOBAL_SHORT_156"));
    assert!(!master_req0.contains("AGENTS_SHORT_156"));
    let master_out = tool_result_output(&captured_master[before_master + 1]);
    assert!(!master_out.contains("V2_DISK_RULE"), "{master_out}");
    assert!(!master_out.contains("NEW_DISK_RULE"), "{master_out}");

    fx.shutdown().await;
}
