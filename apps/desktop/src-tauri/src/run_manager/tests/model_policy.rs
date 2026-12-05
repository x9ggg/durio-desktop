//! 票 70：配置变更、凭证轮换与停用／撤权在发送边界生效。真实 Pi 经宿主中继访问假上游；凭证只来自凭证库替身，
//! 在途 Run 由 `model-held` 场景停在第一次模型调用上（直到测试放行）。

use durio_protocol::app::{
    ModelParameters, ModelServiceChange, ModelSettings, ModelSource, ParameterSource,
    SaveModelSettings,
};

use super::*;
use crate::model_settings::ModelConfig;
use crate::test_support::SYNTHETIC_ROTATED_KEY;

impl Fx {
    /// 等假上游收到 `n` 个请求。
    async fn upstream_has(&self, n: usize) {
        for _ in 0..400 {
            if self.upstream.captured().await.len() >= n {
                return;
            }
            tokio::time::sleep(Duration::from_millis(25)).await;
        }
        panic!("the upstream never received {n} requests");
    }

    /// 假上游收到的请求：路径、正文里的 model、Authorization 头。
    async fn sent(&self) -> Vec<(String, String, String)> {
        self.upstream
            .captured()
            .await
            .iter()
            .map(|c| {
                let body: serde_json::Value =
                    serde_json::from_str(c["body"].as_str().unwrap()).unwrap();
                (
                    c["url"].as_str().unwrap().to_owned(),
                    body["model"].as_str().unwrap().to_owned(),
                    c["headers"]["authorization"].as_str().unwrap().to_owned(),
                )
            })
            .collect()
    }
}

fn bearer(key: &str) -> String {
    format!("Bearer {key}")
}

/// 票 75：通过实际受理、发送与历史查询入口，Binding 必须包含配置已有的稳定服务身份。
#[tokio::test]
async fn a_price_scope_records_the_registered_service_identity_in_run_history() {
    let fx = fx_with(Model::Keychain, GatewayLaunch::development).await;
    let expected = fx
        .store
        .lock()
        .unwrap()
        .model_settings()
        .unwrap()
        .unwrap()
        .service_id;
    let run = fx.start("say hello");
    let detail = fx.finished(&run.id).await;
    let terminal_count = fx.terminals.list().unwrap().len();
    fx.shutdown().await;
    assert!(
        detail.tool_calls.is_empty(),
        "the identity fixture must not execute tools"
    );
    assert_eq!(
        terminal_count, 0,
        "the identity fixture must not start terminals"
    );
    let binding = serde_json::to_value(&detail.binding).unwrap();
    assert_eq!(
        binding["serviceId"],
        serde_json::json!(expected),
        "the persisted binding must use service_id rather than its display name"
    );
}

fn price_version(
    prices: &crate::prices::Prices,
    service_id: i64,
    input: &str,
    at: Option<i64>,
) -> durio_protocol::app::PriceBook {
    let answer = prices
        .save_rule(&durio_protocol::app::NewPriceRule {
            service_id,
            model_id: "fake-model".into(),
            protocol: "openai-responses".into(),
            currency: "USD".into(),
            input_per_mtok: input.into(),
            cached_input_per_mtok: "0.1".into(),
            output_per_mtok: "4".into(),
            effective_at: at,
            note: "synthetic user price".into(),
        })
        .unwrap();
    match answer {
        durio_protocol::app::PriceBookAnswer::Saved { book } => book,
        other => panic!("saved: {other:?}"),
    }
}

fn price_run(fx: &Fx, task_id: Option<&str>) -> RunSummary {
    let submission = TurnSubmission {
        task_id: task_id.map(str::to_owned),
        ..new_turn(&fx.workspace_id, "say hello", &key())
    };
    match fx.manager.start_run(&submission).unwrap() {
        RunAcceptance::Accepted {
            run,
            replayed: false,
        } => run,
        other => panic!("accepted: {other:?}"),
    }
}

