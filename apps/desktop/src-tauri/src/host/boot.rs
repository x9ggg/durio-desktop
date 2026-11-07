//! 启动阶段由宿主发布。WebView 可以边等待边显示进度，主线程继续处理窗口事件。

use durio_protocol::app::{StartupPhase, StartupProgress, StartupReport};
use tokio::sync::watch;

#[derive(Clone)]
pub(crate) struct Boot(watch::Sender<StartupProgress>);

impl Boot {
    pub fn new() -> Self {
        Self(
            watch::channel(StartupProgress::Running {
                step: StartupPhase::Data,
            })
            .0,
        )
    }

    pub fn step(&self, step: StartupPhase) {
        self.0.send_replace(StartupProgress::Running { step });
    }

    pub fn finish(&self, report: StartupReport) {
        self.0.send_replace(StartupProgress::Finished {
            report: Box::new(report),
        });
    }

    pub fn fail(&self, detail: String) {
        self.0.send_replace(StartupProgress::Failed { detail });
    }

    pub async fn after(&self, previous: Option<StartupPhase>) -> StartupProgress {
        self.wait_for(
            |state| !matches!(state, StartupProgress::Running { step } if Some(*step) == previous),
        )
        .await
    }

    pub async fn settled(&self) -> StartupProgress {
        self.wait_for(|state| !matches!(state, StartupProgress::Running { .. }))
            .await
    }

    async fn wait_for(&self, ready: impl FnMut(&StartupProgress) -> bool) -> StartupProgress {
        let mut updates = self.0.subscribe();
        updates
            .wait_for(ready)
            .await
            .expect("Boot still owns its sender")
            .clone()
    }
}
