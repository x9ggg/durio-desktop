// measurement-only：保留既有两轮真实入口，先冻结事实，完整 Fx shutdown 和 no-tools proof 后再断言。
#[tokio::test]
async fn follow_up_turns_keep_the_task_and_carry_instructions_history_and_frozen_attachments() {
    let (first, first_detail, second, second_detail, captured, sent_notes, sent_agents, missing, tampered) =
        super::measurement_no_tools::run(|fx| {
            Box::pin(async move {
                fx.write("AGENTS.md", "SYNTHETIC_AGENTS_RULE_V1\n");
                fx.write("CLAUDE.md", "SYNTHETIC_CLAUDE_RULE\n");
                fx.write(
                    "package.json",
                    r#"{"packageManager":"pnpm@9.1.0","scripts":{"test":"SYNTHETIC_TEST_SCRIPT"}}"#,
                );
                fx.write("notes.md", "SYNTHETIC_NOTES_V1");
                let first = fx.accepted(&turn(
                    fx, None, "SYNTHETIC_FIRST_INPUT", vec![file("notes.md")],
                ));
                let first_detail = fx.finished(&first.id).await;
                fx.write("notes.md", "SYNTHETIC_NOTES_V2");
                fx.write("AGENTS.md", "SYNTHETIC_AGENTS_RULE_V2\n");
                let second = fx.accepted(&turn(
                    fx, Some(&first.task_id), "SYNTHETIC_SECOND_INPUT", vec![file("notes.md")],
                ));
                let second_detail = fx.finished(&second.id).await;
                let captured = fx.upstream.captured().await;
                let first_notes = Fx::context_item(&first_detail, "notes.md");
                let agents_v2 = Fx::context_item(&second_detail, "AGENTS.md");
                // 保留 Result，不在内容回读时 unwrap：变异的诊断应来自收尾后的明确断言。
                let sent_notes = fx.manager.context_content(&first.id, first_notes.ordinal);
                let sent_agents = fx.manager.context_content(&second.id, agents_v2.ordinal);
                let snapshot = |item: &durio_protocol::app::ContextItem| match &item.state {
                    ContextState::Sent { snapshot, .. } => fx.manager.blobs.path_for_test(snapshot),
                    other => panic!("context snapshot setup: {other:?}"),
                };
                std::fs::remove_file(snapshot(&first_notes)).unwrap();
                let missing = fx.manager.context_content(&first.id, first_notes.ordinal);
                std::fs::write(snapshot(&agents_v2), "TAMPERED").unwrap();
                let tampered = fx.manager.context_content(&second.id, agents_v2.ordinal);
                (first, first_detail, second, second_detail, captured, sent_notes, sent_agents, missing, tampered)
            })
        })
        .await;

    // 以下行为断言均在 helper 已消费 Fx、读取终态并输出 proof 之后。
    for detail in [&first_detail, &second_detail] {
        assert_eq!(detail.run.status, RunStatus::Completed, "ordinary context turn completes");
        assert_eq!(detail.run.output.as_deref(), Some("SYNTHETIC_MODEL_REPLY"));
    }
    assert_eq!(second.task_id, first.task_id, "the same goal keeps its Task");
    assert_eq!(second.session_id, first.session_id);
    assert_ne!(second.turn_id, first.turn_id, "each input is its own Turn");
    assert_eq!((first.turn_seq, second.turn_seq), (1, 2));
    assert_eq!(captured.len(), 2, "one model request per turn: no summary, compaction or title request");
    let body = |i: usize| captured[i]["body"].as_str().unwrap().to_owned();
    let (one, two) = (body(0), body(1));
    for needle in [
        "SYNTHETIC_AGENTS_RULE_V1", "SYNTHETIC_NOTES_V1", "SYNTHETIC_FIRST_INPUT", "pnpm", "SYNTHETIC_TEST_SCRIPT",
    ] {
        assert!(one.contains(needle), "turn 1 request carries {needle}");
    }
    assert!(!one.contains("SYNTHETIC_CLAUDE_RULE"), "CLAUDE.md beside AGENTS.md is not loaded");
    for needle in [
        "SYNTHETIC_AGENTS_RULE_V2", "SYNTHETIC_FIRST_INPUT", "SYNTHETIC_NOTES_V1", "SYNTHETIC_MODEL_REPLY", "SYNTHETIC_NOTES_V2", "SYNTHETIC_SECOND_INPUT",
    ] {
        assert!(two.contains(needle), "turn 2 request carries {needle}");
    }
    assert!(!two.contains("SYNTHETIC_AGENTS_RULE_V1"), "the instruction file is re-read for the next run");
    let order = ["SYNTHETIC_FIRST_INPUT", "SYNTHETIC_MODEL_REPLY", "SYNTHETIC_SECOND_INPUT"]
        .map(|needle| two.find(needle).unwrap());
    assert!(order.is_sorted(), "earlier turn, its reply, then this turn");
    let agents = Fx::context_item(&first_detail, "AGENTS.md");
    assert_eq!(agents.role, ContextRole::InstructionFile);
    assert!(matches!(agents.state, ContextState::Sent { truncated: false, .. }));
    assert!(matches!(Fx::context_item(&first_detail, "CLAUDE.md").state, ContextState::NotLoaded { .. }));
    assert_eq!(Fx::context_item(&first_detail, "package.json").state, ContextState::Read);
    let first_notes = Fx::context_item(&first_detail, "notes.md");
    assert_eq!(first_notes.role, ContextRole::Attachment);
    assert_eq!(first_notes.version, Some(crate::editor::version(b"SYNTHETIC_NOTES_V1")));
    assert_eq!(sent_notes, Ok(Some("SYNTHETIC_NOTES_V1".into())), "the attachment sent in turn 1 still reads back as it was");
    let second_notes = Fx::context_item(&second_detail, "notes.md");
    assert_eq!(second_notes.version, Some(crate::editor::version(b"SYNTHETIC_NOTES_V2")));
    assert_eq!(sent_agents, Ok(Some("SYNTHETIC_AGENTS_RULE_V2\n".into())));
    assert_eq!(missing, Ok(None), "a missing context snapshot reads as absent");
    assert!(tampered.is_err(), "a corrupt context snapshot remains an error: {tampered:?}");
}
