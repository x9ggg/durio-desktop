//! 中继行为：以 HTTP 客户端充当 Provider，经真实中继访问假上游进程。
//! 贯通真实 Pi SDK 与 Gateway 的检查见 `runs` 的端到端测试。

use std::path::PathBuf;

use durio_protocol::app::{AttemptView, ProviderBinding, ResponseRecord};

use super::*;
use crate::data_area::AppDataArea;
use crate::model_service::{CredentialRef, Endpoint};
use crate::model_settings::ModelConfig;
use crate::store::NewRun;
use crate::test_support::{
    FakeCredentials, FakeUpstream, SYNTHETIC_ROTATED_KEY, SYNTHETIC_UPSTREAM_KEY, all_file_bytes,
    contains,
};

mod send_boundary;

/// 中继读取凭证的命名引用（凭证库替身中，service 固定）。
const CREDENTIAL_NAME: &str = "fake-upstream";
const KEYCHAIN_SERVICE: &str = "app.durio.desktop.test.model-service";

struct Fx {
    _data: tempfile::TempDir,
    _project: tempfile::TempDir,
    data: PathBuf,
    store: Arc<Mutex<CoreStore>>,
    blobs: Arc<BlobStore>,
    relay: Relay,
    events: mpsc::UnboundedReceiver<RelayEvent>,
    upstream: FakeUpstream,
    workspace_id: String,
    /// 中继发送时为 Run 冻结的上游地址。
    base_url: String,
    /// 凭证库替身：命名凭证 `fake-upstream`（轮换时改写它）。
    credentials: Arc<FakeCredentials>,
    model: Arc<ModelConfig>,
}

struct Reply {
    status: u16,
    headers: Vec<(String, String)>,
    body: String,
}

/// 测试用的重试策略：次数与总时限同产品默认值，退避缩短。
const TEST_RETRY: RetryPolicy = RetryPolicy {
    max_retries: 2,
    deadline: std::time::Duration::from_secs(20 * 60),
    backoff: [
        std::time::Duration::from_millis(10),
        std::time::Duration::from_millis(40),
    ],
};

async fn fx() -> Fx {
    fx_upstream(FakeUpstream::base_url).await
}

/// 中继的上游地址由假上游进程决定（默认是它的 http 监听）。
async fn fx_upstream(upstream_base_url: impl FnOnce(&FakeUpstream) -> String) -> Fx {
    fx_retrying(upstream_base_url, TEST_RETRY).await
}

async fn fx_retrying(
    upstream_base_url: impl FnOnce(&FakeUpstream) -> String,
    retry: RetryPolicy,
) -> Fx {
    let data = tempfile::tempdir().unwrap();
    let project = tempfile::tempdir().unwrap();
    let area = Arc::new(AppDataArea::acquire(data.path()).unwrap());
    let mut store = CoreStore::open(area.clone()).unwrap().0;
    let workspace_id = store
        .register_workspace(project.path().to_str().unwrap())
        .unwrap()
        .id;
    let store = Arc::new(Mutex::new(store));
    let blobs = Arc::new(BlobStore::new(area));
    let upstream = FakeUpstream::start().await;
    let (tx, events) = mpsc::unbounded_channel();
    let credentials = Arc::new(FakeCredentials::default());
    credentials.set(
        KEYCHAIN_SERVICE,
        CREDENTIAL_NAME,
        Ok(SYNTHETIC_UPSTREAM_KEY),
    );
    let sources = Arc::new(ModelSources::new(
        Box::new(|_| None),
        credentials.clone(),
        KEYCHAIN_SERVICE.into(),
    ));
    let model = Arc::new(ModelConfig::new(store.clone(), sources.clone()));
    let base_url = upstream_base_url(&upstream);
    let relay = Relay::start(RelayDeps {
        lifecycle: Arc::default(),
        execution_gate: Arc::default(),
        store: store.clone(),
        blobs: blobs.clone(),
        sources,
        events: tx,
        halt: Box::new(|_, _| {}),
        retry,
    })
    .await
    .unwrap();
    Fx {
        data: data.path().to_path_buf(),
        _data: data,
        _project: project,
        store,
        blobs,
        relay,
        events,
        upstream,
        workspace_id,
        base_url,
        credentials,
        model,
    }
}

impl Fx {
    /// 登记一个 Run 并开放其中继端点，返回 token。
    fn run(&self, run_id: &str) -> String {
        self.run_record(run_id);
        self.relay.open_run(run_id, self.upstream_for(None))
    }

    /// 只在核心库登记 Run（不开放端点）。
    fn run_record(&self, run_id: &str) {
        let binding = ProviderBinding {
            agent_provider: "pi-sdk".into(),
            sdk_package: "test".into(),
            sdk_version: "0".into(),
            adapter_version: "0".into(),
            service_id: None,
            model_service: "fake".into(),
            model_id: "fake-model".into(),
            protocol: "openai-responses".into(),
            upstream_base_url: self.upstream.base_url(),
            relay_endpoint: self.relay.endpoint(run_id),
            credential_source: None,
            model_source: None,
            parameters: None,
        };
        self.store
            .lock()
            .unwrap()
            .accept_run(NewRun {
                run_id,
                workspace_id: &self.workspace_id,
                input: "hi",
                binding: &binding,
            })
            .unwrap();
    }

    /// 本 fixture 的上游：凭证经命名引用读取；`service_id` 为设置修订所属的服务。
    fn upstream_for(&self, service_id: Option<i64>) -> Upstream {
        Upstream {
            endpoint: Endpoint::parse(&self.base_url).unwrap(),
            credential: CredentialRef::Keychain(CREDENTIAL_NAME.into()),
            service_id,
        }
    }

    /// 以 Provider 的身份向本 Run 端点发一次 Responses 请求，返回状态与收到的全部字节（断流时为已收到部分）。
    async fn ask(&self, run_id: &str, token: &str, text: &str) -> (u16, String) {
        let reply = self.exchange(run_id, token, "/responses", text, true).await;
        (reply.status, reply.body)
    }

    /// Provider 收到的完整回复：状态、头与全部字节。
    async fn exchange(
        &self,
        run_id: &str,
        token: &str,
        path: &str,
        text: &str,
        stream: bool,
    ) -> Reply {
        let body = serde_json::json!({
            "model": "fake-model",
            "stream": stream,
            "input": [{ "role": "user", "content": text }],
        });
        // 有时限：中继卡住（例如一次退避拉满总时限）时用例失败，而不是一直等下去（票 70 变异复核）。
        let response = reqwest::Client::builder()
            .redirect(reqwest::redirect::Policy::none())
            .timeout(std::time::Duration::from_secs(60))
            .build()
            .unwrap()
            .post(format!("{}{path}", self.relay.endpoint(run_id)))
            .bearer_auth(token)
            .header("x-client-request-id", "provider-request-1")
            .header(CONTENT_TYPE, "application/json")
            .body(body.to_string())
            .send()
            .await
            .unwrap();
        let status = response.status().as_u16();
        let headers = response
            .headers()
            .iter()
            .map(|(k, v)| {
                (
                    k.to_string(),
                    String::from_utf8_lossy(v.as_bytes()).into_owned(),
                )
            })
            .collect();
        let mut received = Vec::new();
        let mut stream = response.bytes_stream();
        while let Some(Ok(chunk)) = stream.next().await as Option<reqwest::Result<Bytes>> {
            received.extend_from_slice(&chunk);
        }
        Reply {
            status,
            headers,
            body: String::from_utf8_lossy(&received).into_owned(),
        }
    }

    fn attempts(&self, run_id: &str) -> Vec<AttemptView> {
        let detail = self
            .store
            .lock()
            .unwrap()
            .run_detail(run_id)
            .unwrap()
            .unwrap();
        detail
            .model_requests
            .into_iter()
            .flat_map(|r| r.attempts)
            .collect()
    }

    fn records(&self, attempt_id: &str) -> (RequestRecord, Option<ResponseRecord>) {
        let (request, response) = self
            .store
            .lock()
            .unwrap()
            .attempt_blobs(attempt_id)
            .unwrap()
            .unwrap();
        let read = |id: &str| self.blobs.get(id).unwrap();
        (
            serde_json::from_slice(&read(&request)).unwrap(),
            response.map(|id| serde_json::from_slice(&read(&id)).unwrap()),
        )
    }

    /// 等待记录完成（响应结束后的落盘在后台任务中进行）。
    async fn settled(&mut self, run_id: &str) -> Vec<AttemptView> {
        for _ in 0..200 {
            let attempts = self.attempts(run_id);
            if attempts.iter().all(|a| a.state != AttemptState::InFlight) {
                return attempts;
            }
            tokio::time::sleep(std::time::Duration::from_millis(25)).await;
        }
        panic!("attempt still in flight: {:?}", self.attempts(run_id));
    }

