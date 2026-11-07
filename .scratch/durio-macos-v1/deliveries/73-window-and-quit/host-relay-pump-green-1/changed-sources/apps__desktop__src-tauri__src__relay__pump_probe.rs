//! Observe the real JoinHandle retained by Relay for the selected response.
use std::future::{Future, poll_fn};
use std::pin::Pin;
use std::sync::Weak;

use tokio::sync::oneshot;

use super::*;

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct PumpJoinObservation {
    pub(crate) run_id: String,
    pub(crate) attempt_id: String,
    pub(crate) task_id: tokio::task::Id,
}

#[derive(Debug, Clone)]
pub(crate) struct PumpJoined {
    pub(crate) identity: PumpJoinObservation,
    pub(crate) result: Result<(), String>,
}

pub(super) struct ProbeState {
    selected: Mutex<Option<(String, String)>>,
    completed: Mutex<Option<PumpJoined>>,
    recorded: Mutex<Option<oneshot::Sender<PumpJoinObservation>>>,
    pending: Mutex<Option<oneshot::Sender<PumpJoinObservation>>>,
    blocked: Mutex<Option<oneshot::Receiver<()>>>,
}

pub(crate) struct PumpProbe {
    shared: Weak<Shared>,
    state: Arc<ProbeState>,
    recorded: Mutex<Option<oneshot::Receiver<PumpJoinObservation>>>,
    pending: Mutex<Option<oneshot::Receiver<PumpJoinObservation>>>,
    // Only the test caller owns this sender. Dropping it also opens the gate on panic.
    release: Mutex<Option<oneshot::Sender<()>>>,
}

impl Relay {
    pub(crate) fn hold_next_pump_after_record_for_test(&self) -> PumpProbe {
        let (recorded, after_record) = oneshot::channel();
        let (pending, join_pending) = oneshot::channel();
        let (release, blocked) = oneshot::channel();
        let state = Arc::new(ProbeState {
            selected: Mutex::new(None),
            completed: Mutex::new(None),
            recorded: Mutex::new(Some(recorded)),
            pending: Mutex::new(Some(pending)),
            blocked: Mutex::new(Some(blocked)),
        });
        *unpoisoned(&self.shared.pump_probe) = Some(state.clone());
        PumpProbe {
            shared: Arc::downgrade(&self.shared),
            state,
            recorded: Mutex::new(Some(after_record)),
            pending: Mutex::new(Some(join_pending)),
            release: Mutex::new(Some(release)),
        }
    }
}

impl Shared {
    pub(super) fn next_pump_probe(&self, attempt: &Attempt) -> Option<Arc<ProbeState>> {
        let state = unpoisoned(&self.pump_probe).clone()?;
        let mut selected = unpoisoned(&state.selected);
        if selected.is_some() {
            return None;
        }
        *selected = Some((attempt.run_id.clone(), attempt.id.clone()));
        drop(selected);
        Some(state)
    }

    pub(super) async fn after_pump_record_for_test(&self, attempt: &Attempt) {
        let state = unpoisoned(&self.pump_probe).clone();
        let Some(state) = state else { return };
        let matches = unpoisoned(&state.selected)
            .as_ref()
            .is_some_and(|(run, id)| run == &attempt.run_id && id == &attempt.id);
        if !matches {
            return;
        }
        let sender = unpoisoned(&state.recorded).take();
        if let Some(sender) = sender {
            let _ = sender.send(PumpJoinObservation {
                run_id: attempt.run_id.clone(),
                attempt_id: attempt.id.clone(),
                task_id: tokio::task::id(),
            });
        }
        let blocked = unpoisoned(&state.blocked).take();
        if let Some(blocked) = blocked {
            let _ = blocked.await;
        }
    }
}

impl ProbeState {
    pub(super) fn identity(&self, task_id: tokio::task::Id) -> PumpJoinObservation {
        let (run_id, attempt_id) = unpoisoned(&self.selected)
            .clone()
            .expect("probe selected before actual spawn");
        PumpJoinObservation {
            run_id,
            attempt_id,
            task_id,
        }
    }

    /// Observe Pending only when the actual JoinHandle is polled by the waiter.
    pub(super) async fn wait_actual(&self, mut task: JoinHandle<()>) -> Result<(), JoinError> {
        let identity = self.identity(task.id());
        let result = poll_fn(|cx| {
            let result = Pin::new(&mut task).poll(cx);
            if result.is_pending() {
                let observer = unpoisoned(&self.pending).take();
                if let Some(observer) = observer {
                    let _ = observer.send(identity.clone());
                }
            }
            result
        })
        .await;
        self.record_completion(identity, &result);
        result
    }

    pub(super) fn record_completion(
        &self,
        identity: PumpJoinObservation,
        result: &Result<(), JoinError>,
    ) {
        *unpoisoned(&self.completed) = Some(PumpJoined {
            identity,
            result: result.as_ref().map(|_| ()).map_err(ToString::to_string),
        });
    }
}

impl PumpProbe {
    pub(crate) async fn after_record(
        &self,
    ) -> Result<PumpJoinObservation, oneshot::error::RecvError> {
        let recorded = unpoisoned(&self.recorded)
            .take()
            .expect("one actual after-record observation");
        recorded.await
    }

    pub(crate) async fn first_actual_join_pending(
        &self,
    ) -> Result<PumpJoinObservation, oneshot::error::RecvError> {
        let pending = unpoisoned(&self.pending)
            .take()
            .expect("one actual Join Pending observation");
        pending.await
    }

    pub(crate) fn retained_join_snapshot(&self) -> Option<(PumpJoinObservation, bool)> {
        let shared = self.shared.upgrade()?;
        let pumps = unpoisoned(&shared.pumps);
        let task = pumps.waiting.iter().find(|task| self.observes(task))?;
        Some((
            self.state.identity(task.handle.id()),
            task.handle.is_finished(),
        ))
    }

    fn observes(&self, task: &PumpTask) -> bool {
        task.probe
            .as_ref()
            .is_some_and(|probe| Arc::ptr_eq(probe, &self.state))
    }

    pub(crate) fn release(&self) -> bool {
        unpoisoned(&self.release)
            .take()
            .is_some_and(|release| release.send(()).is_ok())
    }

    /// If shutdown left the selected handle in Relay, join it during fixture cleanup.
    pub(crate) async fn join_for_cleanup_after_release(&self) -> Option<PumpJoined> {
        let task = self.shared.upgrade().and_then(|shared| {
            let mut pumps = unpoisoned(&shared.pumps);
            let index = pumps.waiting.iter().position(|task| self.observes(task))?;
            Some(pumps.waiting.swap_remove(index))
        });
        if let Some(task) = task {
            let _ = task.join().await;
        }
        unpoisoned(&self.state.completed).clone()
    }
}
