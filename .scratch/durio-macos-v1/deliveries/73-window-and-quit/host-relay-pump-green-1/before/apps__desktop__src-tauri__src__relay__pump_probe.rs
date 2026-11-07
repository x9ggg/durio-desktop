//! One actual pump task: cfg-only retention for cleanup, never a production shutdown wait.
use std::future::{Future, poll_fn};
use std::pin::Pin;
use std::sync::atomic::{AtomicBool, Ordering};

use tokio::sync::{oneshot, watch};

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

struct Retained {
    identity: PumpJoinObservation,
    task: JoinHandle<()>,
}

pub(super) struct ProbeState {
    selected: Mutex<Option<(String, String)>>,
    task: Mutex<Option<Retained>>,
    claimed: AtomicBool,
    completed: watch::Sender<Option<PumpJoined>>,
    recorded: Mutex<Option<oneshot::Sender<PumpJoinObservation>>>,
    pending: Mutex<Option<oneshot::Sender<PumpJoinObservation>>>,
    blocked: Mutex<Option<oneshot::Receiver<()>>>,
}

pub(crate) struct PumpProbe {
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
            task: Mutex::new(None),
            claimed: AtomicBool::new(false),
            completed: watch::channel(None).0,
            recorded: Mutex::new(Some(recorded)),
            pending: Mutex::new(Some(pending)),
            blocked: Mutex::new(Some(blocked)),
        });
        *unpoisoned(&self.shared.pump_probe) = Some(state.clone());
        PumpProbe {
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
    pub(super) fn retain(&self, task: JoinHandle<()>) {
        let (run_id, attempt_id) = unpoisoned(&self.selected)
            .clone()
            .expect("probe selected before actual spawn");
        let identity = PumpJoinObservation {
            run_id,
            attempt_id,
            task_id: task.id(),
        };
        *unpoisoned(&self.task) = Some(Retained { identity, task });
    }

    /// This future must itself be awaited. There is no notification before actual Join::poll.
    async fn wait_actual(&self, mut owned: Retained) -> PumpJoined {
        let result = poll_fn(|cx| {
            let result = Pin::new(&mut owned.task).poll(cx);
            if result.is_pending() {
                let observer = unpoisoned(&self.pending).take();
                if let Some(observer) = observer {
                    let _ = observer.send(owned.identity.clone());
                }
            }
            result
        })
        .await;
        let joined = PumpJoined {
            identity: owned.identity,
            result: result.map_err(|error| error.to_string()),
        };
        self.completed.send_replace(Some(joined.clone()));
        joined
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
        unpoisoned(&self.state.task)
            .as_ref()
            .map(|owned| (owned.identity.clone(), owned.task.is_finished()))
    }

    pub(crate) fn release(&self) -> bool {
        unpoisoned(&self.release)
            .take()
            .is_some_and(|release| release.send(()).is_ok())
    }

    /// Called only after the test has sealed its shutdown-vs-Pending observation and released.
    pub(crate) async fn join_for_cleanup_after_release(&self) -> Option<PumpJoined> {
        let owned = unpoisoned(&self.state.task).take();
        if let Some(owned) = owned {
            self.state.claimed.store(true, Ordering::SeqCst);
            return Some(self.state.wait_actual(owned).await);
        }
        let mut completed = self.state.completed.subscribe();
        if let Some(joined) = completed.borrow().clone() {
            return Some(joined);
        }
        if !self.state.claimed.load(Ordering::SeqCst) {
            return None; // setup failed before a concrete task was registered; no fictitious wait
        }
        completed
            .wait_for(|result| result.is_some())
            .await
            .ok()
            .and_then(|joined| joined.clone())
    }
}
