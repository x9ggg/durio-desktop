//! Actual RunManager task ownership through final shutdown, including children spawned by parents.
use std::sync::Mutex;
use std::time::Duration;

use futures_util::FutureExt;
use tokio::task::{AbortHandle, JoinHandle};

use crate::shared::unpoisoned;

#[derive(Default)]
pub(super) struct Completion {
    state: Mutex<Tasks>,
}

#[derive(Default)]
struct Tasks {
    closing: bool,
    forcing: bool,
    waiting: Vec<Task>,
    problems: Vec<String>,
}

struct Task {
    label: &'static str,
    handle: JoinHandle<()>,
    observation: bool,
    #[cfg(test)]
    probe: Option<std::sync::Arc<crate::test_support::ExitTaskState>>,
}

impl Task {
    fn completed(&mut self) -> Option<Result<(), String>> {
        #[cfg(test)]
        if let Some(probe) = &self.probe {
            return probe.wait_borrowed(&mut self.handle).now_or_never();
        }
        (&mut self.handle)
            .now_or_never()
            .map(|result| match result {
                Ok(()) => Ok(()),
                Err(error) if self.observation && error.is_cancelled() => Ok(()),
                Err(error) => Err(error.to_string()),
            })
    }
}

impl Tasks {
    fn reap(&mut self) {
        let problems = &mut self.problems;
        self.waiting.retain_mut(|task| {
            let Some(result) = task.completed() else {
                return true;
            };
            problems.extend(
                result
                    .err()
                    .map(|error| format!("{}没有完成：{error}", task.label)),
            );
            false
        });
    }
}

impl Completion {
    pub(super) fn record_problem(&self, problem: String) {
        unpoisoned(&self.state).problems.push(problem);
    }

    pub(super) fn keep(
        &self,
        label: &'static str,
        handle: JoinHandle<()>,
        observation: bool,
    ) -> AbortHandle {
        self.push(
            label,
            handle,
            observation,
            #[cfg(test)]
            None,
        )
    }

    #[cfg(test)]
    pub(super) fn keep_probed(
        &self,
        label: &'static str,
        handle: JoinHandle<()>,
        probe: Option<std::sync::Arc<crate::test_support::ExitTaskState>>,
    ) {
        if let Some(probe) = &probe {
            probe.register(&handle);
        }
        self.push(label, handle, false, probe);
    }

    fn push(
        &self,
        label: &'static str,
        handle: JoinHandle<()>,
        observation: bool,
        #[cfg(test)] probe: Option<std::sync::Arc<crate::test_support::ExitTaskState>>,
    ) -> AbortHandle {
        let abort = handle.abort_handle();
        let mut state = unpoisoned(&self.state);
        state.reap();
        if state.forcing || (state.closing && observation) {
            handle.abort();
        }
        state.waiting.push(Task {
            label,
            handle,
            observation,
            #[cfg(test)]
            probe,
        });
        abort
    }

    pub(super) async fn close(&self) -> Vec<String> {
        {
            let mut state = unpoisoned(&self.state);
            state.closing = true;
            for task in &state.waiting {
                if task.observation {
                    task.handle.abort();
                }
            }
        }
        let deadline = tokio::time::Instant::now()
            + crate::supervisor::STOP_GRACE
            + crate::supervisor::KILL_WAIT
            + Duration::from_secs(1);
        loop {
            let (pending, mut problems) = {
                let mut state = unpoisoned(&self.state);
                state.reap();
                let pending: Vec<_> = state.waiting.iter().map(|task| task.label).collect();
                (pending, state.problems.clone())
            };
            if pending.is_empty() || tokio::time::Instant::now() >= deadline {
                problems.extend(pending.into_iter().map(|label| format!("仍在等待{label}")));
                return problems;
            }
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    }

    pub(super) fn abandon_pending(&self) -> Vec<String> {
        let mut state = unpoisoned(&self.state);
        state.forcing = true;
        state.reap();
        let mut problems = state.problems.clone();
        for task in &state.waiting {
            task.handle.abort();
            problems.push(format!("{}退出前结果未确认，已请求取消", task.label));
        }
        problems
    }
}
