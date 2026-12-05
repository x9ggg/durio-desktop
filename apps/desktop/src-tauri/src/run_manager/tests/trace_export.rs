//! 票 131，接缝 ②：经真实 Gateway、Pi SDK、宿主中继、假上游与执行监督器运行的 Run。导出它的 Trace；Run 里的命令
//! 读不到应用数据区里的核心库、Blob 与账本文件。

use durio_protocol::app::{AttachmentRequest, RunSelection};

use super::*;
use crate::trace_export::Application;

fn app() -> Application {
    Application {
        identifier: "dev.durio.test".into(),
        version: "0.0.0-test".into(),
    }
}

fn jsonl(dir: &std::path::Path, file: &str) -> Vec<serde_json::Value> {
    std::fs::read_to_string(dir.join(file))
        .unwrap()
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect()
}

#[tokio::test]
async fn a_real_run_exports_its_trace_tool_output_and_attachment_without_the_upstream_credential() {
    let fx = fx().await;
    std::fs::write(fx.workspace.join("notes.md"), "SYNTHETIC_NOTES_V1").unwrap();
    let submission = TurnSubmission {
        attachments: vec![AttachmentRequest::File {
            path: "notes.md".into(),
            workspace_id: None,
        }],
        ..new_turn(&fx.workspace_id, "durio-fake:shell-ok", &key())
    };
    let Ok(RunAcceptance::Accepted { run, .. }) = fx.manager.start_run(&submission) else {
        panic!("accepted");
    };
    let detail = fx.finished(&run.id).await;
    assert_eq!(detail.run.status, RunStatus::Completed, "{detail:?}");
    let [tool] = &detail.tool_calls[..] else {
        panic!("one ToolCall: {detail:?}");
    };
    let out = tempfile::tempdir().unwrap();

    let done = fx
        .manager
        .export_runs(
            &fx.area,
            &fx.workspace_id,
            &RunSelection::Runs {
                run_ids: vec![run.id.clone()],
            },
            out.path(),
            &app(),
        )
        .unwrap();

    let dir = std::path::Path::new(&done.directory);
    assert_eq!((done.runs, done.gaps), (1, 0));
    let attempts = jsonl(dir, "attempts.jsonl");
    assert_eq!(attempts.len(), Fx::attempts(&detail).len());
    let tools = jsonl(dir, "tool_calls.jsonl");
    assert_eq!(tools.len(), 1);
    assert_eq!(tools[0]["id"], tool.id.as_str());
    let output = tools[0]["output_blob"]
        .as_str()
        .expect("the tool output is referenced");
    assert_eq!(
        std::fs::read(dir.join("attachments").join(output)).unwrap(),
        fx.records(&tool.id).output.unwrap().as_bytes(),
        "the attachment is the recorded tool output"
    );
    let contexts = jsonl(dir, "turn_contexts.jsonl");
    let sent = contexts
        .iter()
        .find(|c| c["path"] == "notes.md")
        .expect("the attachment's context record");
    let snapshot = sent["snapshot_blob"].as_str().unwrap();
    assert_eq!(
        std::fs::read(dir.join("attachments").join(snapshot)).unwrap(),
        b"SYNTHETIC_NOTES_V1"
    );
    for request in &attempts {
        let blob = request["request_blob"].as_str().unwrap();
        assert!(dir.join("attachments").join(blob).exists(), "{blob}");
    }
    let usage = std::fs::read_to_string(dir.join("usage.csv")).unwrap();
    assert_eq!(
        usage
            .lines()
            .filter(|l| l.starts_with("attempt,") && l.contains(",final,"))
            .count(),
        attempts.len(),
        "one final report per attempt, other measurement versions in rows of their own: {usage}"
    );
    for (path, bytes) in all_file_bytes(dir) {
        assert!(
            !contains(&bytes, SYNTHETIC_UPSTREAM_KEY),
            "{} holds the upstream credential",
            path.display()
        );
    }
    fx.shutdown().await;
}

