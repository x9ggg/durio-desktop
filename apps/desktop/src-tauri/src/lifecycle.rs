//! 73：一次退出的共享身份、阶段与受理边界；由 Host 和所有执行入口共享。
use std::sync::{Arc, Mutex, MutexGuard, OnceLock};

use crate::shared::unpoisoned;
use durio_protocol::lifecycle::{QuitPhase, QuitResource, QuitView};

pub(crate) struct Lifecycle {
    state: Mutex<State>,
    epochs: tokio::sync::watch::Sender<u64>,
    observer: OnceLock<Observer>,
}

type Observer = Box<dyn Fn(&QuitView) + Send + Sync>;

struct State {
    view: QuitView,
    accepting: bool,
    epoch: u64,
}

/// 异步入口在第一次等待前取得身份；最终登记与交出必须仍属同一轮受理。
#[derive(Clone)]
pub(crate) struct Admission {
    lifecycle: Arc<Lifecycle>,
    epoch: u64,
}

impl Default for Lifecycle {
    fn default() -> Self {
        Self {
            epochs: tokio::sync::watch::channel(0).0,
            observer: OnceLock::new(),
            state: Mutex::new(State {
                accepting: true,
                epoch: 0,
                view: QuitView {
                    revision: 0,
                    id: None,
                    phase: QuitPhase::Idle,
                    resources: Vec::new(),
                    problems: Vec::new(),
                },
            }),
        }
    }
}

impl Lifecycle {
    pub fn observe(&self, observer: Observer) {
        assert!(
            self.observer.set(observer).is_ok(),
            "退出状态观察只登记一次"
        );
    }

    fn publish(&self, state: MutexGuard<'_, State>) -> QuitView {
        let view = state.view.clone();
        drop(state);
        if let Some(observer) = self.observer.get() {
            observer(&view);
        }
        view
    }

    pub fn view(&self) -> QuitView {
        unpoisoned(&self.state).view.clone()
    }

    /// 是否处于空闲且开放新受理的状态（既无进行中的退出确认，也未被恢复／重启永久封锁）。
    pub fn is_idle_accepting(&self) -> bool {
        let state = unpoisoned(&self.state);
        state.accepting && state.view.phase == QuitPhase::Idle && state.view.id.is_none()
    }

    /// 运行中损坏停写后准备重启进入启动恢复门禁：封锁后续新受理并推进 epoch（票 152）。
    pub fn seal_for_recovery(&self) {
        let mut state = unpoisoned(&self.state);
        state.accepting = false;
        state.epoch += 1;
        self.epochs.send_replace(state.epoch);
    }

    /// 在与所有执行入口及退出流程共用的临界区内复核前提，确认空闲时永久封锁新受理（票 151）。
    ///
    /// 锁顺序固定为 `lifecycle.state` → 回调（如 `CoreStore`），与 `begin_stop_with` 和
    /// `Admission::commit` 一致；仅当回调返回 `Ok(())` 才关闭 `accepting` 并推进 `epoch`。
    pub fn seal_if_idle<E>(
        &self,
        check: impl FnOnce() -> Result<(), E>,
    ) -> Result<Result<(), E>, String> {
        let mut state = unpoisoned(&self.state);
        if !state.accepting || state.view.phase != QuitPhase::Idle || state.view.id.is_some() {
            return Err("应用正在退出或重启，不能开始恢复".into());
        }
        match check() {
            Ok(()) => {
                state.accepting = false;
                state.epoch += 1;
                self.epochs.send_replace(state.epoch);
                Ok(Ok(()))
            }
            Err(refusal) => Ok(Err(refusal)),
        }
    }

    /// 同步最终判定与确认退出互斥；闭合后不再登记或交出新的执行活动。
    pub fn decide<T>(&self, work: impl FnOnce() -> T) -> Result<T, String> {
        let state = unpoisoned(&self.state);
        if !state.accepting {
            return Err(refused());
        }
        Ok(work())
    }

    pub fn enter(self: &Arc<Self>) -> Result<Admission, String> {
        let state = unpoisoned(&self.state);
        if !state.accepting {
            return Err(refused());
        }
        Ok(Admission {
            lifecycle: self.clone(),
            epoch: state.epoch,
        })
    }

    pub fn request(&self, resources: Vec<QuitResource>) -> QuitView {
        let mut state = unpoisoned(&self.state);
        if state.view.id.is_some() || !state.accepting {
            return state.view.clone();
        }
        state.view.revision += 1;
        state.view.id = Some(uuid::Uuid::now_v7().to_string());
        state.view.phase = QuitPhase::Review;
        state.view.resources = resources;
        state.view.problems.clear();
        self.publish(state)
    }

    pub fn begin_stop(&self, id: &str) -> Result<QuitView, String> {
        self.begin_stop_with(id, || Ok(())).map(|(view, _)| view)
    }

