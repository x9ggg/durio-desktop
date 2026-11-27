//! 启动阶段由宿主发布。WebView 可以边等待边显示进度，主线程继续处理窗口事件。

use durio_protocol::app::{MigrationProgress, StartupPhase, StartupProgress, StartupReport};
use tokio::sync::watch;

#[derive(Clone)]
pub(crate) struct Boot {
    progress: watch::Sender<StartupProgress>,
    /// 测试里按顺序记下每一次发布：watch 只保留最新值，等待者会错过很快过去的步骤。
    #[cfg(test)]
    published: std::sync::Arc<std::sync::Mutex<Vec<StartupProgress>>>,
    /// 测试里在发布之后于发布线程上执行，用来模拟一步耗时的迁移：发布者在此期间不让出线程。
    #[cfg(test)]
    after_publish: std::sync::Arc<std::sync::Mutex<Option<PublishHook>>>,
}

#[cfg(test)]
type PublishHook = Box<dyn Fn(&StartupProgress) + Send + Sync>;

impl Boot {
    pub fn new() -> Self {
        Self {
            progress: watch::channel(StartupProgress::Running {
                step: StartupPhase::Data,
                migration: None,
            })
            .0,
            #[cfg(test)]
            published: Default::default(),
            #[cfg(test)]
            after_publish: Default::default(),
        }
    }

    fn publish(&self, progress: StartupProgress) {
        #[cfg(test)]
        crate::shared::unpoisoned(&self.published).push(progress.clone());
        #[cfg(test)]
        let published = progress.clone();
        self.progress.send_replace(progress);
        #[cfg(test)]
        if let Some(hook) = crate::shared::unpoisoned(&self.after_publish).as_ref() {
            hook(&published);
        }
    }

    #[cfg(test)]
    pub fn after_publish(&self, hook: impl Fn(&StartupProgress) + Send + Sync + 'static) {
        *crate::shared::unpoisoned(&self.after_publish) = Some(Box::new(hook));
    }

    #[cfg(test)]
    pub fn published(&self) -> Vec<StartupProgress> {
        crate::shared::unpoisoned(&self.published).clone()
    }

    pub fn step(&self, step: StartupPhase) {
        self.publish(StartupProgress::Running {
            step,
            migration: None,
        });
    }

    /// 核对数据目录阶段里的迁移进度（票 117）。
    pub fn migration(&self, progress: MigrationProgress) {
        self.publish(StartupProgress::Running {
            step: StartupPhase::Data,
            migration: Some(progress),
        });
    }

    pub fn finish(&self, report: StartupReport) {
        self.publish(StartupProgress::Finished {
            report: Box::new(report),
        });
    }

    pub fn fail(&self, detail: String) {
        self.publish(StartupProgress::Failed { detail });
    }

    /// 等到进度与调用者上次看到的不同；没有看过时立即返回当前进度。
    pub async fn after(&self, previous: Option<StartupProgress>) -> StartupProgress {
        self.wait_for(|state| previous.as_ref() != Some(state))
            .await
    }

    pub async fn settled(&self) -> StartupProgress {
        self.wait_for(|state| !matches!(state, StartupProgress::Running { .. }))
            .await
    }

    async fn wait_for(&self, ready: impl FnMut(&StartupProgress) -> bool) -> StartupProgress {
        let mut updates = self.progress.subscribe();
        updates
            .wait_for(ready)
            .await
            .expect("Boot still owns its sender")
            .clone()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 下一个与 `previous` 不同的进度；1 秒内没有就是没有发布。
    async fn next(boot: &Boot, previous: &StartupProgress) -> StartupProgress {
        tokio::time::timeout(
            std::time::Duration::from_secs(1),
            boot.after(Some(previous.clone())),
        )
        .await
        .unwrap_or_else(|_| panic!("no progress was published after {previous:?}"))
    }

    #[tokio::test]
    async fn a_waiter_sees_the_snapshot_stage_and_each_migration_step_as_it_comes() {
        let boot = Boot::new();
        let start = boot.after(None).await;
        let unchanged = tokio::time::timeout(
            std::time::Duration::from_millis(50),
            boot.after(Some(start.clone())),
        )
        .await;
        assert!(
            unchanged.is_err(),
            "a waiter is not answered with what it has already seen"
        );

        boot.migration(MigrationProgress::Snapshot);
        let snapshot = next(&boot, &start).await;
        boot.migration(MigrationProgress::Migrating { step: 1, of: 2 });
        let first = next(&boot, &snapshot).await;
        boot.migration(MigrationProgress::Migrating { step: 2, of: 2 });
        let second = next(&boot, &first).await;
        boot.step(StartupPhase::Isolation);
        let isolation = next(&boot, &second).await;

        let running = |migration| StartupProgress::Running {
            step: StartupPhase::Data,
            migration,
        };
        assert_eq!(
            [start, snapshot, first, second, isolation],
            [
                running(None),
                running(Some(MigrationProgress::Snapshot)),
                running(Some(MigrationProgress::Migrating { step: 1, of: 2 })),
                running(Some(MigrationProgress::Migrating { step: 2, of: 2 })),
                StartupProgress::Running {
                    step: StartupPhase::Isolation,
                    migration: None
                },
            ]
        );
    }
}
