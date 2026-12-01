//! 宿主持久化边界的脱敏（票 19 Q14）：已知秘密的值在写入核心库、Blob 库、日志与交给 UI 之前替换。
//! 结构化字段（如 Authorization 头）由调用方按字段规则处理，这里只做按值替换。

use std::sync::{Arc, Mutex};

use crate::shared::unpoisoned;

pub const REDACTED: &str = "[REDACTED]";

/// 宿主已知的秘密值集合（上游凭证、中继 token 等）。
#[derive(Debug, Clone, Default)]
pub struct Redactor {
    secrets: Vec<String>,
}

impl Redactor {
    /// 空串不是秘密（按空串替换会改写全部内容），忽略。
    pub fn new(secrets: impl IntoIterator<Item = String>) -> Self {
        let mut secrets: Vec<String> = secrets.into_iter().filter(|s| !s.is_empty()).collect();
        // 长的先替换：一个秘密包含另一个时不留下残片。
        secrets.sort_by_key(|s| std::cmp::Reverse(s.len()));
        Self { secrets }
    }

    /// 加入一个秘密，返回新集合。
    pub fn with(&self, secret: &str) -> Self {
        Self::new(self.secrets.iter().cloned().chain([secret.to_owned()]))
    }

    /// 两个集合的并集。
    pub fn with_all(&self, other: &Redactor) -> Self {
        Self::new(self.secrets.iter().chain(&other.secrets).cloned())
    }

    pub fn redact(&self, text: &str) -> String {
        // 按字节替换 UTF-8 秘密不会切断字符（UTF-8 自同步），结果仍是合法 UTF-8。
        String::from_utf8(self.redact_bytes(text.as_bytes())).expect("替换不切断 UTF-8 字符")
    }

    pub(crate) fn contains_secret(&self, text: &str) -> bool {
        self.secrets.iter().any(|secret| text.contains(secret))
    }

    pub fn redact_bytes(&self, bytes: &[u8]) -> Vec<u8> {
        self.secrets.iter().fold(bytes.to_vec(), |acc, secret| {
            replace(&acc, secret.as_bytes())
        })
    }

    /// 正在增长的文本（如流式输出）可安全展示的部分：脱敏后保留末尾可能是某个秘密前缀的字符，
    /// 等后续内容到达再展示。`finished` 时全部展示。
    pub fn redact_streaming(&self, text: &str, finished: bool) -> String {
        let mut redacted = self.redact(text);
        if !finished {
            // 暂扣的部分以秘密开头的字节开始，落在字符边界上。
            redacted.truncate(redacted.len() - self.holdback(redacted.as_bytes()));
        }
        redacted
    }

    /// 分块到达的字节流的脱敏器：跨块的秘密也会被替换。
    pub fn stream(&self) -> StreamRedactor {
        StreamRedactor {
            redactor: self.clone(),
            pending: Vec::new(),
        }
    }

    /// `bytes` 末尾与某个秘密开头重合的最长长度（不含完整秘密：完整的已被替换）。
    fn holdback(&self, bytes: &[u8]) -> usize {
        self.secrets
            .iter()
            .filter_map(|secret| {
                let secret = secret.as_bytes();
                (1..secret.len().min(bytes.len() + 1))
                    .rev()
                    .find(|&n| bytes.ends_with(&secret[..n]))
            })
            .max()
            .unwrap_or(0)
    }
}

/// 宿主共用的凭证集合。实际读取或写入的值保留到进程结束，因为旧值仍可能出现在迟到的内容里。
/// 在途设置输入只参与普通字段核对。
#[derive(Clone, Default)]
pub struct KnownSecrets(Arc<Mutex<SettingsSecrets>>);

impl std::fmt::Debug for KnownSecrets {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("KnownSecrets(<redacted>)")
    }
}

impl KnownSecrets {
    pub fn learn(&self, secret: &str) {
        let confirmed = &mut unpoisoned(&self.0).confirmed;
        if !confirmed.secrets.iter().any(|s| s == secret) {
            *confirmed = confirmed.with(secret);
        }
    }

    /// 此刻已确认凭证的脱敏器。
    pub fn redactor(&self) -> Redactor {
        unpoisoned(&self.0).confirmed.clone()
    }

    pub(crate) fn track_settings_input(&self, secret: &str) -> PendingSettingSecret<'_> {
        let secret: Arc<str> = Arc::from(secret);
        unpoisoned(&self.0).pending.push(secret.clone());
        PendingSettingSecret {
            known: self,
            secret,
        }
    }

    /// 保持已知值核对与设置的最终提交有序。调用方不得在闭包内读取或写入钥匙串。
    pub(crate) fn with_settings_secrets<T>(&self, check: impl FnOnce(&SettingsSecrets) -> T) -> T {
        check(&unpoisoned(&self.0))
    }
}

