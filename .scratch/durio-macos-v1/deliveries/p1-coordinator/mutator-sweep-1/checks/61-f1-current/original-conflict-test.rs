#[tokio::test]
async fn an_edit_whose_file_changed_after_its_read_is_not_written_and_pi_hears_of_the_conflict() {
    let fx = fx().await;
    let marker = fx.workspace.join("durio-marker.txt");
    let steps = Arc::new(std::sync::atomic::AtomicUsize::new(0));
    let seen = steps.clone();
    let changed = marker.clone();
    assert!(
        fx.manager
            .authorized_seam
            .set(Box::new(move |_key| {
                // 第二步（写回）交出之前，用户在别处改了这个文件。
                if seen.fetch_add(1, std::sync::atomic::Ordering::SeqCst) == 1 {
                    std::fs::write(&changed, "DURIO_WORKSPACE_MARKER\nUSER_LINE\n").unwrap();
                }
            }))
            .is_ok()
    );

    let run = fx.start("durio-fake:edit-conflict");
    let detail = fx.finished(&run.id).await;

    assert_eq!(
        detail.run.output.as_deref(),
        Some("SYNTHETIC_CONFLICT_SEEN")
    );
    assert_eq!(
        std::fs::read_to_string(&marker).unwrap(),
        "DURIO_WORKSPACE_MARKER\nUSER_LINE\n",
        "the user's change is kept, nothing overwrote it"
    );
    let [tool] = &detail.tool_calls[..] else {
        panic!("one edit: {:?}", detail.tool_calls);
    };
    assert_eq!(tool.tool, "edit");
    assert_ne!(exited(tool), 0, "the write was refused: {tool:?}");
    let output = fx.records(&tool.id).output.unwrap();
    assert!(output.contains("changed since it was read"), "{output}");
    assert_eq!(steps.load(std::sync::atomic::Ordering::SeqCst), 2);
    fx.shutdown().await;
}
