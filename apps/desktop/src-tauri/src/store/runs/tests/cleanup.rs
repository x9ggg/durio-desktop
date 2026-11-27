//! 追踪内容清理的前提与跳过（票 129）：进行中与暂停的 Run 不清理；逐个选中时整次不做，按日期选时跳过并写明原因。

use durio_protocol::app::{CleanupRefusal, RunStatus, SkippedRun};

use super::{Fx, accept, fx};
use crate::store::{Cleaning, CommandReceipt};

/// 三个 Run：已结束、进行中、暂停中。
fn three_runs(fx: &mut Fx) {
    for run in ["done", "running", "paused"] {
        accept(fx, run);
    }
    fx.store.mark_run_running("running").unwrap();
    fx.store.mark_run_running("paused").unwrap();
    fx.store
        .finish_run("done", &RunStatus::Completed, Some("SYNTHETIC_REPLY"))
        .unwrap();
    let pause = fx
        .store
        .begin_pause(
            "paused",
            &CommandReceipt {
                scope: "pause",
                key: "k1",
                content_sha256: "x",
            },
        )
        .unwrap();
    fx.store.mark_paused(&pause).unwrap();
}

fn clean(fx: &mut Fx, cleaning: Cleaning) -> Result<durio_protocol::app::ContentCleanup, String> {
    let empty = fx.blobs.put(b"", "application/octet-stream").unwrap();
    let ids = ["done", "running", "paused", "never-existed"].map(String::from);
    fx.store
        .clean_run_content(&ids, &empty, 7, cleaning, |_| Ok(()))
}

fn input_of(fx: &Fx, run: &str) -> String {
    fx.store.run_detail(run).unwrap().unwrap().run.input
}

#[test]
fn a_running_or_paused_run_is_never_cleaned_and_each_skip_says_why() {
    let mut fx = fx();
    three_runs(&mut fx);
    let skipped = vec![
        SkippedRun {
            run_id: "running".into(),
            reason: CleanupRefusal::Running,
        },
        SkippedRun {
            run_id: "paused".into(),
            reason: CleanupRefusal::Paused,
        },
    ];

    let preview = clean(&mut fx, Cleaning::Preview).unwrap();
    assert_eq!(
        (preview.cleared, &preview.skipped),
        (vec!["done".to_string()], &skipped)
    );
    assert_eq!(input_of(&fx, "done"), "say hi", "a preview changes nothing");

    let picked = clean(&mut fx, Cleaning::Clean { whole: true }).unwrap_err();
    assert!(picked.contains("请先结束"), "{picked}");
    assert_eq!(
        input_of(&fx, "done"),
        "say hi",
        "a refused pick cleans none of them"
    );

    let by_date = clean(&mut fx, Cleaning::Clean { whole: false }).unwrap();
    assert_eq!(
        (by_date.cleared, by_date.skipped),
        (vec!["done".to_string()], skipped)
    );
    assert_eq!(input_of(&fx, "done"), "");
    for run in ["running", "paused"] {
        let detail = fx.store.run_detail(run).unwrap().unwrap();
        assert_eq!(
            (detail.run.input.as_str(), detail.run.content_cleared_at),
            ("say hi", None),
            "{run} keeps its content"
        );
    }
}

#[test]
fn upgrading_leaves_every_existing_run_uncleaned_with_its_content() {
    let before = crate::store::MIGRATIONS.len() - 1;
    let mut fx = super::fx_with_schema(&crate::store::MIGRATIONS[..before]);
    fx.store
        .conn
        .execute_batch(
            "INSERT INTO session VALUES ('s', (SELECT id FROM project), 1);
             INSERT INTO task VALUES ('t', (SELECT id FROM project), (SELECT id FROM workspace), 's', 1);
             INSERT INTO turn (id, session_id, input, accepted_at) VALUES ('u', 's', 'SYNTHETIC_OLD_INPUT', 1);
             INSERT INTO agent_instance VALUES ('a', 't', 'pi-sdk', 1);
             INSERT INTO run (id, task_id, turn_id, agent_instance_id, project_id, workspace_id, workspace_root,
                 agent_provider, sdk_package, sdk_version, adapter_version, model_service, model_id, protocol,
                 upstream_base_url, relay_endpoint, status, output, accepted_at, ended_at)
                 VALUES ('old', 't', 'u', 'a', (SELECT id FROM project), (SELECT id FROM workspace), '/ws',
                 'pi-sdk', 'p', '1', '1', 's', 'm', 'openai-responses', 'http://x', 'http://y', 'completed',
                 'SYNTHETIC_OLD_REPLY', 1, 2);",
        )
        .unwrap();
    let area = fx.store._area.clone();
    drop(fx.store);
    let (store, _) = crate::store::CoreStore::open(area).unwrap();
    let run = store.run_detail("old").unwrap().unwrap().run;
    assert_eq!(
        (
            run.input.as_str(),
            run.output.as_deref(),
            run.content_cleared_at
        ),
        ("SYNTHETIC_OLD_INPUT", Some("SYNTHETIC_OLD_REPLY"), None)
    );
    fx.store = store;
}
