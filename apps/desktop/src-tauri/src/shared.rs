//! 宿主内多处共用的小事：UTC 毫秒时间、不因他处 panic 而失效的加锁、比较 token 的常数时间相等。

use std::sync::{Mutex, MutexGuard};

/// 当前 UTC 毫秒。
pub fn now_millis() -> i64 {
    let elapsed = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default();
    i64::try_from(elapsed.as_millis()).unwrap_or(i64::MAX)
}

/// 加锁；持锁者曾 panic 时仍取回内容（这些锁只保护内存中的表，没有跨步不变量）。
/// 不因首个不同字节提前返回的相等比较（中继 token、监督器 token）。
pub fn constant_time_eq(a: &[u8], b: &[u8]) -> bool {
    a.len() == b.len() && a.iter().zip(b).fold(0u8, |acc, (x, y)| acc | (x ^ y)) == 0
}

pub fn unpoisoned<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(|poison| poison.into_inner())
}
