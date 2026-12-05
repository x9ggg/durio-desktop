//! 最终提交由 Host 拥有，调用者离开不影响实际收束、记录和发布。
use durio_protocol::lifecycle::{QuitDiscard, QuitPhase, QuitView};
use futures_util::FutureExt;
use futures_util::future::{BoxFuture, Shared};

use super::*;
use crate::shared::unpoisoned;

pub(super) type Completion = Shared<BoxFuture<'static, ShutdownReport>>;

struct Commit {
    view: QuitView,
    force: bool,
    discards: Vec<QuitDiscard>,
}

impl Host {
    pub(crate) async fn final_quit(
        &self,
        id: &str,
        force: bool,
        discards: &[QuitDiscard],
    ) -> Result<QuitView, String> {
        #[cfg(test)]
        {
            let gate = unpoisoned(&self.quit_before_commit).take();
            pass_gate(gate).await;
        }
        let (view, started) = self.lifecycle.begin_final(id, force, |view| {
            self.shutdown_task(Some(Commit {
                view,
                force,
                discards: discards.to_vec(),
            }))
        })?;
        let task = match started {
            Some(task) => Some(task),
            None if view.phase == QuitPhase::Committing => self.registered_shutdown(),
            None => return Ok(view),
        };
        task.ok_or("找不到本次已登记的退出结果")?.await;
        Ok(self.lifecycle.view())
    }

    pub(crate) async fn shutdown(&self) -> ShutdownReport {
        self.shutdown_task(None).await
    }

    fn registered_shutdown(&self) -> Option<Completion> {
        unpoisoned(&self.shutdown_result).clone()
    }

    pub(super) fn has_shutdown_started(&self) -> bool {
        unpoisoned(&self.shutdown_result).is_some()
    }

    /// 与 Lifecycle 的不可取消门禁同步登记；锁外共享真实 Join 的唯一结果。
    fn shutdown_task(&self, commit: Option<Commit>) -> Completion {
        let mut memo = unpoisoned(&self.shutdown_result);
        if commit.is_none()
            && let Some(task) = &*memo
        {
            return task.clone();
        }
        let task = self.start_shutdown(memo.clone(), commit);
        let waiting = async move {
            task.await.unwrap_or_else(|error| ShutdownReport {
                problems: vec![format!("宿主收束任务没有完成：{error}")],
                ..ShutdownReport::default()
            })
        }
        .boxed()
        .shared();
        *memo = Some(waiting.clone());
        waiting
    }

    fn start_shutdown(
        &self,
        prior: Option<Completion>,
        commit: Option<Commit>,
    ) -> tokio::task::JoinHandle<ShutdownReport> {
        #[cfg(target_os = "macos")]
        crate::native_power::begin_shutdown();
        self.maintenance.abort();
        self.runs.cancel_wake_reconcile();
        let gateway = self.gateway.clone();
        let runs = self.runs.clone();
        let terminals = self.terminals.clone();
        let git_panel = self.git_panel.clone();
        let clone = self.clone.clone();
        let area = self.area.clone();
        let buffers = self.buffers.clone();
        let corruption = self.corruption.clone();
        let quarantine = self.quarantine.clone();
        let lifecycle = self.lifecycle.clone();
        let force = commit.as_ref().is_some_and(|commit| commit.force);
        #[cfg(test)]
        let before = unpoisoned(&self.shutdown_before_take).take();
        #[cfg(test)]
        let after = unpoisoned(&self.shutdown_after_take).take();
        tokio::spawn(async move {
            let work = async {
                let mut report = if let Some(prior) = prior {
                    let mut report = prior.await;
                    if force {
                        abandon_remaining(&runs, &terminals, &clone, &mut report).await;
                    }
                    report
                } else {
                    #[cfg(test)]
                    pass_gate(before).await;
                    let gateway = unpoisoned(&gateway).take();
                    #[cfg(test)]
                    pass_gate(after).await;
                    collect(gateway, &runs, &terminals, &git_panel, &clone, force).await
                };
                persist_exit(
                    &area,
                    &buffers,
                    &corruption,
                    &quarantine,
                    commit.as_ref(),
                    &mut report,
                );
                report
            };
            let report = std::panic::AssertUnwindSafe(work)
                .catch_unwind()
                .await
                .unwrap_or_else(|_| ShutdownReport {
                    problems: vec!["宿主收束任务异常结束，结果尚未确认".into()],
                    ..ShutdownReport::default()
                });
            if let Some(commit) = commit {
                let id = commit.view.id.as_deref().expect("提交已验证退出身份");
                lifecycle.complete_final(id, force, report.problems.clone());
            }
            report
        })
    }

    #[cfg(test)]
    pub(crate) fn after_final_marker_for_test(&self, observe: impl FnOnce() + Send + 'static) {
        self.area.after_final_marker_for_test(observe);
    }

    #[cfg(test)]
    pub(crate) fn hold_shutdown_after_take_for_test(&self) -> TestGateControl {
        hold_gate(&self.shutdown_after_take)
    }

    #[cfg(test)]
    pub(crate) fn hold_final_before_gateway_take_for_test(&self) -> TestGateControl {
        hold_gate(&self.shutdown_before_take)
    }

    #[cfg(test)]
    pub(crate) fn hold_before_final_commit_for_test(&self) -> TestGateControl {
        hold_gate(&self.quit_before_commit)
    }

