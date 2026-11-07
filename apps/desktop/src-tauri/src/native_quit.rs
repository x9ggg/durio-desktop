//! macOS 的 menu／⌘Q／Dock Quit 都先到 NSApplication 的同步可取消入口。
//! 只在实际 Tao delegate 缺少的方法上安装；其 Reopen、激活和终止回调保持原样。
use std::ffi::{c_char, c_void};
use std::sync::OnceLock;

type Object = *mut c_void;
type Selector = *const c_void;
type QuitRequest = Box<dyn Fn() + Send + Sync>;
static REQUEST: OnceLock<QuitRequest> = OnceLock::new();

#[link(name = "objc")]
unsafe extern "C" {
    fn objc_getClass(name: *const c_char) -> Object;
    fn sel_registerName(name: *const c_char) -> Selector;
    fn object_getClass(object: Object) -> Object;
    fn class_getInstanceMethod(class: Object, selector: Selector) -> Object;
    fn class_addMethod(
        class: Object,
        selector: Selector,
        implementation: *const c_void,
        types: *const c_char,
    ) -> bool;
    #[link_name = "objc_msgSend"]
    fn send_object(receiver: Object, selector: Selector) -> Object;
}

/// 必须在 setup 的主线程调用。请求回调只派发协调工作，不等待 UI 或收束。
pub fn install(request: QuitRequest) -> Result<(), String> {
    let delegate = application_delegate()?;
    // SAFETY: 只为 Tauri 所创建的实际 delegate 增加尚不存在的实例方法，不替换 delegate 或旧实现。
    unsafe {
        let class = object_getClass(delegate);
        let selector = sel_registerName(c"applicationShouldTerminate:".as_ptr());
        if !class_getInstanceMethod(class, selector).is_null() {
            return Err("当前 delegate 已有退出判定，拒绝覆盖未知实现".into());
        }
        REQUEST
            .set(request)
            .map_err(|_| "退出确认已安装".to_owned())?;
        if !class_addMethod(
            class,
            selector,
            should_terminate as *const c_void,
            c"Q@:@".as_ptr(),
        ) {
            return Err("无法安装 macOS 退出确认".into());
        }
    }
    Ok(())
}

fn application_delegate() -> Result<Object, String> {
    // SAFETY: AppKit 已由 Tauri 初始化，以上两个 selector 都无参数且返回 Objective-C 对象。
    let delegate = unsafe {
        let application = send_object(
            objc_getClass(c"NSApplication".as_ptr()),
            sel_registerName(c"sharedApplication".as_ptr()),
        );
        if application.is_null() {
            return Err("NSApplication 尚未就绪，无法安装退出确认".into());
        }
        send_object(application, sel_registerName(c"delegate".as_ptr()))
    };
    if delegate.is_null() {
        return Err("应用 delegate 尚未就绪，无法安装退出确认".into());
    }
    Ok(delegate)
}

/// NSUInteger NSApplicationTerminateReply；0 即 NSTerminateCancel。最终获准退出另走 AppHandle.exit，
/// 不再调用 NSApplication.terminate，避免再次进入这扇门。
unsafe extern "C" fn should_terminate(
    _delegate: Object,
    _selector: Selector,
    _sender: Object,
) -> usize {
    if let Some(request) = REQUEST.get() {
        // 不允许 Rust panic 穿过 Objective-C 的 ABI。失败时仍保持同步取消，绝不绕过确认退出。
        let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(request));
    }
    0
}
