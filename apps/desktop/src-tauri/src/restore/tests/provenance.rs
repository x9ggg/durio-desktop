//! 批次的完整快照差异不等于 Agent 的写入范围（票 09 恢复第 1、3 条，票 53、票 62 混合来源）：Agent 的范围按真实交出
//! 记录（票 61 的写入步目标、票 72 的交出事实）得出，用户的写入按保存与文件操作记录得出。范围之外的用户内容不被整批
//! 恢复删改；范围之内也有用户写入（或写入结果未知）时按冲突暂缓。

use std::path::Path;

use durio_protocol::app::{
    FileOperation, FileOperationOutcome, FileProblem, SaveAs, SaveAsOutcome, SaveFile, SaveOutcome,
};

use super::*;
use crate::editor::version;
use crate::review::tests::sha;
use crate::store::{NewToolCall, NewToolStep};

/// 交出记录：Run 的一个 Pi 文件工具 ToolCall 已交给监督器，写入步按交出前的登记带着目标（`None` 是没有记下目标）。
fn handed_pi_writes(fx: &Fx, call: &str, targets: &[Option<&Path>]) {
    let run = &fx.r.run_id;
    let mut store = fx.r.store.lock().unwrap();
    store.inject_failure_for_test(&format!(
        "INSERT INTO model_request VALUES ('{run}-{call}', '{run}',
             (SELECT coalesce(max(seq), 0) + 1 FROM model_request WHERE run_id = '{run}'), 'agent', 1);
         INSERT INTO tool_call_proposal VALUES ('{run}', '{call}', '{run}-{call}');"
    ));
    let tool = store
        .register_tool_call(&NewToolCall {
            run_id: run,
            provider_call_id: &format!("{call}|fc"),
            model_call_id: call,
            tool: "write",
            command: "write",
            workspace_root: fx.r.ws.to_str().unwrap(),
            executor: "executionSupervisor",
            proposed_by: &format!("{run}-{call}"),
        })
        .unwrap();
    for (step, target) in targets.iter().enumerate() {
        store
            .begin_tool_step(&NewToolStep {
                tool_call_id: &tool,
                step: step as u32,
                op: "write",
                target: target.map(|path| path.to_str().unwrap()),
            })
            .unwrap();
    }
    store.mark_tool_handed_over(&tool, true).unwrap();
    store.inject_failure_for_test(&format!(
        "UPDATE tool_step SET state = 'unknown', detail = 'synthetic', ended_at = requested_at
           WHERE tool_call_id = '{tool}';
         UPDATE tool_call SET state = 'unknown', detail = 'synthetic', ended_at = handed_over_at
           WHERE id = '{tool}';"
    ));
}

fn save_as(fx: &Fx, path: &str, text: &str) {
    let saved =
        fx.r.editor
            .save_as(
                &SaveAs {
                    workspace_id: Some(fx.r.workspace_id.clone()),
                    path: path.to_owned(),
                    text: text.to_owned(),
                    encoding: TextEncoding::Utf8,
                    eol: LineEnding::Lf,
                    decision: None,
                },
                &fx.buffers,
            )
            .unwrap();
    assert!(matches!(saved, SaveAsOutcome::Saved { .. }), "{saved:?}");
}

/// 文件树的一次用户操作（票 52）：先登记意图，执行，再记下实际结果。
fn file_tree(fx: &Fx, operation: FileOperation, act: impl FnOnce(), outcome: FileOperationOutcome) {
    let id =
        fx.r.store
            .lock()
            .unwrap()
            .begin_file_operation(&fx.r.workspace_id, &operation)
            .unwrap();
    act();
    fx.r.store
        .lock()
        .unwrap()
        .end_file_operation(id, &outcome)
        .unwrap();
}

fn held_with_conflict_on(record: &RestoreRecord, path: &str) {
    assert_eq!(record.state, RestoreState::Held, "{record:?}");
    assert!(
        matches!(
            outcome_of(record, path),
            RestoreItemOutcome::Conflict {
                conflict: RestoreConflict::MixedSource
            }
        ),
        "{record:?}"
    );
}

/// 没有可靠交出记录（夹具批次如同 shell）时范围是整个根目录：用户在批次期间保存的结果不能被整批恢复覆盖。
#[tokio::test]
async fn a_whole_root_batch_holds_instead_of_overwriting_a_save_made_while_it_ran() {
    let fx = fx().await;
    fx.r.write("a.txt", "base\n");
    fx.r.write("agent.txt", "a1\n");
    let batch = fx.r.open_batch();
    fx.r.write("agent.txt", "a2\n");
    fx.r.user_saves("a.txt", "saved while it ran\n");
    fx.r.settle(&batch);

    let record = fx.whole(&batch, ConflictChoice::HoldBatch).await;

    assert_eq!(
        fx.bytes("a.txt").as_deref(),
        Some(&b"saved while it ran\n"[..]),
        "whole-batch Restore overwrote the user's save: {record:?}"
    );
    held_with_conflict_on(&record, "a.txt");
    assert_eq!(fx.bytes("agent.txt").as_deref(), Some(&b"a2\n"[..]));
}

