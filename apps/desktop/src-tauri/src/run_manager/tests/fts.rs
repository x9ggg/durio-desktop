//! 票 153 接缝 ② 端到端测试：
//! 经真实 Gateway 内的真实 Pi SDK、宿主中继与假上游运行带已知凭证回显的 Run，证明：
//! - 已知凭证出现在用户输入与模型回复中时，在写入核心库与 FTS5 之前已彻底脱敏（`search_history` 与 `core.db` 零明文）；
//! - 脱敏后的模型最终回复与用户输入可经 FTS5 正常检索；
//! - 追踪内容清理与追踪彻底清除后，FTS5 与 1–2 字短词回退均返回 0 命中。

use durio_protocol::app::{HistoryEntityKind, HistorySearchQuery, RunSelection};

use super::*;
use crate::trace_cleanup::TraceCleanup;

#[tokio::test]
async fn end_to_end_redacted_run_never_indexes_known_secrets_and_clears_fts_on_cleanup_and_erasure()
{
    let mut fx = fx_with(Model::Keychain, GatewayLaunch::development).await;

    // 1. 已知凭证同时出现在用户输入与假上游流式回复（durio-fake:echo-key-stream）中。
    let input_with_secret =
        format!("durio-fake:echo-key-stream 端到端秘密测试 {SYNTHETIC_UPSTREAM_KEY}");
    let run1 = fx.start(&input_with_secret);
    let detail1 = fx.finished(&run1.id).await;
    assert_eq!(
        detail1.run.status,
        RunStatus::Completed,
        "{:?}",
        detail1.run
    );
    assert_eq!(
        detail1.run.output.as_deref(),
        Some(&*format!("echo Bearer {REDACTED}"))
    );

    // 2. 第二条 Run 供后续追踪彻底清除验证。
    let run2 = fx.start("durio-fake:echo-key-stream 端到端彻底清除标记");
    let detail2 = fx.finished(&run2.id).await;
    assert_eq!(
        detail2.run.status,
        RunStatus::Completed,
        "{:?}",
        detail2.run
    );

    // 核验：已知秘密及其前后片段在 FTS5 与短词回退中均为 0 命中；脱敏后正文可正常命中。
    {
        let store = fx.store.lock().unwrap();
        let secret_hits = store
            .search_history(&HistorySearchQuery {
                query: SYNTHETIC_UPSTREAM_KEY.to_owned(),
                project_id: None,
                entity_kinds: None,
                limit: None,
            })
            .unwrap();
        assert!(
            secret_hits.hits.is_empty(),
            "known secret must never be indexed in FTS: {:?}",
            secret_hits.hits
        );
        let prefix_hits = store
            .search_history(&HistorySearchQuery {
                query: SYNTHETIC_UPSTREAM_KEY[..8].to_owned(),
                project_id: None,
                entity_kinds: None,
                limit: None,
            })
            .unwrap();
        assert!(
            prefix_hits.hits.is_empty(),
            "known secret substring must never appear in FTS: {:?}",
            prefix_hits.hits
        );

        let reply_hits = store
            .search_history(&HistorySearchQuery {
                query: "echo Bearer".to_owned(),
                project_id: None,
                entity_kinds: Some(vec![HistoryEntityKind::RunOutput]),
                limit: None,
            })
            .unwrap();
        assert_eq!(reply_hits.hits.len(), 2);
        assert!(
            reply_hits.hits.iter().all(
                |h| h.snippet.contains(REDACTED) && !h.snippet.contains(SYNTHETIC_UPSTREAM_KEY)
            )
        );

        let turn_hits = store
            .search_history(&HistorySearchQuery {
                query: "端到端秘密测试".to_owned(),
                project_id: None,
                entity_kinds: Some(vec![HistoryEntityKind::TurnInput]),
                limit: None,
            })
            .unwrap();
        assert_eq!(turn_hits.hits.len(), 1);
        assert!(turn_hits.hits[0].snippet.contains(REDACTED));
        assert!(!turn_hits.hits[0].snippet.contains(SYNTHETIC_UPSTREAM_KEY));
        store.verify_fts_integrity_for_test().unwrap();
    }

    // 3. 经真实 TraceCleanup 执行内容清理（run1）与彻底清除（run2），核验 FTS 与短词回退均 0 命中。
    let cleanup = TraceCleanup::new(fx.store.clone(), fx.panel_parts.2.clone(), fx.area.clone());
    let cleaned = cleanup
        .clean(
            &fx.workspace_id,
            &RunSelection::Runs {
                run_ids: vec![detail1.run.id.clone()],
            },
            &Default::default(),
        )
        .unwrap();
    assert_eq!(cleaned.cleared, vec![detail1.run.id.clone()]);

    let erased = cleanup
        .erase(
            &fx.workspace_id,
            &RunSelection::Runs {
                run_ids: vec![detail2.run.id.clone()],
            },
            &Default::default(),
        )
        .unwrap();
    assert_eq!(erased.erased, vec![detail2.run.id.clone()]);

    {
        let store = fx.store.lock().unwrap();
        for needle in [
            "端到端秘密测试",
            "端到端彻底清除标记",
            "echo Bearer",
            "秘密",
            "清除",
        ] {
            let hits = store
                .search_history(&HistorySearchQuery {
                    query: needle.to_owned(),
                    project_id: None,
                    entity_kinds: None,
                    limit: None,
                })
                .unwrap()
                .hits;
            assert!(
                hits.is_empty(),
                "cleaned/erased e2e runs must leave 0 FTS hits for {needle}: {hits:?}"
            );
        }
        store.verify_fts_integrity_for_test().unwrap();
    }

    fx.stop_gateway().await;
    for (path, bytes) in all_file_bytes(&fx.data) {
        assert!(
            !contains(&bytes, SYNTHETIC_UPSTREAM_KEY),
            "known secret leaked on disk into {}",
            path.display()
        );
    }
}
