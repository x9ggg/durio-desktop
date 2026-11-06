#[tokio::test]
async fn an_edit_whose_file_changed_after_its_read_is_not_written_and_pi_hears_of_the_conflict() {
    let (detail, disk, records, steps) = super::measurement_file_conflict::run(|fx| {
        Box::pin(async move {
            let marker = fx.workspace.join("durio-marker.txt");
            let steps = Arc::new(std::sync::atomic::AtomicUsize::new(0));
            let seen = steps.clone();
            let changed = marker.clone();
            assert!(
                fx.manager.authorized_seam.set(Box::new(move |_key| {
                    // 沿用原始真实窗口：第二步写回交出之前，用户在别处改文件。
                    if seen.fetch_add(1, std::sync::atomic::Ordering::SeqCst) == 1 {
                        std::fs::write(&changed, "DURIO_WORKSPACE_MARKER\nUSER_LINE\n").unwrap();
                    }
                })).is_ok()
            );
            let run = fx.start("durio-fake:edit-conflict");
            let detail = fx.finished(&run.id).await;
            let disk = std::fs::read_to_string(&marker);
            let records: Vec<_> = detail.tool_calls.iter()
                .map(|tool| fx.manager.tool_call_records(&tool.id))
                .collect();
            let steps = steps.load(std::sync::atomic::Ordering::SeqCst);
            let frames: Vec<_> = fx.frames.lock().unwrap().iter().filter(|frame| matches!(
                frame,
                GatewayFrame::RunEvent { event: RunEvent::FileOpRequested { .. }, .. }
            )).cloned().collect();
            let requests = fx.upstream.captured().await.len();
            println!("measurement_f1_business_snapshot: {}", serde_json::json!({
                "run": detail.run,
                "tool_calls": detail.tool_calls,
                "file_request_frames": frames,
                "disk": format!("{disk:?}"),
                "tool_records": format!("{records:?}"),
                "authorized_steps_seen": steps,
                "actual_upstream_requests": requests,
            }));
            (detail, disk, records, steps)
        })
    }).await;

    // 以下保留原测试全部观察与断言；只移动到正常 shutdown／资源 proof 之后。
    assert_eq!(
        detail.run.output.as_deref(), Some("SYNTHETIC_CONFLICT_SEEN"),
        "61 F1 real edit keeps the read identity and reports the actual changed file"
    );
    assert_eq!(
        disk.expect("the synthetic marker remains readable"),
        "DURIO_WORKSPACE_MARKER\nUSER_LINE\n",
        "61 F1 real edit preserves the user's change"
    );
    let [tool] = &detail.tool_calls[..] else {
        panic!("61 F1 real edit records one ToolCall: {:?}", detail.tool_calls);
    };
    assert_eq!(tool.tool, "edit", "61 F1 real edit records its tool identity");
    assert_ne!(exited(tool), 0, "61 F1 real edit refuses the conflicting write: {tool:?}");
    let [record] = &records[..] else {
        panic!("61 F1 real edit keeps one result record: {records:?}");
    };
    let output = record.as_ref().expect("the actual edit record can be read")
        .output.as_ref().expect("the actual conflict output is recorded");
    assert!(output.contains("changed since it was read"), "61 F1 real edit returns its actual conflict: {output}");
    assert_eq!(steps, 2, "61 F1 real edit reaches the read and write boundaries");
}
