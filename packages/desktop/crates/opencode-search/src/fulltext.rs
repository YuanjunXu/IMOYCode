//! Full text's side of the storage contract (`notes/resilience-status.md`, "From SEARCH"): the
//! storage lane answers a quoted `fts_query` with up to 250 newest matching rows; this ranks
//! them, keeps at most two a session, and cuts each row's snippet with its marks.
//! Integer scores only, so equal inputs always order the same.

use std::ops::Range;

#[cfg(not(target_arch = "wasm32"))]
use crate::SearchFold;

/// What a row matched in: weighs it (`better-search.md` 4.4, tier 2).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Kind {
    SessionTitle,
    Draft,
    UserPrompt,
    AssistantReply,
    Tool,
}

#[cfg(not(target_arch = "wasm32"))]
impl Kind {
    fn weight(self) -> i32 {
        match self {
            Kind::SessionTitle => 8_000,
            Kind::Draft => 6_500,
            Kind::UserPrompt => 5_000,
            Kind::AssistantReply => 3_500,
            Kind::Tool => 2_500,
        }
    }
}

/// One row the storage lane returned, with its text as stored.
#[cfg(not(target_arch = "wasm32"))]
#[derive(Clone, Debug)]
pub struct Hit {
    pub session: String,
    /// The message, part or draft it is in; `None` for a session's title.
    pub entity: Option<String>,
    pub kind: Kind,
    pub title: String,
    pub body: String,
    pub updated_ms: i64,
    /// In the window's open project.
    pub active_project: bool,
}

/// A ranked row: its index in the hits, and how many more of its session's rows it stands for.
#[cfg(not(target_arch = "wasm32"))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Ranked {
    pub hit: usize,
    pub more: usize,
}

#[cfg(not(target_arch = "wasm32"))]
fn recency(now_ms: i64, updated_ms: i64) -> i32 {
    const HOUR: i64 = 3_600_000;
    match now_ms.saturating_sub(updated_ms) {
        age if age < HOUR => 2_500,
        age if age < 24 * HOUR => 1_800,
        age if age < 7 * 24 * HOUR => 1_000,
        age if age < 30 * 24 * HOUR => 400,
        _ => 0,
    }
}

/// The query, folded once as each surface folds it, in one phrase.
#[cfg(not(target_arch = "wasm32"))]
struct PreparedQuery {
    mode: SearchFold,
    needle: String,
}

#[cfg(not(target_arch = "wasm32"))]
impl PreparedQuery {
    fn new(query: &str) -> Self {
        let trimmed = query.trim();
        let mode = SearchFold::for_query(trimmed);
        if trimmed.is_empty() {
            return Self {
                mode,
                needle: String::new(),
            };
        }
        let mut joined = String::with_capacity(trimmed.len());
        for (i, word) in trimmed.split_whitespace().enumerate() {
            if i > 0 {
                joined.push(' ');
            }
            joined.push_str(word);
        }
        let needle = if joined.is_ascii() {
            joined.make_ascii_lowercase();
            joined
        } else {
            mode.fold(&joined)
        };
        Self { mode, needle }
    }
}

/// First byte offset `at` in `from..max_start_excl` where `hay[at..]` starts with `pat`,
/// ignoring ASCII case. Caller ensures `hay` is ASCII and `pat` was produced by `SearchFold::fold`
/// (so it contains no uppercase ASCII bytes).
#[cfg(not(target_arch = "wasm32"))]
fn find_ascii_ci(hay: &[u8], pat: &[u8], mut from: usize, max_start_excl: usize) -> Option<usize> {
    if !pat.is_ascii() || pat.len() > hay.len() {
        return None;
    }
    let (&first, tail) = pat.split_first()?;
    let upper = first.to_ascii_uppercase();
    let end = max_start_excl.min(hay.len() - tail.len());
    while from < end {
        let rel = memchr::memchr2(first, upper, &hay[from..end])?;
        let at = from + rel;
        if hay[at + 1..at + pat.len()].eq_ignore_ascii_case(tail) {
            return Some(at);
        }
        from = at + 1;
    }
    None
}

#[cfg(not(target_arch = "wasm32"))]
fn contains_folded(mode: SearchFold, text: &str, needle: &str, scratch: &mut String) -> bool {
    if text.is_ascii() {
        needle.is_empty()
            || find_ascii_ci(text.as_bytes(), needle.as_bytes(), 0, text.len()).is_some()
    } else {
        mode.fold_into(text, scratch);
        scratch.contains(needle)
    }
}

#[cfg(not(target_arch = "wasm32"))]
fn score_prepared(hit: &Hit, query: &PreparedQuery, now_ms: i64, scratch: &mut String) -> i32 {
    let mut score = hit.kind.weight() + recency(now_ms, hit.updated_ms);
    if !query.needle.is_empty() {
        if contains_folded(query.mode, &hit.title, &query.needle, scratch) {
            score += 6_000;
        } else if contains_folded(query.mode, &hit.body, &query.needle, scratch) {
            score += 3_000;
        }
    }
    if hit.active_project {
        score += 3_000;
    }
    score
}

#[cfg(not(target_arch = "wasm32"))]
pub fn score(hit: &Hit, query: &str, now_ms: i64) -> i32 {
    let mut scratch = String::new();
    score_prepared(hit, &PreparedQuery::new(query), now_ms, &mut scratch)
}