#[tokio::test]
async fn a_command_inside_a_run_cannot_read_the_core_store_a_blob_or_the_ledger() {
    let fx = fx().await;
    let earlier = fx.start("durio-fake:shell-ok");
    fx.finished(&earlier.id).await;
    fx.wait_workspace_idle(&fx.workspace_id).await;
    let (blob, _) = all_file_bytes(&fx.data.join("blobs"))
        .into_iter()
        .next()
        .expect("a real blob of the earlier run");
    let ledger = fx.data.join("ledger");
    std::fs::create_dir_all(&ledger).unwrap();
    std::fs::write(ledger.join("entries.jsonl"), "SYNTHETIC_LEDGER_ENTRY\n").unwrap();
    let probe = format!(
        "cat '{data}/core.db' >/dev/null && echo STORE_READ || echo STORE_READ_REFUSED\n\
         cat '{blob}' >/dev/null && echo BLOB_READ || echo BLOB_READ_REFUSED\n\
         ls '{data}/blobs' >/dev/null && echo BLOBS_LISTED || echo BLOBS_LIST_REFUSED\n\
         cat '{data}/ledger/entries.jsonl' || echo LEDGER_READ_REFUSED\n\
         ls '{data}/ledger' >/dev/null && echo LEDGER_LISTED || echo LEDGER_LIST_REFUSED\n\
         echo DURIO_PROBE_DONE\n",
        data = fx.data.display(),
        blob = blob.display(),
    );
    std::fs::write(fx.workspace.join("durio-probe.sh"), probe).unwrap();

    let run = fx.start("durio-fake:shell-probe");
    let detail = fx.finished(&run.id).await;

    assert_eq!(detail.run.status, RunStatus::Completed, "{detail:?}");
    let [tool] = detail.tool_calls.as_slice() else {
        panic!("one ToolCall: {:?}", detail.tool_calls);
    };
    let output = fx.records(&tool.id).output.unwrap();
    for refused in [
        "STORE_READ_REFUSED",
        "BLOB_READ_REFUSED",
        "BLOBS_LIST_REFUSED",
        "LEDGER_READ_REFUSED",
        "LEDGER_LIST_REFUSED",
    ] {
        assert!(output.contains(refused), "{refused} missing: {output}");
    }
    assert!(!output.contains("SYNTHETIC_LEDGER_ENTRY"), "{output}");
    fx.shutdown().await;
}

/// 评审修复 D-4：启动后还没跑过 Run、也没打开设置时，宿主还不知道当前凭证；导出的扫描集要自己纳入此刻启用、获准读取的
/// 来源（这里是开发接缝的环境变量）的凭证。
#[tokio::test]
async fn the_export_scan_includes_the_credential_of_the_source_enabled_now() {
    let fx = fx().await;
    assert!(
        fx.manager
            .redactor()
            .redact(SYNTHETIC_UPSTREAM_KEY)
            .contains(SYNTHETIC_UPSTREAM_KEY),
        "nothing has read the credential yet"
    );
    let (scan, coverage) = fx.manager.export_scan().unwrap();
    assert!(
        !scan
            .redact(SYNTHETIC_UPSTREAM_KEY)
            .contains(SYNTHETIC_UPSTREAM_KEY)
    );
    assert!(coverage.contains("当前启用的模型服务"), "{coverage}");
    fx.shutdown().await;
}

/// 评审修复 D-4：适用的来源（已启用的钥匙串凭证）读不出时核对不了，导出停止并说明，所选目录里什么都不出现。
#[tokio::test]
async fn an_export_whose_enabled_credential_cannot_be_read_stops_and_writes_nothing() {
    let fx = fx_with(Model::Keychain, GatewayLaunch::development).await;
    fx.credentials.set(
        KEYCHAIN_SERVICE,
        "fake-upstream",
        Err(durio_platform::CredentialFailure::Denied { code: -128 }),
    );
    let out = tempfile::tempdir().unwrap();
    let refused = fx
        .manager
        .export_runs(
            &fx.area,
            &fx.workspace_id,
            &RunSelection::Before { before: i64::MAX },
            out.path(),
            &app(),
        )
        .unwrap_err();
    assert!(
        refused.starts_with("无法核对当前模型服务的凭证（") && refused.ends_with("），没有导出"),
        "{refused}"
    );
    assert_eq!(std::fs::read_dir(out.path()).unwrap().count(), 0);
    fx.shutdown().await;
}

/// 评审修复 D-4：当前模型服务已停用或撤权时不读取它的凭证（此时读会失败），导出照常完成，manifest 如实写明覆盖范围。
#[tokio::test]
async fn an_export_with_the_service_disabled_or_revoked_does_not_read_its_credential() {
    use durio_protocol::app::ModelServiceChange;
    for change in [ModelServiceChange::Disable, ModelServiceChange::Revoke] {
        let fx = fx_with(Model::Keychain, GatewayLaunch::development).await;
        let run = fx.start("durio-fake:reply-only");
        fx.finished(&run.id).await;
        fx.manager.change_model_service(change).unwrap();
        fx.credentials.set(
            KEYCHAIN_SERVICE,
            "fake-upstream",
            Err(durio_platform::CredentialFailure::Denied { code: -128 }),
        );
        let out = tempfile::tempdir().unwrap();
        let done = fx
            .manager
            .export_runs(
                &fx.area,
                &fx.workspace_id,
                &RunSelection::Runs {
                    run_ids: vec![run.id.clone()],
                },
                out.path(),
                &app(),
            )
            .unwrap_or_else(|e| panic!("{change:?}: {e}"));
        let manifest: serde_json::Value = serde_json::from_slice(
            &std::fs::read(std::path::Path::new(&done.directory).join("manifest.json")).unwrap(),
        )
        .unwrap();
        assert_eq!(
            manifest["redactionCoverage"],
            "本进程已知的凭证（当前模型服务已停用或撤权，不读取它的凭证）",
            "{change:?}"
        );
        fx.shutdown().await;
    }
}