/// 文件树在批次期间新建的目录与文件同样是用户写入：整批恢复不能删掉它们。
#[tokio::test]
async fn a_whole_root_batch_holds_instead_of_removing_what_the_file_tree_created() {
    let fx = fx().await;
    fx.r.write("agent.txt", "a1\n");
    let batch = fx.r.open_batch();
    fx.r.write("agent.txt", "a2\n");
    let made = fx.r.ws.join("made");
    file_tree(
        &fx,
        FileOperation::CreateDirectory {
            parent: String::new(),
            name: "made".into(),
        },
        || fs::create_dir(&made).unwrap(),
        FileOperationOutcome::Done {
            path: "made".into(),
            absolute: made.display().to_string(),
            previous: None,
        },
    );
    file_tree(
        &fx,
        FileOperation::CreateFile {
            parent: "made".into(),
            name: "note.txt".into(),
        },
        || fs::write(made.join("note.txt"), "").unwrap(),
        FileOperationOutcome::Done {
            path: "made/note.txt".into(),
            absolute: made.join("note.txt").display().to_string(),
            previous: None,
        },
    );
    fx.r.settle(&batch);

    let record = fx.whole(&batch, ConflictChoice::HoldBatch).await;

    assert!(
        fx.exists("made/note.txt"),
        "whole-batch Restore removed what the file tree created: {record:?}"
    );
    held_with_conflict_on(&record, "made/note.txt");
    held_with_conflict_on(&record, "made");
}

/// 文件树对目录的操作作用于整个子树：目录下的文件也是用户写入，不只是目录本身。
#[tokio::test]
async fn a_file_tree_operation_on_a_directory_covers_the_files_under_it() {
    let fx = fx().await;
    fx.r.write("docs/a.txt", "a\n");
    fx.r.write("agent.txt", "a1\n");
    let batch = fx.r.open_batch();
    fx.r.write("agent.txt", "a2\n");
    let docs = fx.r.ws.join("docs");
    file_tree(
        &fx,
        FileOperation::Delete {
            path: "docs".into(),
            object: "synthetic".into(),
        },
        || fs::remove_dir_all(&docs).unwrap(),
        FileOperationOutcome::Done {
            path: "docs".into(),
            absolute: docs.display().to_string(),
            previous: None,
        },
    );
    fx.r.settle(&batch);

    let record = fx.whole(&batch, ConflictChoice::HoldBatch).await;

    held_with_conflict_on(&record, "docs/a.txt");
    assert!(!fx.exists("docs"), "{record:?}");
}

/// 交出记录只有 Pi 的精确写入：整批恢复撤销这些目标（连同 mkdir -p 建出的上级），用户的保存与外部程序的新文件
/// 留在原处，审阅仍然列出它们并标明来源。
#[tokio::test]
async fn a_pi_batch_restores_only_its_recorded_targets() {
    let fx = fx().await;
    fx.r.write("a.txt", "a1\n");
    fx.r.write("b.txt", "b1\n");
    let batch = fx.r.open_batch();
    let deep = fx.r.ws.join("new/deep/c.txt");
    handed_pi_writes(&fx, "call_pi", &[Some(&fx.r.ws.join("a.txt")), Some(&deep)]);
    fx.r.write("a.txt", "a2\n");
    fs::create_dir_all(deep.parent().unwrap()).unwrap();
    fs::write(&deep, "c\n").unwrap();
    fx.r.user_saves("b.txt", "b by the user\n");
    fx.r.write("x.txt", "from another program\n");
    fx.r.settle(&batch);

    let record = fx.whole(&batch, ConflictChoice::HoldBatch).await;

    assert_eq!(
        fx.bytes("b.txt").as_deref(),
        Some(&b"b by the user\n"[..]),
        "whole-batch Restore reverted a save outside the Pi targets: {record:?}"
    );
    assert!(fx.exists("x.txt"), "{record:?}");
    assert_eq!(fx.bytes("a.txt").as_deref(), Some(&b"a1\n"[..]));
    assert!(!fx.exists("new"), "{record:?}");
    assert_eq!(
        fx.r.file("b.txt").sources,
        [
            ChangeSource::IncludesYourEdits,
            ChangeSource::OutsideAgentReach
        ]
    );
    assert_eq!(
        fx.r.file("x.txt").sources,
        [
            ChangeSource::AttributionUncertain,
            ChangeSource::OutsideAgentReach
        ]
    );
    assert_eq!(fx.r.file("a.txt").sources, [ChangeSource::Restored]);
    assert_eq!(
        fx.restore(
            &batch,
            AcceptScope::File,
            &["b.txt"],
            ConflictChoice::HoldBatch
        )
        .await,
        RestoreOutcome::Refused {
            reason: RestoreRefusal::NotInBatch {
                path: "b.txt".into()
            }
        },
        "a change outside the Agent writes is not one of its changes to restore"
    );
}

