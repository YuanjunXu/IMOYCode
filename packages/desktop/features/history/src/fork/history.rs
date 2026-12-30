//! 分叉弹窗按需加载旧消息，保留服务端顺序和撤销边界。

use std::collections::hash_map::Entry;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Weak};

use opencode_kit::client::Server;
use opencode_kit::mention;
use opencode_kit::model::{Message, ProseText, SessionInfo, Transcript, parse_message};
use opencode_kit::servers::ServerKey;
use rune::LocalTime;
use serde_json::Value;

use crate::message_nav::jump::{TranscriptStamp, transcript_stamp};
use super::{FULL_SESSION_KEY, ForkHost, ForkModal, ForkState, ForkableMessage, set_modal_active};

const MAX_HISTORY_PAGES: usize = 50;
const MAX_HISTORY_BYTES: usize = 32 * 1024 * 1024;

#[derive(Debug)]
pub struct HistoryRequest {
    pub server: ServerKey,
    pub session: String,
    pub request_gen: u64,
    pub cancel: Arc<AtomicBool>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Coverage { Complete, Partial }

pub struct HistoryReply {
    pub server: ServerKey,
    pub session: String,
    pub request_gen: u64,
    raw: Vec<Value>,
    coverage: Coverage,
}

#[derive(Clone, Debug)]
pub(crate) struct FetchedPrompt {
    pub(crate) id: String,
    pub(crate) text: ProseText,
}

/// 供其他窗口回收用户消息元数据时检查。
#[derive(Clone, Debug)]
pub struct FetchedRef(Weak<[FetchedPrompt]>);

impl FetchedRef {
    pub fn visit_user_message_ids(&self, visit: &mut impl FnMut(&str)) {
        let Some(entries) = self.0.upgrade() else { return };
        visit_entries(&entries, visit);
    }
}

fn visit_entries(entries: &[FetchedPrompt], visit: &mut impl FnMut(&str)) {
    for entry in entries {
        visit(&entry.id);
    }
}

// 关闭或替换弹窗时取消下一页读取。
#[derive(Debug, Default)]
struct CancelOnDrop(Arc<AtomicBool>);

impl Clone for CancelOnDrop {
    fn clone(&self) -> Self {
        Self(Arc::new(AtomicBool::new(self.0.load(Ordering::Relaxed))))
    }
}

impl Drop for CancelOnDrop {
    fn drop(&mut self) {
        self.0.store(true, Ordering::Relaxed);
    }
}

#[derive(Clone, Debug)]
enum State {
    Local,
    Loading { server: ServerKey, generation: u64, cancel: CancelOnDrop },
    Loaded { entries: Arc<[FetchedPrompt]>, coverage: Coverage },
}

enum Event {
    Load { server: ServerKey, generation: u64 },
    Finished { entries: Arc<[FetchedPrompt]>, coverage: Coverage },
}

#[derive(Clone, Debug)]
pub struct ForkHistory {
    session: String,
    allow_full: bool,
    state: State,
}

impl ForkHistory {
    pub(super) fn new(session: String, allow_full: bool) -> Self {
        Self { session, allow_full, state: State::Local }
    }

    fn step(&mut self, event: Event) -> Option<HistoryRequest> {
        match (&self.state, event) {
            (State::Local, Event::Load { server, generation }) => {
                let cancel = CancelOnDrop::default();
                let request = HistoryRequest {
                    server: server.clone(), session: self.session.clone(), request_gen: generation,
                    cancel: Arc::clone(&cancel.0),
                };
                self.state = State::Loading { server, generation, cancel };
                Some(request)
            }
            (State::Loading { .. }, Event::Finished { entries, coverage }) => {
                self.state = State::Loaded { entries, coverage };
                None
            }
            _ => None,
        }
    }

    fn snapshot(&self) -> (&[FetchedPrompt], bool) {
        match &self.state {
            State::Local => (&[], true),
            State::Loading { .. } => (&[], false),
            State::Loaded { entries, coverage } => (entries, *coverage == Coverage::Complete),
        }
    }

    pub(super) fn visit_user_message_ids(&self, visit: &mut impl FnMut(&str)) {
        visit_entries(self.snapshot().0, visit);
    }

    pub(super) fn fetched_ref(&self) -> Option<FetchedRef> {
        let State::Loaded { entries, .. } = &self.state else { return None };
        (!entries.is_empty()).then(|| FetchedRef(Arc::downgrade(entries)))
    }

