//! Editing a queued prompt in the composer, as Desktop's queue does (`queue.ts:70-121, 430-479`,
//! `composer/model.ts:540-560`, `editor/interaction.ts:535-540`, `editor/editor.tsx:358-362`).

use std::ops::Range;

use opencode_kit::client::rewrite::{edited_admission, is_composer_file};
use opencode_kit::client::{PathAttachment, Prompt, message_id};
use opencode_kit::model::{self, Attachment, Delivery, PromptComment};
use opencode_runtime::{ContextFile, DehydratedFile};
use opencode_ui::prompt_history::Entry;
use rune::{Key, KeyEvent, Tx};

use super::QueueHost;
use super::machine::{Effect, Event, Queue, Row};
use super::view::row_label;

/// What the composer holds, or held before an edit opened (`EditStash`): its words and pills,
/// caret, files, paths, context, quotes and mode.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Draft {
    pub entry: Entry,
    pub caret: usize,
    pub files: Vec<Attachment>,
    pub paths: Vec<PathAttachment>,
    pub context: Vec<ContextFile>,
    pub quotes: Vec<PromptComment>,
    pub shell: bool,
}

impl Draft {
    /// 正文保留每次引用，重复附件的标记指向已有卡片。
    pub fn reuse_attachments<'a>(
        &mut self,
        files: impl Iterator<Item = &'a Attachment> + Clone,
        paths: &[PathAttachment],
        stubs: &mut [(usize, DehydratedFile)],
    ) {
        self.paths.retain(|path| !paths.iter().any(|p| p.path == path.path));
        if self.files.is_empty() { return; }
        let mut kept = 0;
        self.files.retain(|file| {
            let Some(existing) = matching_file(files.clone(), file) else {
                kept += 1;
                return true;
            };
            let old = format!("attachment:{}", opencode_kit::prompt::inline_attachment_key(file));
            for (_, key) in &mut self.entry.pills {
                if *key == old {
                    *key = format!("attachment:{}", opencode_kit::prompt::inline_attachment_key(existing));
                }
            }
            // 未加载的附件按完整列表的下标恢复。
            let mut slot = kept;
            for (index, _) in &mut *stubs {
                if *index <= slot { slot += 1; } else { *index -= 1; }
            }
            false
        });
    }

    pub(super) fn same_prompt(&self, other: &Self) -> bool {
        self.entry.text.trim() == other.entry.text.trim()
            && self.entry.pills == other.entry.pills
            && self.files == other.files
            && self.paths == other.paths
            && self.quotes == other.quotes
    }

    /// Nothing to send: no words, files, paths or quotes.
    pub fn is_empty(&self) -> bool {
        self.entry.text.trim().is_empty() && self.files.is_empty() && self.paths.is_empty() && self.quotes.is_empty()
    }
}

/// The queued prompt open in the composer (`ActiveEdit`). `stash` is the draft the composer held
/// before the first row opened; `draft` keeps typed edits across tab switches; `loaded` is what
/// the row originally put in the composer.
#[derive(Clone, Debug, PartialEq)]
pub struct Edit {
    pub id: String,
    pub loaded: Draft,
    pub draft: Draft,
    pub stash: Draft,
}

pub fn append_shifted_pills(
    target: &mut Vec<(Range<usize>, String)>,
    incoming: Vec<(Range<usize>, String)>,
    prefix_len: Option<usize>,
    merged: &str,
) {
    let shift = match prefix_len {
        Some(len) => {
            target.retain(|(r, _)| r.end <= len);
            len.saturating_add(2)
        }
        None => {
            target.clear();
            0
        }
    };
    for (r, id) in incoming {
        let start = r.start.saturating_add(shift);
        let end = r.end.saturating_add(shift);
        if merged.get(start..end).is_some() {
            target.push((start..end, id));
        }
    }
}

fn matching_file<'a>(mut files: impl Iterator<Item = &'a Attachment>, file: &Attachment) -> Option<&'a Attachment> {
    files.find(|f| f.media == file.media && f.bytes == file.bytes)
}

pub fn merge(into: &mut Draft, incoming: Draft) {
    merge_with_stubs(into, incoming, &mut []);
}

