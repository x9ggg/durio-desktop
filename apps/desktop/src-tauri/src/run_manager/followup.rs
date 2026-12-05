//! 运行中同任务追问（`HostFrame::FollowUp`）的宿主受理、附件与规则两阶段预留、
//! Gateway 事件落盘（`FollowUpQueued`/`FollowUpAdopted`/`FollowUpUnconsumed`/`FollowUpUnsupported`）
//! 及跨工作目录显式二选一保护（票 173）。

use std::path::Path;

use durio_protocol::app::{ContextState, FollowUpAcceptance, FollowUpSubmission, RunStatus};
use durio_protocol::control::HostFrame;

use super::{MAX_IDEMPOTENCY_KEY, RunManager, sha256_hex};
use crate::shared::unpoisoned;
use crate::store::{CommandReceipt, FollowUpStoreError, NewFollowUp, Receipted, TurnInput};
use crate::turn_context;

/// 运行中追问命令在回执表里的作用范围。
const FOLLOW_UP: &str = "followUp";

enum FollowUpStored {
    Created(durio_protocol::app::RunFollowUpView),
    Replayed(FollowUpAcceptance),
}

fn workspace_choice_reply(
    run_workspace_id: String,
    requested_workspace_id: &str,
) -> FollowUpAcceptance {
    FollowUpAcceptance::RequiresChoice {
        reason: "目标工作目录与当前运行中的任务不一致，不能直接注入在途执行；请选择排作下一条 Run，或先停止当前 Run 再在新目录启动".into(),
        run_workspace_id,
        requested_workspace_id: requested_workspace_id.to_owned(),
    }
}

fn followup_content(
    submission: &FollowUpSubmission,
    input: &str,
    redactor: &crate::redact::Redactor,
) -> String {
    let content = serde_json::to_string(&(
        &submission.run_id,
        &submission.workspace_id,
        input,
        &submission.attachments,
    ))
    .expect("追问提交内容可序列化");
    sha256_hex(&redactor.redact(&content))
}

impl RunManager {
    /// 向进行中的 Run 提交一条运行中追问（独立 `Turn` + `run_followup` + `HostFrame::FollowUp`）：
    /// - 目标 Workspace 与当前 Run 绑定不一致时返回 `RequiresChoice`（绝不篡改在途绑定）；
    /// - 满盘／损坏停写保护态直接拒绝；
    /// - 复核附件快照、绑定单次门控决定，并在本 Run 的 `RunRuleTracker` 上两阶段预留命中规则；
    /// - 发送失败时立刻转 `unconsumed` 并退还预留规则预算。
    pub fn submit_followup(
        &self,
        submission: &FollowUpSubmission,
    ) -> Result<FollowUpAcceptance, String> {
        let input = self.validate_followup_input(submission)?;
        let content = followup_content(submission, input, &self.redactor());
        let receipt = CommandReceipt {
            scope: FOLLOW_UP,
            key: &submission.idempotency_key,
            content_sha256: &content,
        };
        if let Some(earlier) = self.followup_receipted(&receipt)? {
            return Ok(earlier);
        }
        self.storage_full.preflight_app_data()?;
        if let Some(reason) = self.execution_gate.blocking_reason() {
            return Err(reason);
        }
        let _admission = self.supervisors.lifecycle.enter()?;
        let (run_workspace_id, run_rules) = self.live_followup_target(&submission.run_id)?;
        if submission.workspace_id != run_workspace_id {
            return Ok(workspace_choice_reply(
                run_workspace_id,
                &submission.workspace_id,
            ));
        }
        self.persist_and_dispatch_followup(
            submission,
            input,
            &run_workspace_id,
            &run_rules,
            &receipt,
        )
    }

