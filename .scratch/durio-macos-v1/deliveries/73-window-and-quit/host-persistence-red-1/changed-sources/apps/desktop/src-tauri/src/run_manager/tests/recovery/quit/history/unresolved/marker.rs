use super::*;

#[tokio::test]
async fn an_unrecorded_sent_model_attempt_keeps_abnormal_exit_independently_of_process_writers() {
    let data = tempfile::tempdir().unwrap();
    let exec = tempfile::tempdir().unwrap();
    let project = tempfile::tempdir().unwrap();
    let root = project.path().canonicalize().unwrap();
    let id = prior_attempt(data.path(), &root, false);
    let host = reopen(data.path(), exec.path()).await;
    let gateway = connected_gateway(&host).await;
    let original = std::fs::read(data.path().join("exit.marker")).unwrap();
    let before = host.runs.run_detail("r").unwrap().unwrap();
    let report = normal_history_host_shutdown(&host, gateway).await;
    let marker = std::fs::read(data.path().join("exit.marker")).unwrap();
    let after = host.runs.run_detail("r").unwrap().unwrap();
    let records = host.runs.attempt_records(&id).unwrap();
    let actual = &after.model_requests[0].attempts[0];
    assert_eq!(
        after, before,
        "shutdown cannot invent a prior remote result"
    );
    assert!(
        actual.state == AttemptState::Unrecorded
            && actual.sent_at.is_some()
            && actual.ended_at.is_none()
            && !actual.has_response_record
    );
    assert!(records.request.is_some() && records.response.is_none());
    assert!(
        marker == original && !marker.is_empty() && !report.problems.is_empty(),
        "an actual unknown sent Attempt remains abnormal after every current Child closes: attempt={id}, report={report:?}, marker={marker:?}"
    );
}
