//! 命令受理回执与 Gateway 事件流（票 07「Accepted、幂等、流与错误语义」、票 19 Q9）。
//!
//! - 客户端提交的命令带幂等键；回执与它受理的操作在同一事务里写入（[`super::runs`] 的 `accept_run_once`）。
//!   同一作用范围内同键同内容返回原操作，同键异内容是冲突。内容只存摘要。
//! - Gateway 的每个 Run 一条事件流，按 (Run, 序号) 只记一次；同一序号内容不同是冲突。只存类型与摘要，
//!   事实本身在各自的表里。等不到的序号写显式缺口，不按快照补造。

use rusqlite::{OptionalExtension, params};

use super::CoreStore;
use crate::shared::now_millis;

/// 一次命令的回执依据：作用范围、客户端的幂等键与内容摘要。
pub struct CommandReceipt<'a> {
    pub scope: &'a str,
    pub key: &'a str,
    pub content_sha256: &'a str,
}

/// 幂等键此前已受理过命令时的结论。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Receipted {
    /// 同一内容：原操作的身份。
    Same(String),
    /// 另一内容：原操作的身份。
    Conflict(String),
}

/// 记下一条事件的结论。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EventRecord {
    /// 第一次收到该序号，已提交。
    New,
    /// 该序号已记录过同一内容：不再生效。
    Repeated,
    /// 该序号已记录过另一内容：不生效。
    Conflicting,
}

