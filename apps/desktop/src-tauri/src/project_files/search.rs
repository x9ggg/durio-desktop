//! 全局搜索（票 22「全局搜索」，不含替换）：按遍历规则逐个读取文件，按编辑器的解码规则只搜索文本；
//! 二进制、不能可靠解码、超过可编辑上限、读不到的文件与链接只计数。指向禁区的链接是受限文件：只计数，
//! 不读取、不返回内容。

use std::path::Path;
use std::time::Instant;

use durio_protocol::app::{
    FileMatches, SearchLimit, SearchOutcome, SearchQuery, SearchStats, SkippedWorkspace, TextMatch,
};
use globset::{Glob, GlobSet, GlobSetBuilder};
use ignore::DirEntry;
use regex::{Regex, RegexBuilder};

use super::{Limits, ScopedRoot, relative_to, walk_failure, walker};
use crate::editor::{Decoded, EDIT_BYTES, decode, version};
use crate::workspace::ProtectedDirs;

/// 匹配前后保留的上下文（字符数）。
const BEFORE_CHARS: usize = 40;
const AFTER_CHARS: usize = 80;
/// 匹配文本本身最多交回的字符数（长度仍按完整匹配计）。
const MATCH_CHARS: usize = 200;

enum SearchInputError {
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

pub(super) fn run(
    roots: &[ScopedRoot],
    skipped_workspaces: Vec<SkippedWorkspace>,
    query: &SearchQuery,
    limits: Limits,
    protected: &ProtectedDirs,
) -> SearchOutcome {
    let prepared = pattern(query)
        .and_then(|pattern| Ok((pattern, globs(&query.include)?, globs(&query.exclude)?)));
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
        }
    }
    SearchOutcome::Searched {
        files: search.files,
        stats: search.stats,
    }
}

/// 搜索模式：非正则时按字面；整词时两端要求单词边界；不区分大小写时忽略大小写。
fn pattern(query: &SearchQuery) -> Result<Regex, SearchInputError> {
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

fn globs(patterns: &[String]) -> Result<GlobSet, SearchInputError> {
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
        let matches = self.scan(&text);
        if !matches.is_empty() {
            self.files.push(FileMatches {
                workspace_id: scoped.workspace_id.clone(),
                workspace_label: scoped.workspace_label.clone(),
                path: rel,
                version: version(&bytes),
                matches,
            });
        }
    }

    /// 逐行查找；到达匹配上限时停下。空匹配不算。
    fn scan(&mut self, text: &str) -> Vec<TextMatch> {
        let mut found = Vec::new();
        for (index, line) in text.split('\n').enumerate() {
            let line = line.strip_suffix('\r').unwrap_or(line);
            for m in self.pattern.find_iter(line).filter(|m| !m.is_empty()) {
                if self.stats.matches >= self.limits.matches {
                    return found;
                }
                self.stats.matches += 1;
                found.push(text_match(index, line, m.start(), m.end()));
            }
        }
        found
    }
}

/// 第 `index` 行（从 0 起）中 `start..end` 处的匹配。
fn text_match(index: usize, line: &str, start: usize, end: usize) -> TextMatch {
    let (before, matched, after) = (&line[..start], &line[start..end], &line[end..]);
    let skip = before.chars().count().saturating_sub(BEFORE_CHARS);
    TextMatch {
        line: index as u32 + 1,
        column: utf16_len(before) + 1,
        length: utf16_len(matched),
        before: before.chars().skip(skip).collect(),
        text: matched.chars().take(MATCH_CHARS).collect(),
        after: after.chars().take(AFTER_CHARS).collect(),
    }
}

fn utf16_len(text: &str) -> u32 {
    text.encode_utf16().count() as u32
}