/// 整批恢复不写 Agent 写入范围之外的改动，但恢复记录逐项列出它们（保留：不在 Agent 写入范围），不把它们算作
/// 已恢复，也不因此暂缓整批。
#[tokio::test]
async fn a_whole_batch_restore_lists_the_changes_it_kept_outside_agent_reach() {
    let fx = fx().await;
    fx.r.write("a.txt", "a1\n");
    fx.r.write("b.txt", "b1\n");
    let batch = fx.r.open_batch();
    handed_pi_writes(&fx, "call_pi", &[Some(&fx.r.ws.join("a.txt"))]);
    fx.r.write("a.txt", "a2\n");
    fx.r.user_saves("b.txt", "b by the user\n");
    fx.r.write("x.txt", "from another program\n");
    fx.r.settle(&batch);

    let record = fx.whole(&batch, ConflictChoice::HoldBatch).await;

    let outcomes: Vec<(&str, Option<&RestoreItemOutcome>)> = record
        .items
        .iter()
        .map(|i| (i.path.as_str(), i.outcome.as_ref()))
        .collect();
    assert_eq!(
        outcomes,
        [
            (
                "a.txt",
                Some(&RestoreItemOutcome::Restored { replaced: false })
            ),
            ("b.txt", Some(&RestoreItemOutcome::OutsideAgentReach)),
            ("x.txt", Some(&RestoreItemOutcome::OutsideAgentReach)),
        ],
        "the restore record silently left out the changes it kept: {record:?}"
    );
    assert_eq!(record.state, RestoreState::Restored, "{record:?}");
    assert_eq!(fx.bytes("b.txt").as_deref(), Some(&b"b by the user\n"[..]));
    assert!(fx.exists("x.txt"));
    let b = &record.items[1];
    assert_eq!(
        (&b.target, &b.before),
        (&file_version("b1\n"), &read("b by the user\n")),
        "a kept change records the baseline it was not restored to and what was on disk"
    );
    assert_eq!(
        fx.r.reviews()[0].restores,
        [record],
        "the kept changes stay in the restore history"
    );
}

/// 用户经链接（别名）保存了 Pi 写过的真实文件：按真实路径认出这是混合来源，整批暂缓。
#[tokio::test]
async fn a_save_through_an_alias_of_a_pi_target_holds_the_restore() {
    let fx = fx().await;
    fx.r.write("real.txt", "r1\n");
    std::os::unix::fs::symlink("real.txt", fx.r.ws.join("link.txt")).unwrap();
    let batch = fx.r.open_batch();
    let real = fx.r.ws.join("real.txt");
    handed_pi_writes(&fx, "call_pi", &[Some(&real)]);
    fx.r.write("real.txt", "agent\n");
    let saved =
        fx.r.editor
            .save(&SaveFile {
                workspace_id: Some(fx.r.workspace_id.clone()),
                path: fx.r.ws.join("link.txt").display().to_string(),
                target: real.display().to_string(),
                base: sha(b"agent\n"),
                text: "mine through the link\n".into(),
                eol: LineEnding::Lf,
                decision: None,
            })
            .unwrap();
    assert!(matches!(
        saved,
        durio_protocol::app::SaveOutcome::Saved { .. }
    ));
    fx.r.settle(&batch);

    let record = fx.whole(&batch, ConflictChoice::HoldBatch).await;

    assert_eq!(
        fx.bytes("real.txt").as_deref(),
        Some(&b"mine through the link\n"[..]),
        "whole-batch Restore overwrote a save made through an alias: {record:?}"
    );
    held_with_conflict_on(&record, "real.txt");
}

/// 保存写入了磁盘、结果却没能记下（结果未知）：不能当作没有用户写入。
#[tokio::test]
async fn a_save_with_an_unrecorded_outcome_on_a_pi_target_holds_the_restore() {
    let fx = fx().await;
    fx.r.write("a.txt", "a1\n");
    let batch = fx.r.open_batch();
    handed_pi_writes(&fx, "call_pi", &[Some(&fx.r.ws.join("a.txt"))]);
    fx.r.write("a.txt", "agent\n");
    fx.r.store.lock().unwrap().inject_failure_for_test(
        "CREATE TEMP TRIGGER lose_save_outcome BEFORE UPDATE ON file_save
         BEGIN SELECT RAISE(ABORT, 'synthetic outcome failure'); END;",
    );
    fx.r.user_saves("a.txt", "saved, outcome lost\n");
    fx.r.store
        .lock()
        .unwrap()
        .inject_failure_for_test("DROP TRIGGER temp.lose_save_outcome;");
    fx.r.settle(&batch);

    let record = fx.whole(&batch, ConflictChoice::HoldBatch).await;

    assert_eq!(
        fx.bytes("a.txt").as_deref(),
        Some(&b"saved, outcome lost\n"[..]),
        "whole-batch Restore overwrote a save whose outcome is unknown: {record:?}"
    );
    held_with_conflict_on(&record, "a.txt");
}

