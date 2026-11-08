use durio_platform::CredentialFailure;
use durio_protocol::app::{ModelSettings, NotSavedReason, SaveModelSettings, SavedModelSettings};

use super::*;

const RUN: &str = "run-rotation";

impl Fx {
    fn model_settings(&self) -> ModelSettings {
        ModelSettings {
            label: "fake".into(),
            base_url: self.base_url.clone(),
            model_id: "fake-model".into(),
            credential_name: CREDENTIAL_NAME.into(),
        }
    }

    fn configured_run(&self) -> (String, SavedModelSettings) {
        let saved = save(&self.model, self.model_settings(), SYNTHETIC_UPSTREAM_KEY);
        self.run_record(RUN);
        let token = self
            .relay
            .open_run(RUN, self.upstream_for(Some(saved.service_id)));
        (token, saved)
    }

    /// 按此刻保存的设置受理一个 Run，返回 token。
    fn admit(&self, run_id: &str) -> String {
        let current = self.store.lock().unwrap().model_settings().unwrap();
        let model = crate::model_service::select(&self.relay.shared.deps.sources, Ok(current))
            .service
            .unwrap()
            .unwrap();
        self.run_record(run_id);
        self.relay.open_run(run_id, model.upstream().clone())
    }

    fn rotate_at(
        &self,
        seam: SendSeam,
        previous: SavedModelSettings,
        check: impl Fn(Vec<AttemptView>) + Send + Sync + 'static,
    ) {
        let (config, store) = (self.model.clone(), self.store.clone());
        self.relay.set_send_seam(
            seam,
            Box::new(move |run_id| {
                assert_eq!(run_id, RUN);
                let detail = store.lock().unwrap().run_detail(run_id).unwrap().unwrap();
                check(
                    detail
                        .model_requests
                        .into_iter()
                        .flat_map(|r| r.attempts)
                        .collect(),
                );
                rotate(&config, &previous);
            }),
        );
    }
}

fn save(config: &ModelConfig, settings: ModelSettings, secret: &str) -> SavedModelSettings {
    let result = config.save(settings, Some(secret.into()));
    let SaveModelSettings::Saved { view } = result else {
        panic!("the real settings save did not complete: {result:?}");
    };
    view.saved.unwrap()
}

fn rotate(config: &ModelConfig, previous: &SavedModelSettings) {
    let saved = save(config, previous.settings.clone(), SYNTHETIC_ROTATED_KEY);
    assert!(saved.revision > previous.revision);
    assert_eq!(saved.service_id, previous.service_id);
}

fn assert_auth(received: &[serde_json::Value], keys: &[&str], diagnosis: &str) {
    let auth: Vec<_> = received
        .iter()
        .map(|c| c["headers"]["authorization"].as_str().unwrap())
        .collect();
    let expected: Vec<_> = keys.iter().map(|key| format!("Bearer {key}")).collect();
    assert_eq!(auth, expected, "{diagnosis}");
    assert!(received.iter().all(|c| c["authOk"] == true));
}

fn version(attempt: &AttemptView) -> String {
    serde_json::to_value(attempt).unwrap()["credentialVersion"]
        .as_str()
        .expect("a sent Attempt is missing its effective credential version")
        .to_owned()
}

#[tokio::test]
async fn a_saved_rotation_after_the_first_read_changes_the_credential_sent() {
    let mut fx = fx_upstream(FakeUpstream::https_base_url).await;
    let (token, previous) = fx.configured_run();
    fx.rotate_at(SendSeam::AfterCredentialRead, previous, |attempts| {
        assert!(attempts.is_empty(), "the first send has not been admitted");
    });

    let text = format!("durio-fake:echo-key-stream {SYNTHETIC_ROTATED_KEY}");
    let (status, body) = fx.ask(RUN, &token, &text).await;
    let attempts = fx.settled(RUN).await;

    assert_auth(
        &fx.upstream.captured().await,
        &[SYNTHETIC_ROTATED_KEY],
        "the first send used an old credential after the settings save completed",
    );
    assert_eq!(status, 200, "{body}");
    assert_eq!(attempts.len(), 1);
    assert_eq!(attempts[0].state, AttemptState::Completed);
    assert!(!body.contains(SYNTHETIC_ROTATED_KEY));
    assert!(body.contains(REDACTED));
    for (path, bytes) in all_file_bytes(&fx.data) {
        for key in [SYNTHETIC_UPSTREAM_KEY, SYNTHETIC_ROTATED_KEY] {
            assert!(
                !contains(&bytes, key),
                "credential leaked into {}",
                path.display()
            );
        }
    }
}