/// 价格配置、真实 Pi 发送、历史查询与前端请求/Task 估算贯通；同一个 Task 先改名再删除重建同名服务。
#[tokio::test]
async fn service_prices_survive_renames_but_never_cross_a_recreated_service_in_real_history() {
    let fx = fx_with(Model::Keychain, GatewayLaunch::development).await;
    let first = fx.store.lock().unwrap().model_settings().unwrap().unwrap();
    let prices = crate::prices::Prices::new(fx.store.clone());
    price_version(&prices, first.service_id, "1", Some(0));
    let original = price_run(&fx, None);
    fx.finished(&original.id).await;
    let renamed = ModelSettings {
        label: "renamed".into(),
        ..first.settings.clone()
    };
    fx.store
        .lock()
        .unwrap()
        .save_model_settings(&renamed)
        .unwrap();
    price_version(&prices, first.service_id, "2", None);
    let renamed_run = price_run(&fx, Some(&original.task_id));
    fx.finished(&renamed_run.id).await;
    fx.manager
        .change_model_service(ModelServiceChange::Delete)
        .unwrap();
    let second = fx
        .store
        .lock()
        .unwrap()
        .save_model_settings(&first.settings)
        .unwrap();
    let recreated = price_run(&fx, Some(&original.task_id));
    fx.finished(&recreated.id).await;
    let before = prices.book().unwrap();
    let after = price_version(&prices, second.service_id, "9", Some(0));
    let details: Vec<_> = [&original, &renamed_run, &recreated]
        .iter()
        .map(|run| fx.manager.run_detail(&run.id).unwrap().unwrap())
        .collect();
    let export = tempfile::tempdir().unwrap();
    let fixture = export.path().join("price-history.json");
    std::fs::write(
        &fixture,
        serde_json::to_vec(
            &serde_json::json!({ "details": details, "before": before, "after": after }),
        )
        .unwrap(),
    )
    .unwrap();
    fx.shutdown().await;
    let desktop = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap();
    let result = std::process::Command::new(desktop.join("sidecars/node/bin/node"))
        .arg(desktop.join("src-tauri/src/run_manager/tests/price_history.mjs"))
        .arg(fixture)
        .env_clear()
        .output()
        .unwrap();
    assert!(
        result.status.success(),
        "frontend cost integration: {} {}",
        String::from_utf8_lossy(&result.stdout),
        String::from_utf8_lossy(&result.stderr)
    );
}

/// 在途 Run 期间保存的新修订（地址与 model ID 都变了）只供之后的 Run：在途 Run 的后续调用仍按受理时的修订发送，
/// Binding 记下各自选用的修订与交给 Provider 的参数（来源是 adapter 默认值，未经验证）。
#[tokio::test]
async fn a_revision_saved_while_a_run_is_in_flight_is_used_by_later_runs_and_not_by_that_run() {
    let fx = fx_with(Model::Keychain, GatewayLaunch::development).await;
    let first = fx.start("durio-fake:model-held");
    fx.upstream_has(1).await;
    let alt = format!("http://127.0.0.1:{}/alt/v1", fx.upstream.port);
    let config = ModelConfig::new(fx.store.clone(), fx.manager.sources.clone());
    let saved = config.save(
        ModelSettings {
            label: "OpenDesign (edited)".into(),
            base_url: alt.clone(),
            model_id: "fake-model-2".into(),
            credential_name: "another-upstream".into(),
        },
        Some(SYNTHETIC_ROTATED_KEY.into()),
    );
    assert!(
        matches!(saved, SaveModelSettings::Saved { .. }),
        "{saved:?}"
    );

    assert_eq!(fx.upstream.release().await, 1);
    let held = fx.finished(&first.id).await;
    fx.wait_workspace_idle(&fx.workspace_id).await;
    let later = fx.start("say hello");
    let fresh = fx.finished(&later.id).await;

    assert_eq!(
        (&held.run.status, &fresh.run.status),
        (&RunStatus::Completed, &RunStatus::Completed),
        "{:?} {:?}",
        held.run,
        fresh.run
    );
    let key = bearer(SYNTHETIC_UPSTREAM_KEY);
    assert_eq!(
        fx.sent().await,
        [
            ("/v1/responses".into(), "fake-model".into(), key.clone()),
            ("/v1/responses".into(), "fake-model".into(), key),
            (
                "/alt/v1/responses".into(),
                "fake-model-2".into(),
                bearer(SYNTHETIC_ROTATED_KEY)
            ),
        ],
        "the in-flight run keeps its revision; the next run takes the new one"
    );
    let parameters = Some(ModelParameters {
        limits: crate::model_service::ADAPTER_LIMITS,
        source: ParameterSource::AdapterDefault,
        rules_version: None,
    });
    let chosen = |detail: &RunDetail| {
        let b = &detail.binding;
        (
            b.model_source.clone(),
            b.model_id.clone(),
            b.upstream_base_url.clone(),
            b.parameters.clone(),
        )
    };
    assert_eq!(
        chosen(&held),
        (
            Some(ModelSource::Settings { revision: Some(1) }),
            "fake-model".into(),
            fx.upstream.base_url(),
            parameters.clone(),
        )
    );
    assert_eq!(
        chosen(&fresh),
        (
            Some(ModelSource::Settings { revision: Some(2) }),
            "fake-model-2".into(),
            alt,
            parameters,
        )
    );
    fx.shutdown().await;
}

