//! 宿主持久化边界的脱敏（票 19 Q14）：已知秘密的值在写入核心库、Blob 库、日志与交给 UI 之前替换。
//! 结构化字段（如 Authorization 头）由调用方按字段规则处理，这里只做按值替换。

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

    pub fn redact(&self, text: &str) -> String {
        self.secrets
            .iter()
            .fold(text.to_owned(), |acc, secret| acc.replace(secret, REDACTED))
    }

    /// 正在增长的文本（如流式输出）可安全展示的部分：脱敏后保留末尾可能是某个秘密前缀的字符，
    /// 等后续内容到达再展示。`finished` 时全部展示。
    pub fn redact_streaming(&self, text: &str, finished: bool) -> String {
        let redacted = self.redact(text);
        if finished {
            return redacted;
        }
        let holdback = self
            .secrets
            .iter()
            .filter_map(|secret| longest_suffix_prefix(&redacted, secret))
            .max()
            .unwrap_or(0);
        redacted[..redacted.len() - holdback].to_owned()
    }
}

/// `text` 末尾与 `secret` 开头重合的最长长度（字节，落在字符边界上）。
fn longest_suffix_prefix(text: &str, secret: &str) -> Option<usize> {
    (1..secret.len().min(text.len() + 1))
        .rev()
        .find(|&n| secret.is_char_boundary(n) && text.ends_with(&secret[..n]))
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
}