/// 写入步没有记下目标：交出记录不可靠，范围按整个根目录，期间另存的文件按混合来源暂缓。
#[tokio::test]
async fn a_pi_write_without_a_recorded_target_reaches_the_whole_root() {
    let fx = fx().await;
    fx.r.write("a.txt", "a1\n");
    let batch = fx.r.open_batch();
    handed_pi_writes(&fx, "call_pi", &[None]);
    fx.r.write("a.txt", "a2\n");
    save_as(&fx, "b.txt", "saved as\n");
    fx.r.settle(&batch);

    let record = fx.whole(&batch, ConflictChoice::HoldBatch).await;

    assert_eq!(
        fx.bytes("b.txt").as_deref(),
        Some(&b"saved as\n"[..]),
        "whole-batch Restore removed a Save As although the Agent's reach is unknown: {record:?}"
    );
    held_with_conflict_on(&record, "b.txt");
}

/// 票 62：A→B 之后用户另存重建 A。B 的来源要同时说明源 A 一侧的用户修改。
#[tokio::test]
async fn a_save_as_recreating_the_rename_source_marks_the_rename_as_including_your_edits() {
    let fx = fx().await;
    fx.r.write("old.txt", "moved content\n");
    let batch = fx.r.open_batch();
    fs::rename(fx.r.ws.join("old.txt"), fx.r.ws.join("new.txt")).unwrap();
    fx.r.settle(&batch);
    assert!(matches!(
        fx.r.file("new.txt").change,
        ChangeKind::Renamed { .. }
    ));

    save_as(&fx, "old.txt", "recreated by the user\n");

    let file = fx.r.file("new.txt");
    assert!(
        file.sources.contains(&ChangeSource::IncludesYourEdits),
        "the user's save at the rename source is not shown: {file:?}"
    );
}

/// 票 62：A→B 之后外部程序重建 A，没有记录说明来源：B 标「归属不确定」。
#[tokio::test]
async fn an_unexplained_recreation_of_the_rename_source_is_uncertain() {
    let fx = fx().await;
    fx.r.write("old.txt", "moved content\n");
    let batch = fx.r.open_batch();
    fs::rename(fx.r.ws.join("old.txt"), fx.r.ws.join("new.txt")).unwrap();
    fx.r.settle(&batch);

    fx.r.write("old.txt", "recreated by another program\n");

    let file = fx.r.file("new.txt");
    assert!(
        file.sources.contains(&ChangeSource::AttributionUncertain),
        "the unexplained change at the rename source is not shown: {file:?}"
    );
}

/// 只有一侧在 Agent 的写入范围内：不把外部程序删掉的文件与 Pi 新建的同内容文件合为重命名，各自按真实观察处理。
#[tokio::test]
async fn a_rename_is_not_inferred_across_the_edge_of_agent_write_reach() {
    let fx = fx().await;
    fx.r.write("old.txt", "same\n");
    let batch = fx.r.open_batch();
    handed_pi_writes(&fx, "call_pi", &[Some(&fx.r.ws.join("new.txt"))]);
    fx.r.write("new.txt", "same\n");
    fs::remove_file(fx.r.ws.join("old.txt")).unwrap();
    fx.r.settle(&batch);
    assert_eq!(fx.r.file("new.txt").change, ChangeKind::Created);
    assert_eq!(fx.r.file("old.txt").change, ChangeKind::Deleted);

    let record = fx.whole(&batch, ConflictChoice::HoldBatch).await;

    assert_eq!(record.state, RestoreState::Restored, "{record:?}");
    assert!(!fx.exists("new.txt"));
    assert!(
        !fx.exists("old.txt"),
        "the deletion by another program is not the Agent's to undo"
    );
}

