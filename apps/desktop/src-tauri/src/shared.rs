//! 宿主内多处共用的两件小事：UTC 毫秒时间，以及不因他处 panic 而失效的加锁。

use std::sync::{Mutex, MutexGuard};

/// 当前 UTC 毫秒。
pub fn now_millis() -> i64 {
    let elapsed = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default();
    i64::try_from(elapsed.as_millis()).unwrap_or(i64::MAX)
}

/// 加锁；持锁者曾 panic 时仍取回内容（这些锁只保护内存中的表，没有跨步不变量）。
pub fn unpoisoned<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(|poison| poison.into_inner())
}