/// 在途 Run 的下一次实际发送采用轮换后的凭证；Gateway（Pi SDK）从未持有上游凭证，也就没有可沿用的旧值，
/// 新凭证同样不进入 Gateway、核心库或 Blob。
#[tokio::test]
async fn the_next_send_of_a_running_run_uses_the_rotated_credential() {
    let mut fx = fx_with(Model::Keychain, GatewayLaunch::development).await;
    let run = fx.start("durio-fake:model-held");
    fx.upstream_has(1).await;
    fx.credentials
        .set(KEYCHAIN_SERVICE, "fake-upstream", Ok(SYNTHETIC_ROTATED_KEY));

    assert_eq!(fx.upstream.release().await, 1);
    let detail = fx.finished(&run.id).await;

    assert_eq!(detail.run.status, RunStatus::Completed, "{:?}", detail.run);
    let auth: Vec<String> = fx.sent().await.into_iter().map(|(_, _, a)| a).collect();
    assert_eq!(
        auth,
        [
            bearer(SYNTHETIC_UPSTREAM_KEY),
            bearer(SYNTHETIC_ROTATED_KEY)
        ]
    );
    let frames = fx.frames_text();
    assert!(
        !frames.contains(SYNTHETIC_ROTATED_KEY) && !frames.contains(SYNTHETIC_UPSTREAM_KEY),
        "the Gateway received a credential: {frames}"
    );
    fx.stop_gateway().await;
    for (path, bytes) in all_file_bytes(&fx.data) {
        assert!(
            !contains(&bytes, SYNTHETIC_ROTATED_KEY),
            "rotated key leaked into {}",
            path.display()
        );
    }
}