pub fn merge_with_stubs(into: &mut Draft, mut incoming: Draft, stubs: &mut [(usize, DehydratedFile)]) {
    incoming.reuse_attachments(into.files.iter(), &into.paths, stubs);
    let into_blank = into.entry.text.trim_end().is_empty();
    let incoming_blank = incoming.entry.text.trim().is_empty();
    if into_blank {
        if !incoming_blank {
            let caret = incoming
                .entry
                .text
                .floor_char_boundary(incoming.caret.min(incoming.entry.text.len()));
            into.entry = incoming.entry;
            into.caret = caret;
        }
    } else if !incoming_blank {
        let prefix_len = into.entry.text.trim_end().len();
        let merged = merged_text(&into.entry.text, &incoming.entry.text);
        append_shifted_pills(&mut into.entry.pills, incoming.entry.pills, Some(prefix_len), &merged);
        into.caret = merged.len();
        into.entry.text = merged;
    }
    into.files.extend(incoming.files);
    into.paths.extend(incoming.paths);
    into.context.extend(incoming.context);
    for q in incoming.quotes {
        if !into.quotes.contains(&q) {
            into.quotes.push(q);
        }
    }
    into.shell |= incoming.shell;
}

/// `appendPrompt`: a paragraph break between two prompts with words; a prompt of only files adds
/// none.
pub fn merged_text(draft: &str, prompt: &str) -> String {
    match (draft.trim_end().is_empty(), prompt.trim().is_empty()) {
        (true, _) => prompt.to_owned(),
        (false, true) => draft.to_owned(),
        (false, false) => format!("{}\n\n{prompt}", draft.trim_end()),
    }
}

fn mention_range(text: &str, m: &serde_json::Value) -> Option<Range<usize>> {
    let (start, end) = (m["start"].as_u64()?, m["end"].as_u64()?);
    let a = opencode_kit::mention::utf16_to_byte(text, usize::try_from(start).ok()?)?;
    let b = opencode_kit::mention::utf16_to_byte(text, usize::try_from(end).ok()?)?;
    (a < b && m["text"].as_str().is_none_or(|t| text.get(a..b) == Some(t))).then_some(a..b)
}

fn file_uri_path(uri: &str) -> Option<String> {
    let raw = uri.strip_prefix("file://")?;
    if raw.is_empty() || raw.contains(['?', '#']) {
        return None;
    }
    let bytes = raw.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%'
            && let (Some(hi), Some(lo)) = (
                bytes.get(i + 1).and_then(|&b| (b as char).to_digit(16)),
                bytes.get(i + 2).and_then(|&b| (b as char).to_digit(16)),
            )
        {
            out.push(((hi << 4) | lo) as u8);
            i += 3;
        } else {
            out.push(bytes[i]);
            i += 1;
        }
    }
    let decoded = String::from_utf8(out).ok()?;
    let is_drive = |s: &str| s.len() >= 2 && s.as_bytes()[0].is_ascii_alphabetic() && s.as_bytes()[1] == b':';
    // 还原 Windows 盘符和 UNC 路径。
    if let Some(rest) = decoded.strip_prefix('/') {
        return Some(if is_drive(rest) { rest.to_owned() } else { decoded });
    }
    if is_drive(&decoded) {
        return Some(decoded);
    }
    Some(format!("//{decoded}"))
}

pub(super) fn queued_draft(item: &model::InboxItem) -> Draft {
    draft_from_payload(item, model::inbox_payload(&item.id).as_ref())
}

pub(super) fn draft_from_payload(item: &model::InboxItem, payload: Option<&serde_json::Value>) -> Draft {
    let id = &item.id;
    let text = &item.text;
    let stored = model::user_files(id);
    let files = if stored.is_empty() { item.files.clone() } else { stored.to_vec() };
    let paths = opencode_kit::mention::user_path_attachments(id).to_vec();
    let quotes = model::user_comments(id).to_vec();
    let mut pills = Vec::new();
    if let Some(payload) = payload {
        let inline = model::user_file_mentions(id);
        for file in payload["files"].as_array().into_iter().flatten() {
            let m = &file["mention"];
            let Some(range) = mention_range(text, m) else { continue };
            let key = if is_composer_file(file) {
                let Some(key) = m["start"].as_u64().and_then(|n| inline.get(&(n as usize))).cloned()
                    .or_else(|| {
                        let parsed = model::parse_attachment(file)?;
                        matching_file(files.iter(), &parsed).map(opencode_kit::prompt::inline_attachment_key)
                    })
                else { continue };
                format!("attachment:{key}")
            } else {
                let uri = file["source"]["uri"].as_str().or_else(|| file["uri"].as_str());
                let Some(path) = uri.and_then(file_uri_path) else { continue };
                let kind = if file["mime"] == "application/x-directory" { "reference" } else { "file" };
                format!("{kind}:{path}")
            };
            pills.push((range, key));
        }
        for (field, key, kind) in [("agents", "name", "agent"), ("skills", "id", "skill")] {
            for entry in payload[field].as_array().into_iter().flatten() {
                if let Some(value) = entry[key].as_str()
                    && let Some(range) = mention_range(text, &entry["mention"])
                {
                    pills.push((range, format!("{kind}:{value}")));
                }
            }
        }
    }
    for path in &paths {
        for m in &path.mentions {
            if let (Some(a), Some(b)) = (
                opencode_kit::mention::utf16_to_byte(text, m.start),
                opencode_kit::mention::utf16_to_byte(text, m.end),
            ) && a < b && text.get(a..b) == Some(m.text.as_str())
            {
                let key = opencode_kit::prompt::path_attachment_key(&path.path);
                pills.push((a..b, format!("attachment:{key}")));
            }
        }
    }
    pills.sort_by_key(|(range, _)| range.start);
    Draft { caret: text.len(), entry: Entry { text: text.clone(), pills }, files, paths, quotes, ..Default::default() }
}

