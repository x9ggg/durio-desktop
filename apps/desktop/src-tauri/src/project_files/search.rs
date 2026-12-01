//! 全局搜索与替换共用同源匹配器（票 22、票 52、票 157）：
//! 按遍历规则逐个读取文件，按编辑器的解码规则只搜索文本；二进制、不能可靠解码、超过可编辑上限、
//! 读不到的文件与链接只计数。指向禁区的链接是受限文件：只计数，不读取、不返回内容。
//! 预览替换与实际替换共用同一匹配与捕获组展开逻辑，绝不从 200 字符截断片段重建替换文本。

use std::collections::HashSet;
use std::path::Path;
use std::time::Instant;

use durio_protocol::app::{
    FileMatches, SearchLimit, SearchOutcome, SearchQuery, SearchStats, SkippedWorkspace, TextMatch,
};
use globset::{Glob, GlobSet, GlobSetBuilder};
use ignore::DirEntry;
use regex::{Captures, Regex, RegexBuilder};

use super::{Limits, ScopedRoot, relative_to, walk_failure, walker};
use crate::editor::{Decoded, EDIT_BYTES, decode, version};
use crate::workspace::ProtectedDirs;

/// 匹配前后保留的上下文（字符数）。
const BEFORE_CHARS: usize = 40;
const AFTER_CHARS: usize = 80;
/// 匹配与替换预览片段最多交回的字符数（实际替换始终用完整未截断字节区间与全文计算）。
pub(crate) const MATCH_CHARS: usize = 200;

pub(crate) enum SearchInputError {
    InvalidPattern(String),
    InvalidGlob { glob: String, detail: String },
}

impl SearchInputError {
    fn into_outcome(self) -> SearchOutcome {
        match self {
            Self::InvalidPattern(detail) => SearchOutcome::InvalidPattern { detail },
            Self::InvalidGlob { glob, detail } => SearchOutcome::InvalidGlob { glob, detail },
        }
    }
}

/// 单源匹配器产出的一处精确匹配：携带解码全文中的精确 UTF-8 字节区间（严格位于行尾之前）、
/// UTF-16 行列位置（与 Monaco 一致）、供界面展示的截断片段，以及按全文计算的完整未截断替换文本。
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct MatchedSpan {
    pub(crate) match_index: u32,
    pub(crate) byte_start: usize,
    pub(crate) byte_end: usize,
    pub(crate) line: u32,
    pub(crate) column: u32,
    pub(crate) length: u32,
    pub(crate) before: String,
    pub(crate) text: String,
    pub(crate) after: String,
    pub(crate) replacement: Option<String>,
}

impl MatchedSpan {
    pub(crate) fn replacement_preview(&self) -> String {
        self.replacement
            .as_deref()
            .map(|r| truncate_chars(r, MATCH_CHARS))
            .unwrap_or_default()
    }
}

pub(crate) fn truncate_chars(text: &str, max_chars: usize) -> String {
    text.chars().take(max_chars).collect()
}

/// 搜索与替换共用的单一模式编译入口：非正则时按字面；整词时两端要求单词边界；不区分大小写时忽略大小写。
pub(crate) fn compile_pattern(query: &SearchQuery) -> Result<Regex, SearchInputError> {
    if query.text.is_empty() {
        return Err(SearchInputError::InvalidPattern("搜索内容为空".to_owned()));
    }
    let text = if query.regex {
        query.text.clone()
    } else {
        regex::escape(&query.text)
    };
    let text = if query.whole_word {
        format!(r"\b(?:{text})\b")
    } else {
        text
    };
    RegexBuilder::new(&text)
        .case_insensitive(!query.case_sensitive)
        .build()
        .map_err(|e| SearchInputError::InvalidPattern(e.to_string()))
}

pub(crate) fn compile_globs(patterns: &[String]) -> Result<GlobSet, SearchInputError> {
    let mut set = GlobSetBuilder::new();
    for pattern in patterns {
        let glob = Glob::new(pattern).map_err(|e| SearchInputError::InvalidGlob {
            glob: pattern.clone(),
            detail: e.to_string(),
        })?;
        set.add(glob);
    }
    set.build().map_err(|e| SearchInputError::InvalidGlob {
        glob: patterns.join(", "),
        detail: e.to_string(),
    })
}

/// 单源捕获组展开：非正则按原样字面替换；正则模式支持 `$0`/`$&`、`$1`/`${1}`、`$name` 与 `$$`。
pub(crate) fn expand_replacement(
    caps: &Captures<'_>,
    replacement: &str,
    regex_mode: bool,
) -> String {
    if !regex_mode {
        return replacement.to_owned();
    }
    let normalized = normalize_regex_replacement(replacement);
    let mut out = String::new();
    caps.expand(&normalized, &mut out);
    out
}

