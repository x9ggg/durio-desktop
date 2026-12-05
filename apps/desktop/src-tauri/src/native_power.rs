//! macOS `NSWorkspace` 休眠／唤醒电源通知观察者（票 175，硬化 #5）：
//!
//! - 向 `NSWorkspace.sharedWorkspace.notificationCenter` 注册 `NSWorkspaceWillSleepNotification` 与
//!   `NSWorkspaceDidWakeNotification`；
//! - 主线程安装与注销（`NSThread::isMainThread_class()` 显式核验），显式持有 observer token 所有权，
//!   第二项注册失败自动回滚第一项，重复安装拒绝，`Drop`/shutdown 完整注销并释放对象；
//! - 回调全程 `catch_unwind` 防 panic 跨 Objective-C ABI 传播；回调内只投递轻量 `PowerEvent`（不阻塞 I/O 或拿重锁）；
//! - 携带单调 `generation`、`ready` 与 `shutting_down` 守卫：宿主未就绪、已注销或已进入 shutdown 时自动忽略旧代次事件。

use std::ptr::NonNull;
use std::sync::{Arc, Mutex, OnceLock};

use block2::RcBlock;
use objc2::rc::Retained;
use objc2::runtime::{AnyObject, ProtocolObject};
use objc2_app_kit::{
    NSWorkspace, NSWorkspaceDidWakeNotification, NSWorkspaceWillSleepNotification,
};
use objc2_foundation::{NSNotification, NSNotificationCenter, NSObjectProtocol, NSThread};

pub use crate::execution_gate::PowerEvent;
use crate::shared::unpoisoned;

/// 轻量电源事件回调（禁止在回调内阻塞 I/O 或持有重锁）。
pub type PowerHandler = Arc<dyn Fn(PowerEvent) + Send + Sync>;

/// 电源通知注册后端接缝：生产使用 `NSWorkspace.sharedWorkspace.notificationCenter`，单测可注入假后端。
trait PowerNotificationBackend: Send + Sync {
    type Token: Send + 'static;

    fn is_main_thread(&self) -> bool;

    fn add_observer(
        &self,
        event: PowerEvent,
        callback: Arc<dyn Fn() + Send + Sync>,
    ) -> Result<Self::Token, String>;

    fn remove_observer(&self, token: Self::Token);
}

/// 持有 macOS `NSNotificationCenter` observer token 与对应 center 引用；仅允许在主线程注销释放。
struct MacOsObserverToken {
    center: Retained<NSNotificationCenter>,
    token: Retained<ProtocolObject<dyn NSObjectProtocol>>,
    /// 保留 heap block 引用直至 observer 移除，确保 ObjC 侧块指针生命周期明确且受控。
    _block: RcBlock<dyn Fn(NonNull<NSNotification>)>,
}

// SAFETY: `MacOsObserverToken` 仅在主线程构造、仅在主线程 `remove_observer` 中消费释放，
// 从不在后台线程向 AppKit/Foundation 发送消息；`PowerRegistry` 在 `install`/`uninstall` 均显式核验 `is_main_thread`。
unsafe impl Send for MacOsObserverToken {}

struct NsWorkspaceBackend;

impl PowerNotificationBackend for NsWorkspaceBackend {
    type Token = MacOsObserverToken;

    fn is_main_thread(&self) -> bool {
        NSThread::isMainThread_class()
    }

    fn add_observer(
        &self,
        event: PowerEvent,
        callback: Arc<dyn Fn() + Send + Sync>,
    ) -> Result<Self::Token, String> {
        if !self.is_main_thread() {
            return Err("必须在 macOS 主线程注册电源通知观察者".into());
        }
        let center = NSWorkspace::sharedWorkspace().notificationCenter();
        let name = match event {
            PowerEvent::WillSleep => unsafe { NSWorkspaceWillSleepNotification },
            PowerEvent::DidWake => unsafe { NSWorkspaceDidWakeNotification },
        };
        let block = RcBlock::new(move |_notification: NonNull<NSNotification>| {
            // 严禁 Rust panic 穿过 Objective-C 块 ABI。
            let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                callback();
            }));
        });
        // SAFETY: 在主线程调用 `NSWorkspace.sharedWorkspace.notificationCenter` 的标准 block 注册接口，
        // `name` 是 AppKit 静态常量，`queue = None` 同步投递到发送线程，`block` 由 `MacOsObserverToken` 持有至移除。
        let token = unsafe {
            center.addObserverForName_object_queue_usingBlock(Some(name), None, None, &block)
        };
        Ok(MacOsObserverToken {
            center,
            token,
            _block: block,
        })
    }

    fn remove_observer(&self, token: Self::Token) {
        let MacOsObserverToken {
            center,
            token,
            _block,
        } = token;
        let observer: &AnyObject = token.as_ref();
        // SAFETY: `token` 正是由同一 `center.addObserverForName_object_queue_usingBlock` 返回的保留对象。
        unsafe {
            center.removeObserver(observer);
        }
        drop(token);
        drop(_block);
        drop(center);
    }
}