    pub(crate) fn estimated_bytes(&self, seen_bytes: &mut HashSet<usize>) -> usize {
        let mut total = self.session.capacity();
        if let State::Loading { server, .. } = &self.state
            && !server.0.is_empty()
            && seen_bytes.insert(Arc::as_ptr(&server.0).cast::<()>().addr())
        {
            total = total.saturating_add(server.0.len());
        }
        if let State::Loaded { entries, .. } = &self.state
            && !entries.is_empty() && seen_bytes.insert(Arc::as_ptr(entries).cast::<()>().addr())
        {
            total = total.saturating_add(entries.len().saturating_mul(size_of::<FetchedPrompt>()));
            for entry in entries.iter() {
                total = total.saturating_add(entry.id.capacity()).saturating_add(entry.text.heap_bytes());
            }
        }
        total
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
struct ForkCacheKey {
    transcript: Option<TranscriptStamp>,
    shown: usize,
    allow_full: bool,
    locale_tag: &'static str,
    full_label: &'static str,
    sys_locale: usize,
}

pub(super) struct ForkCache {
    key: ForkCacheKey,
    session: Box<str>,
    revert: Option<Box<str>>,
    options: Rc<[ForkableMessage]>,
    query: Box<str>,
    filtered: Rc<[ForkableMessage]>,
}

impl ForkCache {
    pub(super) fn estimated_bytes(&self) -> usize {
        let mut total = self.session.len() + self.query.len() + self.revert.as_ref().map_or(0, |r| r.len());
        let slices = [&self.options, &self.filtered];
        let count = if Rc::ptr_eq(&self.options, &self.filtered) { 1 } else { 2 };
        for rows in &slices[..count] {
            total = total.saturating_add(size_of_val(rows.as_ref()));
            for row in rows.iter() {
                total = total.saturating_add(row.id.capacity())
                    .saturating_add(row.text.capacity()).saturating_add(row.time.capacity());
            }
        }
        total
    }
}

pub async fn fetch(server: &Server, request: &HistoryRequest) -> HistoryReply {
    let mut pages = crate::prompts::Pages::default();
    let mut raw = Vec::new();
    let mut bytes = 0usize;
    let mut coverage = Coverage::Partial;
    'read: for _ in 0..MAX_HISTORY_PAGES {
        if request.cancel.load(Ordering::Relaxed) { break; }
        let Ok(Some(page)) = pages.next(server, &request.session).await else { break };
        if request.cancel.load(Ordering::Relaxed) { break; }
        // 重试成功后才替换上次的部分结果。
        if page.restart {
            raw.clear();
            bytes = 0;
        }
        for message in page.messages {
            let Some(room) = MAX_HISTORY_BYTES.checked_sub(bytes + size_of::<Value>()) else { break 'read };
            let Some(heap) = opencode_kit::json::value_heap_bytes_within(&message, 16_384, room) else { break 'read };
            bytes += size_of::<Value>() + heap;
            raw.push(message);
        }
        if pages.finished() {
            coverage = Coverage::Complete;
            break;
        }
    }
    HistoryReply {
        server: request.server.clone(), session: request.session.clone(), request_gen: request.request_gen, raw, coverage,
    }
}

pub(super) fn start_load(host: &mut dyn ForkHost, server: ServerKey) {
    let f = host.fork_mut();
    let ForkModal::Open { history, .. } = &mut f.modal else { return };
    f.history_seq = f.history_seq.wrapping_add(1);
    let Some(request) = history.step(Event::Load { server, generation: f.history_seq }) else { return };
    if !host.spawn_history_load(request)
        && let ForkModal::Open { history, .. } = &mut host.fork_mut().modal
    {
        history.step(Event::Finished { entries: Arc::default(), coverage: Coverage::Partial });
    }
}

pub fn apply_reply(host: &mut dyn ForkHost, reply: HistoryReply) {
    let ForkModal::Open { history, .. } = &host.fork().modal else { return };
    let State::Loading { server, generation, cancel } = &history.state else { return };
    if *generation != reply.request_gen || *server != reply.server || history.session != reply.session
        || host.active_session_id() != Some(&reply.session) || cancel.0.load(Ordering::Relaxed)
    {
        return;
    }
    let parsed = {
        let transcript = host.transcript(&reply.session);
        let mut seen = HashSet::with_capacity(reply.raw.len());
        let mut out = Vec::with_capacity(reply.raw.len());
        // 服务端按序号倒序返回，ID 和时间都不能代替序号。
        for m in reply.raw.iter().rev() {
            let Some(id) = m["id"].as_str().filter(|id| !id.is_empty()) else { continue };
            if !seen.insert(id) {
                continue;
            }
            // 复用已加载的正文，压缩旧页后仍可选择这条消息。
            let loaded = transcript.and_then(|t| t.messages.get(t.hot_index_of(id)?));
            if let Some(Message::User { id, text }) = loaded {
                out.push(FetchedPrompt { id: id.clone(), text: text.clone() });
            } else if let Some(Message::User { id, mut text }) = parse_message(m) {
                text.settle();
                out.push(FetchedPrompt { id, text });
            }
        }
        Arc::<[FetchedPrompt]>::from(out)
    };
    let needs_active = {
        let f = host.fork_mut();
        let ForkModal::Open { active, history, .. } = &mut f.modal else { return };
        history.step(Event::Finished { entries: parsed, coverage: reply.coverage });
        let needs_active = active.is_none();
        f.clear_cache();
        needs_active
    };
    if needs_active {
        let first = cached_filtered(host).1.first().map(|m| m.id.clone());
        set_modal_active(host, first);
    }
}

pub(super) fn snapshot_for<'a>(fork: &'a ForkState, session: &str) -> (&'a [FetchedPrompt], bool) {
    match &fork.modal {
        ForkModal::Open { history, .. } if history.session == session => history.snapshot(),
        ForkModal::Open { .. } | ForkModal::Closed => (&[], true),
    }
}

pub(super) fn allow_full(fork: &ForkState, session: &str) -> bool {
    matches!(&fork.modal, ForkModal::Open { history, .. } if history.session == session && history.allow_full)
}

pub(super) fn section_note(fork: &ForkState, session: &str) -> &'static str {
    if let ForkModal::Open { history, .. } = &fork.modal && history.session == session {
        match history.state {
            State::Loading { .. } => return opencode_i18n::t!("dialog.jump.loading"),
            State::Loaded { coverage: Coverage::Partial, .. } => return opencode_i18n::t!("dialog.jump.failed"),
            _ => {}
        }
    }
    opencode_i18n::t!("dialog.fork.description")
}

pub(super) fn find_body(fork: &ForkState, session: &str, message_id: &str) -> Option<String> {
    snapshot_for(fork, session).0.iter().find(|p| p.id == message_id)
        .map(|p| p.text.as_cow().into_owned())
}

fn created_opt(id: &str) -> Option<i64> {
    opencode_kit::model::user_created(id)
        .or_else(|| mention::user_created(id))
        .or_else(|| {
            let hex = id.strip_prefix("msg_")?.get(..12)?;
            u64::from_str_radix(hex, 16).ok().map(|v| (v >> 12) as i64).filter(|&v| v > 1_500_000_000_000)
        })
}

fn short_time(id: &str, sys_locale: usize) -> String {
    let moment = |ms| session_view::turn_errors::moment(LocalTime::at(ms));
    created_opt(id)
        .map(|ms| opencode_i18n::date::format_in(sys_locale, opencode_i18n::date::Style::Time, moment(ms)))
        .unwrap_or_default()
}

fn format_prompt(id: &str, text: &ProseText, sys_locale: usize) -> Option<ForkableMessage> {
    if text.is_blank() {
        return None;
    }
    let preview: String = text.prefix(800).replace('\n', " ").chars().take(200).collect();
    Some(ForkableMessage { id: id.to_owned(), text: preview, time: short_time(id, sys_locale) })
}

pub(super) fn merged_messages(
    transcript: Option<&Transcript>,
    shown: usize,
    revert: Option<&str>,
    fetched: &[FetchedPrompt],
    complete: bool,
    sys_locale: usize,
) -> Vec<ForkableMessage> {
    if fetched.is_empty() {
        let Some(t) = transcript else { return Vec::new() };
        if !complete && revert.is_some_and(|r| !t.contains_id(r)) {
            return Vec::new();
        }
        let mut out: Vec<ForkableMessage> = t.messages[..shown]
            .iter()
            .filter_map(|m| match m {
                Message::User { id, text } => format_prompt(id, text, sys_locale),
                _ => None,
            })
            .collect();
        out.reverse();
        return out;
    }
    let mut fetched_ids: HashSet<&str> = HashSet::with_capacity(fetched.len());
    for entry in fetched {
        fetched_ids.insert(entry.id.as_str());
    }
    let t_users: Vec<(&str, &ProseText)> = transcript.map_or_else(Vec::new, |t| {
        t.messages
            .iter()
            .filter_map(|m| match m {
                Message::User { id, text } => Some((id.as_str(), text)),
                _ => None,
            })
            .collect()
    });
    let overlap = t_users.iter().position(|&(id, _)| fetched_ids.contains(id));
    let (t_prefix, t_rest) = t_users.split_at(overlap.unwrap_or(0));
    let cap = fetched.len().saturating_add(t_prefix.len()).saturating_add(t_rest.len());
    let mut all: Vec<(&str, &ProseText)> = Vec::with_capacity(cap);
    let mut index: HashMap<&str, usize> = HashMap::with_capacity(cap);
    for &(id, text) in t_prefix {
        if let Entry::Vacant(v) = index.entry(id) {
            v.insert(all.len());
            all.push((id, text));
        }
    }
    for entry in fetched {
        let id = entry.id.as_str();
        if let Entry::Vacant(v) = index.entry(id) {
            v.insert(all.len());
            all.push((id, &entry.text));
        }
    }
    for &(id, text) in t_rest {
        match index.get(id).copied() {
            Some(slot) => all[slot].1 = text,
            None => {
                index.insert(id, all.len());
                all.push((id, text));
            }
        }
    }
    if let Some(r) = revert {
        if let Some(pos) = all.iter().position(|&(id, _)| id == r) {
            all.truncate(pos);
        } else if overlap.is_some()
            && let Some(t) = transcript
            && t.contains_id(r)
        {
            let vis: HashSet<&str> = t.visible_user_message_ids(Some(r)).into_iter().collect();
            if let Some(pos) = all.iter().position(|&(id, _)| t.contains_id(id) && !vis.contains(id)) {
                all.truncate(pos);
            } else if let Some(last_t) = all.iter().rposition(|&(id, _)| t.contains_id(id)) {
                all.truncate(last_t + 1);
            } else {
                all.clear();
            }
        } else {
            // 无法定位撤回边界时不展示可能已撤回的消息。
            all.clear();
        }
    }
    all.into_iter().rev().filter_map(|(id, text)| format_prompt(id, text, sys_locale)).collect()
}

pub(super) fn prepend_full(msgs: Vec<ForkableMessage>, full_label: &str, allow_full: bool) -> Vec<ForkableMessage> {
    if msgs.is_empty() && !allow_full {
        return msgs;
    }
    let mut out = Vec::with_capacity(msgs.len() + 1);
    out.push(ForkableMessage { id: FULL_SESSION_KEY.to_owned(), text: full_label.to_owned(), time: String::new() });
    out.extend(msgs);
    out
}

pub(super) fn cached_filtered(host: &dyn ForkHost) -> (bool, Rc<[ForkableMessage]>) {
    let fork = host.fork();
    let query = fork.search.text.trim();
    let Some(session) = host.active_session_id() else { return (false, Rc::from([])) };
    let revert = host.session(session).and_then(SessionInfo::revert);
    let transcript = host.transcript(session);
    let (fetched, complete) = snapshot_for(fork, session);
    let allow_full = host.more_above(session) || allow_full(fork, session);
    if transcript.is_none() && fetched.is_empty() && !allow_full {
        return (false, Rc::from([]));
    }
    let shown = transcript.map_or(0, |t| t.visible_len(revert));
    let (locale_tag, full_label, sys_locale) =
        (opencode_i18n::locale().tag(), opencode_i18n::t!("dialog.fork.full"), opencode_i18n::system_locale());
    let t_stamp = match transcript {
        Some(t) => host.transcript_summary_version(session).map(|sv| Some(transcript_stamp(t, sv))),
        None => Some(None),
    };
    let key = t_stamp.map(|transcript| ForkCacheKey {
        transcript, shown, allow_full, locale_tag, full_label, sys_locale,
    });
    let mut reuse_options: Option<Rc<[ForkableMessage]>> = None;
    if let Some(key) = key
        && let Ok(guard) = fork.cache.try_borrow()
        && let Some(c) = guard.as_ref()
        && c.key == key && c.session.as_ref() == session && c.revert.as_deref() == revert
    {
        if c.query.as_ref() == query {
            return (!c.options.is_empty(), Rc::clone(&c.filtered));
        }
        reuse_options = Some(Rc::clone(&c.options));
    }
    let options = reuse_options.unwrap_or_else(|| {
        Rc::from(prepend_full(merged_messages(transcript, shown, revert, fetched, complete, sys_locale), full_label, allow_full))
    });
    let filtered = if query.is_empty() || options.is_empty() {
        Rc::clone(&options)
    } else {
        let fold = rune_kit::search::Fold::for_language(locale_tag);
        Rc::from(options.iter().filter(|m| fold.contains(&m.text, query)).cloned().collect::<Vec<_>>())
    };
    let any = !options.is_empty();
    if let Some(key) = key
        && let Ok(mut guard) = fork.cache.try_borrow_mut()
    {
        *guard = Some(ForkCache {
            key, session: session.into(), revert: revert.map(Into::into),
            options, query: query.into(), filtered: Rc::clone(&filtered),
        });
    }
    (any, filtered)
}