impl CoreStore {
    /// 此前以该幂等键受理的命令；没有时为 None。
    pub fn receipted(&self, receipt: &CommandReceipt<'_>) -> rusqlite::Result<Option<Receipted>> {
        let found: Option<(String, String)> = self
            .conn
            .query_row(
                "SELECT content_sha256, operation_id FROM command_receipt
                 WHERE scope = ?1 AND idempotency_key = ?2",
                [receipt.scope, receipt.key],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .optional()?;
        Ok(found.map(|(content, operation)| {
            if content == receipt.content_sha256 {
                Receipted::Same(operation)
            } else {
                Receipted::Conflict(operation)
            }
        }))
    }

    /// 记下 Run 事件流里的一条事件（类型与内容摘要）。同一序号已记录时不改写，按摘要是否相同给出结论。
    pub fn record_run_event(
        &mut self,
        run_id: &str,
        seq: u64,
        kind: &str,
        digest: &str,
    ) -> rusqlite::Result<EventRecord> {
        let tx = self.conn.transaction()?;
        let seq =
            i64::try_from(seq).map_err(|e| rusqlite::Error::ToSqlConversionFailure(e.into()))?;
        let recorded: Option<String> = tx
            .query_row(
                "SELECT digest FROM run_event WHERE run_id = ?1 AND seq = ?2",
                params![run_id, seq],
                |r| r.get(0),
            )
            .optional()?;
        let outcome = match recorded {
            Some(same) if same == digest => EventRecord::Repeated,
            Some(_) => EventRecord::Conflicting,
            None => {
                tx.execute(
                    "INSERT INTO run_event (run_id, seq, kind, digest, received_at)
                     VALUES (?1, ?2, ?3, ?4, ?5)",
                    params![run_id, seq, kind, digest, now_millis()],
                )?;
                EventRecord::New
            }
        };
        tx.commit()?;
        Ok(outcome)
    }

    /// 记下 Run 事件流里等不到的一段序号（含两端）及原因。
    pub fn record_event_gap(
        &mut self,
        run_id: &str,
        from: u64,
        to: u64,
        detail: &str,
    ) -> rusqlite::Result<()> {
        let range = |n: u64| {
            i64::try_from(n).map_err(|e| rusqlite::Error::ToSqlConversionFailure(e.into()))
        };
        self.conn.execute(
            "INSERT INTO run_event_gap (run_id, from_seq, to_seq, detail, recorded_at)
             VALUES (?1, ?2, ?3, ?4, ?5)",
            params![run_id, range(from)?, range(to)?, detail, now_millis()],
        )?;
        Ok(())
    }

    /// 执行中的 Run 至今已记录的流式输出（已脱敏）；Run 结束后不再改写，最终输出由结束记录给出。
    pub fn record_streamed_output(&mut self, run_id: &str, output: &str) -> rusqlite::Result<()> {
        self.conn.execute(
            "UPDATE run SET output = ?2 WHERE id = ?1 AND status IN ('accepted', 'running')",
            params![run_id, output],
        )?;
        Ok(())
    }

    /// 该 Run 已记录的事件（序号与类型）与缺口（起止序号与原因），按序号。测试用：事实本身经各自的查询读取，
    /// 恢复核对（票 72）再按需要接入。
    #[cfg(test)]
    pub fn run_events(&self, run_id: &str) -> rusqlite::Result<RunEvents> {
        Ok(RunEvents {
            events: self.rows(
                "SELECT seq, kind FROM run_event WHERE run_id = ?1 ORDER BY seq",
                run_id,
                |r| Ok((r.get(0)?, r.get(1)?)),
            )?,
            gaps: self.rows(
                "SELECT from_seq, to_seq, detail FROM run_event_gap WHERE run_id = ?1 ORDER BY from_seq",
                run_id,
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
            )?,
        })
    }

    /// 按同一查询边界收集行；恢复与审阅读取复用，测试事件查询也走同一实现。
    pub(super) fn rows<T>(
        &self,
        sql: &str,
        run_id: &str,
        row: impl FnMut(&rusqlite::Row<'_>) -> rusqlite::Result<T>,
    ) -> rusqlite::Result<Vec<T>> {
        self.conn.prepare(sql)?.query_map([run_id], row)?.collect()
    }
}

/// 一个 Run 已记录的事件流。
#[cfg(test)]
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct RunEvents {
    pub events: Vec<(u64, String)>,
    pub gaps: Vec<(u64, u64, String)>,
}

/// 回执写入受理事务（[`super::runs`]）：幂等键已被占用时返回 false，什么都不写。
pub(super) fn insert_receipt(
    tx: &rusqlite::Transaction<'_>,
    receipt: &CommandReceipt<'_>,
    operation_id: &str,
) -> rusqlite::Result<bool> {
    let inserted = tx.execute(
        "INSERT INTO command_receipt (scope, idempotency_key, content_sha256, operation_id, accepted_at)
         VALUES (?1, ?2, ?3, ?4, ?5) ON CONFLICT (scope, idempotency_key) DO NOTHING",
        params![
            receipt.scope,
            receipt.key,
            receipt.content_sha256,
            operation_id,
            now_millis()
        ],
    )?;
    Ok(inserted == 1)
}

#[cfg(test)]
mod tests {
    use durio_protocol::app::RunStatus;

    use super::super::runs::tests::{accept, binding, fx};
    use super::*;
    use crate::store::{AcceptError, NewRun};

    const START: &str = "startRun";

    fn receipt<'a>(key: &'a str, content: &'a str) -> CommandReceipt<'a> {
        CommandReceipt {
            scope: START,
            key,
            content_sha256: content,
        }
    }

    fn accept_once(
        fx: &mut super::super::runs::tests::Fx,
        run_id: &str,
        receipt: &CommandReceipt<'_>,
    ) -> Result<String, AcceptError> {
        let workspace_id = fx.workspace_id.clone();
        fx.store
            .accept_run_once(
                NewRun {
                    run_id,
                    workspace_id: &workspace_id,
                    input: "say hi",
                    binding: &binding(run_id),
                },
                &crate::store::TurnInput::default(),
                receipt,
            )
            .map(|run| run.id)
    }

    #[test]
    fn a_repeated_command_finds_the_run_it_was_received_as_and_a_changed_one_conflicts() {
        let mut fx = fx();
        assert_eq!(
            accept_once(&mut fx, "r1", &receipt("k1", "A")),
            Ok("r1".into())
        );

        assert_eq!(
            fx.store.receipted(&receipt("k1", "A")).unwrap(),
            Some(Receipted::Same("r1".into()))
        );
        assert_eq!(
            fx.store.receipted(&receipt("k1", "B")).unwrap(),
            Some(Receipted::Conflict("r1".into()))
        );
        assert_eq!(fx.store.receipted(&receipt("k2", "A")).unwrap(), None);
        let other_scope = CommandReceipt {
            scope: "another",
            key: "k1",
            content_sha256: "A",
        };
        assert_eq!(fx.store.receipted(&other_scope).unwrap(), None);

        assert_eq!(
            accept_once(&mut fx, "r2", &receipt("k1", "A")),
            Err(AcceptError::KeyTaken),
            "a key already taken creates nothing"
        );
        assert!(fx.store.run_detail("r2").unwrap().is_none());
        assert_eq!(fx.store.row_count_for_test("run"), 1);
    }

    #[test]
    fn a_receipt_is_committed_with_its_run_or_not_at_all() {
        let mut fx = fx();
        fx.store.inject_failure_for_test(
            "CREATE TRIGGER no_receipt BEFORE INSERT ON command_receipt
             BEGIN SELECT RAISE(ABORT, 'synthetic receipt failure'); END;",
        );
        let refused = accept_once(&mut fx, "r1", &receipt("k1", "A"));
        assert!(
            matches!(&refused, Err(AcceptError::Store(e)) if e.contains("synthetic receipt failure")),
            "{refused:?}"
        );
        assert_eq!(
            fx.store.row_count_for_test("run"),
            0,
            "no run without its receipt"
        );

        fx.store.inject_failure_for_test(
            "DROP TRIGGER no_receipt;
             CREATE TRIGGER no_run BEFORE INSERT ON run
             BEGIN SELECT RAISE(ABORT, 'synthetic run failure'); END;",
        );
        assert!(accept_once(&mut fx, "r1", &receipt("k1", "A")).is_err());
        assert_eq!(
            fx.store.row_count_for_test("command_receipt"),
            0,
            "no receipt without its run"
        );
        assert_eq!(fx.store.receipted(&receipt("k1", "A")).unwrap(), None);
    }

    #[test]
    fn each_event_of_a_run_is_kept_once_and_a_changed_repeat_conflicts() {
        let mut fx = fx();
        accept(&mut fx, "r1");
        accept(&mut fx, "r2");
        let s = &mut fx.store;

        assert_eq!(
            s.record_run_event("r1", 1, "started", "d1").unwrap(),
            EventRecord::New
        );
        assert_eq!(
            s.record_run_event("r1", 1, "started", "d1").unwrap(),
            EventRecord::Repeated
        );
        assert_eq!(
            s.record_run_event("r1", 1, "output", "d2").unwrap(),
            EventRecord::Conflicting
        );
        assert_eq!(
            s.record_run_event("r1", 3, "output", "d3").unwrap(),
            EventRecord::New
        );
        assert_eq!(
            s.record_run_event("r2", 1, "output", "d2").unwrap(),
            EventRecord::New,
            "each run has its own stream"
        );
        s.record_event_gap("r1", 2, 2, "等不到序号 2").unwrap();

        assert_eq!(
            s.run_events("r1").unwrap(),
            RunEvents {
                events: vec![(1, "started".into()), (3, "output".into())],
                gaps: vec![(2, 2, "等不到序号 2".into())],
            },
            "the missing event stays a gap; nothing is made up for it"
        );
        assert!(
            s.record_run_event("missing-run", 1, "started", "d")
                .is_err()
        );
    }

    #[test]
    fn streamed_output_is_kept_while_the_run_is_live_and_its_final_output_wins() {
        let mut fx = fx();
        accept(&mut fx, "r1");
        let s = &mut fx.store;

        s.record_streamed_output("r1", "so far").unwrap();
        assert_eq!(
            s.run_detail("r1").unwrap().unwrap().run.output.as_deref(),
            Some("so far")
        );

        s.finish_run("r1", &RunStatus::Completed, Some("final"))
            .unwrap();
        s.record_streamed_output("r1", "late").unwrap();
        assert_eq!(
            s.run_detail("r1").unwrap().unwrap().run.output.as_deref(),
            Some("final")
        );
    }
}