    /// 中继的下一个事件；30 秒内没有就让用例失败（不一直等，票 70 变异复核）。
    async fn next_event(&mut self) -> Option<RelayEvent> {
        tokio::time::timeout(std::time::Duration::from_secs(30), self.events.recv())
            .await
            .expect("no relay event within 30 s")
    }

    fn trace_gaps(&mut self) -> Vec<(String, String)> {
        let mut gaps = Vec::new();
        while let Ok(event) = self.events.try_recv() {
            if let RelayEvent::TraceGap { run_id, detail } = event {
                gaps.push((run_id, detail));
            }
        }
        gaps
    }
}

#[tokio::test]
async fn a_wrong_or_missing_token_is_refused_without_reaching_the_upstream() {
    let fx = fx().await;
    let token = fx.run("run-1");
    fx.run("run-2");

    let (wrong, _) = fx.ask("run-1", "guessed", "hi").await;
    let other_run = fx.relay.open_run("run-2", fx.upstream_for(None));
    let (crossed, _) = fx.ask("run-1", &other_run, "hi").await;
    let (unknown, _) = fx.ask("run-9", &token, "hi").await;
    fx.relay.close_run("run-1");
    let (closed, _) = fx.ask("run-1", &token, "hi").await;

    assert_eq!((wrong, crossed, unknown, closed), (401, 401, 401, 401));
    assert!(
        fx.upstream.captured().await.is_empty(),
        "nothing reached the upstream"
    );
    assert!(
        fx.attempts("run-1").is_empty(),
        "no model request was recorded"
    );
}

#[tokio::test]
async fn a_relayed_request_reaches_the_upstream_with_the_host_credential_and_is_recorded_in_order()
{
    let mut fx = fx().await;
    let token = fx.run("run-1");

    let (status, received) = fx.ask("run-1", &token, "hello upstream").await;
    let attempts = fx.settled("run-1").await;

    assert_eq!(status, 200);
    let captured = fx.upstream.captured().await;
    assert_eq!(captured.len(), 1);
    assert_eq!(captured[0]["authOk"], true);
    assert_eq!(
        captured[0]["headers"]["authorization"],
        format!("Bearer {SYNTHETIC_UPSTREAM_KEY}")
    );
    assert_eq!(captured[0]["url"], "/v1/responses");

    let [attempt] = attempts.as_slice() else {
        panic!("{attempts:?}")
    };
    assert_eq!(attempt.state, AttemptState::Completed);
    assert_eq!(attempt.http_status, Some(200));
    assert!(attempt.sent_at.is_some() && attempt.has_response_record);
    let (request, response) = fx.records(&attempt.id);
    assert_eq!(
        request.body,
        captured[0]["body"].as_str().unwrap(),
        "stored payload is what the upstream got"
    );
    assert_eq!(request.path, "/responses");
    assert!(
        request
            .headers
            .contains(&("authorization".into(), REDACTED.into()))
    );
    assert!(
        request
            .headers
            .contains(&("x-client-request-id".into(), "provider-request-1".into()))
    );

    let response = response.unwrap();
    let kinds: Vec<_> = response
        .events
        .iter()
        .map(|e| e.event.clone().unwrap())
        .collect();
    assert_eq!(kinds.first().map(String::as_str), Some("response.created"));
    assert_eq!(kinds.last().map(String::as_str), Some("response.completed"));
    assert!(
        response
            .events
            .windows(2)
            .all(|w| w[0].seq + 1 == w[1].seq && w[0].received_at <= w[1].received_at)
    );
    let replayed: String = response
        .events
        .iter()
        .map(|e| {
            format!(
                "event: {}\ndata: {}\n\n",
                e.event.as_deref().unwrap(),
                e.data
            )
        })
        .collect();
    assert_eq!(
        replayed, received,
        "the provider got exactly the recorded events"
    );

    let usage = attempt.usage.final_report.clone().unwrap();
    assert_eq!(usage.source, "response.completed");
    assert_eq!(
        (usage.input_tokens, usage.output_tokens, usage.total_tokens),
        (Some(5), Some(3), Some(8)),
        "final usage, not added to the in-progress snapshot"
    );
    assert_eq!(usage.cached_input_tokens, Some(0));
    assert_eq!(usage.reasoning_tokens, Some(0));
    let snapshot = attempt.usage.snapshot.clone().unwrap();
    assert_eq!(
        (
            snapshot.source.as_str(),
            snapshot.input_tokens,
            snapshot.output_tokens,
            snapshot.total_tokens
        ),
        ("response.in_progress", Some(5), Some(1), Some(6)),
        "the cumulative snapshot is kept beside the final report, not added to it"
    );
    assert!(fx.trace_gaps().is_empty());
}

// ---- 票 70：发送边界按 Run 冻结的引用重读凭证、核对服务的使用状态 ----

/// 轮换后，同一 Run 的下一次发送采用钥匙串里此刻的凭证；新凭证同样不交给 Provider、不进记录。
#[tokio::test]
async fn a_rotated_credential_is_used_by_the_next_send_of_the_same_run() {
    let mut fx = fx().await;
    let token = fx.run("run-1");
    let (before, _) = fx.ask("run-1", &token, "before rotation").await;
    fx.credentials
        .set(KEYCHAIN_SERVICE, CREDENTIAL_NAME, Ok(SYNTHETIC_ROTATED_KEY));

    let after = fx
        .exchange(
            "run-1",
            &token,
            "/responses",
            "durio-fake:echo-key-stream",
            true,
        )
        .await;
    let attempts = fx.settled("run-1").await;

    assert_eq!((before, after.status), (200, 200));
    let captured = fx.upstream.captured().await;
    let sent: Vec<_> = captured
        .iter()
        .map(|c| (c["headers"]["authorization"].clone(), c["authOk"].clone()))
        .collect();
    assert_eq!(
        sent,
        [
            (
                format!("Bearer {SYNTHETIC_UPSTREAM_KEY}").into(),
                true.into()
            ),
            (
                format!("Bearer {SYNTHETIC_ROTATED_KEY}").into(),
                true.into()
            ),
        ]
    );
    assert_eq!(
        fx.credentials.reads().len(),
        2,
        "the credential is read once per send"
    );
    assert!(
        !after.body.contains(SYNTHETIC_ROTATED_KEY)
            && after
                .headers
                .iter()
                .all(|(k, v)| !k.contains(SYNTHETIC_ROTATED_KEY)
                    && !v.contains(SYNTHETIC_ROTATED_KEY)),
        "the rotated credential reached the provider: {:?}",
        after.headers
    );
    assert_eq!(attempts.len(), 2);
    for (path, bytes) in all_file_bytes(&fx.data) {
        assert!(
            !contains(&bytes, SYNTHETIC_ROTATED_KEY),
            "rotated key leaked into {}",
            path.display()
        );
    }
}

/// 发送时读不到冻结引用的凭证：不改用另一个引用名下的凭证，不登记、不发往上游，Provider 得到原因。
#[tokio::test]
async fn a_credential_that_cannot_be_read_at_send_time_is_not_replaced_and_nothing_is_sent() {
    let fx = fx().await;
    let token = fx.run("run-1");
    fx.credentials.set(
        KEYCHAIN_SERVICE,
        CREDENTIAL_NAME,
        Err(durio_platform::CredentialFailure::Denied { code: -128 }),
    );
    fx.credentials
        .set(KEYCHAIN_SERVICE, "other", Ok(SYNTHETIC_ROTATED_KEY));

    let (status, body) = fx.ask("run-1", &token, "hi").await;

    assert_eq!(status, 503, "{body}");
    assert!(
        body.contains("被拒绝（OSStatus -128）") && body.contains("不会改用其他凭证"),
        "{body}"
    );
    assert!(fx.upstream.captured().await.is_empty());
    assert!(fx.attempts("run-1").is_empty(), "nothing was registered");
    assert!(
        fx.credentials
            .reads()
            .iter()
            .all(|(_, account)| account == CREDENTIAL_NAME),
        "{:?}",
        fx.credentials.reads()
    );
}