/// 文件树改名的结果没能记下：按意图的两侧都算用户写入（结果未知），改名不被恢复覆盖。
#[tokio::test]
async fn a_file_tree_rename_with_an_unrecorded_outcome_holds_the_restore() {
    let fx = fx().await;
    fx.r.write("keep.txt", "kept\n");
    fx.r.write("agent.txt", "a1\n");
    let batch = fx.r.open_batch();
    fx.r.write("agent.txt", "a2\n");
    fx.r.store
        .lock()
        .unwrap()
        .begin_file_operation(
            &fx.r.workspace_id,
            &FileOperation::Rename {
                path: "keep.txt".into(),
                object: "synthetic".into(),
                name: "kept.txt".into(),
            },
        )
        .unwrap();
    fs::rename(fx.r.ws.join("keep.txt"), fx.r.ws.join("kept.txt")).unwrap();
    fx.r.settle(&batch);

    let record = fx.whole(&batch, ConflictChoice::HoldBatch).await;

    assert!(fx.exists("kept.txt"), "{record:?}");
    held_with_conflict_on(&record, "kept.txt");
    assert_eq!(
        fx.r.file("kept.txt").sources,
        [ChangeSource::AttributionUncertain]
    );
}

/// 经目录链接（别名）的文件树新建，结果没能记下：执行侧在链接解析后的真实目录里新建，用户写入也要按同一真实
/// 位置认出，不能按字面路径匹配不上而把新建的文件当作 Agent 改动删掉。
#[tokio::test]
async fn a_file_tree_create_through_an_alias_with_an_unrecorded_outcome_holds_the_restore() {
    let fx = fx().await;
    fx.r.write("real/kept.txt", "kept\n");
    std::os::unix::fs::symlink("real", fx.r.ws.join("alias")).unwrap();
    fx.r.write("agent.txt", "a1\n");
    let batch = fx.r.open_batch();
    fx.r.write("agent.txt", "a2\n");
    fx.r.store
        .lock()
        .unwrap()
        .begin_file_operation(
            &fx.r.workspace_id,
            &FileOperation::CreateFile {
                parent: "alias".into(),
                name: "made.txt".into(),
            },
        )
        .unwrap();
    fs::write(fx.r.ws.join("real/made.txt"), "").unwrap();
    fx.r.settle(&batch);

    let record = fx.whole(&batch, ConflictChoice::HoldBatch).await;

    assert!(
        fx.exists("real/made.txt"),
        "whole-batch Restore removed a file the user created through an alias: {record:?}"
    );
    held_with_conflict_on(&record, "real/made.txt");
}

/// 结果没能记下的文件树操作，其所在目录此刻已解析不了：说明不了用户写到了哪里，按整个根目录都有结果未知的用户写入。
#[tokio::test]
async fn an_unrecorded_file_tree_operation_in_a_directory_that_is_gone_holds_the_whole_root() {
    let fx = fx().await;
    fx.r.write("agent.txt", "a1\n");
    let batch = fx.r.open_batch();
    fx.r.write("agent.txt", "a2\n");
    fx.r.store
        .lock()
        .unwrap()
        .begin_file_operation(
            &fx.r.workspace_id,
            &FileOperation::CreateDirectory {
                parent: "gone".into(),
                name: "made".into(),
            },
        )
        .unwrap();
    fx.r.settle(&batch);

    let record = fx.whole(&batch, ConflictChoice::HoldBatch).await;

    assert_eq!(
        fx.bytes("agent.txt").as_deref(),
        Some(&b"a2\n"[..]),
        "whole-batch Restore went ahead although where the user wrote is unknown: {record:?}"
    );
    held_with_conflict_on(&record, "agent.txt");
}

/// 结果没能记下的文件树操作登记在批次之前：批次的基线扫描要等在途的用户写入退出（宿主重启时操作随进程结束），
/// 它可能的写入都在基线里。之后的纯 Agent 批次不因它暂缓，即使它所在的目录已经不在了。
#[tokio::test]
async fn an_unrecorded_file_tree_operation_before_a_batch_does_not_hold_it() {
    let fx = fx().await;
    fx.r.write("agent.txt", "a1\n");
    fx.r.store
        .lock()
        .unwrap()
        .begin_file_operation(
            &fx.r.workspace_id,
            &FileOperation::CreateFile {
                parent: "gone".into(),
                name: "x".into(),
            },
        )
        .unwrap();
    std::thread::sleep(Duration::from_millis(2));
    let batch = fx.r.open_batch();
    fx.r.write("agent.txt", "a2\n");
    fx.r.settle(&batch);

    let record = fx.whole(&batch, ConflictChoice::HoldBatch).await;

    assert_eq!(record.state, RestoreState::Restored, "{record:?}");
    assert_eq!(fx.bytes("agent.txt").as_deref(), Some(&b"a1\n"[..]));
}