#[tokio::test]
async fn a_saved_credential_for_a_second_endpoint_cannot_be_sent_to_the_frozen_endpoint() {
    let mut fx = fx_upstream(FakeUpstream::https_base_url).await;
    let destination = FakeUpstream::start().await;
    let (token, previous) = fx.configured_run();
    assert_eq!(
        fx.ask(RUN, &token, "admitted at the first endpoint")
            .await
            .0,
        200
    );
    let admitted = fx.settled(RUN).await;
    let config = fx.model.clone();
    let replacement = ModelSettings {
        base_url: destination.https_base_url(),
        ..previous.settings
    };
    let first_service = previous.service_id;
    fx.relay.set_send_seam(
        SendSeam::AfterCredentialRead,
        Box::new(move |_| {
            let saved = save(&config, replacement.clone(), SYNTHETIC_ROTATED_KEY);
            assert_eq!(saved.service_id, first_service);
        }),
    );

    let (blocked, reason) = fx.ask(RUN, &token, "keep the frozen destination").await;
    let old_posts = fx.upstream.captured().await;
    let replacement_bearer = format!("Bearer {SYNTHETIC_ROTATED_KEY}");
    assert!(
        !old_posts
            .iter()
            .any(|post| post["headers"]["authorization"] == replacement_bearer),
        "the first HTTPS endpoint received the second endpoint's Bearer credential (reply {blocked})",
    );
    assert_eq!(
        old_posts.len(),
        1,
        "another request reached the first endpoint after the configured purpose changed",
    );
    assert_auth(&old_posts, &[SYNTHETIC_UPSTREAM_KEY], "admitted request");
    assert_eq!(blocked, 503, "{reason}");
    assert_eq!(
        fx.attempts(RUN),
        admitted,
        "the refused send has no Attempt"
    );
    assert!(
        destination.captured().await.is_empty(),
        "the old Run was retargeted"
    );

    let sources = &fx.relay.shared.deps.sources;
    let current = fx.store.lock().unwrap().model_settings().unwrap();
    let model = crate::model_service::select(sources, Ok(current))
        .service
        .unwrap()
        .unwrap();
    let new_run = "run-after-endpoint-change";
    fx.run_record(new_run);
    let new_token = fx.relay.open_run(new_run, model.upstream().clone());
    assert_eq!(
        fx.ask(new_run, &new_token, "explicitly saved destination")
            .await
            .0,
        200
    );
    assert_auth(
        &destination.captured().await,
        &[SYNTHETIC_ROTATED_KEY],
        "the next Run sends to its newly admitted endpoint",
    );
}