/// 将未转义的 `$&` 统一映射为 `${0}`，其余 `$1`/`${1}`/`$name`/`$$` 原样交由 Rust `regex` 展开。
fn normalize_regex_replacement(replacement: &str) -> String {
    let mut out = String::with_capacity(replacement.len());
    let mut chars = replacement.chars().peekable();
    while let Some(ch) = chars.next() {
        if ch == '$' {
            match chars.peek().copied() {
                Some('$') => {
                    out.push('$');
                    out.push(chars.next().unwrap());
                }
                Some('&') => {
                    chars.next();
                    out.push_str("${0}");
                }
                _ => out.push('$'),
            }
        } else {
            out.push(ch);
        }
    }
    out
}

/// 单源扫描结果：采集到的匹配片段及是否因命中单次匹配上限而提前截断。
#[derive(Debug, Clone)]
pub(crate) struct ScanResult {
    pub(crate) spans: Vec<MatchedSpan>,
    pub(crate) truncated: bool,
}

/// 单源逐行扫描：保持每个匹配严格落在行内容内（绝不触碰行尾 `\r` / `\n`），记录精确字节区间与未截断替换结果。
/// `remaining_limit` 为 `Some(n)` 时最多采集 `n` 处匹配（用于全局上限统计）；一旦遇到第 `n + 1` 处非空匹配即设
/// `truncated = true` 并立即停止，避免最后/唯一文件或脏缓冲溢出上限时静默丢弃匹配。空匹配跳过。
pub(crate) fn scan_text(
    pattern: &Regex,
    text: &str,
    replacement: Option<(&str, bool)>,
    remaining_limit: Option<u64>,
) -> ScanResult {
    let mut found = Vec::new();
    let mut offset = 0usize;
    let mut line_index = 0usize;
    let mut match_index = 0u32;
    while offset <= text.len() {
        let rest = &text[offset..];
        let (line_with_cr, next_offset) = match rest.find('\n') {
            Some(nl) => (&rest[..nl], offset + nl + 1),
            None => (rest, text.len() + 1),
        };
        let line = line_with_cr.strip_suffix('\r').unwrap_or(line_with_cr);
        for caps in pattern.captures_iter(line) {
            let Some(m) = caps.get(0).filter(|m| !m.is_empty()) else {
                continue;
            };
            if remaining_limit.is_some_and(|limit| found.len() as u64 >= limit) {
                return ScanResult {
                    spans: found,
                    truncated: true,
                };
            }
            let (before, matched, after) = (&line[..m.start()], m.as_str(), &line[m.end()..]);
            let skip = before.chars().count().saturating_sub(BEFORE_CHARS);
            let replaced =
                replacement.map(|(rep, regex_mode)| expand_replacement(&caps, rep, regex_mode));
            found.push(MatchedSpan {
                match_index,
                byte_start: offset + m.start(),
                byte_end: offset + m.end(),
                line: line_index as u32 + 1,
                column: utf16_len(before) + 1,
                length: utf16_len(matched),
                before: before.chars().skip(skip).collect(),
                text: truncate_chars(matched, MATCH_CHARS),
                after: truncate_chars(after, AFTER_CHARS),
                replacement: replaced,
            });
            match_index += 1;
        }
        line_index += 1;
        offset = next_offset;
    }
    ScanResult {
        spans: found,
        truncated: false,
    }
}

/// 按精确字节区间替换选中的匹配项，未改动行的原始行尾与全部非匹配字节原样保留。
/// 返回 `Some((new_text, replaced_count))`；没有选中任何有效匹配时返回 `None`。
pub(crate) fn apply_spans(
    text: &str,
    spans: &[MatchedSpan],
    selected_indices: Option<&[u32]>,
) -> Option<(String, u32)> {
    let filter: Option<HashSet<u32>> = selected_indices.map(|ids| ids.iter().copied().collect());
    let mut out = String::with_capacity(text.len());
    let mut cursor = 0usize;
    let mut replaced = 0u32;
    for span in spans {
        if let Some(ref set) = filter
            && !set.contains(&span.match_index)
        {
            continue;
        }
        let Some(ref rep) = span.replacement else {
            continue;
        };
        if span.byte_start < cursor || span.byte_end > text.len() {
            continue;
        }
        out.push_str(&text[cursor..span.byte_start]);
        out.push_str(rep);
        cursor = span.byte_end;
        replaced += 1;
    }
    if replaced == 0 {
        return None;
    }
    out.push_str(&text[cursor..]);
    Some((out, replaced))
}