/// Best first, at most `per_session` rows a session (its best ones); the last row kept for a
/// session counts the ones left out. Ties go to the newer row, then the session id, then the entity.
#[cfg(not(target_arch = "wasm32"))]
pub fn rank(hits: &[Hit], query: &str, now_ms: i64, per_session: usize) -> Vec<Ranked> {
    if hits.is_empty() {
        return Vec::new();
    }
    let prepared = PreparedQuery::new(query);
    let mut scratch = String::new();
    let mut order: Vec<(i32, usize)> = hits
        .iter()
        .enumerate()
        .map(|(i, h)| (score_prepared(h, &prepared, now_ms, &mut scratch), i))
        .collect();
    order.sort_unstable_by(|(sa, a), (sb, b)| {
        let (ha, hb) = (&hits[*a], &hits[*b]);
        sb.cmp(sa).then(hb.updated_ms.cmp(&ha.updated_ms)).then_with(|| ha.session.cmp(&hb.session)).then_with(|| ha.entity.cmp(&hb.entity))
    });
    let mut kept: Vec<Ranked> = Vec::new();
    let mut seen: std::collections::HashMap<&str, (usize, usize)> = std::collections::HashMap::new();
    for (_, i) in order {
        let entry = seen.entry(hits[i].session.as_str()).or_insert((0, usize::MAX));
        if entry.0 < per_session.max(1) {
            entry.0 += 1;
            entry.1 = kept.len();
            kept.push(Ranked { hit: i, more: 0 });
        } else {
            kept[entry.1].more += 1;
        }
    }
    kept
}

/// A row's line of context: `text` from the body (line breaks as spaces), the query's words
/// marked in it, and whether it was cut before or after.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Snippet {
    pub text: String,
    pub marks: Vec<Range<usize>>,
    pub cut_before: bool,
    pub cut_after: bool,
}

/// 同一轮全文搜索只折叠一次查询词。
#[cfg(not(target_arch = "wasm32"))]
pub struct SnippetQuery {
    mode: SearchFold,
    words: Vec<String>,
}

#[cfg(not(target_arch = "wasm32"))]
impl SnippetQuery {
    pub fn new(query: &str) -> Self {
        let mode = SearchFold::for_query(query.trim());
        let words = query.split_whitespace().map(|w| mode.fold(w)).filter(|w| !w.is_empty()).collect();
        Self { mode, words }
    }

    fn visit(&self, body: &str, mut hit: impl FnMut(Range<usize>) -> bool) {
        if body.is_ascii() {
            for word in &self.words {
                let mut from = 0;
                while let Some(at) = find_ascii_ci(body.as_bytes(), word.as_bytes(), from, body.len()) {
                    from = at + word.len();
                    if !hit(at..from) { break; }
                }
            }
        } else {
            let hay = self.mode.fold_with_map(body);
            for word in &self.words {
                for (at, _) in hay.text().match_indices(word.as_str()) {
                    if let Some(range) = hay.source_range(at..at + word.len()) && !hit(range) {
                        break;
                    }
                }
            }
        }
    }

    // 每个词仅定位首处，长正文分块以限制 Unicode 偏移映射的内存。
    fn first_match(&self, body: &str) -> Option<usize> {
        const BLOCK: usize = 32 * 1024;
        if self.words.is_empty() { return None; }
        let overlap = self.words.iter().map(String::len).max().unwrap_or(0).saturating_mul(4).max(128);
        let mut start = 0;
        while start < body.len() {
            let next = body.floor_char_boundary(start.saturating_add(BLOCK.max(overlap)));
            let end = body.floor_char_boundary(next.saturating_add(overlap));
            let mut first = usize::MAX;
            self.visit(&body[start..end], |range| {
                first = first.min(range.start);
                false
            });
            if first != usize::MAX { return Some(start + first); }
            if end == body.len() { break; }
            start = next;
        }
        None
    }

    pub fn matches(&self, body: &str) -> bool { self.first_match(body).is_some() }

    pub fn window<'a>(&self, body: &'a str, width: usize) -> Option<&'a str> {
        let first = self.first_match(body)?;
        Some(&body[around(body, first, width)])
    }

    pub fn snippet(&self, body: &str, width: usize) -> Option<Snippet> {
        let first = self.first_match(body)?;
        let Range { start, end } = around(body, first, width);
        let mut marks = Vec::new();
        self.visit(&body[start..end], |range| {
            marks.push(range);
            true
        });
        Some(finish_snippet(body, start, end, marks))
    }
}

#[cfg(not(target_arch = "wasm32"))]
fn around(body: &str, first: usize, width: usize) -> Range<usize> {
    let start = match (width / 3).checked_sub(1) {
        Some(skip) => body[..first].char_indices().rev().nth(skip).map_or(0, |(i, _)| i),
        None => first,
    };
    let end = body[start..].char_indices().nth(width).map_or(body.len(), |(i, _)| start + i);
    start..end
}

#[cfg(not(target_arch = "wasm32"))]
pub fn snippet(body: &str, query: &str, width: usize) -> Option<Snippet> {
    SnippetQuery::new(query).snippet(body, width)
}

#[cfg(not(target_arch = "wasm32"))]
fn finish_snippet(body: &str, start: usize, end: usize, mut marks: Vec<Range<usize>>) -> Snippet {
    // Equal `(start, end)` keys are identical ranges, so the unstable sort is exact.
    marks.sort_unstable_by_key(|r| (r.start, r.end));
    marks.dedup_by(|b, a| {
        if b.start <= a.end {
            a.end = a.end.max(b.end);
            true
        } else {
            false
        }
    });
    let mut text = String::with_capacity(end - start);
    for c in body[start..end].chars() {
        text.push(match c {
            '\n' | '\r' | '\t' => ' ',
            _ => c,
        });
    }
    Snippet {
        text,
        marks,
        cut_before: start > 0,
        cut_after: end < body.len(),
    }
}