pub fn editing(host: &dyn QueueHost) -> Option<&str> {
    let id = host.active_session_id()?;
    host.queue_ops().get(id).and_then(|q| q.editing())
}

/// The open session's queue rows, as the strip shows them.
pub fn rows(host: &dyn QueueHost, session: &str) -> Vec<Row> {
    let items: Vec<&model::InboxItem> = host.inboxes().get(session).map(|i| i.queued().collect()).unwrap_or_default();
    match host.queue_ops().get(session) {
        Some(q) => q.rows(&items, row_label),
        None => Queue::default().rows(&items, row_label),
    }
}

/// The session's raw server queued rows filtered only by `gone` (`queuedPromptRows(items, [], gone)`).
pub fn base_rows(host: &dyn QueueHost, session: &str) -> Vec<Row> {
    let items: Vec<&model::InboxItem> = host.inboxes().get(session).map(|i| i.queued().collect()).unwrap_or_default();
    match host.queue_ops().get(session) {
        Some(q) => q.base_rows(&items, row_label),
        None => Queue::default().base_rows(&items, row_label),
    }
}

/// A row's words: the queued prompt goes into the composer (`edit.start`).
pub fn edit_queued(host: &mut dyn QueueHost, session: &str, id: &str) -> bool {
    #[cfg(target_arch = "wasm32")]
    { super::rewrite_bridge::edit_queued(host, session, id) }
    #[cfg(not(target_arch = "wasm32"))]
    { edit_queued_impl(host, session, id) }
}

#[inline(never)]
pub(super) fn edit_queued_impl(host: &mut dyn QueueHost, session: &str, id: &str) -> bool {
    if super::core_ops::is_acting(host, session, id) {
        return false;
    }
    if host.has_pending_draft_blobs(session) {
        host.toast_say(
            opencode_i18n::t!("rune.send.loadingAttachments.title").into(),
            opencode_i18n::t!("rune.send.loadingAttachments.description").into(),
        );
        return false;
    }
    let Some(item) = host.inboxes().get(session).and_then(|i| i.queued().find(|i| i.id == id)).cloned() else { return false };
    let loaded = queued_draft(&item);
    let event = Event::EditStart { id: id.to_owned(), reverted: host.has_staged_revert(session), draft: super::core_ops::composer_draft(host), loaded };
    super::core_ops::step_queue(host, session, event);
    host.queue_ops().get(session).and_then(|q| q.editing()) == Some(id)
}

/// Mod+Up: the first queued prompt goes into the composer.
fn edit_first_queued(host: &mut dyn QueueHost) -> bool {
    let Some(id) = host.active_session_id().map(str::to_owned) else { return false };
    let Some(first) = rows(host, &id).into_iter().next() else { return false };
    if edit_queued(host, &id, &first.id) { return true; }
    #[cfg(target_arch = "wasm32")]
    { super::rewrite_bridge::has_pending_edit(&id, &first.id) }
    #[cfg(not(target_arch = "wasm32"))]
    { false }
}

/// The projected prompt after a queue edit, including any rewritten id.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ConfirmedEdit {
    None,
    Queued { id: String },
    Steered { id: String },
}

/// Return (`queue`) or the other delivery (`steer`) while a queued prompt is open: it goes
/// back as the composer has it (`edit.confirm`).
pub fn confirm_edit(host: &mut dyn QueueHost, alternate: bool) -> ConfirmedEdit {
    #[cfg(target_arch = "wasm32")]
    { super::rewrite_bridge::confirm_edit(host, alternate) }
    #[cfg(not(target_arch = "wasm32"))]
    { confirm_edit_impl(host, alternate) }
}

