//! 暂停与明确继续（票 58、票 10「暂停、停止与控制范围」「继续、重连、重建和重试」）。
//!
//! - 暂停受理（核心库提交）即在派发锁内生效：之后宿主不开启新步骤——不交出命令、不把已记下的结果交还 Provider
//!   （交还即开启下一次模型调用）。判定只在 [`RunManager::pause_holds`]，与停止判定 [`RunManager::halted`] 分开：
//!   暂停不是停止，等审批的操作不因暂停过时；Run 停止、出现缺口或结束时暂停不再扣住任何东西。
//! - 扣住的位置：审批批准之后、取得写入归属之前（[`RunManager::until_resumed`]）；派发点（暂停在那之后才生效时）；
//!   结果交还之前。在途的命令照常跑完、结果照常记下；在途的模型调用照常收完。
//! - 已暂停（到达可继续边界）的判定见 [`RunManager::at_boundary`]：Provider 正等宿主答复本 Run 的工具调用，它们都停在
//!   边界上（[`Parked`]：等审批、等继续、结果等交还）。确认前显示正在暂停。
//! - 继续须用户明确操作，并指明继续哪一次暂停（迟到的继续不会解除之后的另一次暂停）；暂停经幂等键受理（重复的暂停
//!   不再生效）。继续前核对 Run 仍在执行且没有缺口（否则答复需要重建，不另建 Run、不重放动作），再核对隔离与工具链、
//!   Workspace 目录（不通过则暂停保持）；之后交出的命令照常在派发前重新形成并核对有效授权。暂停期间的批准只更新审批。

use std::collections::HashMap;
use std::sync::Arc;

use durio_protocol::app::{RunControlAnswer, RunControlKind, RunControlOutcome};

use super::{MAX_IDEMPOTENCY_KEY, RunManager, ToolKey, ToolLife, sha256_hex};
use crate::shared::unpoisoned;
use crate::store::{CommandReceipt, PauseEnd, Receipted};

/// 暂停命令在回执里的作用范围。
const PAUSE_RUN: &str = "pauseRun";

/// ToolCall 停在可继续边界期间（等审批、等继续、结果等交还）持有；丢弃即离开边界。
pub(super) struct Parked<'a> {
    manager: &'a RunManager,
    key: &'a ToolKey,
}

impl<'a> Parked<'a> {
    pub(super) fn new(manager: &'a RunManager, key: &'a ToolKey) -> Self {
        manager.set_parked(key, true);
        // 正在暂停的 Run 据此重新判定是否已到达边界。
        manager.wake_tools();
        Self { manager, key }
    }
}

impl Drop for Parked<'_> {
    fn drop(&mut self) {
        self.manager.set_parked(self.key, false);
    }
}

fn read_failed(e: rusqlite::Error) -> String {
    format!("读取暂停记录失败：{e}")
}

/// 此前以该回执受理的暂停：同内容为原暂停（重复），异内容（另一个 Run）不受理；没有时为 None。
fn earlier_pause(
    store: &crate::store::CoreStore,
    receipt: &CommandReceipt<'_>,
) -> Result<Option<(RunControlOutcome, Option<String>)>, String> {
    Ok(match store.receipted(receipt).map_err(read_failed)? {
        Some(Receipted::Same(pause_id)) => Some((RunControlOutcome::Repeated, Some(pause_id))),
        Some(Receipted::Conflict(_)) => {
            let detail = "这个幂等键已用于另一个 Run 的暂停，未受理".to_owned();
            Some((RunControlOutcome::Refused { detail }, None))
        }
        None => None,
    })
}

fn rebuild(why: &str) -> RunControlOutcome {
    RunControlOutcome::NeedsRebuild {
        detail: format!(
            "{why}：原执行不能继续，需要以新 Run 重建（宿主不会自动创建新 Run 或重放动作）"
        ),
    }
}