/// 与批次打开落在同一毫秒登记的、结果没能记下的文件树操作：分不出先后，仍按批次期间的用户写入暂缓。
#[tokio::test]
async fn an_unrecorded_file_tree_operation_in_the_millisecond_the_batch_opens_still_holds_it() {
    let fx = fx().await;
    fx.r.write("agent.txt", "a1\n");
    let batch = fx.r.open_batch();
    fx.r.write("agent.txt", "a2\n");
    fx.r.store
        .lock()
        .unwrap()
        .begin_file_operation(
            &fx.r.workspace_id,
            &FileOperation::CreateFile {
                parent: "gone".into(),
                name: "x".into(),
            },
        )
        .unwrap();
    fx.r.store.lock().unwrap().inject_failure_for_test(&format!(
        "UPDATE file_operation SET requested_at = (SELECT opened_at FROM change_batch WHERE id = '{batch}');"
    ));
    fx.r.settle(&batch);

    let record = fx.whole(&batch, ConflictChoice::HoldBatch).await;

    assert_eq!(
        fx.bytes("agent.txt").as_deref(),
        Some(&b"a2\n"[..]),
        "whole-batch Restore went ahead past a user write registered as the batch opened: {record:?}"
    );
    held_with_conflict_on(&record, "agent.txt");
}

/// 结果没能记下的保存登记在批次之前：同样在基线扫描前已结束，之后 Agent 改同一文件的批次照常恢复。
#[tokio::test]
async fn an_unrecorded_save_before_a_batch_does_not_hold_it() {
    let fx = fx().await;
    fx.r.write("a.txt", "a0\n");
    fx.r.store.lock().unwrap().inject_failure_for_test(
        "CREATE TEMP TRIGGER lose_save_outcome BEFORE UPDATE ON file_save
         BEGIN SELECT RAISE(ABORT, 'synthetic outcome failure'); END;",
    );
    fx.r.user_saves("a.txt", "a1\n");
    fx.r.store
        .lock()
        .unwrap()
        .inject_failure_for_test("DROP TRIGGER temp.lose_save_outcome;");
    std::thread::sleep(Duration::from_millis(2));
    let batch = fx.r.open_batch();
    fx.r.write("a.txt", "agent\n");
    fx.r.settle(&batch);

    let record = fx.whole(&batch, ConflictChoice::HoldBatch).await;

    assert_eq!(record.state, RestoreState::Restored, "{record:?}");
    assert_eq!(fx.bytes("a.txt").as_deref(), Some(&b"a1\n"[..]));
}

/// 保存打开文件就失败（还没截断）：失败后读回的磁盘版本仍是依据的版本，用户没有写入任何字节，Agent 的改动照常恢复。
#[tokio::test]
async fn a_save_that_failed_before_touching_the_disk_does_not_hold_the_restore() {
    let fx = fx().await;
    fx.r.write("a.txt", "a1\n");
    let batch = fx.r.open_batch();
    let target = fx.r.ws.join("a.txt");
    handed_pi_writes(&fx, "call_pi", &[Some(&target)]);
    fx.r.write("a.txt", "agent\n");
    fs::set_permissions(&target, fs::Permissions::from_mode(0o444)).unwrap();
    let path = target.to_str().unwrap().to_owned();
    let failed =
        fx.r.editor
            .save(&SaveFile {
                workspace_id: Some(fx.r.workspace_id.clone()),
                path: path.clone(),
                target: path,
                base: sha(b"agent\n"),
                text: "mine\n".into(),
                eol: LineEnding::Lf,
                decision: None,
            })
            .unwrap();
    assert!(
        matches!(&failed, SaveOutcome::WriteFailed { disk: Some(disk), .. } if disk.sha256 == sha(b"agent\n")),
        "{failed:?}"
    );
    fs::set_permissions(&target, fs::Permissions::from_mode(0o644)).unwrap();
    fx.r.settle(&batch);

    let record = fx.whole(&batch, ConflictChoice::HoldBatch).await;

    assert_eq!(record.state, RestoreState::Restored, "{record:?}");
    assert_eq!(fx.bytes("a.txt").as_deref(), Some(&b"a1\n"[..]));
}

/// 保存写入失败后连磁盘也读不回来：证明不了没有写入，仍按结果未知的用户写入暂缓。
#[tokio::test]
async fn a_failed_save_whose_disk_could_not_be_read_back_holds_the_restore() {
    let fx = fx().await;
    fx.r.write("a.txt", "a1\n");
    let batch = fx.r.open_batch();
    let target = fx.r.ws.join("a.txt");
    handed_pi_writes(&fx, "call_pi", &[Some(&target)]);
    fx.r.write("a.txt", "agent\n");
    let failed = SaveOutcome::WriteFailed {
        problem: FileProblem::Other {
            detail: "Input/output error".into(),
        },
        disk: None,
    };
    {
        let mut store = fx.r.store.lock().unwrap();
        let id = store
            .begin_save(
                Some(&fx.r.workspace_id),
                crate::store::SaveKind::Save,
                target.to_str().unwrap(),
                Some(&sha(b"agent\n")),
                None,
            )
            .unwrap();
        fs::write(&target, "half of the us").unwrap();
        store
            .end_save(id, &serde_json::to_string(&failed).unwrap(), None)
            .unwrap();
    }
    fx.r.settle(&batch);

    let record = fx.whole(&batch, ConflictChoice::HoldBatch).await;

    assert_eq!(
        fx.bytes("a.txt").as_deref(),
        Some(&b"half of the us"[..]),
        "whole-batch Restore overwrote what a failed save may have left on disk: {record:?}"
    );
    held_with_conflict_on(&record, "a.txt");
}