/// 停用之后，在途 Run 的下一次模型调用在中继被拒绝（不登记、不发出），它已在执行的步骤不被停止；新 Run 不受理。
/// 重新启用后新 Run 照常发送。
#[tokio::test]
async fn disabling_the_service_refuses_the_next_send_of_a_running_run_and_any_new_run() {
    let fx = fx_with(Model::Keychain, GatewayLaunch::development).await;
    let run = fx.start("durio-fake:model-held");
    fx.upstream_has(1).await;

    let affected = fx
        .manager
        .change_model_service(ModelServiceChange::Disable)
        .unwrap();
    assert_eq!(affected, std::slice::from_ref(&run.id));
    assert_eq!(fx.upstream.release().await, 1);
    let detail = fx.finished(&run.id).await;

    let RunStatus::Failed { stage, detail: why } = &detail.run.status else {
        panic!("the run fails at its next model call: {:?}", detail.run)
    };
    assert_eq!(*stage, RunFailureStage::Model, "{why}");
    assert!(why.contains("已停用"), "the reason reaches the run: {why}");
    assert_eq!(fx.upstream.captured().await.len(), 1);
    assert_eq!(
        detail.model_requests.len(),
        1,
        "the refused call is not registered"
    );
    assert_eq!(
        std::fs::read_to_string(fx.workspace.join("durio-ran.log")).unwrap(),
        "ran\n",
        "the command proposed before disabling still ran"
    );
    let blocked = fx.manager.readiness().blocked.unwrap();
    assert!(blocked.contains("已停用"), "{blocked}");
    let refused = fx
        .manager
        .start_run(&new_turn(&fx.workspace_id, "hello", &key()))
        .unwrap_err();
    assert!(refused.contains("已停用"), "{refused}");

    fx.manager
        .change_model_service(ModelServiceChange::Enable)
        .unwrap();
    let again = fx.start("hello");
    assert_eq!(
        fx.finished(&again.id).await.run.status,
        RunStatus::Completed
    );
    assert_eq!(fx.upstream.captured().await.len(), 2);
    fx.shutdown().await;
}

/// 撤权立即阻止发送并停止依赖该服务的进行中 Run：在途的响应照常收尾记录，它提出的命令不再交出，Run 不再发送。
#[tokio::test]
async fn revoking_the_service_stops_its_running_runs() {
    let fx = fx_with(Model::Keychain, GatewayLaunch::development).await;
    let run = fx.start("durio-fake:model-held");
    fx.upstream_has(1).await;

    let affected = fx
        .manager
        .change_model_service(ModelServiceChange::Revoke)
        .unwrap();
    assert_eq!(affected, std::slice::from_ref(&run.id));
    assert_eq!(fx.upstream.release().await, 1);
    let detail = fx.finished(&run.id).await;

    // 停止落在 Pi 读取响应流期间时，Pi 按自己的约定可能报 aborted，也可能报模型阶段的 "operation was aborted"
    // （停止的既有用例同样只核对不是完成）；停止原因与没有后续发送才是本票的事实。
    assert!(
        !matches!(detail.run.status, RunStatus::Completed),
        "{:?}",
        detail.run
    );
    assert_eq!(
        detail.run.stop_request.as_ref().map(|s| s.reason.as_str()),
        Some(SERVICE_REVOKED)
    );
    let attempts = Fx::attempts(&detail);
    assert_eq!(
        attempts.iter().map(|a| a.state).collect::<Vec<_>>(),
        [AttemptState::Completed],
        "the call already sent is recorded as it ended"
    );
    assert_eq!(fx.upstream.captured().await.len(), 1);
    assert!(!fx.workspace.join("durio-ran.log").exists());
    let blocked = fx.manager.readiness().blocked.unwrap();
    assert!(blocked.contains("撤销"), "{blocked}");
    fx.shutdown().await;
}

/// 删除之后不再有新 Run 可选的配置；已结束 Run 的 Binding 与调用记录、各修订都保留。
#[tokio::test]
async fn deleting_the_service_keeps_its_history_and_leaves_nothing_for_new_runs() {
    let fx = fx_with(Model::Keychain, GatewayLaunch::development).await;
    let run = fx.start("say hello");
    let before = fx.finished(&run.id).await;

    fx.manager
        .change_model_service(ModelServiceChange::Delete)
        .unwrap();

    let after = fx.manager.run_detail(&run.id).unwrap().unwrap();
    assert_eq!(
        (&after.binding, &after.model_requests),
        (&before.binding, &before.model_requests)
    );
    let saved = fx.store.lock().unwrap().model_settings().unwrap().unwrap();
    assert_eq!(
        (saved.revision, saved.state),
        (1, durio_protocol::app::ModelServiceState::Deleted)
    );
    let blocked = fx.manager.readiness().blocked.unwrap();
    assert!(blocked.contains("未配置"), "{blocked}");
    assert!(
        fx.manager
            .change_model_service(ModelServiceChange::Enable)
            .is_err()
    );
    fx.shutdown().await;
}