    fn validate_followup_input<'a>(
        &self,
        submission: &'a FollowUpSubmission,
    ) -> Result<&'a str, String> {
        if self.store()?.is_corrupt_halted() {
            return Err(crate::store::STORE_CORRUPT_WRITE_HALT_MSG.to_owned());
        }
        let input = submission.input.trim();
        if input.is_empty() {
            return Err("追问输入为空".into());
        }
        let key = &submission.idempotency_key;
        if key.is_empty() || key.len() > MAX_IDEMPOTENCY_KEY {
            return Err("追问缺少有效的幂等键".into());
        }
        Ok(input)
    }

    fn live_followup_target(
        &self,
        run_id: &str,
    ) -> Result<
        (
            String,
            std::sync::Arc<crate::instructions::rules::RunRuleTracker>,
        ),
        String,
    > {
        let live = unpoisoned(&self.live);
        let Some(run) = live.get(run_id) else {
            return Err("目标 Run 已结束或不在运行中，请直接作为新 Run 发送".into());
        };
        Ok((run.workspace_id.clone(), run.rules.clone()))
    }

    fn persist_and_dispatch_followup(
        &self,
        submission: &FollowUpSubmission,
        input: &str,
        run_workspace_id: &str,
        run_rules: &std::sync::Arc<crate::instructions::rules::RunRuleTracker>,
        receipt: &CommandReceipt<'_>,
    ) -> Result<FollowUpAcceptance, String> {
        let target = self.workspace_usable(run_workspace_id)?;
        self.preflight_run_volumes(Path::new(&target.root))?;
        let followup_id = uuid::Uuid::now_v7().to_string();
        let redactor = self.redactor();
        let prepared = turn_context::prepare_followup_in_project(
            turn_context::TargetContext {
                workspace_id: Some(&target.id),
                root: Path::new(&target.root),
                instructions_disabled: target.instructions_disabled,
                global_instructions: None,
                file_overrides: None,
                siblings: &target.siblings,
                known_secrets: Some(self.sources.known_secrets()),
            },
            &followup_id,
            input,
            &submission.attachments,
            run_rules,
            &redactor,
            &self.blobs,
        )?;
        let reservation_key = format!("followup:{followup_id}");
        let view = match self.record_followup_turn(
            submission,
            &followup_id,
            &redactor.redact(input),
            &prepared,
            receipt,
            run_rules,
            &reservation_key,
        )? {
            FollowUpStored::Created(view) => view,
            FollowUpStored::Replayed(reply) => return Ok(reply),
        };
        self.send_followup_frame(
            &submission.run_id,
            &followup_id,
            view,
            prepared,
            run_rules,
            &reservation_key,
        )
    }

    #[allow(clippy::too_many_arguments)]
    fn record_followup_turn(
        &self,
        submission: &FollowUpSubmission,
        followup_id: &str,
        redacted_input: &str,
        prepared: &turn_context::PreparedFollowUp,
        receipt: &CommandReceipt<'_>,
        run_rules: &crate::instructions::rules::RunRuleTracker,
        reservation_key: &str,
    ) -> Result<FollowUpStored, String> {
        let turn_input = TurnInput {
            task: None,
            prompt: Some(&prepared.prompt),
            context: &prepared.records,
            gate_decision: submission.gate_decision.as_deref(),
        };
        let stored = self.store()?.record_followup_once(
            NewFollowUp {
                followup_id,
                run_id: &submission.run_id,
                input: redacted_input,
            },
            &turn_input,
            receipt,
        );
        match stored {
            Ok(view) => Ok(FollowUpStored::Created(view)),
            Err(FollowUpStoreError::KeyTaken) => {
                run_rules.settle(reservation_key, false);
                let reply = self
                    .followup_receipted(receipt)?
                    .ok_or_else(|| "追问幂等键已被占用，但读不到原记录".to_owned())?;
                Ok(FollowUpStored::Replayed(reply))
            }
            Err(err) => {
                run_rules.settle(reservation_key, false);
                Err(followup_store_error(err))
            }
        }
    }

    fn send_followup_frame(
        &self,
        run_id: &str,
        followup_id: &str,
        view: durio_protocol::app::RunFollowUpView,
        prepared: turn_context::PreparedFollowUp,
        run_rules: &crate::instructions::rules::RunRuleTracker,
        reservation_key: &str,
    ) -> Result<FollowUpAcceptance, String> {
        let frame = HostFrame::FollowUp {
            run_id: run_id.to_owned(),
            followup_id: followup_id.to_owned(),
            turn_id: view.turn_id.clone(),
            input: prepared.wire_input,
            attachments: prepared.wire_attachments,
            rules: prepared.wire_rules,
        };
        if let Err(reason) = self.gateway.send(frame) {
            self.fail_unconsumed_followup(run_id, followup_id, run_rules, reservation_key, &reason);
            return Err(format!("无法向 Gateway 发送追问：{reason}"));
        }
        if !unpoisoned(&self.live).contains_key(run_id) {
            self.fail_unconsumed_followup(
                run_id,
                followup_id,
                run_rules,
                reservation_key,
                "Run 在追问送达前已结束",
            );
        } else {
            self.changed(run_id);
        }
        let latest = self
            .store()?
            .followup_view(followup_id)
            .map_err(|e| format!("读取追问状态失败：{e}"))?
            .unwrap_or(view);
        Ok(FollowUpAcceptance::Accepted {
            followup: latest,
            replayed: false,
        })
    }

    fn fail_unconsumed_followup(
        &self,
        run_id: &str,
        followup_id: &str,
        run_rules: &crate::instructions::rules::RunRuleTracker,
        reservation_key: &str,
        reason: &str,
    ) {
        run_rules.settle(reservation_key, false);
        let _ = self.store().and_then(|mut s| {
            s.mark_followup_unconsumed(followup_id, reason)
                .map_err(|e| e.to_string())
        });
        self.changed(run_id);
    }

    fn followup_receipted(
        &self,
        receipt: &CommandReceipt<'_>,
    ) -> Result<Option<FollowUpAcceptance>, String> {
        let found = self
            .store()?
            .receipted(receipt)
            .map_err(|e| format!("读取追问回执失败：{e}"))?;
        Ok(match found {
            None => None,
            Some(Receipted::Same(followup_id)) => {
                let view = self
                    .store()?
                    .followup_view(&followup_id)
                    .map_err(|e| format!("读取原追问失败：{e}"))?;
                Some(match view {
                    Some(followup) => FollowUpAcceptance::Accepted {
                        followup,
                        replayed: true,
                    },
                    None => FollowUpAcceptance::Erased { followup_id },
                })
            }
            Some(Receipted::Conflict(followup_id)) => {
                Some(FollowUpAcceptance::Conflict { followup_id })
            }
        })
    }

    pub(super) fn on_followup_queued(&self, run_id: &str, followup_id: &str) {
        self.write(run_id, |store| {
            store
                .mark_followup_waiting_boundary(followup_id)
                .map(|_| ())
        });
        self.changed(run_id);
    }

    /// Gateway 确认 Pi 已实际采纳该追问 Turn（`message_start`）：
    /// 必须在 `sequence()` 发送 `RunEventsAcked` 之前落盘；若落盘失败，触发 `event_fault` 停止 ACK，
    /// 从而阻塞 Gateway `prepareRequest` 发出下一次 Relay 请求，防止后续步骤归因错误（票 173）。
    pub(super) fn on_followup_adopted(
        &self,
        run_id: &str,
        followup_id: &str,
        turn_id: &str,
        event_seq: u64,
    ) {
        let persisted = self.store().and_then(|mut store| {
            store
                .mark_followup_adopted(followup_id, event_seq)
                .map_err(|e| {
                    store.observe_sqlite_error(&e, "追问采纳落盘失败");
                    format!("追问 {followup_id} 采纳状态写入核心库失败：{e}")
                })
        });
        if let Err(detail) = persisted {
            self.event_fault(run_id, &detail);
            return;
        }
        self.settle_followup_rules(run_id, followup_id, turn_id, true);
        self.changed(run_id);
    }

    pub(super) fn on_followup_unconsumed(&self, run_id: &str, followup_id: &str, reason: &str) {
        self.settle_followup_rules(run_id, followup_id, "", false);
        let redactor = self.redactor_for(run_id);
        let safe = redactor.redact(reason);
        self.write(run_id, |store| {
            store
                .mark_followup_unconsumed(followup_id, &safe)
                .map(|_| ())
        });
        self.changed(run_id);
    }

    pub(super) fn on_followup_unsupported(&self, run_id: &str, followup_id: &str, detail: &str) {
        self.settle_followup_rules(run_id, followup_id, "", false);
        let redactor = self.redactor_for(run_id);
        let safe = redactor.redact(detail);
        self.write(run_id, |store| {
            store
                .mark_followup_unsupported(followup_id, &safe)
                .map(|_| ())
        });
        self.changed(run_id);
    }

    fn settle_followup_rules(
        &self,
        run_id: &str,
        followup_id: &str,
        turn_id: &str,
        delivered: bool,
    ) {
        let rules = unpoisoned(&self.live)
            .get(run_id)
            .map(|run| run.rules.clone());
        let Some(rules) = rules else {
            return;
        };
        let reservation_key = format!("followup:{followup_id}");
        let settled = rules.settle(&reservation_key, delivered);
        if !delivered || settled.is_empty() || turn_id.is_empty() {
            return;
        }
        let records = match settled.save_blobs(&self.blobs) {
            Ok(records) => records,
            Err(detail) => {
                self.record_gap(run_id, &detail);
                return;
            }
        };
        let written = self.store().and_then(|mut store| {
            store
                .append_turn_rule_context(run_id, turn_id, &records)
                .map_err(|e| format!("追问规则上下文写入核心库失败：{e}"))
        });
        if let Err(detail) = written {
            self.record_gap(run_id, &detail);
        }
    }

    /// Run 终结时（含正常结束、停止、失败或 Gateway 断开）将仍停留于 `queued`/`accepted_waiting_boundary`
    /// 的追问收束为 `unconsumed`，避免前端永久停留等待态。
    pub(super) fn finalize_pending_followups(&self, run_id: &str, status: &RunStatus) {
        let reason = match status {
            RunStatus::Aborted { .. } => "Run 已中止，未采纳排队中的追问",
            RunStatus::Failed { .. } => "Run 已失败，未采纳排队中的追问",
            _ => "Run 已结束，未采纳排队中的追问",
        };
        self.write(run_id, |store| {
            store
                .finish_pending_followups_for_run(run_id, reason)
                .map(|_| ())
        });
    }

    /// 按可选 `turn_id` 读取某条 Run（初始 Turn 或追问 Turn）的上下文快照内容（票 60、票 173）。
    pub fn context_content_for_turn(
        &self,
        run_id: &str,
        turn_id: Option<&str>,
        ordinal: i64,
    ) -> Result<Option<String>, String> {
        let detail = self.run_detail(run_id)?.ok_or("Run 不存在")?;
        let context = match turn_id {
            None => detail.turn.context.unwrap_or_default(),
            Some(tid) if tid == detail.turn.id => detail.turn.context.unwrap_or_default(),
            Some(tid) => detail
                .followups
                .into_iter()
                .find(|f| f.turn_id == tid)
                .and_then(|f| f.turn.context)
                .ok_or("该 Run 不存在指定的追问 Turn")?,
        };
        let item = context
            .into_iter()
            .find(|item| item.ordinal == ordinal)
            .ok_or("没有这项上下文记录")?;
        let ContextState::Sent { snapshot, .. } = item.state else {
            return Err("这项上下文没有交给模型的内容".into());
        };
        match self.blobs.get_verified(&snapshot) {
            Ok(bytes) => Ok(Some(String::from_utf8_lossy(&bytes).into_owned())),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
            Err(e) => Err(format!("上下文快照读取失败（Blob {snapshot}）：{e}")),
        }
    }
}

fn followup_store_error(err: FollowUpStoreError) -> String {
    match err {
        FollowUpStoreError::UnknownRun => "目标 Run 不存在".into(),
        FollowUpStoreError::RunEnded => "目标 Run 已结束，不能再注入追问".into(),
        FollowUpStoreError::GateDecision => "未保存门控决定已失效，请重新确认后再发送".into(),
        FollowUpStoreError::KeyTaken => "追问幂等键已占用".into(),
        FollowUpStoreError::Store(e) => format!("追问落库失败：{e}"),
    }
}