#[inline(never)]
pub(super) fn confirm_edit_impl(host: &mut dyn QueueHost, alternate: bool) -> ConfirmedEdit {
    let Some(session) = host.active_session_id().map(str::to_owned) else {
        return ConfirmedEdit::None;
    };
    let Some(original) = host.queue_ops().get(&session).and_then(|q| q.editing()).map(str::to_owned) else {
        return ConfirmedEdit::None;
    };
    let wire = host.edit_wire();
    let mut refs = host.composer_paths().to_vec();
    for r in &mut refs {
        r.mentions = wire
            .attachment_mentions
            .get(&opencode_kit::prompt::path_attachment_key(&r.path))
            .cloned()
            .unwrap_or_default();
    }
    let inline = opencode_kit::prompt::attachment_inputs_with_mentions(host.composer_files(), &wire.attachment_mentions);
    let draft = super::core_ops::composer_draft(host);
    let was_empty = draft.is_empty();
    let body = opencode_kit::prompt::path_lines(&wire.text, &refs);
    let prompt = Prompt {
        text: opencode_kit::quote::model_text(&body, &draft.quotes),
        files: wire.files.into_iter().chain(inline).collect(),
        agents: wire.agents,
        skills: wire.skills,
        display_text: Some(wire.display),
        attachments: refs,
        comments: draft.quotes.clone(),
        ..Default::default()
    };
    let payload = model::inbox_payload(&original).unwrap_or_else(|| {
        serde_json::json!({
            "text": host.inboxes().get(&session).and_then(|i| i.items.iter().find(|i| i.id == original)).map(|i| i.text.clone()).unwrap_or_default()
        })
    });
    let ids: Vec<String> = (0..host.inboxes().get(&session).map_or(0, |i| i.queued().count()).max(1))
        .map(|_| message_id())
        .collect();
    let first_new_id = ids.first().cloned();
    let event = Event::EditConfirm {
        delivery: if alternate { Delivery::Steer } else { Delivery::Queue },
        reverted: host.has_staged_revert(&session),
        prompt: draft,
        admission: edited_admission(&session, &payload, &prompt),
        ids,
        now: host.clock(),
    };
    super::core_ops::step_queue(host, &session, event);
    if was_empty || host.queue_ops().get(&session).and_then(|q| q.editing()).is_some() {
        return ConfirmedEdit::None;
    }
    if alternate {
        let is_steered = |cid: &str| {
            host.inboxes()
                .get(&session)
                .is_some_and(|i| i.items.iter().any(|it| it.id == cid && it.delivery == Delivery::Steer))
        };
        if let Some(nid) = first_new_id.as_ref().filter(|nid| is_steered(nid)) {
            return ConfirmedEdit::Steered { id: nid.clone() };
        }
        if is_steered(&original) {
            return ConfirmedEdit::Steered { id: original };
        }
    }
    let current = super::core_ops::rows(host, &session);
    let Some(row) = current.iter().find(|r| {
        r.id == original || first_new_id.as_deref().is_some_and(|nid| r.id == nid)
    }) else {
        return ConfirmedEdit::None;
    };
    super::core_ops::bump_edit_gen(host, session, &row.id);
    ConfirmedEdit::Queued { id: row.id.clone() }
}

/// Parks an open edit in `session` when its composer swaps out (`show_draft`).
pub fn park_edit(host: &mut dyn QueueHost, session: &str) {
    if host.queue_ops().get(session).and_then(|q| q.editing()).is_none() {
        return;
    }
    let draft = composer_draft(host);
    let Some(queue) = host.queue_ops_mut().get_mut(session) else { return };
    for effect in queue.step(Event::EditPark { draft }, &[], &[]) {
        if let Effect::Park(stash) = effect {
            put_draft(host, stash, false);
        }
    }
}

/// Resumes a parked edit in `session` after its draft swaps into the composer (`show_draft`).
pub fn resume_edit(host: &mut dyn QueueHost, session: &str) {
    if host.queue_ops().get(session).and_then(|q| q.editing()).is_none() {
        return;
    }
    let stash = composer_draft(host);
    let Some(queue) = host.queue_ops_mut().get_mut(session) else { return };
    for effect in queue.step(Event::EditResume { stash }, &[], &[]) {
        if let Effect::Resume(draft) = effect {
            put_draft(host, draft, false);
        }
    }
}

/// Closes an open edit in `session` (e.g. when its tab closes).
pub fn leave_edit(host: &mut dyn QueueHost, session: &str) {
    if host.queue_ops().get(session).and_then(|q| q.editing()).is_some() {
        super::step_queue(host, session, Event::Leave);
    }
}