/// 停用、撤权与删除对已开放 Run 的下一次发送都在最终发送判定处生效：不登记、不发往上游；重新启用后照常发送。
#[tokio::test]
async fn a_service_disabled_revoked_or_deleted_after_the_run_opened_refuses_its_next_send() {
    use durio_protocol::app::{ModelServiceChange, ModelSettings};
    let fx = fx().await;
    let service_id = {
        let mut store = fx.store.lock().unwrap();
        store
            .save_model_settings(&ModelSettings {
                label: "fake".into(),
                base_url: fx.base_url.clone(),
                model_id: "fake-model".into(),
                credential_name: CREDENTIAL_NAME.into(),
            })
            .unwrap()
            .service_id
    };
    let token = fx
        .relay
        .open_run("run-1", fx.upstream_for(Some(service_id)));
    fx.run_record("run-1");
    let mut refused = Vec::new();
    for (change, reason) in [
        (ModelServiceChange::Disable, "已停用"),
        (ModelServiceChange::Revoke, "使用授权已撤销"),
    ] {
        fx.store
            .lock()
            .unwrap()
            .change_model_service(change)
            .unwrap()
            .unwrap();
        let (status, body) = fx.ask("run-1", &token, "hi").await;
        assert!(body.contains(reason), "{change:?}: {body}");
        refused.push(status);
    }
    assert!(fx.upstream.captured().await.is_empty());
    assert!(fx.attempts("run-1").is_empty(), "nothing was registered");

    fx.store
        .lock()
        .unwrap()
        .change_model_service(ModelServiceChange::Enable)
        .unwrap()
        .unwrap();
    let (enabled, _) = fx.ask("run-1", &token, "hi").await;
    fx.store
        .lock()
        .unwrap()
        .change_model_service(ModelServiceChange::Delete)
        .unwrap()
        .unwrap();
    let (deleted, body) = fx.ask("run-1", &token, "hi").await;

    assert_eq!((refused, enabled, deleted), (vec![403, 403], 200, 403));
    assert!(body.contains("已删除"), "{body}");
    assert_eq!(fx.upstream.captured().await.len(), 1);
}

#[tokio::test]
async fn a_relayed_request_reaches_an_https_upstream_and_streams_back_completed() {
    // 实际模型服务走 https：中继须能以 TLS 连接上游（证书由测试 CA 签发）。
    let mut fx = fx_upstream(FakeUpstream::https_base_url).await;
    let token = fx.run("run-1");

    let (status, received) = fx.ask("run-1", &token, "hello upstream").await;
    let attempts = fx.settled("run-1").await;

    assert_eq!(status, 200, "{received}");
    let captured = fx.upstream.captured().await;
    assert_eq!(captured.len(), 1);
    assert_eq!(captured[0]["authOk"], true);
    assert_eq!(captured[0]["url"], "/v1/responses");
    let [attempt] = attempts.as_slice() else {
        panic!("{attempts:?}")
    };
    assert_eq!(
        attempt.state,
        AttemptState::Completed,
        "{:?}",
        attempt.error
    );
    assert!(received.contains("event: response.completed"));
    assert!(fx.trace_gaps().is_empty());
}

#[tokio::test]
async fn upstream_faults_are_recorded_as_what_actually_happened() {
    let mut fx = fx().await;
    let token = fx.run("run-1");

    let (http_status, http_body) = fx.ask("run-1", &token, "durio-fake:http-error").await;
    let (_, cut_body) = fx.ask("run-1", &token, "durio-fake:stream-cut").await;
    let (no_usage_status, _) = fx.ask("run-1", &token, "durio-fake:no-usage").await;
    let attempts = fx.settled("run-1").await;

    assert_eq!(http_status, 500, "the provider sees the upstream error");
    assert!(http_body.contains("synthetic upstream failure"));
    assert!(
        cut_body.contains("response.output_text.delta") && !cut_body.contains("response.completed")
    );
    assert_eq!(no_usage_status, 200);

    let states: Vec<_> = attempts.iter().map(|a| a.state).collect();
    assert_eq!(
        states,
        vec![
            AttemptState::HttpError,
            AttemptState::StreamInterrupted,
            AttemptState::Completed
        ]
    );
    for attempt in &attempts {
        assert_eq!(
            attempt.usage.final_report, None,
            "missing is not zero: {:?}",
            attempt.state
        );
    }
    assert_eq!(attempts[0].usage.snapshot, None);
    assert_eq!(attempts[2].usage.snapshot, None, "no usage at all");
    let partial = attempts[1].usage.snapshot.clone().unwrap();
    assert_eq!(
        (
            partial.source.as_str(),
            partial.input_tokens,
            partial.output_tokens,
            partial.total_tokens,
            partial.cached_input_tokens
        ),
        ("response.in_progress", Some(5), Some(1), Some(6), None),
        "usage reported before the cut is kept as a partial snapshot"
    );
    assert_eq!(attempts[1].state, AttemptState::StreamInterrupted);
    let (_, http_record) = fx.records(&attempts[0].id);
    assert!(
        http_record
            .unwrap()
            .body
            .unwrap()
            .contains("synthetic upstream failure")
    );
    assert!(attempts[0].error.as_deref().unwrap().contains("HTTP 500"));

    let (_, cut_record) = fx.records(&attempts[1].id);
    let cut_record = cut_record.unwrap();
    assert!(
        cut_record
            .events
            .iter()
            .any(|e| e.event.as_deref() == Some("response.output_text.delta")),
        "events received before the cut are kept"
    );
    assert!(
        !cut_record
            .events
            .iter()
            .any(|e| e.event.as_deref() == Some("response.completed"))
    );
    assert!(attempts[1].error.is_some());
    assert_eq!(attempts[2].error, None);
    assert!(
        fx.trace_gaps().is_empty(),
        "upstream faults are not trace gaps"
    );
}