impl RunManager {
    /// 用户请求暂停该 Run。同一幂等键此前受理过时返回原暂停（不再生效）；该 Run 已有未结束的暂停时也不再生效；
    /// Run 不在执行中（已结束、记录缺口）时不受理。受理在派发锁内提交并生效，之后不会再有新步骤开启。
    pub fn pause_run(
        self: &Arc<Self>,
        run_id: &str,
        idempotency_key: &str,
    ) -> Result<RunControlAnswer, String> {
        if idempotency_key.is_empty() || idempotency_key.len() > MAX_IDEMPOTENCY_KEY {
            return Err("暂停请求缺少有效的幂等键".into());
        }
        let content = sha256_hex(run_id);
        let receipt = CommandReceipt {
            scope: PAUSE_RUN,
            key: idempotency_key,
            content_sha256: &content,
        };
        // 原暂停连同它的 Run 已彻底清除（票 130）：回执仍去重，告知而不再执行。
        let erased = {
            let store = self.store()?;
            match store.receipted(&receipt).map_err(read_failed)? {
                Some(Receipted::Same(pause_id)) => store
                    .pause_record(&pause_id)
                    .map_err(read_failed)?
                    .is_none(),
                _ => false,
            }
        };
        if erased {
            return Err("原操作已彻底清除，未再执行".into());
        }
        let (outcome, pause_id) = self.gate.locked(|| self.try_pause(run_id, &receipt))?;
        match (&outcome, &pause_id) {
            (RunControlOutcome::Applied, Some(pause_id)) => {
                let watch = self
                    .clone()
                    .watch_pause(run_id.to_owned(), pause_id.clone());
                let task = self.runtime.spawn(watch);
                self.keep_work("Run 暂停边界核对", task, true);
            }
            _ => self.log_control(run_id, RunControlKind::Pause, pause_id.as_deref(), &outcome),
        }
        self.answer(run_id, outcome)
    }

    /// 在派发锁内：按回执、Run 是否仍在执行、是否已有未结束的暂停受理一次暂停；生效时同一事务写入暂停、回执与
    /// 控制记录，再登记到派发资格里。返回结果与作用的暂停。
    fn try_pause(
        &self,
        run_id: &str,
        receipt: &CommandReceipt<'_>,
    ) -> Result<(RunControlOutcome, Option<String>), String> {
        let not_running = self.not_running(run_id);
        let mut store = self.store()?;
        if let Some(earlier) = earlier_pause(&store, receipt)? {
            return Ok(earlier);
        }
        if let Some(why) = not_running {
            let detail = format!("{why}，不能暂停");
            return Ok((RunControlOutcome::Refused { detail }, None));
        }
        if let Some(open) = store.open_pause(run_id).map_err(read_failed)? {
            return Ok((RunControlOutcome::Repeated, Some(open)));
        }
        let pause_id = store
            .begin_pause(run_id, receipt)
            .map_err(|e| format!("暂停没能记下，未生效：{e}"))?;
        unpoisoned(&self.gate.pauses).insert(run_id.to_owned(), pause_id.clone());
        Ok((RunControlOutcome::Applied, Some(pause_id)))
    }

    /// 用户明确继续该 Run 的某次暂停。已继续过为重复；原执行已不在（Run 结束、缺口、宿主重启）答复需要重建；
    /// 继续前的核对不通过时暂停保持。生效在派发锁内提交，之后扣住的步骤按原路径继续（派发前仍重新核对授权）。
    pub fn resume_run(&self, run_id: &str, pause_id: &str) -> Result<RunControlAnswer, String> {
        let record = self
            .store()?
            .pause_record(pause_id)
            .map_err(read_failed)?
            .filter(|record| record.run_id == run_id)
            .ok_or("该 Run 没有这次暂停")?;
        let outcome = self.resume_outcome(run_id, pause_id, record.end)?;
        if outcome != RunControlOutcome::Applied {
            self.log_control(run_id, RunControlKind::Resume, Some(pause_id), &outcome);
        }
        self.wake_tools();
        self.answer(run_id, outcome)
    }