#[tokio::test]
async fn a_credential_written_for_another_endpoint_cannot_pair_with_settings_reopened_after_failure()
 {
    let fx = fx_upstream(FakeUpstream::https_base_url).await;
    let destination = FakeUpstream::start().await;
    let (token, previous) = fx.configured_run();
    fx.store.lock().unwrap().inject_failure_for_test(
        "CREATE TEMP TRIGGER no_settings BEFORE INSERT ON model_settings
         BEGIN SELECT RAISE(ABORT, 'synthetic settings write failure'); END;",
    );
    let replacement = ModelSettings {
        base_url: destination.https_base_url(),
        ..previous.settings.clone()
    };
    let save_failed = fx
        .model
        .save(replacement.clone(), Some(SYNTHETIC_ROTATED_KEY.into()));
    assert!(matches!(
        save_failed,
        SaveModelSettings::NotSaved {
            reason: NotSavedReason::Store {
                credential_written: true,
                ..
            }
        }
    ));
    let (blocked, _) = fx.ask(RUN, &token, "settings write failed").await;
    let sent = fx.upstream.captured().await.len();
    assert!(fx.relay.close(false).await.is_empty());
    let (data, credentials) = {
        let Fx {
            _data,
            credentials,
            store,
            blobs,
            relay,
            model,
            ..
        } = fx;
        drop((store, blobs, relay, model));
        (_data, credentials)
    };
    let area = Arc::new(AppDataArea::reacquire(data.path()).unwrap());
    let store = Arc::new(Mutex::new(CoreStore::open(area).unwrap().0));
    let sources = Arc::new(ModelSources::new(
        Box::new(|_| None),
        credentials,
        KEYCHAIN_SERVICE.into(),
    ));
    let config = ModelConfig::new(store, sources);
    let reopened = config.view().unwrap();
    assert_eq!(reopened.saved, Some(previous));
    assert!(
        matches!(
            reopened.active,
            durio_protocol::app::ActiveModel::Unusable { .. }
        ),
        "reopening made the old endpoint ready with the replacement credential; the old Run got {blocked} and the first endpoint received {sent} requests"
    );
    assert_eq!(
        (blocked, sent),
        (503, 0),
        "the open Run also refused the mismatched credential"
    );
    assert!(destination.captured().await.is_empty());
    let recovered = config.save(replacement, None);
    assert!(
        matches!(recovered, SaveModelSettings::Saved { view } if matches!(view.active, durio_protocol::app::ActiveModel::Ready { .. })),
        "an explicit save of the matching endpoint can complete the prior partial save"
    );
}

#[tokio::test]
async fn a_saved_rotation_after_the_retry_read_changes_only_the_retry_credential() {
    let port = closed_port();
    let mut fx = fx_upstream(|_| format!("http://127.0.0.1:{port}/v1")).await;
    let (token, previous) = fx.configured_run();
    let late = LateUpstream::new(port);
    let start = late.clone();
    fx.rotate_at(
        SendSeam::AfterRetryCredentialRead,
        previous,
        move |attempts| {
            assert_eq!(attempts.len(), 1, "only the first connection was attempted");
            assert_eq!(attempts[0].state, AttemptState::UpstreamUnreachable);
            assert_eq!(attempts[0].http_status, None);
            start.start_now();
        },
    );

    // 同一请求里的合成文本在首次连接时还不是凭证，重试的记录需要按后来实际读取的凭证脱敏。
    let input = format!("durio-fake:echo-key-stream {SYNTHETIC_ROTATED_KEY}");
    let (status, body) = fx.ask(RUN, &token, &input).await;
    let attempts = fx.settled(RUN).await;

    let received = late.captured().await;
    assert_auth(
        &received,
        &[SYNTHETIC_ROTATED_KEY],
        "the retry used an old credential after the settings save completed",
    );
    assert_eq!(status, 200, "{body}");
    assert_eq!(
        fx.requests(RUN),
        [vec![
            (1, AttemptState::UpstreamUnreachable),
            (2, AttemptState::Completed)
        ]]
    );
    assert_ne!(version(&attempts[0]), version(&attempts[1]));
    let wire: serde_json::Value =
        serde_json::from_str(received[0]["body"].as_str().unwrap()).unwrap();
    assert_eq!(
        wire["input"][0]["content"], input,
        "retry preserves the actual request body"
    );
    let (first, _) = fx.records(&attempts[0].id);
    assert!(
        first.body.contains(SYNTHETIC_ROTATED_KEY),
        "the first attempt's record is preserved as originally observed"
    );
    let (retry, _) = fx.records(&attempts[1].id);
    assert!(
        retry.body.contains(REDACTED) && !retry.body.contains(SYNTHETIC_ROTATED_KEY),
        "retry republished text now known to be a credential"
    );
    assert!(!body.contains(SYNTHETIC_ROTATED_KEY));
}