/// Pi SDK 自己不重发（adapter 关闭了它的重试），也看不到上游凭证：连接建立后的失败只有一次 Attempt；连不上的上游由
/// 中继按共用的次数重试，全部记在 Pi 发出的那一个 ModelRequest 之下。
#[tokio::test]
async fn pi_sends_each_call_once_and_only_the_relay_retries_a_connection_that_never_opened() {
    let fx = fx_with(Model::Keychain, GatewayLaunch::development).await;
    let failed = fx.start("durio-fake:http-error");
    let failed = fx.finished(&failed.id).await;
    let closed = crate::test_support::free_port();
    fx.store
        .lock()
        .unwrap()
        .save_model_settings(&ModelSettings {
            label: "OpenDesign (down)".into(),
            base_url: format!("http://127.0.0.1:{closed}/v1"),
            model_id: "fake-model".into(),
            credential_name: "fake-upstream".into(),
        })
        .unwrap();
    let unreachable = fx.start("say hello");
    let unreachable = fx.finished(&unreachable.id).await;

    let shape = |detail: &RunDetail| -> Vec<Vec<AttemptState>> {
        detail
            .model_requests
            .iter()
            .map(|r| r.attempts.iter().map(|a| a.state).collect())
            .collect()
    };
    assert_eq!(shape(&failed), [vec![AttemptState::HttpError]]);
    assert_eq!(
        shape(&unreachable),
        [vec![AttemptState::UpstreamUnreachable; 3]],
        "one call from Pi, three attempts by the relay"
    );
    assert!(matches!(
        unreachable.run.status,
        RunStatus::Failed {
            stage: RunFailureStage::Model,
            ..
        }
    ));
    assert!(
        unreachable.run.last_attempt_unreachable && !failed.run.last_attempt_unreachable,
        "the run summary carries the structured reason, an HTTP error does not count"
    );
    let RunStatus::Failed { detail, .. } = &unreachable.run.status else {
        unreachable!()
    };
    assert_eq!(
        detail, "durio relay: 无法连接上游（HTTP 502）",
        "the run keeps the relay's reason, not its JSON reply"
    );
    assert!(
        matches!(&failed.run.status, RunStatus::Failed { detail, .. } if detail.contains(r#""type":"server_error""#)),
        "an upstream's own error reply is kept as reported: {:?}",
        failed.run.status
    );
    let last = unreachable.model_requests[0].attempts.last().unwrap();
    let transport = fx
        .manager
        .attempt_records(&last.id)
        .unwrap()
        .response
        .unwrap()
        .transport_error
        .unwrap();
    assert!(
        transport.contains(&format!("127.0.0.1:{closed}")),
        "the attempt keeps the connection error as sent: {transport}"
    );
    assert_eq!(fx.upstream.captured().await.len(), 1);
    assert_eq!(
        failed.binding.service_id, unreachable.binding.service_id,
        "retries and a renamed configuration keep the frozen service identity"
    );
    assert!(failed.binding.service_id.is_some());
    fx.shutdown().await;
}

/// 票 84：中继答复过之后，Run 若在 Adapter 阶段失败，原因是 Provider 报告的，不是过期的中继原因。
#[test]
fn a_relay_reply_names_the_failure_only_when_the_model_stage_failed() {
    let failed = |stage| RunOutcome::Failed {
        stage,
        detail: "Provider 报告的原因".into(),
        partial_text: String::new(),
    };
    let reply = || Some("durio relay: 无法连接上游（HTTP 502）".to_owned());

    let (adapter, _) = status_of(failed(ProviderStage::Adapter), reply());
    assert_eq!(
        adapter,
        RunStatus::Failed {
            stage: RunFailureStage::Adapter,
            detail: "Provider 报告的原因".into(),
        }
    );
    let (model, _) = status_of(failed(ProviderStage::Model), reply());
    assert_eq!(
        model,
        RunStatus::Failed {
            stage: RunFailureStage::Model,
            detail: "durio relay: 无法连接上游（HTTP 502）".into(),
        }
    );
}
