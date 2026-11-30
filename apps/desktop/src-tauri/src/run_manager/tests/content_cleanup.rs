//! 票 129：追踪内容清理。经真实 Gateway 内的真实 Pi SDK 与宿主中继对假上游运行带附件、说明文件与工具调用的 Run，
//! 再对它做内容清理：内容与 Blob 引用删除，骨架、用量与费用保留。

use durio_protocol::app::{AttachmentRequest, ContextState, RunSelection};

use super::*;
use crate::trace_cleanup::TraceCleanup;

/// 输入、说明文件、附件、工具输出与回复里各自的合成片段；清理后骨架里一个都不能有。
const SAID: [&str; 5] = [
    "SYNTHETIC_PROMPT_TEXT",
    "SYNTHETIC_RULE_V1",
    "SYNTHETIC_NOTES_V1",
    "DURIO_WORKSPACE_MARKER",
    "SYNTHETIC_TOOL_REPLY",
];

impl Fx {
    fn cleanup(&self) -> TraceCleanup {
        TraceCleanup::new(
            self.store.clone(),
            self.panel_parts.2.clone(),
            self.area.clone(),
        )
    }

    /// 一个带说明文件与附件的 Run，跑到结束；`input` 选假上游的场景。
    async fn run_with_attachment(&self, input: &str) -> RunDetail {
        let submission = TurnSubmission {
            attachments: vec![AttachmentRequest::File {
                path: "notes.md".into(),
                workspace_id: None,
            }],
            ..new_turn(&self.workspace_id, input, &key())
        };
        let Ok(RunAcceptance::Accepted { run, .. }) = self.manager.start_run(&submission) else {
            panic!("accepted");
        };
        let detail = self.finished(&run.id).await;
        assert_eq!(detail.run.status, RunStatus::Completed, "{detail:?}");
        detail
    }

    /// 这个 Run 的记录引用的 Blob：请求、响应与工具输出（只属于这个 Run），以及交给模型的上下文快照（内容可能与
    /// 工作区文件相同，因而与检查点共用）。
    fn content_blobs(&self, detail: &RunDetail) -> (Vec<String>, Vec<String>) {
        let mut records = vec![];
        for attempt in Fx::attempts(detail) {
            let (request, response) = self
                .store
                .lock()
                .unwrap()
                .attempt_blobs(&attempt.id)
                .unwrap()
                .unwrap();
            records.push(request);
            records.extend(response);
        }
        for tool in &detail.tool_calls {
            let blobs = self
                .store
                .lock()
                .unwrap()
                .tool_call_blobs(&tool.id)
                .unwrap()
                .unwrap();
            records.extend(blobs.output_blob);
        }
        let context = detail
            .turn
            .context
            .clone()
            .unwrap_or_default()
            .into_iter()
            .filter_map(|item| match item.state {
                ContextState::Sent { snapshot, .. } => Some(snapshot),
                _ => None,
            })
            .collect();
        (records, context)
    }

    fn blob_file(&self, id: &str) -> PathBuf {
        self.data.join("blobs").join(&id[..2]).join(id)
    }
}

fn skeleton(detail: &RunDetail) -> serde_json::Value {
    serde_json::to_value(detail).unwrap()
}