/// 保存中途写入失败（截断后只写了一部分）：磁盘内容已被用户的保存改变，结果是「写入失败」也不能当作没有用户
/// 写入，整批恢复按结果未知的用户写入暂缓。
#[tokio::test]
async fn a_save_that_failed_halfway_on_a_pi_target_holds_the_restore() {
    let fx = fx().await;
    fx.r.write("a.txt", "a1\n");
    let batch = fx.r.open_batch();
    let target = fx.r.ws.join("a.txt");
    handed_pi_writes(&fx, "call_pi", &[Some(&target)]);
    fx.r.write("a.txt", "agent\n");
    let failed = SaveOutcome::WriteFailed {
        problem: FileProblem::Other {
            detail: "No space left on device".into(),
        },
        disk: Some(version(b"half of the us")),
    };
    {
        let mut store = fx.r.store.lock().unwrap();
        let id = store
            .begin_save(
                Some(&fx.r.workspace_id),
                crate::store::SaveKind::Save,
                target.to_str().unwrap(),
                Some(&sha(b"agent\n")),
                None,
            )
            .unwrap();
        fs::write(&target, "half of the us").unwrap();
        store
            .end_save(id, &serde_json::to_string(&failed).unwrap(), None)
            .unwrap();
    }
    fx.r.settle(&batch);

    let record = fx.whole(&batch, ConflictChoice::HoldBatch).await;

    assert_eq!(
        fx.bytes("a.txt").as_deref(),
        Some(&b"half of the us"[..]),
        "whole-batch Restore overwrote what a failed save left on disk: {record:?}"
    );
    held_with_conflict_on(&record, "a.txt");
}

/// Agent 经 dev_server 启动的进程仍在运行：它能写整个根目录，Pi 的精确目标不再说明范围。
#[tokio::test]
async fn an_agent_dev_server_during_a_pi_batch_reaches_the_whole_root() {
    let fx = fx().await;
    fx.r.write("a.txt", "a1\n");
    fx.r.store.lock().unwrap().inject_failure_for_test(&format!(
        "INSERT INTO terminal_session (id, workspace_id, command, pty, created_at)
           VALUES ('s1', '{ws}', 'pnpm dev', 0, 1);
         INSERT INTO terminal_instance (id, session_id, seq, execution_grant, access_sources, started_at, run_id)
           VALUES ('i1', 's1', 1, '{{}}', '[]', 1, '{run}');",
        ws = fx.r.workspace_id,
        run = fx.r.run_id,
    ));
    let batch = fx.r.open_batch();
    handed_pi_writes(&fx, "call_pi", &[Some(&fx.r.ws.join("a.txt"))]);
    fx.r.write("a.txt", "a2\n");
    save_as(&fx, "b.txt", "saved as\n");
    fx.r.store.lock().unwrap().inject_failure_for_test(
        "UPDATE terminal_instance SET end_state = 'lost', detail = 'synthetic',
           ended_at = (SELECT max(opened_at) FROM change_batch);",
    );
    fx.r.settle(&batch);

    let record = fx.whole(&batch, ConflictChoice::HoldBatch).await;

    assert_eq!(fx.bytes("b.txt").as_deref(), Some(&b"saved as\n"[..]));
    held_with_conflict_on(&record, "b.txt");
}