pub(super) fn run(
    roots: &[ScopedRoot],
    skipped_workspaces: Vec<SkippedWorkspace>,
    query: &SearchQuery,
    limits: Limits,
    protected: &ProtectedDirs,
) -> SearchOutcome {
    let prepared = compile_pattern(query).and_then(|pattern| {
        Ok((
            pattern,
            compile_globs(&query.include)?,
            compile_globs(&query.exclude)?,
        ))
    });
    let (pattern, include, exclude) = match prepared {
        Ok(prepared) => prepared,
        Err(error) => return error.into_outcome(),
    };
    let mut search = Search {
        pattern,
        include,
        exclude,
        protected,
        limits,
        started: Instant::now(),
        files: Vec::new(),
        stats: SearchStats {
            searched: 0,
            matches: 0,
            limit: None,
            binary: 0,
            too_large: 0,
            restricted: 0,
            links: 0,
            unreadable: Vec::new(),
            skipped_workspaces,
        },
    };
    'roots: for scoped in roots {
        if let Some(limit) = search.reached() {
            search.stats.limit = Some(limit);
            break;
        }
        for entry in walker(&scoped.root, query.include_ignored, |_| true).build() {
            if let Some(limit) = search.reached() {
                search.stats.limit = Some(limit);
                break 'roots;
            }
            match entry {
                Ok(entry) => search.entry(scoped, &entry),
                Err(e) => search.stats.unreadable.push(walk_failure(scoped, &e)),
            }
            if search.stats.limit.is_some() {
                break 'roots;
            }
        }
    }
    SearchOutcome::Searched {
        files: search.files,
        stats: search.stats,
    }
}

struct Search<'a> {
    pattern: Regex,
    include: GlobSet,
    exclude: GlobSet,
    protected: &'a ProtectedDirs,
    limits: Limits,
    started: Instant,
    files: Vec<FileMatches>,
    stats: SearchStats,
}

impl Search<'_> {
    /// 已达到的上限；之后不再读取文件。
    fn reached(&self) -> Option<SearchLimit> {
        if self.stats.matches >= self.limits.matches {
            Some(SearchLimit::Matches)
        } else if self.files.len() >= self.limits.files {
            Some(SearchLimit::Files)
        } else if self.started.elapsed() >= self.limits.time {
            Some(SearchLimit::Time)
        } else {
            None
        }
    }

    fn entry(&mut self, scoped: &ScopedRoot, entry: &DirEntry) {
        let Some(file_type) = entry.file_type().filter(|t| !t.is_dir()) else {
            return;
        };
        let rel = relative_to(&scoped.root, entry.path());
        let included = self.include.is_empty() || self.include.is_match(&rel);
        if !included || self.exclude.is_match(&rel) {
            return;
        }
        if file_type.is_symlink() {
            self.link(entry.path());
        } else if file_type.is_file() {
            self.file(scoped, entry.path(), rel);
        }
    }

    /// 链接不跟随；指向禁区的计为受限文件。
    fn link(&mut self, path: &Path) {
        let restricted = path
            .canonicalize()
            .is_ok_and(|real| self.protected.holds(&real));
        if restricted {
            self.stats.restricted += 1;
        } else {
            self.stats.links += 1;
        }
    }

    fn file(&mut self, scoped: &ScopedRoot, path: &Path, rel: String) {
        let read = std::fs::metadata(path).and_then(|m| {
            if m.len() > EDIT_BYTES {
                Ok(None)
            } else {
                std::fs::read(path).map(Some)
            }
        });
        let bytes = match read {
            Ok(Some(bytes)) => bytes,
            Ok(None) => return self.stats.too_large += 1,
            Err(e) => {
                return self
                    .stats
                    .unreadable
                    .push(durio_protocol::app::UnreadablePath {
                        workspace_id: scoped.workspace_id.clone(),
                        workspace_label: scoped.workspace_label.clone(),
                        path: rel,
                        problem: crate::workspace::access_problem(&e),
                    });
            }
        };
        let Decoded::Text(_, text) = decode(&bytes) else {
            return self.stats.binary += 1;
        };
        self.stats.searched += 1;
        let remaining = self.limits.matches.saturating_sub(self.stats.matches);
        let scanned = scan_text(&self.pattern, &text, None, Some(remaining));
        if scanned.truncated {
            self.stats.limit = Some(SearchLimit::Matches);
        }
        if !scanned.spans.is_empty() {
            self.stats.matches += scanned.spans.len() as u64;
            let matches = scanned
                .spans
                .into_iter()
                .map(|s| TextMatch {
                    line: s.line,
                    column: s.column,
                    length: s.length,
                    before: s.before,
                    text: s.text,
                    after: s.after,
                })
                .collect();
            self.files.push(FileMatches {
                workspace_id: scoped.workspace_id.clone(),
                workspace_label: scoped.workspace_label.clone(),
                path: rel,
                version: version(&bytes),
                matches,
            });
        }
    }
}

fn utf16_len(text: &str) -> u32 {
    text.encode_utf16().count() as u32
}