    /// 按暂停的结束方式与此刻的核对决定这次继续的结果；生效在派发锁内提交。
    fn resume_outcome(
        &self,
        run_id: &str,
        pause_id: &str,
        end: Option<PauseEnd>,
    ) -> Result<RunControlOutcome, String> {
        Ok(match end {
            Some(PauseEnd::Resumed) => RunControlOutcome::Repeated,
            Some(PauseEnd::RunEnded) => rebuild("Run 已结束"),
            Some(PauseEnd::HostRestarted) => rebuild("宿主已重新启动，原执行已不在"),
            Some(PauseEnd::Stopped) => rebuild("Run 已被用户停止"),
            None => match self.resume_check(run_id) {
                Err(refused) => refused,
                Ok(()) => self.gate.locked(|| self.finish_resume(run_id, pause_id))?,
            },
        })
    }

    /// 继续前的核对：原执行仍在（否则需要重建），隔离与工具链此刻可用、Workspace 目录仍是登记的那一个（否则暂停保持）。
    fn resume_check(&self, run_id: &str) -> Result<(), RunControlOutcome> {
        if let Some(why) = self.not_running(run_id) {
            return Err(rebuild(&why));
        }
        let refuse = |why: String| RunControlOutcome::Refused {
            detail: format!("继续前的核对未通过：{why}；暂停保持"),
        };
        self.execution_basis().map_err(refuse)?;
        let workspace_id = unpoisoned(&self.live)
            .get(run_id)
            .map(|run| run.workspace_id.clone())
            .unwrap_or_default();
        self.workspace_usable(&workspace_id).map_err(refuse)?;
        Ok(())
    }

    /// 在派发锁内：原执行仍在时结束暂停（与这次继续的记录同一事务），再从派发资格里撤掉它。
    fn finish_resume(&self, run_id: &str, pause_id: &str) -> Result<RunControlOutcome, String> {
        if let Some(why) = self.not_running(run_id) {
            return Ok(rebuild(&why));
        }
        let resumed = self
            .store()?
            .resume_pause(pause_id)
            .map_err(|e| format!("继续没能记下，未生效：{e}"))?;
        if !resumed {
            return Ok(RunControlOutcome::Repeated);
        }
        unpoisoned(&self.gate.pauses).remove(run_id);
        Ok(RunControlOutcome::Applied)
    }

    /// Run 不在执行中的原因（用户已停止〔票 59〕、记录缺口、已结束）；仍在执行为 None。调用者持有派发锁时，结论与
    /// 停止互不错过。用户的停止先于缺口报告：停止请求本身记不下来时（缺口），命令仍是因停止而未执行。暂停判定也经
    /// 这里，所以 Run 停止后暂停不再扣住任何东西。
    pub(super) fn not_running(&self, run_id: &str) -> Option<String> {
        if let Some(why) = unpoisoned(&self.gate.stops).get(run_id) {
            return Some(format!("Run 已停止（{why}）"));
        }
        if let Some(gap) = unpoisoned(&self.gate.gaps).get(run_id) {
            return Some(format!("Run 因记录缺口已停止（{gap}）"));
        }
        if !self.is_live(run_id) {
            return Some("Run 已结束".into());
        }
        None
    }

    /// 暂停判定的唯一位置：该 Run 有未结束的暂停且仍在执行时，宿主不开启新步骤（不交出命令、不交还结果）。
    /// 调用者持有派发锁（`tools`），暂停、继续与停止都在这把锁内生效。
    pub(super) fn pause_holds(&self, run_id: &str) -> bool {
        unpoisoned(&self.gate.pauses).contains_key(run_id) && self.not_running(run_id).is_none()
    }

    /// 暂停期间等用户继续，期间停在可继续边界上；ToolCall 不能再继续（Provider 取消、Run 缺口或结束）时返回其原因。
    pub(super) async fn until_resumed(&self, key: &ToolKey) -> Result<(), String> {
        self.while_paused(key, |tools| match self.halted(tools, key) {
            Some(why) => Some(Err(why)),
            None => (!self.pause_holds(&key.0)).then_some(Ok(())),
        })
        .await
    }

    /// 结果已记下：暂停期间不交还 Provider，继续之后（或 Run 不再执行时）才交还；交还前在派发锁内撤掉该 ToolCall
    /// （文件工具还有后续步骤时留着等下一步，票 61），此后 Provider 推进下一步（[`Self::at_boundary`] 据此不再把它算作
    /// 停在边界上）。返回交还前该 ToolCall 是否已收到 Provider 取消。
    pub(super) async fn until_result_may_go(&self, key: &ToolKey) -> bool {
        let (cancelled, unfinished) = self
            .while_paused(key, |tools| {
                (!self.pause_holds(&key.0)).then(|| {
                    let cancelled = tools.get(key).is_some_and(|tool| tool.cancelled);
                    (cancelled, self.hand_back(tools, key))
                })
            })
            .await;
        if let Some((call, why)) = unfinished {
            self.end_file_call(&key.0, call, &why);
        }
        cancelled
    }