    /// 封受理、捕获原对象并同步受理停止共用同一临界区；取消只能在这些动作之后重新开放新请求。
    pub fn begin_stop_with<T>(
        &self,
        id: &str,
        work: impl FnOnce() -> Result<T, String>,
    ) -> Result<(QuitView, Option<T>), String> {
        let mut state = unpoisoned(&self.state);
        if state.view.id.as_deref() != Some(id) || state.view.phase != QuitPhase::Review {
            return Err("退出请求已变化，请读取当前状态".into());
        }
        state.accepting = false;
        state.epoch += 1;
        self.epochs.send_replace(state.epoch);
        state.view.revision += 1;
        state.view.phase = QuitPhase::Stopping;
        let accepted = match work() {
            Ok(accepted) => Some(accepted),
            Err(problem) => {
                state.view.phase = QuitPhase::Pending;
                state.view.problems.push(problem);
                for resource in &mut state.view.resources {
                    resource.state = durio_protocol::lifecycle::QuitResourceState::Unresolved;
                    resource.detail = "退出核对失败，实际状态仍待确认".into();
                }
                None
            }
        };
        Ok((self.publish(state), accepted))
    }

    pub fn cancel(&self, id: &str) -> Result<QuitView, String> {
        let mut state = unpoisoned(&self.state);
        if state.view.id.as_deref() != Some(id) {
            return Err("退出请求已变化".into());
        }
        if matches!(state.view.phase, QuitPhase::Committing | QuitPhase::Exiting) {
            return Err("宿主已开始完成退出，不能再取消".into());
        }
        state.accepting = true;
        state.view.revision += 1;
        state.view.id = None;
        state.view.phase = QuitPhase::Idle;
        state.view.resources.clear();
        state.view.problems.clear();
        Ok(self.publish(state))
    }

    /// 只发布仍属于本轮停止的实际结果；取消后到达的旧结果不能覆盖当前状态。
    pub fn complete_stop(
        &self,
        id: &str,
        resources: Vec<QuitResource>,
        problems: Vec<String>,
    ) -> QuitView {
        use durio_protocol::lifecycle::QuitResourceState;
        let mut state = unpoisoned(&self.state);
        if state.view.id.as_deref() != Some(id) || state.view.phase != QuitPhase::Stopping {
            return state.view.clone();
        }
        let settled = problems.is_empty()
            && resources
                .iter()
                .all(|resource| resource.state == QuitResourceState::Ended);
        state.view.revision += 1;
        state.view.phase = if settled {
            QuitPhase::Ready
        } else {
            QuitPhase::Pending
        };
        state.view.resources = resources;
        state.view.problems = problems;
        self.publish(state)
    }

    /// 同取消共用临界区；公布不可取消之前，已经同步登记结果拥有者。
    pub fn begin_final<T>(
        &self,
        id: &str,
        force: bool,
        start: impl FnOnce(QuitView) -> T,
    ) -> Result<(QuitView, Option<T>), String> {
        let mut state = unpoisoned(&self.state);
        if state.view.id.as_deref() != Some(id) {
            return Err("退出请求已变化".into());
        }
        match (state.view.phase, force) {
            (QuitPhase::Ready, false) | (QuitPhase::Pending, true) => {}
            (QuitPhase::Committing | QuitPhase::Exiting, _) | (QuitPhase::Pending, false) => {
                return Ok((state.view.clone(), None));
            }
            _ => return Err("当前退出阶段不能完成这项选择".into()),
        }
        state.view.phase = QuitPhase::Committing;
        state.view.revision += 1;
        let task = start(state.view.clone());
        Ok((self.publish(state), Some(task)))
    }

    pub fn complete_final(&self, id: &str, force: bool, problems: Vec<String>) -> QuitView {
        let mut state = unpoisoned(&self.state);
        if state.view.id.as_deref() != Some(id) || state.view.phase != QuitPhase::Committing {
            return state.view.clone();
        }
        state.view.revision += 1;
        state.view.phase = if force || problems.is_empty() {
            QuitPhase::Exiting
        } else {
            QuitPhase::Pending
        };
        state.view.problems = problems;
        self.publish(state)
    }
}

impl Admission {
    /// 旧轮受理只会失效；取消退出后也不会恢复。后台任务无需持有可被取消的调用 future。
    pub async fn invalidated(&self) {
        let mut epochs = self.lifecycle.epochs.subscribe();
        loop {
            let current = *epochs.borrow_and_update();
            if current != self.epoch {
                return;
            }
            if epochs.changed().await.is_err() {
                return;
            }
        }
    }

    /// 与确认退出共用一把锁：检查与真正登记／交出之间没有第二个可漏入的窗口。
    pub fn commit<T>(&self, work: impl FnOnce() -> Result<T, String>) -> Result<T, String> {
        self.decide(work)?
    }

    pub fn decide<T>(&self, work: impl FnOnce() -> T) -> Result<T, String> {
        let state = unpoisoned(&self.lifecycle.state);
        if !state.accepting || state.epoch != self.epoch {
            return Err(refused());
        }
        Ok(work())
    }
}

fn refused() -> String {
    "应用正在退出或这次受理已失效，未启动新活动".into()
}