struct DispatchState {
    generation: u64,
    ready: bool,
    shutting_down: bool,
    handler: Option<PowerHandler>,
}

struct InstalledPair<T> {
    will_sleep: T,
    did_wake: T,
}

/// 具显式代次、单槽守卫、部分失败回滚与 shutdown 过滤的电源观察者注册表。
struct PowerRegistry<B: PowerNotificationBackend> {
    backend: B,
    installed: Mutex<Option<InstalledPair<B::Token>>>,
    dispatch: Arc<Mutex<DispatchState>>,
}

impl<B: PowerNotificationBackend> PowerRegistry<B> {
    fn new(backend: B) -> Self {
        Self {
            backend,
            installed: Mutex::new(None),
            dispatch: Arc::new(Mutex::new(DispatchState {
                generation: 0,
                ready: false,
                shutting_down: false,
                handler: None,
            })),
        }
    }

    /// 在主线程安装 `WillSleep` 与 `DidWake` 观察者；重复安装或第二项失败时干净拒绝并回滚。
    fn install(&self, handler: PowerHandler) -> Result<u64, String> {
        if !self.backend.is_main_thread() {
            return Err("必须在主线程安装 macOS 电源通知观察者".into());
        }
        let mut slot = unpoisoned(&self.installed);
        if slot.is_some() {
            return Err("电源通知观察者已安装，拒绝重复安装".into());
        }
        let generation = {
            let mut st = unpoisoned(&self.dispatch);
            if st.shutting_down {
                return Err("宿主已进入关闭流程，拒绝安装电源通知观察者".into());
            }
            st.generation = st.generation.saturating_add(1);
            // 仅在两项均注册完成后才开启 `ready`，防止安装半途收到通知提前触发。
            st.ready = false;
            st.handler = Some(handler);
            st.generation
        };

        let will_sleep_cb = make_callback(self.dispatch.clone(), generation, PowerEvent::WillSleep);
        let will_sleep = match self
            .backend
            .add_observer(PowerEvent::WillSleep, will_sleep_cb)
        {
            Ok(token) => token,
            Err(err) => {
                self.invalidate_after_failed_install(generation);
                return Err(format!("注册休眠通知失败：{err}"));
            }
        };

        let did_wake_cb = make_callback(self.dispatch.clone(), generation, PowerEvent::DidWake);
        let did_wake = match self.backend.add_observer(PowerEvent::DidWake, did_wake_cb) {
            Ok(token) => token,
            Err(err) => {
                // 第二项失败时立即回滚第一项，避免遗留半注册泄漏。
                self.backend.remove_observer(will_sleep);
                self.invalidate_after_failed_install(generation);
                return Err(format!("注册唤醒通知失败（已回滚休眠观察者）：{err}"));
            }
        };

        *slot = Some(InstalledPair {
            will_sleep,
            did_wake,
        });
        {
            let mut st = unpoisoned(&self.dispatch);
            if st.generation == generation && !st.shutting_down {
                st.ready = true;
            }
        }
        Ok(generation)
    }

    fn invalidate_after_failed_install(&self, generation: u64) {
        let mut st = unpoisoned(&self.dispatch);
        if st.generation == generation {
            st.generation = st.generation.saturating_add(1);
            st.ready = false;
            st.handler = None;
        }
    }

    /// 可在任意线程（如 `host/shutdown.rs`）调用：立即封锁后续与旧代次回调，不接触 AppKit 线程对象。
    fn begin_shutdown(&self) {
        let mut st = unpoisoned(&self.dispatch);
        st.shutting_down = true;
        st.ready = false;
        st.generation = st.generation.saturating_add(1);
        st.handler = None;
    }

    /// 在主线程注销观察者并释放 token；即使此前未安装也幂等返回 `Ok(())`。
    fn uninstall(&self) -> Result<(), String> {
        {
            let mut st = unpoisoned(&self.dispatch);
            st.ready = false;
            st.generation = st.generation.saturating_add(1);
            st.handler = None;
        }
        let mut slot = unpoisoned(&self.installed);
        if slot.is_none() {
            return Ok(());
        }
        if !self.backend.is_main_thread() {
            return Err("必须在主线程注销 macOS 电源通知观察者".into());
        }
        if let Some(pair) = slot.take() {
            self.backend.remove_observer(pair.will_sleep);
            self.backend.remove_observer(pair.did_wake);
        }
        Ok(())
    }
}