    #[cfg(test)]
    pub(crate) async fn wait_registered_shutdown_for_test(&self) -> Option<ShutdownReport> {
        Some(self.registered_shutdown()?.await)
    }
}

async fn collect(
    gateway: Option<Gateway>,
    runs: &RunManager,
    terminals: &Terminals,
    git_panel: &GitPanel,
    clone: &CloneService,
    force: bool,
) -> ShutdownReport {
    let mut report = ShutdownReport::default();
    if let Some(gateway) = gateway {
        report.gateway = gateway.shutdown().await;
    }
    report.problems.extend(report.gateway.problems());
    runs.close_supervisors();
    let terminals = if force {
        terminals.force_close()
    } else {
        terminals.close().await
    };
    report.problems.extend(terminals);
    report.supervisors = runs.supervisor_completion().await;
    report.problems.extend(report.supervisors.problems());
    report.problems.extend(git_panel.wait_completion().await);
    report.problems.extend(clone.shutdown().await);
    report.problems.extend(runs.relay_completion(force).await);
    report.problems.extend(runs.wait_drive(force).await);
    report.problems.extend(runs.finish_background(force).await);
    report.problems.extend(runs.exit_record_problems());
    report
}

async fn abandon_remaining(
    runs: &RunManager,
    terminals: &Terminals,
    clone: &CloneService,
    report: &mut ShutdownReport,
) {
    report.problems.extend(terminals.force_close());
    report.problems.extend(clone.shutdown().await);
    report.problems.extend(runs.abandon_relay());
    report.problems.extend(runs.wait_drive(true).await);
    report.problems.extend(runs.finish_background(true).await);
}

fn record_shutdown(area: &AppDataArea, commit: Option<&Commit>, report: &mut ShutdownReport) {
    let force = commit.is_some_and(|commit| commit.force);
    if let Some(commit) = commit {
        for problem in &commit.view.problems {
            if !report.problems.contains(problem) {
                report.problems.push(problem.clone());
            }
        }
    }
    let record = serde_json::json!({
        "at": crate::shared::now_millis(),
        "event": "shutdown",
        "quit": commit.map(|commit| &commit.view),
        "forced": force,
        "gateway": format!("{:?}", report.gateway),
        "supervisors": format!("{:?}", report.supervisors),
        "problems": report.problems,
    });
    if let Err(problem) = append_host_log(area, record) {
        report.problems.push(problem);
    }
}

fn persist_exit(
    area: &AppDataArea,
    buffers: &Buffers,
    corruption: &crate::store::StoreCorruptionGate,
    quarantine: &crate::storage_gate::RevocationQuarantine,
    commit: Option<&Commit>,
    report: &mut ShutdownReport,
) {
    if corruption.is_halted() {
        // 损坏停写态下绝不调用 exit_cleanly() 或写入草稿退出事务，保持 corrupt:<pid> 标记供下次启动进入恢复门禁（票 152）。
        record_shutdown(area, commit, report);
        if let Err(problem) = area.mark_corrupt_exit() {
            report.problems.push(problem);
        }
        return;
    }
    if quarantine.has_unpersisted_entries() {
        report.problems.push(
            "存在尚未耐久写入核心库或账本的撤权隔离项，保留异常退出标记供下次启动强制复核".into(),
        );
    }
    if let Some(forced) = commit.filter(|commit| commit.force) {
        // “仍然退出”仍结束，但不能把未成功丢弃的草稿写成已删除。
        if !forced.discards.is_empty()
            && let Err(problem) = buffers.discard_quit_drafts(&forced.discards, None, || Ok(()))
        {
            report
                .problems
                .push(format!("未成功丢弃退出草稿：{problem}"));
        }
        record_shutdown(area, commit, report);
        return;
    }
    record_shutdown(area, commit, report);
    if report.problems.is_empty()
        && let Err(problem) = finish_orderly_exit(area, buffers, commit)
    {
        report.problems.push(problem);
    }
}

fn finish_orderly_exit(
    area: &AppDataArea,
    buffers: &Buffers,
    commit: Option<&Commit>,
) -> Result<(), String> {
    let Some(commit) = commit.filter(|commit| !commit.discards.is_empty()) else {
        return area.exit_cleanly();
    };
    let id = commit.view.id.as_deref().expect("提交已验证退出身份");
    buffers.discard_quit_drafts(&commit.discards, Some(id), || area.prepare_quit_exit(id))?;
    area.compact_proven_exit();
    Ok(())
}

#[cfg(test)]
pub(super) type TestGate<T = ()> = (
    tokio::sync::oneshot::Sender<T>,
    tokio::sync::oneshot::Receiver<()>,
);
#[cfg(test)]
pub(super) type TestGateControl<T = ()> = (
    tokio::sync::oneshot::Receiver<T>,
    tokio::sync::oneshot::Sender<()>,
);

#[cfg(test)]
pub(super) fn hold_gate<T>(slot: &Mutex<Option<TestGate<T>>>) -> TestGateControl<T> {
    let (entered, observed) = tokio::sync::oneshot::channel();
    let (release, blocked) = tokio::sync::oneshot::channel();
    *unpoisoned(slot) = Some((entered, blocked));
    (observed, release)
}

#[cfg(test)]
async fn pass_gate(gate: Option<TestGate>) {
    if let Some((entered, release)) = gate {
        let _ = entered.send(());
        let _ = release.await;
    }
}
