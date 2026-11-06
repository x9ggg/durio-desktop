// measurement-only：仍经真实RunManager→真实Gateway/Pi→假上游；事实先冻结，shutdown后断言。
#[tokio::test]
async fn the_same_key_replays_only_the_same_turn_with_the_same_attachments() {
    let (empty, overlong, first, again, changed) = super::measurement_no_tools::run(|fx| Box::pin(async move {
        fx.write("a.md", "A");
        fx.write("b.md", "B");
        let ordinary = turn(fx, None, "hi", vec![file("a.md")]);
        let empty = fx.manager.start_run(&TurnSubmission { idempotency_key: String::new(), ..ordinary.clone() });
        let overlong = fx.manager.start_run(&TurnSubmission { idempotency_key: "k".repeat(MAX_IDEMPOTENCY_KEY + 1), ..ordinary.clone() });
        let submission = TurnSubmission { idempotency_key: "k".repeat(MAX_IDEMPOTENCY_KEY), ..ordinary };
        let first = fx.manager.start_run(&submission);
        let again = fx.manager.start_run(&submission);
        let changed = fx.manager.start_run(&TurnSubmission { attachments: vec![file("b.md")], ..submission });
        let mut runs = std::collections::BTreeSet::new();
        for answer in [&empty, &overlong, &first, &again, &changed] {
            if let Ok(RunAcceptance::Accepted { run, .. }) = answer { runs.insert(run.id.clone()); }
        }
        for id in runs { fx.finished(&id).await; }
        (empty, overlong, first, again, changed)
    })).await;
    assert!(empty.is_err(), "empty idempotency key is refused: {empty:?}");
    assert!(overlong.is_err(), "overlong idempotency key is refused: {overlong:?}");
    let first_id = match first {
        Ok(RunAcceptance::Accepted { run, replayed: false }) => run.id,
        other => panic!("maximum key creates a new run: {other:?}"),
    };
    assert!(matches!(again, Ok(RunAcceptance::Accepted { run, replayed: true }) if run.id == first_id));
    assert_eq!(changed, Ok(RunAcceptance::Conflict { run_id: first_id }));
}