#[tokio::test]
async fn cleaning_a_runs_content_deletes_what_was_said_and_keeps_the_skeleton_usage_and_cost() {
    let fx = fx().await;
    std::fs::write(fx.workspace.join("AGENTS.md"), "SYNTHETIC_RULE_V1\n").unwrap();
    std::fs::write(fx.workspace.join("notes.md"), "SYNTHETIC_NOTES_V1").unwrap();
    let before = fx
        .run_with_attachment("SYNTHETIC_PROMPT_TEXT durio-fake:shell-ok")
        .await;
    let run_id = before.run.id.clone();
    let (records, context) = fx.content_blobs(&before);
    assert!(
        records
            .iter()
            .chain(&context)
            .all(|id| fx.blob_file(id).exists()),
        "the run saved its records as blobs"
    );
    let said = serde_json::to_string(&before).unwrap()
        + &Fx::attempts(&before)
            .iter()
            .map(|a| format!("{:?}", fx.manager.attempt_records(&a.id).unwrap()))
            .collect::<String>();
    for fragment in SAID {
        assert!(said.contains(fragment), "the run recorded {fragment}");
    }

    let cleaned = fx
        .cleanup()
        .clean(
            &fx.workspace_id,
            &RunSelection::Runs {
                run_ids: vec![run_id.clone()],
            },
            &Default::default(),
        )
        .unwrap();
    assert_eq!(cleaned.cleared, vec![run_id.clone()]);
    assert!(cleaned.skipped.is_empty() && cleaned.already_cleared.is_empty());
    // 改动批次的基线检查点存着工作区当时的 notes.md：附件内容仍被它引用，留在本机。
    assert_eq!(
        cleaned.shared_attachments,
        vec![durio_protocol::app::SharedAttachment {
            run_id: run_id.clone(),
            path: Some("notes.md".into()),
        }]
    );

    let after = fx.manager.run_detail(&run_id).unwrap().unwrap();
    assert!(after.run.content_cleared_at.is_some(), "{:?}", after.run);
    let shown = serde_json::to_string(&after).unwrap();
    for fragment in SAID {
        assert!(
            !shown.contains(fragment),
            "the skeleton keeps no {fragment}: {shown}"
        );
    }
    assert_eq!(after.run.input, "");
    assert_eq!(after.run.output, None);
    let [tool] = &after.tool_calls[..] else {
        panic!("the ToolCall stays: {after:?}");
    };
    assert_eq!(tool.command, "");
    assert_eq!(
        (tool.tool.as_str(), &tool.state),
        (
            before.tool_calls[0].tool.as_str(),
            &before.tool_calls[0].state
        ),
        "tool name and exit code stay"
    );
    // 骨架：身份与关系、时间、状态、模型与 Provider、usage、价格版本、批次都与清理前相同。
    let keep = |d: &RunDetail| {
        let mut run = d.run.clone();
        (run.input, run.output, run.content_cleared_at) = (String::new(), None, None);
        let attempts: Vec<_> = Fx::attempts(d)
            .into_iter()
            .map(|a| {
                (
                    a.id,
                    a.state,
                    a.usage,
                    a.price_book_revision,
                    a.recorded_at,
                    a.ended_at,
                )
            })
            .collect();
        let context: Vec<_> = d
            .turn
            .context
            .clone()
            .unwrap_or_default()
            .into_iter()
            .map(|c| (c.ordinal, c.role, c.path))
            .collect();
        (
            run,
            d.binding.clone(),
            attempts,
            context,
            d.change_batches.clone(),
            d.tool_calls
                .iter()
                .map(|t| (t.id.clone(), t.seq, t.requested_at))
                .collect::<Vec<_>>(),
        )
    };
    assert_eq!(keep(&after), keep(&before));

    // 原内容的 Blob 不再被引用：维护作业过了宽限期就回收。
    let clock_after_grace = crate::shared::now_millis() + 25 * 60 * 60 * 1000;
    crate::maintenance::Maintenance::new(
        fx.store.clone(),
        fx.panel_parts.2.clone(),
        fx.area.clone(),
        Arc::new(move || clock_after_grace),
    )
    .run_once();
    for id in &records {
        assert!(
            !fx.blob_file(id).exists(),
            "blob {id} of the cleaned records is collected"
        );
    }
    // 说明文件与附件的快照和检查点里的文件内容相同：检查点不受清理影响，它们随检查点留下；其余上下文快照回收。
    let checkpoint = ["SYNTHETIC_RULE_V1\n", "SYNTHETIC_NOTES_V1"].map(|text| {
        use sha2::Digest;
        format!("{:x}", sha2::Sha256::digest(text))
    });
    for id in &context {
        assert_eq!(
            fx.blob_file(id).exists(),
            checkpoint.contains(id),
            "context snapshot {id}"
        );
    }

    // 再清理一次：没有额外效果。
    let again = fx
        .cleanup()
        .clean(
            &fx.workspace_id,
            &RunSelection::Runs {
                run_ids: vec![run_id.clone()],
            },
            &Default::default(),
        )
        .unwrap();
    assert_eq!(
        (again.cleared.len(), again.already_cleared),
        (0, vec![run_id.clone()])
    );
    assert_eq!(
        skeleton(&fx.manager.run_detail(&run_id).unwrap().unwrap()),
        skeleton(&after)
    );
}

#[tokio::test]
async fn an_attachment_another_run_also_sent_is_named_as_staying_on_this_machine() {
    let fx = fx().await;
    std::fs::write(fx.workspace.join("notes.md"), "SYNTHETIC_NOTES_V1").unwrap();
    // 不调用工具的 Run 没有改动批次，附件内容只被这两个 Run 引用。
    let first = fx.run_with_attachment("SYNTHETIC_PROMPT_TEXT").await;
    assert!(first.change_batches.is_empty(), "{first:?}");
    let first = first.run.id;
    let second = fx.run_with_attachment("SYNTHETIC_PROMPT_TEXT").await.run.id;
    let pick = |ids: &[&String]| RunSelection::Runs {
        run_ids: ids.iter().map(|id| id.to_string()).collect(),
    };

    let preview = fx
        .cleanup()
        .preview(&fx.workspace_id, &pick(&[&first]))
        .unwrap();
    assert_eq!(preview.cleared, vec![first.clone()]);
    assert_eq!(
        preview.shared_attachments,
        vec![durio_protocol::app::SharedAttachment {
            run_id: first.clone(),
            path: Some("notes.md".into()),
        }],
        "the second run still holds the same attachment"
    );
    let both = fx
        .cleanup()
        .preview(&fx.workspace_id, &pick(&[&first, &second]))
        .unwrap();
    assert_eq!(both.cleared.len(), 2);
    assert_eq!(
        both.shared_attachments,
        vec![],
        "nothing else holds it once both are cleaned"
    );
    let unchanged = fx.manager.run_detail(&first).unwrap().unwrap();
    assert_eq!(
        unchanged.run.content_cleared_at, None,
        "a preview cleans nothing"
    );
    assert!(unchanged.run.input.contains("SYNTHETIC_PROMPT_TEXT"));

    let cleaned = fx
        .cleanup()
        .clean(&fx.workspace_id, &pick(&[&first]), &Default::default())
        .unwrap();
    assert_eq!(cleaned.shared_attachments, preview.shared_attachments);
    let kept = fx.manager.run_detail(&second).unwrap().unwrap();
    let ContextState::Sent { snapshot, .. } = kept
        .turn
        .context
        .unwrap()
        .into_iter()
        .find(|c| c.path.as_deref() == Some("notes.md"))
        .unwrap()
        .state
    else {
        panic!("the second run sent the attachment");
    };
    assert_eq!(
        std::fs::read(fx.blob_file(&snapshot)).unwrap(),
        b"SYNTHETIC_NOTES_V1",
        "the shared attachment is still on this machine for the second run"
    );
}