fn make_callback(
    dispatch: Arc<Mutex<DispatchState>>,
    expected_gen: u64,
    event: PowerEvent,
) -> Arc<dyn Fn() + Send + Sync> {
    Arc::new(move || {
        let handler = {
            let st = unpoisoned(&dispatch);
            if st.shutting_down || !st.ready || st.generation != expected_gen {
                return;
            }
            st.handler.clone()
        };
        if let Some(handler) = handler {
            // 再次保护：无论是生产 ObjC 块还是假后端测试，均不允许回调 panic 逃逸。
            let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(move || {
                handler(event);
            }));
        }
    })
}

static REGISTRY: OnceLock<PowerRegistry<NsWorkspaceBackend>> = OnceLock::new();

fn global_registry() -> &'static PowerRegistry<NsWorkspaceBackend> {
    REGISTRY.get_or_init(|| PowerRegistry::new(NsWorkspaceBackend))
}

/// 在 macOS 主线程安装 `NSWorkspace` 休眠／唤醒通知观察者。
pub fn install(handler: PowerHandler) -> Result<u64, String> {
    global_registry().install(handler)
}

/// 宿主进入关闭流程时立即调用（任意线程安全）：使旧代次回调与延迟通知立即静默丢弃。
pub fn begin_shutdown() {
    global_registry().begin_shutdown();
}