#[tokio::test]
async fn a_send_admitted_before_a_saved_rotation_keeps_its_actual_result() {
    let mut fx = fx_upstream(FakeUpstream::https_base_url).await;
    let (token, previous) = fx.configured_run();
    fx.rotate_at(SendSeam::AfterDecision, previous, |attempts| {
        assert_eq!(attempts.len(), 1);
        assert!(attempts[0].sent_at.is_some());
        assert_eq!(attempts[0].state, AttemptState::InFlight);
    });

    let (admitted, previous_body) = fx.ask(RUN, &token, "durio-fake:echo-key-stream").await;
    let (next, _) = fx.ask(RUN, &token, "sent after the save").await;
    let attempts = fx.settled(RUN).await;

    assert_eq!((admitted, next), (200, 200));
    assert_auth(
        &fx.upstream.captured().await,
        &[SYNTHETIC_UPSTREAM_KEY, SYNTHETIC_ROTATED_KEY],
        "the admitted send and the subsequent send use their own effective credentials",
    );
    assert_eq!(attempts.len(), 2);
    assert!(attempts.iter().all(|a| a.state == AttemptState::Completed));
    assert!(previous_body.contains(REDACTED));
    assert!(!previous_body.contains(SYNTHETIC_UPSTREAM_KEY));
}

#[tokio::test]
async fn a_keychain_write_survives_a_failed_settings_save_and_replaces_prepared_material() {
    let mut fx = fx().await;
    let (token, previous) = fx.configured_run();
    fx.store.lock().unwrap().inject_failure_for_test(
        "CREATE TRIGGER no_settings BEFORE INSERT ON model_settings
         BEGIN SELECT RAISE(ABORT, 'synthetic settings write failure'); END;",
    );
    let (config, store) = (fx.model.clone(), fx.store.clone());
    fx.relay.set_send_seam(
        SendSeam::AfterCredentialRead,
        Box::new(move |_| {
            let saved = config.save(
                previous.settings.clone(),
                Some(SYNTHETIC_ROTATED_KEY.into()),
            );
            assert!(matches!(
                saved,
                SaveModelSettings::NotSaved {
                    reason: NotSavedReason::Store {
                        credential_written: true,
                        ..
                    }
                }
            ));
            assert_eq!(
                store.lock().unwrap().model_settings().unwrap().as_ref(),
                Some(&previous)
            );
        }),
    );

    let (status, body) = fx
        .ask(RUN, &token, "credential persisted but settings did not")
        .await;
    let attempts = fx.settled(RUN).await;

    assert_auth(
        &fx.upstream.captured().await,
        &[SYNTHETIC_ROTATED_KEY],
        "a partial settings save left a stale credential eligible for dispatch",
    );
    assert_eq!(status, 200, "{body}");
    assert_eq!(attempts.len(), 1);
    assert_eq!(attempts[0].state, AttemptState::Completed);
}

#[tokio::test]
async fn a_failed_rotation_cannot_dispatch_prepared_material_if_the_credential_is_now_unreadable() {
    let fx = fx().await;
    let (token, previous) = fx.configured_run();
    let (config, credentials) = (fx.model.clone(), fx.credentials.clone());
    fx.relay.set_send_seam(
        SendSeam::AfterCredentialRead,
        Box::new(move |_| {
            credentials.set(
                KEYCHAIN_SERVICE,
                CREDENTIAL_NAME,
                Err(CredentialFailure::Denied { code: -128 }),
            );
            credentials.fail_writes(CredentialFailure::Denied { code: -61 });
            let saved = config.save(
                previous.settings.clone(),
                Some(SYNTHETIC_ROTATED_KEY.into()),
            );
            assert!(matches!(
                saved,
                SaveModelSettings::NotSaved {
                    reason: NotSavedReason::Keychain { .. }
                }
            ));
        }),
    );

    let (status, body) = fx.ask(RUN, &token, "read denied after preparing").await;

    assert_eq!(
        status, 503,
        "a failed rotation reused now-unreadable prepared material"
    );
    assert!(body.contains("OSStatus -128"), "{body}");
    assert!(fx.upstream.captured().await.is_empty());
    assert!(fx.attempts(RUN).is_empty());
}