/// Closes every open edit across all sessions (window close or app quit).
pub fn leave_edits(host: &mut dyn QueueHost) {
    let editing_sessions: Vec<String> = host
        .queue_ops()
        .iter()
        .filter(|(_, q)| q.editing().is_some())
        .map(|(s, _)| s.clone())
        .collect();
    for session in editing_sessions {
        super::step_queue(host, &session, Event::Leave);
    }
}

/// Steps [`Event::Leave`] on a removed `(session, queue)` entry.
pub fn leave_removed_queue(host: &mut dyn QueueHost, session: &str, queue: &mut Queue) {
    for effect in queue.step(Event::Leave, &[], &[]) {
        let _ = apply_draft_effect(host, session, effect);
    }
}

/// Escape cancels an open edit; Mod+Up opens the first queued prompt.
pub fn key(host: &mut dyn QueueHost, ev: &KeyEvent, tx: &mut Tx) -> bool {
    let plain = !ev.mods.shift && !ev.mods.alt;
    if ev.key == Key::Escape && plain && !ev.mods.cmd && !ev.mods.ctrl && editing(host).is_some() {
        let Some(id) = host.active_session_id().map(str::to_owned) else { return false };
        tx.instant();
        super::step_queue(host, &id, Event::EditCancel);
        return true;
    }
    #[cfg(target_arch = "wasm32")]
    if ev.key == Key::Escape
        && plain
        && !ev.mods.cmd
        && !ev.mods.ctrl
        && !super::rewrite_bridge::is_ready()
        && super::rewrite_bridge::has_pending()
        && let Some(id) = host.active_session_id().map(str::to_owned)
        && super::rewrite_bridge::cancel_pending_edit(host, &id)
    {
        tx.instant();
        return true;
    }
    if ev.key == Key::Up && plain && (ev.mods.cmd || ev.mods.ctrl) {
        tx.instant();
        return edit_first_queued(host);
    }
    false
}

/// What the composer holds (`EditStash`).
pub fn composer_draft(host: &dyn QueueHost) -> Draft {
    Draft {
        entry: Entry::of(host.composer()),
        caret: host.composer().range().1,
        files: host.composer_files().to_vec(),
        paths: host.composer_paths().to_vec(),
        context: host.composer_context().to_vec(),
        quotes: host.composer_quotes(),
        shell: host.composer_shell(),
    }
}

/// The composer takes `draft`, focused with the caret at `caret`.
fn put_draft(host: &mut dyn QueueHost, draft: Draft, focus: bool) {
    if draft.shell != host.composer_shell() {
        host.sync_composer_shell(draft.shell);
    }
    let caret = draft.caret.min(draft.entry.text.len());
    draft.entry.put(host.composer_mut(), caret);
    host.set_composer_attachments(draft.files, draft.paths);
    host.set_composer_context(draft.context);
    host.set_composer_quotes(draft.quotes);
    if focus && !opencode_ui::style::touch_controls() {
        host.composer_mut().focused = true;
    }
}

pub fn merge_into_composer(host: &mut dyn QueueHost, draft: Draft) {
    let mut active = composer_draft(host);
    merge(&mut active, draft);
    put_draft(host, active, true);
}

fn restored_draft(mut stash: Draft, current: Draft, keep: Option<Draft>) -> Draft {
    if keep.is_some_and(|k| !current.same_prompt(&k)) {
        merge(&mut stash, current);
    }
    stash
}

/// Carries out the queue's composer effects for `session`; the others go back to the caller.
pub(super) fn apply_draft_effect(host: &mut dyn QueueHost, session: &str, effect: Effect) -> Option<Effect> {
    let shown = host.composer_holds_session(session);
    match effect {
        Effect::Load(draft) if shown => {
            put_draft(host, draft, true);
        }
        Effect::Park(stash) if shown => {
            put_draft(host, stash, false);
        }
        Effect::Resume(draft) if shown => {
            put_draft(host, draft, false);
        }
        Effect::Restore(r) if shown => {
            let current = composer_draft(host);
            put_draft(host, restored_draft(r.stash, current, r.keep), r.focus);
        }
        Effect::Restore(r) => {
            host.set_parked_draft(session, restored_draft(r.stash, r.edited, r.keep));
        }
        Effect::Merge(draft) if shown => merge_into_composer(host, draft),
        Effect::Merge(draft) => host.merge_parked_draft(session, draft),
        Effect::Load(_) | Effect::Park(_) | Effect::Resume(_) => {}
        other => return Some(other),
    }
    None
}