/// 票 158：文件树跨目录 Move 的源路径与目标路径双边均计入用户写入集合（含已记结果与结果未知意图），
/// 与活跃 Run 并发改同路径时标为「混合来源」并暂缓整批恢复，且绝不独立产生 Agent Change Batch。
#[tokio::test]
async fn a_file_tree_move_records_both_source_and_target_paths_for_mixed_source_attribution() {
    let fx = fx().await;
    fx.r.write("src/a.txt", "orig\n");
    fx.r.write("pkg/inner.txt", "pkg-orig\n");
    fx.r.write("agent.txt", "a1\n");
    fs::create_dir_all(fx.r.ws.join("dst")).unwrap();
    let batch = fx.r.open_batch();
    let batches_before = fx.r.review.batches(&fx.r.workspace_id).unwrap().len();

    // 1. 已记结果的跨目录文件移动：src/a.txt -> dst/a.txt，随后同批次又在源路径重写 src/a.txt。
    let src_a = fx.r.ws.join("src/a.txt");
    let dst_a = fx.r.ws.join("dst/a.txt");
    file_tree(
        &fx,
        FileOperation::Move {
            path: "src/a.txt".into(),
            object: "synthetic".into(),
            target_dir: "dst".into(),
        },
        || fs::rename(&src_a, &dst_a).unwrap(),
        FileOperationOutcome::Done {
            path: "dst/a.txt".into(),
            absolute: dst_a.display().to_string(),
            previous: Some(src_a.display().to_string()),
        },
    );
    fx.r.write("src/a.txt", "agent-recreated-source\n");
    fx.r.write("agent.txt", "a2\n");

    // 2. 结果未知（仅登记意图未写 outcome）的目录移动：pkg -> dst/pkg。
    fx.r.store
        .lock()
        .unwrap()
        .begin_file_operation(
            &fx.r.workspace_id,
            &FileOperation::Move {
                path: "pkg".into(),
                object: "synthetic".into(),
                target_dir: "dst".into(),
            },
        )
        .unwrap();
    fs::rename(fx.r.ws.join("pkg"), fx.r.ws.join("dst/pkg")).unwrap();
    fx.r.write("pkg/inner.txt", "agent-recreated-pkg\n");
    fx.r.settle(&batch);

    // 用户 Move 绝不新建 Agent Change Batch。
    assert_eq!(
        fx.r.review.batches(&fx.r.workspace_id).unwrap().len(),
        batches_before
    );

    // 已记结果的移动：源路径 src/a.txt 与目标路径 dst/a.txt 双边均带 IncludesYourEdits 并判混合来源。
    assert_eq!(
        fx.r.file("src/a.txt").sources,
        [ChangeSource::IncludesYourEdits]
    );
    assert_eq!(
        fx.r.file("dst/a.txt").sources,
        [ChangeSource::IncludesYourEdits]
    );

    // 结果未知的目录移动：源子树 pkg/inner.txt 与目标子树 dst/pkg/inner.txt 双边均带 AttributionUncertain。
    assert_eq!(
        fx.r.file("pkg/inner.txt").sources,
        [ChangeSource::AttributionUncertain]
    );
    assert_eq!(
        fx.r.file("dst/pkg/inner.txt").sources,
        [ChangeSource::AttributionUncertain]
    );

    let record = fx.whole(&batch, ConflictChoice::HoldBatch).await;
    held_with_conflict_on(&record, "src/a.txt");
    held_with_conflict_on(&record, "dst/a.txt");
    held_with_conflict_on(&record, "pkg/inner.txt");
    held_with_conflict_on(&record, "dst/pkg/inner.txt");
    assert_eq!(fx.bytes("dst/a.txt").as_deref(), Some(&b"orig\n"[..]));
    assert_eq!(
        fx.bytes("dst/pkg/inner.txt").as_deref(),
        Some(&b"pkg-orig\n"[..])
    );
}

/// 票 158：Pi 精确目标只写入 agent.txt 时，用户 Move 位于范围外，整批恢复保留用户移动结果。
#[tokio::test]
async fn a_pi_batch_does_not_revert_a_user_file_tree_move_outside_its_reach() {
    let fx = fx().await;
    fx.r.write("agent.txt", "a1\n");
    fx.r.write("src/user.txt", "user-content\n");
    fs::create_dir_all(fx.r.ws.join("dst")).unwrap();
    let batch = fx.r.open_batch();
    handed_pi_writes(&fx, "call_pi", &[Some(&fx.r.ws.join("agent.txt"))]);
    fx.r.write("agent.txt", "a2\n");

    let from = fx.r.ws.join("src/user.txt");
    let to = fx.r.ws.join("dst/user.txt");
    file_tree(
        &fx,
        FileOperation::Move {
            path: "src/user.txt".into(),
            object: "synthetic".into(),
            target_dir: "dst".into(),
        },
        || fs::rename(&from, &to).unwrap(),
        FileOperationOutcome::Done {
            path: "dst/user.txt".into(),
            absolute: to.display().to_string(),
            previous: Some(from.display().to_string()),
        },
    );
    fx.r.settle(&batch);

    let record = fx.whole(&batch, ConflictChoice::HoldBatch).await;

    assert_eq!(record.state, RestoreState::Restored, "{record:?}");
    assert_eq!(fx.bytes("agent.txt").as_deref(), Some(&b"a1\n"[..]));
    assert_eq!(
        fx.bytes("dst/user.txt").as_deref(),
        Some(&b"user-content\n"[..])
    );
    assert!(!fx.exists("src/user.txt"));
    assert_eq!(
        fx.r.file("dst/user.txt").sources,
        [
            ChangeSource::IncludesYourEdits,
            ChangeSource::OutsideAgentReach
        ]
    );
}
