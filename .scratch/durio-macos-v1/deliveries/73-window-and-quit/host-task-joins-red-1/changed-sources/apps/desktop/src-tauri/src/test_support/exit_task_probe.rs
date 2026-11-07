//! Test-only observation of an actual spawned task and its final return boundary.
//! The probe starts no task and supplies no production wait.
use std::future::{Future, poll_fn};
use std::pin::Pin;
use std::sync::{Arc, Mutex};

use tokio::sync::{oneshot, watch};
use tokio::task::{Id, JoinHandle};

use crate::shared::unpoisoned;

pub(crate) struct ExitTaskState {
    registered: Mutex<Option<Id>>,
    retained: Mutex<Option<JoinHandle<()>>>,
    completed: Mutex<Option<(Id, Result<(), String>)>>,
    reached: watch::Sender<Option<Id>>,
    pending: Mutex<Option<oneshot::Sender<Id>>>,
    blocked: Mutex<Option<oneshot::Receiver<()>>>,
}

impl Default for ExitTaskState {
    fn default() -> Self {
        Self {
            registered: Mutex::new(None),
            retained: Mutex::new(None),
            completed: Mutex::new(None),
            reached: watch::channel(None).0,
            pending: Mutex::new(None),
            blocked: Mutex::new(None),
        }
    }
}

pub(crate) struct ExitTaskProbe {
    state: Arc<ExitTaskState>,
    pending: Mutex<Option<oneshot::Receiver<Id>>>,
    // Only the fixture caller owns this sender. Drop also opens the boundary.
    release: Mutex<Option<oneshot::Sender<()>>>,
}

impl ExitTaskState {
    pub(crate) fn arm(self: &Arc<Self>) -> ExitTaskProbe {
        let (release, blocked) = oneshot::channel();
        let (pending, observer) = oneshot::channel();
        assert!(
            unpoisoned(&self.blocked).is_none(),
            "one return hold per actual task"
        );
        *unpoisoned(&self.blocked) = Some(blocked);
        *unpoisoned(&self.pending) = Some(pending);
        ExitTaskProbe {
            state: self.clone(),
            pending: Mutex::new(Some(observer)),
            release: Mutex::new(Some(release)),
        }
    }

    pub(crate) fn register(&self, task: &JoinHandle<()>) {
        assert!(
            unpoisoned(&self.registered).is_none(),
            "one actual task per probe"
        );
        *unpoisoned(&self.registered) = Some(task.id());
    }

    /// Keep the real handle that the unmodified production entry used to detach.
    /// This owner is used only for RED fixture cleanup, after sealing the observation.
    pub(crate) fn retain_for_cleanup(&self, task: JoinHandle<()>) {
        self.register(&task);
        *unpoisoned(&self.retained) = Some(task);
    }

    pub(crate) async fn before_return(&self) {
        let blocked = unpoisoned(&self.blocked).take();
        if let Some(blocked) = blocked {
            self.reached.send_replace(Some(tokio::task::id()));
            let _ = blocked.await;
        }
    }

    /// Pending is observed only from the actual JoinHandle's poll.
    pub(crate) async fn wait_actual(&self, mut task: JoinHandle<()>) -> Result<(), String> {
        let id = task.id();
        let result = poll_fn(|cx| {
            let result = Pin::new(&mut task).poll(cx);
            if result.is_pending()
                && let Some(observer) = unpoisoned(&self.pending).take()
            {
                let _ = observer.send(id);
            }
            result
        })
        .await
        .map_err(|error| error.to_string());
        *unpoisoned(&self.completed) = Some((id, result.clone()));
        result
    }
}

impl ExitTaskProbe {
    pub(crate) fn selected_task_id(&self) -> Option<Id> {
        *unpoisoned(&self.state.registered)
    }

    /// The watch retains the identity. Canceling a read never consumes the observation.
    pub(crate) async fn reached(&self) -> Id {
        let mut reached = self.state.reached.subscribe();
        let actual = reached
            .wait_for(Option::is_some)
            .await
            .expect("probe state is retained");
        actual.expect("just observed actual task identity")
    }

    pub(crate) async fn first_actual_join_pending(&self) -> Id {
        let pending = unpoisoned(&self.pending)
            .take()
            .expect("one actual Join observer");
        pending
            .await
            .expect("actual selected task remains observable")
    }

    pub(crate) fn release(&self) {
        if let Some(release) = unpoisoned(&self.release).take() {
            let _ = release.send(());
        }
    }

    pub(crate) async fn join_for_cleanup_after_release(&self) -> Option<(Id, Result<(), String>)> {
        let task = unpoisoned(&self.state.retained).take();
        if let Some(task) = task {
            let _ = self.state.wait_actual(task).await;
        }
        unpoisoned(&self.state.completed).clone()
    }
}