    /// 在派发锁内反复核对 `done`，有结论即返回；没有时停在边界上等下一次变化。
    async fn while_paused<T>(
        &self,
        key: &ToolKey,
        mut done: impl FnMut(&mut HashMap<ToolKey, ToolLife>) -> Option<T>,
    ) -> T {
        let mut progress = self.progress.subscribe();
        let mut parked = None;
        loop {
            let settled = done(&mut unpoisoned(&self.gate.tools));
            if let Some(settled) = settled {
                return settled;
            }
            parked.get_or_insert_with(|| Parked::new(self, key));
            // 发送端属于 self，不会关闭。
            let _ = progress.changed().await;
        }
    }

    fn set_parked(&self, key: &ToolKey, parked: bool) {
        if let Some(tool) = unpoisoned(&self.gate.tools).get_mut(key) {
            tool.parked = parked;
        }
    }

    /// 等暂停到达可继续边界并记下；暂停已结束（继续、Run 结束）即退出。
    async fn watch_pause(self: Arc<Self>, run_id: String, pause_id: String) {
        let mut progress = self.progress.subscribe();
        while !self.settle_pause(&run_id, &pause_id) {
            let _ = progress.changed().await;
        }
    }

    /// 测试接缝：驱动实际 watcher 的 Future，核对暂停到达边界或已结束时它会终止；不用计时推断任务退出。
    #[cfg(test)]
    pub(super) fn pause_watcher_for_test(
        self: Arc<Self>,
        run_id: &str,
        pause_id: &str,
    ) -> impl Future<Output = ()> + use<> {
        self.watch_pause(run_id.to_owned(), pause_id.to_owned())
    }

    /// 一次判定：到达边界时记下（只记一次）并通知界面。返回是否不必再等。
    fn settle_pause(&self, run_id: &str, pause_id: &str) -> bool {
        {
            let tools = unpoisoned(&self.gate.tools);
            let current = unpoisoned(&self.gate.pauses)
                .get(run_id)
                .is_some_and(|id| id == pause_id);
            if !current {
                return true;
            }
            if !self.at_boundary(&tools, run_id) {
                return false;
            }
        }
        self.write(run_id, |store| store.mark_paused(pause_id));
        self.changed(run_id);
        true
    }

    /// 已到达可继续边界（持派发锁）：Provider 正等宿主答复本 Run 的工具调用，且它们都停在边界上。Pi 的 Agent Loop
    /// 在等工具结果期间不发模型请求；没有等宿主答复的调用时，Provider 自己还在推进（模型调用在途或其前后）。
    fn at_boundary(&self, tools: &HashMap<ToolKey, ToolLife>, run_id: &str) -> bool {
        let mut calls = tools.iter().filter(|(key, _)| key.0 == run_id).peekable();
        calls.peek().is_some() && calls.all(|(_, tool)| tool.parked)
    }

    /// 记下未在受理事务里写入的控制请求（重复、未生效、需要重建）；写不进核心库只报告，答复照常返回。
    fn log_control(
        &self,
        run_id: &str,
        kind: RunControlKind,
        pause_id: Option<&str>,
        outcome: &RunControlOutcome,
    ) {
        let logged = self.store().and_then(|mut store| {
            store
                .record_control(run_id, kind, pause_id, outcome)
                .map_err(|e| e.to_string())
        });
        if let Err(e) = logged {
            eprintln!("[durio] Run {run_id} 的控制请求没能记下：{e}");
        }
    }

    fn answer(&self, run_id: &str, outcome: RunControlOutcome) -> Result<RunControlAnswer, String> {
        self.changed(run_id);
        Ok(RunControlAnswer {
            outcome,
            run: self.summary(run_id)?,
        })
    }
}