#[derive(Default)]
pub(crate) struct SettingsSecrets {
    confirmed: Redactor,
    pending: Vec<Arc<str>>,
}

impl SettingsSecrets {
    pub(crate) fn contains_secret(&self, text: &str) -> bool {
        self.confirmed.contains_secret(text)
            || self
                .pending
                .iter()
                .any(|secret| text.contains(secret.as_ref()))
    }
}

#[must_use]
pub(crate) struct PendingSettingSecret<'a> {
    known: &'a KnownSecrets,
    secret: Arc<str>,
}

impl Drop for PendingSettingSecret<'_> {
    fn drop(&mut self) {
        // 同值输入也各自占一项。只结束这一次登记。
        unpoisoned(&self.known.0)
            .pending
            .retain(|secret| !Arc::ptr_eq(secret, &self.secret));
    }
}

/// 逐块脱敏：每块输出已脱敏的部分，末尾可能是秘密前缀的字节暂扣到下一块；`finish` 交出剩余部分。
/// 暂扣的内容已经过替换，再次替换不改变它（标记本身不含秘密），所以拼接后与整体脱敏一致。
pub struct StreamRedactor {
    redactor: Redactor,
    pending: Vec<u8>,
}

impl StreamRedactor {
    pub fn push(&mut self, chunk: &[u8]) -> Vec<u8> {
        self.pending.extend_from_slice(chunk);
        let mut redacted = self.redactor.redact_bytes(&self.pending);
        self.pending = redacted.split_off(redacted.len() - self.redactor.holdback(&redacted));
        redacted
    }

    pub fn finish(self) -> Vec<u8> {
        self.pending
    }
}

/// 把 `bytes` 中所有 `secret` 换成 [`REDACTED`]。
fn replace(bytes: &[u8], secret: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(bytes.len());
    let mut rest = bytes;
    while let Some(at) = rest.windows(secret.len()).position(|w| w == secret) {
        out.extend_from_slice(&rest[..at]);
        out.extend_from_slice(REDACTED.as_bytes());
        rest = &rest[at + secret.len()..];
    }
    out.extend_from_slice(rest);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_occurrence_of_every_known_secret_is_replaced() {
        let redactor = Redactor::new(["key-1".to_owned(), "tok".to_owned()]);
        assert_eq!(
            redactor.redact("a key-1 b tok c key-1"),
            "a [REDACTED] b [REDACTED] c [REDACTED]"
        );
    }

    #[test]
    fn empty_secrets_are_ignored_and_longer_secrets_win() {
        let redactor = Redactor::new([String::new(), "abc".to_owned(), "abcdef".to_owned()]);
        assert_eq!(redactor.redact("xabcdefx abc"), "x[REDACTED]x [REDACTED]");
    }

    #[test]
    fn a_growing_text_never_shows_a_prefix_of_a_secret() {
        let redactor = Redactor::new(["SECRET-VALUE".to_owned()]);
        let mut shown = Vec::new();
        let full = "reply SECRET-VALUE done";
        for end in 1..=full.len() {
            shown.push(redactor.redact_streaming(&full[..end], false));
        }
        shown.push(redactor.redact_streaming(full, true));

        for text in &shown {
            assert!(!text.contains("SECRET"), "{text}");
        }
        assert_eq!(shown.last().unwrap(), "reply [REDACTED] done");
        assert!(shown.iter().any(|t| t == "reply "));
    }

    #[test]
    fn a_byte_stream_cut_anywhere_never_lets_a_secret_or_its_prefix_through() {
        let redactor = Redactor::new(["SECRET-VALUE".to_owned()]);
        let full = "é SECRET-VALUE ü SECRET-VALUE".as_bytes();
        for cut in 0..=full.len() {
            let mut stream = redactor.stream();
            let first = stream.push(&full[..cut]);
            let second = stream.push(&full[cut..]);
            let rest = stream.finish();

            assert!(!first.contains(&b'S'), "cut {cut}: {first:?}");
            assert_eq!(
                [first, second, rest].concat(),
                "é [REDACTED] ü [REDACTED]".as_bytes(),
                "cut {cut}: non-secret bytes, split characters included, pass unchanged"
            );
        }
        assert_eq!(
            redactor.redact_bytes(b"x SECRET-VALUE y"),
            b"x [REDACTED] y".to_vec()
        );
    }
}