#[tokio::test]
async fn the_upstream_credential_never_reaches_the_provider_in_headers_bodies_or_split_chunks() {
    let mut fx = fx().await;
    let token = fx.run("run-1");

    let error = fx
        .exchange("run-1", &token, "/responses", "durio-fake:echo-key", true)
        .await;
    let stream = fx
        .exchange(
            "run-1",
            &token,
            "/responses",
            "durio-fake:echo-key-stream",
            true,
        )
        .await;
    let attempts = fx.settled("run-1").await;

    let captured = fx.upstream.captured().await;
    assert!(
        captured.iter().all(|c| c["authOk"] == true),
        "the upstream still gets the host credential"
    );
    for reply in [&error, &stream] {
        let seen = format!("{:?} {}", reply.headers, reply.body);
        assert!(!seen.contains(SYNTHETIC_UPSTREAM_KEY), "{seen}");
        assert!(
            reply
                .headers
                .contains(&("x-synthetic-echo".into(), format!("Bearer {REDACTED}"))),
            "{:?}",
            reply.headers
        );
    }
    assert_eq!(error.status, 400);
    assert!(
        error
            .body
            .contains(&format!("rejected credential Bearer {REDACTED}")),
        "{}",
        error.body
    );
    assert_eq!(stream.status, 200);
    assert!(
        stream
            .body
            .contains(&format!("event: synthetic.echo Bearer {REDACTED}\n")),
        "{}",
        stream.body
    );
    assert!(
        stream
            .body
            .contains(&format!(r#""delta":"echo Bearer {REDACTED}""#)),
        "the secret split across chunks is replaced in place: {}",
        stream.body
    );
    assert!(stream.body.contains("event: response.completed\n") && stream.body.ends_with("\n\n"));
    assert_eq!(
        attempts.iter().map(|a| a.state).collect::<Vec<_>>(),
        vec![AttemptState::HttpError, AttemptState::Completed]
    );
}

#[tokio::test]
async fn a_stream_that_ends_cleanly_without_a_terminal_event_is_interrupted_not_completed() {
    let mut fx = fx().await;
    let token = fx.run("run-1");

    let (empty_status, _) = fx.ask("run-1", &token, "durio-fake:sse-empty").await;
    let (half_status, half_body) = fx.ask("run-1", &token, "durio-fake:sse-half").await;
    let whole = fx
        .exchange("run-1", &token, "/responses", "hello", false)
        .await;
    let attempts = fx.settled("run-1").await;

    assert_eq!((empty_status, half_status, whole.status), (200, 200, 200));
    assert!(half_body.ends_with(r#""delta":"TRUNC"#), "{half_body}");
    let states: Vec<_> = attempts.iter().map(|a| a.state).collect();
    assert_eq!(
        states,
        vec![
            AttemptState::StreamInterrupted,
            AttemptState::StreamInterrupted,
            AttemptState::Completed
        ],
        "an HTTP 200 event stream without a terminal event is not a success"
    );
    for attempt in &attempts[..2] {
        assert_eq!(attempt.error.as_deref(), Some("响应流在终止事件之前结束"));
    }

    let (_, empty) = fx.records(&attempts[0].id);
    let empty = empty.unwrap();
    assert!(empty.events.is_empty() && empty.transport_error.is_none());
    let (_, half) = fx.records(&attempts[1].id);
    let half = half.unwrap();
    let kinds: Vec<_> = half
        .events
        .iter()
        .filter_map(|e| e.event.as_deref())
        .collect();
    assert_eq!(
        kinds,
        [
            "response.created",
            "response.in_progress",
            "response.output_item.added",
            "response.output_text.delta"
        ],
        "events received before the end are kept, no completed is invented"
    );
    assert_eq!(
        half.body.as_deref(),
        Some("event: response.output_text.delta\ndata: {\"delta\":\"TRUNC"),
        "the half frame is kept as residual content"
    );

    let (_, whole_record) = fx.records(&attempts[2].id);
    let whole_record = whole_record.unwrap();
    assert!(whole_record.events.is_empty());
    assert!(
        whole_record
            .body
            .unwrap()
            .contains(r#""status":"completed""#)
    );
    assert_eq!(attempts[2].error, None);
}

#[tokio::test]
async fn known_secrets_never_reach_the_core_store_blobs_or_error_summaries() {
    let mut fx = fx().await;
    let token = fx.run("run-1");

    // 上游错误体回显它收到的凭证；Provider 的输入里也带着两种秘密。
    fx.ask(
        "run-1",
        &token,
        &format!("durio-fake:echo-key {SYNTHETIC_UPSTREAM_KEY} {token}"),
    )
    .await;
    fx.ask("run-1", &token, &format!("ok {token}")).await;
    // 上游把凭证放进事件名与跨块的回复文本；请求的查询串带着两种秘密。
    fx.ask("run-1", &token, "durio-fake:echo-key-stream").await;
    let query = format!("/responses?probe={SYNTHETIC_UPSTREAM_KEY}&run={token}");
    fx.exchange("run-1", &token, &query, "hi", true).await;
    let attempts = fx.settled("run-1").await;

    let captured = fx.upstream.captured().await;
    assert!(
        captured[0]["body"]
            .as_str()
            .unwrap()
            .contains(SYNTHETIC_UPSTREAM_KEY)
    );
    assert_eq!(
        captured[3]["url"],
        format!("/v1{query}"),
        "the request is sent as the provider made it"
    );
    assert!(attempts[0].error.as_deref().unwrap().contains(REDACTED));
    let (_, echoed) = fx.records(&attempts[2].id);
    assert!(
        echoed
            .unwrap()
            .events
            .iter()
            .any(|e| e.event.as_deref() == Some(&*format!("synthetic.echo Bearer {REDACTED}"))),
        "event names are redacted, not dropped"
    );
    let shown_path = format!("/responses?probe={REDACTED}&run={REDACTED}");
    assert_eq!(attempts[3].path, shown_path);
    assert_eq!(fx.records(&attempts[3].id).0.path, shown_path);

    let mut files = all_file_bytes(&fx.data.join("blobs"));
    files.extend(all_file_bytes(&fx.data).into_iter().filter(|(p, _)| {
        p.file_name()
            .unwrap()
            .to_string_lossy()
            .starts_with("core.db")
    }));
    assert!(files.len() >= 4, "{files:?}");
    for (path, bytes) in &files {
        for secret in [SYNTHETIC_UPSTREAM_KEY, token.as_str()] {
            assert!(
                !contains(bytes, secret),
                "{secret} leaked into {}",
                path.display()
            );
        }
    }
    let detail =
        serde_json::to_string(&fx.store.lock().unwrap().run_detail("run-1").unwrap()).unwrap();
    assert!(!detail.contains(SYNTHETIC_UPSTREAM_KEY) && !detail.contains(&token));
}

#[tokio::test]
async fn an_unreachable_upstream_is_recorded_as_such_without_leaking_the_address_credential() {
    // 关闭的端口；地址里带着凭证值，连接错误的描述会带出地址。
    let closed = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let port = closed.local_addr().unwrap().port();
    drop(closed);
    let mut fx =
        fx_upstream(|_| format!("http://127.0.0.1:{port}/k/{SYNTHETIC_UPSTREAM_KEY}/v1")).await;
    let token = fx.run("run-1");

    let reply = fx.exchange("run-1", &token, "/responses", "hi", true).await;
    let attempts = fx.settled("run-1").await;

    assert_eq!(reply.status, 502);
    assert!(!reply.body.contains(SYNTHETIC_UPSTREAM_KEY));
    // 连接从未建立：按策略重试（票 70），每次都如实记下。
    assert_eq!(attempts.len(), 3, "{attempts:?}");
    let attempt = &attempts[0];
    assert!(
        attempts
            .iter()
            .all(|a| a.state == AttemptState::UpstreamUnreachable && a.error == attempt.error)
    );
    assert_eq!(attempt.state, AttemptState::UpstreamUnreachable);
    assert_eq!(attempt.http_status, None);
    let error = attempt.error.as_deref().unwrap();
    assert!(
        error.contains(REDACTED) && !error.contains(SYNTHETIC_UPSTREAM_KEY),
        "{error}"
    );
    assert!(
        error.contains("Connection refused"),
        "the recorded error names the actual cause, not only the failed request: {error}"
    );
    let (_, response) = fx.records(&attempt.id);
    let response = response.unwrap();
    assert_eq!(response.status, None);
    assert_eq!(response.transport_error.as_deref(), Some(error));
    assert!(fx.trace_gaps().is_empty());
}

#[tokio::test]
async fn a_request_record_that_cannot_be_saved_is_never_sent_and_closes_the_run() {
    use std::os::unix::fs::PermissionsExt;
    let mut fx = fx().await;
    let token = fx.run("run-1");
    let blobs = fx.data.join("blobs");
    std::fs::create_dir_all(&blobs).unwrap();
    std::fs::set_permissions(&blobs, std::fs::Permissions::from_mode(0o500)).unwrap();

    let (status, body) = fx.ask("run-1", &token, "hi").await;
    std::fs::set_permissions(&blobs, std::fs::Permissions::from_mode(0o700)).unwrap();
    let (after, _) = fx.ask("run-1", &token, "hi again").await;

    assert_eq!(status, 503);
    assert!(body.contains("Trace 记录失败"));
    assert_eq!(after, 401, "the run's endpoint stays closed");
    assert!(
        fx.upstream.captured().await.is_empty(),
        "nothing was sent upstream"
    );
    let gaps = fx.trace_gaps();
    assert_eq!(gaps.len(), 1);
    assert!(gaps[0].1.contains("请求记录保存失败"), "{gaps:?}");
    let run = fx.store.lock().unwrap().runs().unwrap().remove(0);
    assert_eq!(run.trace_gap, Some(gaps[0].1.clone()));
}

#[tokio::test]
async fn a_response_that_cannot_be_recorded_leaves_a_gap_and_stops_further_requests() {
    let mut fx = fx().await;
    let token = fx.run("run-1");
    fx.store.lock().unwrap().inject_failure_for_test(
        "CREATE TRIGGER fail_finish BEFORE UPDATE OF state ON attempt
             BEGIN SELECT RAISE(ABORT, 'injected write failure'); END",
    );

    let (status, _) = fx.ask("run-1", &token, "hi").await;
    let mut gaps = Vec::new();
    for _ in 0..200 {
        gaps.extend(fx.trace_gaps());
        if !gaps.is_empty() {
            break;
        }
        tokio::time::sleep(std::time::Duration::from_millis(25)).await;
    }
    let (after, _) = fx.ask("run-1", &token, "hi again").await;

    assert_eq!(status, 200, "the response had already been relayed");
    assert_eq!(gaps.len(), 1, "{gaps:?}");
    assert!(gaps[0].1.contains("injected write failure"), "{gaps:?}");
    assert_eq!(after, 401);
    assert_eq!(
        fx.upstream.captured().await.len(),
        1,
        "no further upstream send"
    );
    let attempts = fx.attempts("run-1");
    assert_eq!(
        attempts[0].state,
        AttemptState::InFlight,
        "the failed write is not papered over"
    );
    assert!(
        fx.store.lock().unwrap().runs().unwrap()[0]
            .trace_gap
            .is_some()
    );
}

#[test]
fn routes_only_accept_a_run_scoped_v1_path() {
    let route = |p: &str| route(&p.parse().unwrap());
    assert_eq!(
        route("/runs/r1/v1/responses"),
        Some(("r1".into(), "/responses".into()))
    );
    assert_eq!(
        route("/runs/r1/v1/responses?x=1"),
        Some(("r1".into(), "/responses?x=1".into()))
    );
    assert_eq!(route("/runs/r1/v1"), Some(("r1".into(), String::new())));
    for bad in [
        "/v1/responses",
        "/runs//v1/responses",
        "/runs/r1/v2/responses",
        "/runs/r1/v1x",
    ] {
        assert_eq!(route(bad), None, "{bad}");
    }
}

#[test]
fn route_rejects_upstream_path_traversal_and_encoded_separators() {
    let parse_route = |p: &str| p.parse::<hyper::Uri>().ok().and_then(|uri| route(&uri));
    assert_eq!(
        parse_route("/runs/r1/v1?api-version=2025"),
        Some(("r1".into(), "?api-version=2025".into()))
    );
    assert_eq!(
        parse_route("/runs/r1/v1/models/gpt-5.4?hint=../ok"),
        Some(("r1".into(), "/models/gpt-5.4?hint=../ok".into()))
    );
    assert_eq!(
        parse_route("/runs/r1/v1/models/foo%3Abar"),
        Some(("r1".into(), "/models/foo%3Abar".into()))
    );
    for bad in [
        "/runs/r1/v1/..",
        "/runs/r1/v1/../admin",
        "/runs/r1/v1/responses/../../admin",
        "/runs/r1/v1/.",
        "/runs/r1/v1/./responses",
        "/runs/r1/v1/%2e%2e/admin",
        "/runs/r1/v1/%2E%2e/admin",
        "/runs/r1/v1/.%2e/admin",
        "/runs/r1/v1/%2e./admin",
        "/runs/r1/v1/%2e/responses",
        "/runs/r1/v1/%252e%252e/admin",
        "/runs/r1/v1/%2f..%2fadmin",
        "/runs/r1/v1/%5c..%5cadmin",
        "/runs/r1/v1/..%5cadmin",
        "/runs/r1/v1/responses%00/admin",
        "/runs/r1/v1/%2",
    ] {
        assert_eq!(parse_route(bad), None, "must reject traversal route {bad}");
    }
}

#[tokio::test]
async fn traversal_requests_are_refused_without_reading_keychain_or_forwarding_credentials() {
    use tokio::io::{AsyncReadExt, AsyncWriteExt};

    let fx = fx_upstream(|u| {
        format!(
            "{}/team-a/v1",
            u.base_url().strip_suffix("/v1").expect("fake upstream /v1")
        )
    })
    .await;
    let token = fx.run("run-1");
    let port = fx.relay.port;

    for target in [
        "/runs/run-1/v1/../../admin",
        "/runs/run-1/v1/%2e%2e/%2e%2e/admin",
        "/runs/run-1/v1/%2E%2e/admin",
        "/runs/run-1/v1/responses/../../../admin",
        "/runs/run-1/v1/..\\..\\admin",
        "/runs/run-1/v1/..%5c..%5cadmin",
        "/runs/run-1/v1/%252e%252e/admin",
    ] {
        let mut stream = tokio::net::TcpStream::connect(("127.0.0.1", port))
            .await
            .unwrap();
        let body =
            r#"{"model":"fake-model","stream":false,"input":[{"role":"user","content":"hi"}]}"#;
        let raw = format!(
            "POST {target} HTTP/1.1\r\n\
             Host: 127.0.0.1:{port}\r\n\
             Authorization: Bearer {token}\r\n\
             Content-Type: application/json\r\n\
             Content-Length: {}\r\n\
             Connection: close\r\n\r\n{body}",
            body.len()
        );
        stream.write_all(raw.as_bytes()).await.unwrap();
        let mut reply = String::new();
        stream.read_to_string(&mut reply).await.unwrap();
        let status_line = reply.lines().next().unwrap_or_default();
        assert!(
            status_line.starts_with("HTTP/1.1 404") || status_line.starts_with("HTTP/1.1 400"),
            "traversal target {target} must be refused with 4xx, got: {status_line:?}"
        );
    }

    assert!(
        fx.upstream.captured().await.is_empty(),
        "traversal requests must never reach upstream or carry Keychain credentials"
    );
    assert!(
        fx.credentials.reads().is_empty(),
        "traversal requests must be refused before reading Keychain credentials"
    );
    assert!(
        fx.attempts("run-1").is_empty(),
        "refused traversal requests must not record ModelRequest attempts"
    );

    // Valid relative path under `/team-a/v1` still succeeds and keeps the configured prefix.
    let reply = fx
        .exchange("run-1", &token, "/responses", "ok", false)
        .await;
    assert_eq!(reply.status, 200);
    let captured = fx.upstream.captured().await;
    assert_eq!(captured.len(), 1);
    assert_eq!(captured[0]["url"], "/team-a/v1/responses");
    assert_eq!(
        captured[0]["headers"]["authorization"],
        format!("Bearer {SYNTHETIC_UPSTREAM_KEY}")
    );
}

#[test]
fn sse_blocks_keep_event_names_and_multi_line_data() {
    assert_eq!(
        parse_sse_block("event: a\ndata: {\"x\":1}\n\n"),
        Some((Some("a".into()), "{\"x\":1}".into()))
    );
    assert_eq!(
        parse_sse_block("data: one\ndata:two\n\n"),
        Some((None, "one\ntwo".into()))
    );
    assert_eq!(parse_sse_block(": keep-alive\n\n"), None);
}

#[test]
fn a_crlf_stream_split_across_chunks_yields_whole_events() {
    let mut recorder = Recorder::new(true, Redactor::default());
    recorder.push(b"event: a\r\ndata: 1\r", 10);
    recorder.push(b"\n\r\nevent: b\r\ndata: 2\r\n\r\ntrailing", 20);
    let record = recorder.finish(200, Vec::new(), Some("cut".into()));

    let events: Vec<_> = record
        .events
        .iter()
        .map(|e| {
            (
                e.seq,
                e.received_at,
                e.event.clone().unwrap(),
                e.data.clone(),
            )
        })
        .collect();
    assert_eq!(
        events,
        vec![
            (1, 20, "a".into(), "1".into()),
            (2, 20, "b".into(), "2".into())
        ]
    );
    assert_eq!(record.body.as_deref(), Some("trailing"));
}

fn record(status: Option<u16>, events: &[(&str, &str)], body: Option<&str>) -> ResponseRecord {
    ResponseRecord {
        status,
        headers: Vec::new(),
        events: events
            .iter()
            .enumerate()
            .map(|(i, (event, data))| StreamEvent {
                seq: i as u64 + 1,
                received_at: 0,
                event: (!event.is_empty()).then(|| (*event).to_owned()),
                data: (*data).to_owned(),
            })
            .collect(),
        body: body.map(str::to_owned),
        transport_error: (status.is_none()).then(|| "connection refused".to_owned()),
    }
}

#[test]
fn classification_covers_whole_json_bodies_failed_streams_and_unreachable_upstreams() {
    let redactor = Redactor::new(["sk-x".to_owned()]);

    let (state, usage, error) = classify(
        &record(
            Some(200),
            &[],
            Some(
                r#"{"id":"resp","object":"response","status":"completed","output":[],"usage":{"input_tokens":2,"total_tokens":3,"note":"sk-x"}}"#,
            ),
        ),
        false,
        &redactor,
    );
    assert_eq!((state, error), (AttemptState::Completed, None));
    let usage = usage.final_report.unwrap();
    assert_eq!(
        (usage.input_tokens, usage.output_tokens, usage.total_tokens),
        (Some(2), None, Some(3))
    );
    assert_eq!(usage.source, "response body");
    assert!(usage.raw.contains(REDACTED));

    // 事件名缺省时按 data.type 判定；response.failed 是终止，但不是成功。
    let (state, usage, error) = classify(
        &record(
            Some(200),
            &[("", r#"{"type":"response.failed","response":{}}"#)],
            None,
        ),
        true,
        &redactor,
    );
    assert_eq!(
        state,
        AttemptState::UpstreamFailed,
        "a failed terminal event is not success"
    );
    assert_eq!(error.as_deref(), Some("上游以 response.failed 结束"));
    assert_eq!(usage, AttemptUsage::default());

    // 非流式 200：只有完整的 Responses 结果才算完成；只写着 completed 的对象或其他协议对象不算。
    for body in [
        None,
        Some("not json"),
        Some(r#"{"id":"resp","output":[]}"#),
        Some(r#"{"status":"completed""#),
        Some(r#"{"status":"completed"}"#),
        Some(r#"{"object":"batch","status":"completed"}"#),
        Some(r#"{"object":"batch","status":"completed","output":[]}"#),
        Some(r#"{"id":"resp","object":"response","status":"completed"}"#),
    ] {
        let (state, usage, error) = classify(&record(Some(200), &[], body), false, &redactor);
        assert_eq!(state, AttemptState::StreamInterrupted, "{body:?}");
        assert_eq!(usage, AttemptUsage::default());
        assert_eq!(
            error.as_deref(),
            Some("响应正文不是完整的 Responses 结果"),
            "{body:?}"
        );
    }

    let (state, usage, error) = classify(
        &record(
            Some(200),
            &[],
            Some(
                r#"{"id":"resp","object":"response","status":"incomplete","output":[],"usage":{"input_tokens":1}}"#,
            ),
        ),
        false,
        &redactor,
    );
    assert_eq!(
        (state, error.as_deref()),
        (
            AttemptState::UpstreamFailed,
            Some("上游响应 status 为 incomplete")
        )
    );
    assert_eq!(usage.final_report.unwrap().input_tokens, Some(1));

    // 非成功的 HTTP 状态不是完成，无论正文或事件流写着什么；正文原样留作错误摘要。
    let response =
        r#"{"id":"resp_synthetic","object":"response","status":"completed","output":[]}"#;
    let completed = (
        "response.completed",
        r#"{"response":{"status":"completed"}}"#,
    );
    for (sse, events, body) in [
        (false, &[][..], Some(response)),
        (true, &[completed][..], None),
    ] {
        let (state, usage, error) = classify(&record(Some(302), events, body), sse, &redactor);
        assert_eq!(state, AttemptState::HttpError, "sse={sse}");
        assert_eq!(usage, AttemptUsage::default());
        assert_eq!(error, Some(format!("HTTP 302：{}", body.unwrap_or(""))));
    }

    let mut cut = record(Some(200), &[], Some(r#"{"status":"comp"#));
    cut.transport_error = Some("connection reset".into());
    let (state, _, error) = classify(&cut, false, &redactor);
    assert_eq!(
        (state, error.as_deref()),
        (
            AttemptState::StreamInterrupted,
            Some("响应正文中断：connection reset")
        )
    );

    // 事件流：没有事件、也没有传输错误（首帧前正常结束）仍是中断。
    let (state, _, error) = classify(&record(Some(200), &[], None), true, &redactor);
    assert_eq!(
        (state, error.as_deref()),
        (
            AttemptState::StreamInterrupted,
            Some("响应流在终止事件之前结束")
        )
    );

    let (state, _, error) = classify(&record(None, &[], None), false, &redactor);
    assert_eq!(
        (state, error.as_deref()),
        (
            AttemptState::UpstreamUnreachable,
            Some("connection refused")
        )
    );
}

#[test]
fn snapshots_merge_field_by_field_and_the_final_report_wins_without_being_added() {
    let redactor = Redactor::default();
    let events = [
        ("response.created", r#"{"response":{"usage":null}}"#),
        (
            "response.in_progress",
            r#"{"response":{"usage":{"input_tokens":5,"output_tokens":1}}}"#,
        ),
        (
            "response.in_progress",
            r#"{"response":{"usage":{"output_tokens":2,"input_tokens_details":{"cached_tokens":0}}}}"#,
        ),
        ("response.output_text.delta", r#"{"delta":"x"}"#),
    ];
    let completed = (
        "response.completed",
        r#"{"response":{"usage":{"output_tokens":3,"total_tokens":8}}}"#,
    );

    let (state, usage, _) = classify(
        &record(Some(200), &[&events[..], &[completed]].concat(), None),
        true,
        &redactor,
    );
    assert_eq!(state, AttemptState::Completed);
    let last = usage.final_report.unwrap();
    assert_eq!(
        (
            last.source.as_str(),
            last.input_tokens,
            last.output_tokens,
            last.total_tokens
        ),
        ("response.completed", None, Some(3), Some(8)),
        "a field the final report leaves out stays unknown there"
    );
    let snapshot = usage.snapshot.unwrap();
    assert_eq!(
        (
            snapshot.source.as_str(),
            snapshot.input_tokens,
            snapshot.cached_input_tokens,
            snapshot.output_tokens,
            snapshot.reasoning_tokens,
            snapshot.total_tokens
        ),
        (
            "response.in_progress",
            Some(5),
            Some(0),
            Some(2),
            None,
            None
        ),
        "later snapshots override, missing fields keep earlier values, a real zero stays zero"
    );
    let raw: serde_json::Value = serde_json::from_str(&snapshot.raw).unwrap();
    assert_eq!(
        raw,
        serde_json::json!([
            { "source": "response.in_progress", "usage": { "input_tokens": 5, "output_tokens": 1 } },
            { "source": "response.in_progress", "usage": { "output_tokens": 2, "input_tokens_details": { "cached_tokens": 0 } } }
        ])
    );

    // 没有终止事件：快照保留为部分值，最终用量未知，状态仍是中断。
    let (state, usage, _) = classify(&record(Some(200), &events, None), true, &redactor);
    assert_eq!(state, AttemptState::StreamInterrupted);
    assert_eq!(usage.final_report, None);
    assert_eq!(usage.snapshot.unwrap().output_tokens, Some(2));
}

/// 票 71（Q1 裁定 A）：首个终止事件是可信终值，状态也以它为准。之后到的 usage——重复的终止事件、修正过的终止事件、
/// 其他带 usage 的事件——按收到顺序另存为迟到报告，不改写终值、不并入快照；与终值逐字段相同的重复不计入。
#[test]
fn usage_after_the_first_terminal_event_is_kept_apart_and_never_rewrites_the_final_report() {
    let redactor = Redactor::default();
    let first = r#"{"response":{"status":"completed","usage":{"input_tokens":5,"output_tokens":3,"total_tokens":8}}}"#;
    let events = [
        (
            "response.in_progress",
            r#"{"response":{"usage":{"input_tokens":5,"output_tokens":1}}}"#,
        ),
        ("response.completed", first),
        ("response.completed", first),
        (
            "response.completed",
            r#"{"response":{"status":"completed","usage":{"output_tokens":4,"total_tokens":9}}}"#,
        ),
        (
            "response.in_progress",
            r#"{"response":{"usage":{"output_tokens":6}}}"#,
        ),
        ("response.failed", r#"{"response":{"status":"failed"}}"#),
    ];

    let (state, usage, error) = classify(&record(Some(200), &events, None), true, &redactor);

    assert_eq!(
        (state, error),
        (AttemptState::Completed, None),
        "the first terminal event decides"
    );
    let last = usage.final_report.unwrap();
    assert_eq!(
        (
            last.source.as_str(),
            last.input_tokens,
            last.output_tokens,
            last.total_tokens
        ),
        ("response.completed", Some(5), Some(3), Some(8)),
        "a later terminal event does not rewrite the trusted final report"
    );
    let snapshot = usage.snapshot.unwrap();
    assert_eq!(
        (snapshot.output_tokens, snapshot.input_tokens),
        (Some(1), Some(5)),
        "the snapshot is what came before the final report"
    );
    let late = usage.late.expect("late reports are kept");
    let raw: serde_json::Value = serde_json::from_str(&late.raw).unwrap();
    assert_eq!(
        raw,
        serde_json::json!([
            { "source": "response.completed", "usage": { "output_tokens": 4, "total_tokens": 9 } },
            { "source": "response.in_progress", "usage": { "output_tokens": 6 } }
        ]),
        "in arrival order with their sources; the repeat equal to the final report is not a revision"
    );
    assert_eq!(
        (
            late.source.as_str(),
            late.input_tokens,
            late.output_tokens,
            late.total_tokens
        ),
        ("response.in_progress", None, Some(6), None),
        "the last late report's own fields, merged with nothing"
    );

    // 只有与终值相同的重复：没有迟到报告。
    let (_, usage, _) = classify(&record(Some(200), &events[1..3], None), true, &redactor);
    assert_eq!(usage.late, None);
}

// ---- 票 45：工具调用的来源与结果门控 ----

#[tokio::test]
async fn a_proposed_tool_call_is_recorded_and_its_result_is_not_forwarded_until_recorded() {
    let mut fx = fx().await;
    let token = fx.run("run-1");

    let (status, _) = fx.ask("run-1", &token, "durio-fake:shell-ok").await;
    assert_eq!(status, 200);
    let first = loop {
        if let Some(RelayEvent::Recorded { .. }) = fx.next_event().await
            && let Some(id) = fx
                .store
                .lock()
                .unwrap()
                .proposal("run-1", "call_synthetic_shell-ok")
                .unwrap()
        {
            break id;
        }
    };
    assert_eq!(first, fx.attempts_request_id("run-1", 0));

    // 携带工具结果、但宿主没有记录该 ToolCall 结果的请求：不发往上游，按缺口关闭端点。
    let body = serde_json::json!({
        "model": "fake-model",
        "stream": true,
        "input": [
            { "role": "user", "content": "durio-fake:shell-ok" },
            { "type": "function_call_output", "call_id": "call_synthetic_shell-ok", "output": "DURIO_WORKSPACE_MARKER" },
        ],
    });
    let refused = reqwest::Client::new()
        .post(format!("{}/responses", fx.relay.endpoint("run-1")))
        .bearer_auth(&token)
        .header(CONTENT_TYPE, "application/json")
        .body(body.to_string())
        .send()
        .await
        .unwrap();
    assert_eq!(refused.status().as_u16(), 503);
    assert_eq!(fx.upstream.captured().await.len(), 1, "never forwarded");
    let gap = loop {
        if let Some(RelayEvent::TraceGap { detail, .. }) = fx.next_event().await {
            break detail;
        }
    };
    assert!(gap.contains("call_synthetic_shell-ok"));
    let (after, _) = fx.ask("run-1", &token, "hello").await;
    assert_eq!(after, 401, "the endpoint is closed");
}

#[tokio::test]
async fn a_tool_call_proposed_by_a_response_that_could_not_be_saved_is_not_registered() {
    let mut fx = fx().await;
    let token = fx.run("run-1");
    // 只有响应记录含 function_call 事件；请求记录照常保存。
    fx.blobs
        .fail_puts_containing_for_test("call_synthetic_shell-ok");

    let (status, _) = fx.ask("run-1", &token, "durio-fake:shell-ok").await;
    let gap = loop {
        if let Some(RelayEvent::TraceGap { detail, .. }) = fx.next_event().await {
            break detail;
        }
    };

    assert_eq!(status, 200, "the response had already been relayed");
    assert!(gap.contains("响应记录保存失败"), "{gap}");
    assert_eq!(
        fx.store
            .lock()
            .unwrap()
            .proposal("run-1", "call_synthetic_shell-ok")
            .unwrap(),
        None,
        "a proposal without its saved response is no basis for running the command"
    );
}

impl Fx {
    fn attempts_request_id(&self, run_id: &str, index: usize) -> String {
        self.store
            .lock()
            .unwrap()
            .run_detail(run_id)
            .unwrap()
            .unwrap()
            .model_requests[index]
            .id
            .clone()
    }
}

// ---- 票 70：单路径重试——只在连接从未建立（请求没有离开本机）时，同一 ModelRequest 的新 Attempt ----

/// 此刻没有监听的本机端口。
fn closed_port() -> u16 {
    crate::test_support::free_port()
}

/// 测试中途才在固定端口启动的假上游（同步启动，可在中继的测试接缝里调用）。
#[derive(Clone)]
struct LateUpstream {
    port: u16,
    child: Arc<Mutex<Option<std::process::Child>>>,
}

impl LateUpstream {
    fn new(port: u16) -> Self {
        Self {
            port,
            child: Arc::default(),
        }
    }

    fn start_now(&self) {
        use std::io::BufRead;
        let mut child = std::process::Command::new(crate::test_support::pinned_node())
            .arg(crate::test_support::repo_root().join("scripts/fake-upstream/serve.mjs"))
            .env_clear()
            .env(
                "DURIO_FAKE_UPSTREAM_KEY",
                format!("{SYNTHETIC_UPSTREAM_KEY},{SYNTHETIC_ROTATED_KEY}"),
            )
            .env("DURIO_FAKE_UPSTREAM_PORT", self.port.to_string())
            .stdin(std::process::Stdio::piped())
            .stdout(std::process::Stdio::piped())
            .stderr(std::process::Stdio::null())
            .spawn()
            .unwrap();
        let mut line = String::new();
        std::io::BufReader::new(child.stdout.take().unwrap())
            .read_line(&mut line)
            .unwrap();
        assert!(line.contains(&self.port.to_string()), "{line}");
        *self.child.lock().unwrap() = Some(child);
    }

    async fn captured(&self) -> Vec<serde_json::Value> {
        reqwest::get(format!("http://127.0.0.1:{}/__fake/requests", self.port))
            .await
            .unwrap()
            .bytes()
            .await
            .map(|b| serde_json::from_slice(&b).unwrap())
            .unwrap()
    }
}

impl Drop for LateUpstream {
    fn drop(&mut self) {
        if Arc::strong_count(&self.child) == 1
            && let Some(mut child) = self.child.lock().unwrap().take()
        {
            let _ = child.kill();
            let _ = child.wait();
        }
    }
}

impl Fx {
    /// 本 Run 的模型调用与各自的 Attempt（编号、状态）。
    fn requests(&self, run_id: &str) -> Vec<Vec<(i64, AttemptState)>> {
        let detail = self
            .store
            .lock()
            .unwrap()
            .run_detail(run_id)
            .unwrap()
            .unwrap();
        detail
            .model_requests
            .iter()
            .map(|r| r.attempts.iter().map(|a| (a.attempt_no, a.state)).collect())
            .collect()
    }
}

/// 第一次连不上上游；重试前上游起来、凭证也轮换了：第二次是同一 ModelRequest 的 Attempt 2，发往冻结的地址、用此刻的
/// 凭证。首个失败如实保留。
#[tokio::test]
async fn a_connection_that_never_opened_is_retried_as_another_attempt_of_the_same_request() {
    let port = closed_port();
    let mut fx = fx_upstream(|_| format!("http://127.0.0.1:{port}/v1")).await;
    let token = fx.run("run-1");
    let late = LateUpstream::new(port);
    let (starting, credentials) = (late.clone(), fx.credentials.clone());
    fx.relay.set_send_seam(
        SendSeam::BeforeRetry,
        Box::new(move |_| {
            credentials.set(KEYCHAIN_SERVICE, CREDENTIAL_NAME, Ok(SYNTHETIC_ROTATED_KEY));
            starting.start_now();
        }),
    );

    let (status, body) = fx.ask("run-1", &token, "hi").await;
    fx.settled("run-1").await;

    assert_eq!(status, 200, "{body}");
    assert_eq!(
        fx.requests("run-1"),
        [vec![
            (1, AttemptState::UpstreamUnreachable),
            (2, AttemptState::Completed)
        ]]
    );
    let captured = late.captured().await;
    assert_eq!(captured.len(), 1);
    assert_eq!(
        captured[0]["headers"]["authorization"],
        format!("Bearer {SYNTHETIC_ROTATED_KEY}")
    );
    assert_eq!(
        fx.relay.take_reply("run-1"),
        None,
        "the upstream answered the retry: the relay's earlier reply is not the run's reason"
    );
}

/// 次数与总时限由同一 ModelRequest 的全部 Attempt 共用：连不上时至多再试 2 次；剩余时限不够等下一次退避时不再试。
#[tokio::test]
async fn retries_share_one_limit_and_one_deadline() {
    let port = closed_port();
    // 总时限留出几秒：停下来的是次数，而不是时限（次数不累加时会一直试到时限，Attempt 远多于 3 个）。
    let counted = RetryPolicy {
        deadline: std::time::Duration::from_secs(3),
        ..TEST_RETRY
    };
    let mut fx = fx_retrying(|_| format!("http://127.0.0.1:{port}/v1"), counted).await;
    let token = fx.run("run-1");

    let (status, _) = fx.ask("run-1", &token, "hi").await;
    fx.settled("run-1").await;

    assert_eq!(status, 502);
    assert_eq!(
        fx.requests("run-1"),
        [vec![
            (1, AttemptState::UpstreamUnreachable),
            (2, AttemptState::UpstreamUnreachable),
            (3, AttemptState::UpstreamUnreachable)
        ]]
    );

    let short = RetryPolicy {
        deadline: std::time::Duration::from_millis(30),
        backoff: [std::time::Duration::from_millis(60); 2],
        ..TEST_RETRY
    };
    let mut fx = fx_retrying(|_| format!("http://127.0.0.1:{port}/v1"), short).await;
    let token = fx.run("run-2");

    let (status, _) = fx.ask("run-2", &token, "hi").await;
    fx.settled("run-2").await;

    assert_eq!(status, 502);
    assert_eq!(
        fx.requests("run-2"),
        [vec![(1, AttemptState::UpstreamUnreachable)]],
        "the deadline left no room for a retry"
    );
}

/// 两次 Attempt 之间停止 Run、停用服务或凭证变得不可读：重试经同一最终发送判定，不再发出；保留第一次的真实失败。
#[tokio::test]
async fn a_stop_a_disable_or_a_lost_credential_between_attempts_ends_the_retries() {
    use durio_protocol::app::{ModelServiceChange, ModelSettings};
    for case in ["stop", "disable", "credential"] {
        let port = closed_port();
        let mut fx = fx_upstream(|_| format!("http://127.0.0.1:{port}/v1")).await;
        let service_id = fx
            .store
            .lock()
            .unwrap()
            .save_model_settings(&ModelSettings {
                label: "fake".into(),
                base_url: fx.base_url.clone(),
                model_id: "fake-model".into(),
                credential_name: CREDENTIAL_NAME.into(),
            })
            .unwrap()
            .service_id;
        fx.run_record("run-1");
        let token = fx
            .relay
            .open_run("run-1", fx.upstream_for(Some(service_id)));
        let late = LateUpstream::new(port);
        let (relay, store, credentials, starting) = (
            Arc::downgrade(&fx.relay.shared),
            fx.store.clone(),
            fx.credentials.clone(),
            late.clone(),
        );
        fx.relay.set_send_seam(
            SendSeam::BeforeRetry,
            Box::new(move |run_id| {
                starting.start_now();
                match case {
                    "stop" => {
                        relay.upgrade().unwrap().grants().remove(run_id);
                    }
                    "disable" => {
                        store
                            .lock()
                            .unwrap()
                            .change_model_service(ModelServiceChange::Disable)
                            .unwrap()
                            .unwrap();
                    }
                    _ => credentials.set(
                        KEYCHAIN_SERVICE,
                        CREDENTIAL_NAME,
                        Err(durio_platform::CredentialFailure::Missing),
                    ),
                }
            }),
        );

        let (status, body) = fx.ask("run-1", &token, "hi").await;
        fx.settled("run-1").await;

        assert_eq!(status, 502, "{case}: {body}");
        assert_eq!(
            fx.requests("run-1"),
            [vec![(1, AttemptState::UpstreamUnreachable)]],
            "{case}"
        );
        assert!(late.captured().await.is_empty(), "{case}");
    }
}

/// 连接建立之后的失败——HTTP 错误、鉴权或参数错误、部分流——效果未知或不是暂态：不重发，只有一个 Attempt。
#[tokio::test]
async fn a_failure_after_the_connection_opened_is_never_resent() {
    let mut fx = fx().await;
    let cases = [
        ("durio-fake:http-error", AttemptState::HttpError),
        ("durio-fake:echo-key", AttemptState::HttpError),
        ("durio-fake:stream-cut", AttemptState::StreamInterrupted),
        ("durio-fake:sse-half", AttemptState::StreamInterrupted),
    ];
    for (i, (input, state)) in cases.iter().enumerate() {
        let run_id = format!("run-{i}");
        let token = fx.run(&run_id);
        fx.ask(&run_id, &token, input).await;
        fx.settled(&run_id).await;
        assert_eq!(fx.requests(&run_id), [vec![(1, *state)]], "{input}");
    }
    let token = fx.run("run-auth");
    fx.credentials
        .set(KEYCHAIN_SERVICE, CREDENTIAL_NAME, Ok("sk-synthetic-wrong"));
    let (status, _) = fx.ask("run-auth", &token, "hi").await;
    fx.settled("run-auth").await;

    assert_eq!(status, 401);
    assert_eq!(
        fx.requests("run-auth"),
        [vec![(1, AttemptState::HttpError)]]
    );
    assert_eq!(fx.upstream.captured().await.len(), cases.len() + 1);
}

/// 默认策略（票 15）：重试前退避 1 s、4 s，各 ±25%；至多 2 次；等完会超出 20 分钟总时限时不再试。
#[test]
fn the_wait_before_a_retry_keeps_to_the_jitter_the_count_and_the_deadline() {
    use std::time::Duration;
    let policy = RetryPolicy::DEFAULT;
    let ms = |d: Duration| d.as_millis();
    for _ in 0..200 {
        let first = ms(policy.next_wait(0, Duration::ZERO).unwrap());
        let second = ms(policy.next_wait(1, Duration::ZERO).unwrap());
        assert!((750..=1250).contains(&first), "{first}");
        assert!((3000..=5000).contains(&second), "{second}");
    }
    assert_eq!(policy.next_wait(2, Duration::ZERO), None);
    // 次数更多的策略：之后的重试沿用最后一项退避。
    let longer = RetryPolicy {
        max_retries: 3,
        ..policy
    };
    for _ in 0..50 {
        let third = ms(longer.next_wait(2, Duration::ZERO).unwrap());
        assert!((3000..=5000).contains(&third), "{third}");
    }
    let deadline = Duration::from_secs(20 * 60);
    assert_eq!(
        policy.next_wait(0, deadline - Duration::from_millis(700)),
        None
    );
    assert!(
        policy
            .next_wait(0, deadline - Duration::from_millis(1300))
            .is_some()
    );
}

/// 票 171（P0-2 & P1-1）：中继在请求落盘遇到真实 `ENOSPC` 时拒绝发往上游并触发全局满盘门禁；
/// `finish` 同时遇到 Blob `ENOSPC` 与数据库 `finish_attempt` 失败时不得吞掉任一错误，且 `trace_gap` 写库失败必须进入收束诊断。
#[tokio::test]
async fn relay_blocks_on_enospc_and_never_swallows_combined_blob_and_db_finish_errors() {
    let mut fx = fx().await;
    let storage_full = fx.store.lock().unwrap().storage_full();

    // 1. 请求阶段绕过预检直接命中 Blob ENOSPC：返回 503，触发 StorageFullGate(Enospc)，绝不发往上游。
    let token1 = fx.run("run-enospc-req");
    fx.blobs.fail_puts_with_enospc_for_test(None);
    let (status, body) = fx.ask("run-enospc-req", &token1, "hello").await;
    assert_eq!(status, 503, "{body}");
    assert!(body.contains("磁盘空间不足"), "{body}");
    assert!(
        fx.upstream.captured().await.is_empty(),
        "request must never reach upstream when blob write hits ENOSPC"
    );
    let snap = storage_full.snapshot();
    assert_eq!(
        snap.state.as_ref().map(|s| s.source),
        Some(durio_protocol::app::StorageFullSource::Enospc)
    );

    // 清空 ENOSPC 并通过 recheck 解封门禁，验证后续响应阶段双错不吞错。
    fx.blobs.clear_enospc_for_test();
    assert!(storage_full.recheck().state.is_none());

    // 2. 响应阶段 Blob ENOSPC + DB finish_attempt 失败 + record_trace_gap 失败同时发生：
    //    两条 finish 错误必须都被报告在 TraceGap 中，且 trace_gap 写库失败记入 Relay 收束问题。
    let token2 = fx.run("run-enospc-finish");
    // 仅拦截响应 Blob（含 "transportError" 字段，区别于请求 Blob）。
    fx.blobs
        .fail_puts_with_enospc_for_test(Some("transportError"));
    fx.store.lock().unwrap().inject_failure_for_test(
        "CREATE TRIGGER fail_attempt_finish BEFORE UPDATE OF ended_at ON attempt
         BEGIN SELECT RAISE(ABORT, 'injected attempt finish failure'); END;
         CREATE TRIGGER fail_trace_gap BEFORE UPDATE OF trace_gap ON run
         BEGIN SELECT RAISE(ABORT, 'injected trace gap write failure'); END;",
    );

    let (status2, _) = fx.ask("run-enospc-finish", &token2, "hello").await;
    assert_eq!(status2, 200);
    let gap_detail = loop {
        match tokio::time::timeout(std::time::Duration::from_secs(5), fx.events.recv())
            .await
            .expect("expected TraceGap event")
        {
            Some(RelayEvent::TraceGap { run_id, detail }) if run_id == "run-enospc-finish" => {
                break detail;
            }
            Some(_) => continue,
            None => panic!("relay event channel closed before TraceGap"),
        }
    };
    assert!(
        gap_detail.contains("响应记录保存失败")
            && gap_detail.contains("injected attempt finish failure"),
        "both blob and DB errors must be preserved without swallowing: {gap_detail}"
    );
    assert!(
        storage_full.is_active(),
        "blob ENOSPC during relay finish must trip StorageFullGate"
    );
    let problems = fx.relay.wait_pumps().await;
    assert!(
        problems
            .iter()
            .any(|p| p.contains("injected trace gap write failure")),
        "trace_gap DB write failure must surface in relay completion problems: {problems:?}"
    );
}

/// 票 171（B8）：`unrecorded_begin` 通过 `CoreStore::observe_sqlite_error` 保留真实 `os_errno`，
/// 将 `SQLITE_IOERR_WRITE + ENOSPC` 精确归类为 `Unsent::DiskFull` 并触发 `StorageFullGate`，
/// 而将 `SQLITE_IOERR_WRITE + EIO` 保留为 `Unsent::Unrecorded`。
#[test]
fn relay_unrecorded_begin_classifies_ioerr_write_enospc_as_disk_full() {
    let dir = tempfile::tempdir().unwrap();
    let area = Arc::new(AppDataArea::acquire(dir.path()).unwrap());
    let (store, _) = CoreStore::open(area).unwrap();
    let gate = store.storage_full();
    let ioerr_write = || {
        rusqlite::Error::SqliteFailure(
            rusqlite::ffi::Error {
                code: rusqlite::ErrorCode::SystemIoFailure,
                extended_code: rusqlite::ffi::SQLITE_IOERR_WRITE,
            },
            Some("disk I/O error".into()),
        )
    };

    store.set_last_sqlite_errno_for_test(rusqlite::ffi::SQLITE_IOERR_WRITE, libc::ENOSPC);
    let full = super::unrecorded_begin(&store, crate::store::BeginError::Store(ioerr_write()));
    assert!(
        matches!(full, super::Unsent::DiskFull(_)),
        "SQLITE_IOERR_WRITE + ENOSPC must classify as Unsent::DiskFull: {full:?}"
    );
    assert!(gate.is_active());

    assert!(gate.recheck().state.is_none());
    store.set_last_sqlite_errno_for_test(rusqlite::ffi::SQLITE_IOERR_WRITE, libc::EIO);
    let other = super::unrecorded_begin(&store, crate::store::BeginError::Store(ioerr_write()));
    assert!(
        matches!(other, super::Unsent::Unrecorded(_)),
        "SQLITE_IOERR_WRITE + EIO must remain Unsent::Unrecorded: {other:?}"
    );
    assert!(!gate.is_active());
}