#[tokio::test]
async fn history_retains_the_effective_credential_version_for_each_attempt() {
    let mut fx = fx().await;
    let (token, previous) = fx.configured_run();
    fx.ask(RUN, &token, "before rotation").await;
    let before = fx.settled(RUN).await;
    let unchanged = fx.model.save(fx.model_settings(), None);
    assert!(matches!(unchanged, SaveModelSettings::Saved { .. }));
    fx.ask(RUN, &token, "after saving settings only").await;
    rotate(&fx.model, &previous);
    fx.ask(RUN, &token, "after rotation").await;
    let attempts = fx.settled(RUN).await;

    assert_auth(
        &fx.upstream.captured().await,
        &[
            SYNTHETIC_UPSTREAM_KEY,
            SYNTHETIC_UPSTREAM_KEY,
            SYNTHETIC_ROTATED_KEY,
        ],
        "the three wire attempts correspond to two effective credential versions",
    );
    assert_eq!(attempts.len(), 3);
    assert_eq!(version(&before[0]), version(&attempts[0]));
    assert_eq!(version(&attempts[0]), version(&attempts[1]));
    assert_ne!(version(&attempts[1]), version(&attempts[2]));
}

const REDIRECT_INPUT: &str = "synthetic business body for redirect";
const REDIRECT_MESSAGE: &str = "synthetic upstream redirect";

fn redirecting_base(upstream: &FakeUpstream, status: u16, destination: u16) -> String {
    format!(
        "{}/redirect-{status}-{destination}",
        upstream.https_base_url()
    )
}

async fn assert_redirect_record(fx: &mut Fx, reply: Reply, status: u16, destination: u16) {
    assert_eq!(
        reply.status, status,
        "Provider did not receive the first HTTP status"
    );
    assert!(reply.body.contains(REDIRECT_MESSAGE));
    assert!(
        reply
            .headers
            .contains(&("content-type".into(), "application/json".into()))
    );
    assert!(
        reply.headers.iter().all(|(name, _)| name != "location"),
        "relay made the Provider followable Location available"
    );
    let attempts = fx.settled(RUN).await;
    assert_eq!(fx.requests(RUN), [vec![(1, AttemptState::HttpError)]]);
    assert_eq!(attempts[0].http_status, Some(status));
    let (_, recorded) = fx.records(&attempts[0].id);
    let recorded = recorded.unwrap();
    assert_eq!(recorded.status, Some(status));
    assert_eq!(recorded.transport_error, None);
    assert!(recorded.body.unwrap().contains(REDIRECT_MESSAGE));
    assert!(recorded.headers.contains(&(
        "location".into(),
        format!("https://127.0.0.1:{destination}/v1/responses"),
    )));
}

#[tokio::test]
async fn a_307_to_a_closed_address_does_not_resend_the_original_post() {
    // 保留已 bind、尚未 listen 的回环端口，防止其他用例抢占它。
    let closed = tokio::net::TcpSocket::new_v4().unwrap();
    closed.bind("127.0.0.1:0".parse().unwrap()).unwrap();
    let destination = closed.local_addr().unwrap().port();
    let mut fx = fx_upstream(|source| redirecting_base(source, 307, destination)).await;
    let token = fx.run(RUN);

    let reply = fx
        .exchange(RUN, &token, "/responses", REDIRECT_INPUT, false)
        .await;
    let posts = fx.upstream.captured().await;

    assert_eq!(
        posts.len(),
        1,
        "the first HTTPS endpoint received repeated POSTs"
    );
    assert_eq!(posts[0]["method"], "POST");
    assert!(posts[0]["body"].as_str().unwrap().contains(REDIRECT_INPUT));
    assert_redirect_record(&mut fx, reply, 307, destination).await;
}