/// 在 macOS 主线程移除已安装的电源通知观察者并释放 token。
pub fn uninstall() -> Result<(), String> {
    global_registry().uninstall()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

    struct FakeObserver {
        id: usize,
        event: PowerEvent,
        callback: Arc<dyn Fn() + Send + Sync>,
    }

    struct FakeBackend {
        main_thread: AtomicBool,
        fail_on_event: Mutex<Option<PowerEvent>>,
        next_id: AtomicUsize,
        active: Mutex<Vec<FakeObserver>>,
        registered_log: Mutex<Vec<(usize, PowerEvent)>>,
        removed_log: Mutex<Vec<usize>>,
        fire_during_register: Mutex<Option<PowerEvent>>,
    }

    impl FakeBackend {
        fn new() -> Self {
            Self {
                main_thread: AtomicBool::new(true),
                fail_on_event: Mutex::new(None),
                next_id: AtomicUsize::new(1),
                active: Mutex::new(Vec::new()),
                registered_log: Mutex::new(Vec::new()),
                removed_log: Mutex::new(Vec::new()),
                fire_during_register: Mutex::new(None),
            }
        }

        fn emit(&self, event: PowerEvent) {
            let callbacks: Vec<_> = unpoisoned(&self.active)
                .iter()
                .filter(|obs| obs.event == event)
                .map(|obs| obs.callback.clone())
                .collect();
            for cb in callbacks {
                cb();
            }
        }

        fn snapshot_callbacks(&self) -> Vec<Arc<dyn Fn() + Send + Sync>> {
            unpoisoned(&self.active)
                .iter()
                .map(|obs| obs.callback.clone())
                .collect()
        }
    }

    impl PowerNotificationBackend for Arc<FakeBackend> {
        type Token = usize;

        fn is_main_thread(&self) -> bool {
            self.main_thread.load(Ordering::SeqCst)
        }

        fn add_observer(
            &self,
            event: PowerEvent,
            callback: Arc<dyn Fn() + Send + Sync>,
        ) -> Result<Self::Token, String> {
            if *unpoisoned(&self.fail_on_event) == Some(event) {
                return Err(format!("injected failure on {event:?}"));
            }
            let id = self.next_id.fetch_add(1, Ordering::SeqCst);
            unpoisoned(&self.registered_log).push((id, event));
            unpoisoned(&self.active).push(FakeObserver {
                id,
                event,
                callback: callback.clone(),
            });
            if *unpoisoned(&self.fire_during_register) == Some(event) {
                callback();
            }
            Ok(id)
        }

        fn remove_observer(&self, token: Self::Token) {
            unpoisoned(&self.removed_log).push(token);
            unpoisoned(&self.active).retain(|obs| obs.id != token);
        }
    }

    #[test]
    fn registers_sleep_then_wake_delivers_in_order_and_rejects_duplicate_and_off_main_thread() {
        let backend = Arc::new(FakeBackend::new());
        let registry = PowerRegistry::new(backend.clone());
        let received = Arc::new(Mutex::new(Vec::new()));
        let r = received.clone();

        // Off-main-thread install is refused cleanly.
        backend.main_thread.store(false, Ordering::SeqCst);
        assert!(
            registry
                .install(Arc::new(move |ev| unpoisoned(&r).push(ev)))
                .is_err()
        );
        assert!(unpoisoned(&backend.active).is_empty());

        // Main-thread install registers WillSleep then DidWake and delivers callbacks in exact order.
        backend.main_thread.store(true, Ordering::SeqCst);
        let r = received.clone();
        let gen1 = registry
            .install(Arc::new(move |ev| unpoisoned(&r).push(ev)))
            .expect("first install succeeds");
        assert_eq!(gen1, 1);
        assert_eq!(
            *unpoisoned(&backend.registered_log),
            vec![(1, PowerEvent::WillSleep), (2, PowerEvent::DidWake)]
        );

        // Duplicate install is refused without adding extra observers.
        assert!(registry.install(Arc::new(|_| {})).is_err());
        assert_eq!(unpoisoned(&backend.active).len(), 2);

        backend.emit(PowerEvent::WillSleep);
        backend.emit(PowerEvent::DidWake);
        assert_eq!(
            *unpoisoned(&received),
            vec![PowerEvent::WillSleep, PowerEvent::DidWake]
        );

        // Snapshot raw callbacks before uninstall to prove late/queued callbacks after uninstall are ignored.
        let stale_callbacks = backend.snapshot_callbacks();
        registry.uninstall().expect("uninstall on main thread");
        assert!(unpoisoned(&backend.active).is_empty());
        assert_eq!(*unpoisoned(&backend.removed_log), vec![1, 2]);
        for cb in stale_callbacks {
            cb();
        }
        assert_eq!(
            received.lock().unwrap().len(),
            2,
            "callbacks delivered after uninstall must be ignored"
        );
    }

    #[test]
    fn partial_failure_on_second_observer_rolls_back_first_and_ignores_pre_ready_events() {
        let backend = Arc::new(FakeBackend::new());
        *unpoisoned(&backend.fire_during_register) = Some(PowerEvent::WillSleep);
        *unpoisoned(&backend.fail_on_event) = Some(PowerEvent::DidWake);
        let registry = PowerRegistry::new(backend.clone());
        let received = Arc::new(Mutex::new(Vec::new()));
        let r = received.clone();

        let err = registry
            .install(Arc::new(move |ev| unpoisoned(&r).push(ev)))
            .expect_err("second observer failure must fail install");
        assert!(err.contains("已回滚"), "{err}");
        assert!(
            unpoisoned(&backend.active).is_empty(),
            "first observer must be rolled back on second failure"
        );
        assert_eq!(*unpoisoned(&backend.removed_log), vec![1]);
        assert!(
            unpoisoned(&received).is_empty(),
            "notification firing before both observers finish installing must be ignored"
        );
    }

    #[test]
    fn shutdown_ignores_queued_stale_generation_events_and_panic_is_contained() {
        let backend = Arc::new(FakeBackend::new());
        let registry = PowerRegistry::new(backend.clone());
        let count = Arc::new(AtomicUsize::new(0));
        let c = count.clone();
        registry
            .install(Arc::new(move |ev| {
                c.fetch_add(1, Ordering::SeqCst);
                if ev == PowerEvent::WillSleep {
                    panic!("simulated callback panic must not cross ABI");
                }
            }))
            .unwrap();

        // Panic inside WillSleep is caught and does not break subsequent DidWake delivery.
        backend.emit(PowerEvent::WillSleep);
        backend.emit(PowerEvent::DidWake);
        assert_eq!(count.load(Ordering::SeqCst), 2);

        // After begin_shutdown (callable from any thread), queued callbacks from old generation are dropped.
        let queued = backend.snapshot_callbacks();
        backend.main_thread.store(false, Ordering::SeqCst);
        registry.begin_shutdown();
        for cb in queued {
            cb();
        }
        assert_eq!(
            count.load(Ordering::SeqCst),
            2,
            "stale callbacks after begin_shutdown must be ignored"
        );

        // Subsequent installs after shutdown are refused even back on main thread.
        backend.main_thread.store(true, Ordering::SeqCst);
        assert!(registry.install(Arc::new(|_| {})).is_err());
        registry.uninstall().unwrap();
        assert!(unpoisoned(&backend.active).is_empty());
    }
}