#[tokio::test]
async fn a_308_to_a_second_https_endpoint_keeps_the_business_body_at_the_configured_endpoint() {
    let target = FakeUpstream::start().await;
    let mut fx = fx_upstream(|source| redirecting_base(source, 308, target.tls_port)).await;
    let token = fx.run(RUN);

    let reply = fx
        .exchange(RUN, &token, "/responses", REDIRECT_INPUT, false)
        .await;
    let leaked = target.captured().await;

    assert!(
        leaked.is_empty(),
        "a second HTTPS endpoint received a redirected {} with the business body: {}",
        leaked[0]["method"],
        leaked[0]["body"].as_str().unwrap().contains(REDIRECT_INPUT),
    );
    let posts = fx.upstream.captured().await;
    assert_eq!(posts.len(), 1);
    assert_eq!(posts[0]["method"], "POST");
    assert!(posts[0]["body"].as_str().unwrap().contains(REDIRECT_INPUT));
    assert_redirect_record(&mut fx, reply, 308, target.tls_port).await;
}

/// 认证用途与实际请求目标由同一解析决定（票 70）：按真实 URL 解析器同一路由的两种写法之间照常轮换，
/// 同源不同路由的旧 Run 拿不到新保存的凭证。
#[tokio::test]
async fn an_old_run_receives_a_rotated_credential_only_when_both_addresses_reach_the_same_route() {
    let fx = fx_upstream(FakeUpstream::https_base_url).await;
    let origin = fx.base_url.strip_suffix("/v1").unwrap().to_owned();
    let at = |path: &str| format!("{origin}{path}");
    // (旧 Run 冻结的地址, 之后保存的地址, 两者是否同一路由)
    let cases = [
        (at(""), at("\\"), true),
        (at("/v1"), at("/v1/"), true),
        (at("/v1/."), at("/v1\\"), true),
        (at("/v1/%2e"), at("/v1\\"), true),
        (at("/v1/x/.."), at("/v1"), true),
        (at("/v1//."), at("/v1/\\/"), true),
        (at("/v1"), at("/v\t1"), true),
        (
            at("/v1"),
            origin.replace("localhost", "LocalHost") + "/v1",
            true,
        ),
        (at("/v1"), at("/v2"), false),
        (at("/v1"), at("/V1"), false),
        (at("/v1"), at("/%761"), false),
        (at("/v1"), at("/v1/v1"), false),
    ];

    let rotated = format!("Bearer {SYNTHETIC_ROTATED_KEY}");
    let (mut observed, mut expected) = (Vec::new(), Vec::new());
    for (index, (old, saved, same_route)) in cases.into_iter().enumerate() {
        let settings = |base_url: &str| ModelSettings {
            base_url: base_url.into(),
            ..fx.model_settings()
        };
        save(&fx.model, settings(&old), SYNTHETIC_UPSTREAM_KEY);
        let old_run = format!("run-old-{index}");
        let old_token = fx.admit(&old_run);
        save(&fx.model, settings(&saved), SYNTHETIC_ROTATED_KEY);
        let new_run = format!("run-new-{index}");
        let new_token = fx.admit(&new_run);

        // 假上游按 URL 解析 `//responses` 时没有路由，只看它实际收到的请求。
        fx.ask(&new_run, &new_token, "the saved address").await;
        let new_post = fx.upstream.captured().await.pop().unwrap();
        assert_eq!(new_post["headers"]["authorization"], rotated, "{saved:?}");
        let before = fx.upstream.captured().await.len();
        let (status, _) = fx.ask(&old_run, &old_token, "the frozen address").await;
        let old_post = fx.upstream.captured().await.get(before).map(|post| {
            let route = post["url"].as_str().unwrap().to_owned();
            (post["headers"]["authorization"] == rotated, route)
        });

        let case = format!("{old:?} after {saved:?} was saved");
        let saved_route = new_post["url"].as_str().unwrap().to_owned();
        observed.push((case.clone(), status, old_post));
        expected.push(match same_route {
            true => (case, 200, Some((true, saved_route))),
            false => (case, 503, None),
        });
    }
    assert_eq!(
        observed, expected,
        "(case, old Run status, (old Run received the saved credential, its actual route))"
    );
}
