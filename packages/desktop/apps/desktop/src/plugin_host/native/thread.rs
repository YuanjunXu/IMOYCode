//! The /btw plugin owns the tab. Each open tab has a session, composer and model selection.
use std::collections::HashMap;
use std::sync::Arc;

use opencode_kernel::Slot;
use opencode_kit::model::{ModelRef, Pending};
use opencode_kit::servers::ServerKey;
use opencode_pickers::{self as pickers, Effort, PickerHost, Selection};
use rune::{El, TextEdit, Tracked, Tx, col, spacer, text};
use session_view::composer;

use crate::App;
use crate::palette::Pal;
use crate::servers::runtime::active;

pub(crate) static THREADS: Slot<Threads> = Slot::new();

#[derive(Default)]
pub(crate) struct Threads(HashMap<String, Thread>);

struct Owner {
    server: ServerKey,
    parent: Box<str>,
}

struct Thread {
    owner: Arc<Owner>,
    state: State,
}

enum State {
    Opening,
    Failed(String),
    Open(Box<Draft>),
}

struct Draft {
    selection: Selection,
    edit: TextEdit,
    phase: Phase,
}

enum Phase {
    Ready,
    Submitting,
}

enum Write {
    Sending(String),
    Switching(ModelRef),
    Stopping,
}

enum Event {
    Loaded(Result<Selection, String>),
    Selected(ModelRef),
    Submit(Write),
    Finished(Write, bool),
}

fn step(state: &mut State, event: Event) -> Option<Write> {
    match (state, event) {
        (slot @ State::Opening, Event::Loaded(result)) => {
            *slot = match result {
                Ok(selection) => State::Open(Box::new(Draft { selection, edit: TextEdit::new(""), phase: Phase::Ready })),
                Err(reason) => State::Failed(reason),
            };
        }
        (State::Open(draft), Event::Selected(model)) => draft.selection.model = model,
        (State::Open(draft), Event::Submit(action)) if matches!(draft.phase, Phase::Ready) => {
            if matches!(action, Write::Sending(_)) { draft.edit.replace_text(""); }
            draft.phase = Phase::Submitting;
            return Some(action);
        }
        (State::Open(draft), Event::Finished(action, ok)) if matches!(draft.phase, Phase::Submitting) => {
            draft.phase = Phase::Ready;
            match action {
                Write::Switching(model) if ok => draft.selection.model = model,
                Write::Sending(words) if !ok => draft.edit.replace_text(&format!("{words}{}", draft.edit.text)),
                _ => {}
            }
        }
        _ => {}
    }
    None
}

impl Threads {
    pub(crate) fn estimated_bytes(&self) -> usize {
        let table = self.0.capacity() * (size_of::<(String, Thread)>() + 1);
        self.0.iter().fold(table, |total, (id, thread)| {
            let owned = match &thread.state {
                State::Opening => 0,
                State::Failed(reason) => reason.capacity(),
                State::Open(draft) => {
                    let m = &draft.selection.model;
                    size_of::<Draft>() + draft.edit.text.capacity() + draft.selection.agent.capacity()
                        + m.provider.capacity() + m.id.capacity() + m.variant.capacity()
                }
            };
            total + id.capacity() + size_of::<Owner>() + thread.owner.parent.len() + owned
        })
    }
}

pub(crate) fn contains(s: &App, id: &str) -> bool {
    s.kernel.slots.try_untracked(&THREADS).and_then(|threads| threads.0.get(id))
        .is_some_and(|thread| thread.owner.server == *active(s))
}

pub(crate) fn refresh(s: &App, id: &str) {
    if contains(s, id) { s.kernel.slots.touch(&THREADS); }
}

fn in_strip(s: &App, parent: &str, id: &str) -> bool {
    s.kernel.slots.untracked(&crate::panels::SIDE).sessions.get(s.panel_root(parent))
        .is_some_and(|st| st.tab_state.tabs.all.iter().any(|key| key.strip_prefix("btw:") == Some(id)))
}

pub(crate) fn keep(s: &mut App, ids: &mut Vec<String>) {
    let Some(threads) = s.kernel.slots.try_untracked(&THREADS) else { return };
    let mut stale = Vec::new();
    for (id, thread) in &threads.0 {
        if thread.owner.server != *active(s) { continue; }
        if in_strip(s, &thread.owner.parent, id) { ids.push(id.clone()); }
        else { stale.push(id.clone()); }
    }
    if !stale.is_empty() {
        let map = &mut s.kernel.slots.get_mut(&THREADS).0;
        for id in stale { map.remove(&id); }
        map.shrink_to_fit();
    }
}

pub(crate) fn close(s: &mut App, id: &str, tx: &mut Tx) {
    if !contains(s, id) { return; }
    if s.pickers().target.as_ref().is_some_and(|target| target.scope == id) {
        s.close_picker_with(pickers::menu::CloseReason::Replaced, tx);
    }
    let map = &mut s.kernel.slots.get_mut(&THREADS).0;
    map.remove(id);
    if map.capacity() > map.len().saturating_mul(2) { map.shrink_to_fit(); }
}

// Reopening a tab creates a new owner even when the session id is unchanged.
fn pending<'a>(s: &'a mut App, id: &str, owner: &Arc<Owner>) -> Option<&'a mut State> {
    let current = s.kernel.slots.try_untracked(&THREADS)?.0.get(id)?;
    if !Arc::ptr_eq(&current.owner, owner) { return None; }
    Some(&mut s.kernel.slots.get_mut(&THREADS).0.get_mut(id)?.state)
}

fn open(s: &mut App, owner: Arc<Owner>, id: String) {
    if *active(s) != owner.server || !in_strip(s, &owner.parent, &id) { return; }
    let threads = &mut s.kernel.slots.get_mut(&THREADS).0;
    if threads.get(&id).is_some_and(|thread| thread.owner.server == owner.server && thread.owner.parent == owner.parent) { return; }
    threads.insert(id.clone(), Thread { owner: owner.clone(), state: State::Opening });
    s.job_async(move |srv| async move {
        let result = srv.get(&format!("/api/experimental/session/{id}/side/metadata")).await;
        Box::new(move |s: &mut App, tx: &mut Tx| {
            let is_current = *active(s) == owner.server;
            let Some(state) = pending(s, &id, &owner) else { return };
            if !is_current {
                s.kernel.slots.get_mut(&THREADS).0.remove(&id);
                return;
            }
            let selection = match result {
                Ok(v) if v["data"]["mainSessionID"] == owner.parent.as_ref() => Ok(Selection {
                    model: ModelRef::parse(&v["data"]["model"]),
                    agent: v["data"]["agent"].as_str().unwrap_or_default().to_owned(),
                    effort: Effort::Chosen,
                }),
                Ok(_) => Err(opencode_i18n::t!("common.requestFailed").to_owned()),
                Err(err) => Err(err.to_string()),
            };
            step(state, Event::Loaded(selection));
            if !matches!(state, State::Open(_)) { return; }
            s.open_page(&id, tx);
            s.read_requests(&id);
            s.reread_inbox(&id);
        }) as crate::jobs::Apply
    });
}

pub(crate) fn selected(s: &mut App, id: &str, model: &ModelRef) {
    if contains(s, id) && let Some(thread) = s.kernel.slots.get_mut(&THREADS).0.get_mut(id) {
        step(&mut thread.state, Event::Selected(model.clone()));
    }
}

pub(crate) fn switch(s: &mut App, id: &str, model: ModelRef) {
    write(s, id, Write::Switching(model));
}

fn editor<'a>(s: &'a mut App, id: &str) -> Option<&'a mut TextEdit> {
    if !contains(s, id) { return None; }
    match &mut s.kernel.slots.get_mut(&THREADS).0.get_mut(id)?.state {
        State::Open(draft) => Some(&mut draft.edit),
        _ => None,
    }
}

fn submit(s: &mut App, id: &str, stop: bool, tx: &mut Tx) {
    if stop {
        write(s, id, Write::Stopping);
        return;
    }
    let Some(edit) = editor(s, id) else { return };
    if edit.text.trim().is_empty() { return; }
    let words = edit.text.clone();
    write(s, id, Write::Sending(words));
    tx.scroll_to_y(format!("scroll-{id}"), f32::MAX);
    tx.focus(format!("prompt-{id}"), false);
}

fn write(s: &mut App, id: &str, action: Write) {
    if !s.can_write() || !contains(s, id) { return; }
    let Some(thread) = s.kernel.slots.get_mut(&THREADS).0.get_mut(id) else { return };
    let Some(action) = step(&mut thread.state, Event::Submit(action)) else { return };
    let owner = thread.owner.clone();
    let id = id.to_owned();
    s.job_async(move |srv| async move {
        let result = match &action {
            Write::Sending(words) => srv.send_prompt(&id, words).await,
            Write::Switching(model) => srv.switch_model(&id, model).await,
            Write::Stopping => srv.stop(&id).await.map(|_| ()),
        };
        Box::new(move |s: &mut App, _: &mut Tx| {
            let Some(state) = pending(s, &id, &owner) else { return };
            step(state, Event::Finished(action, result.is_ok()));
            if let Err(err) = result && *active(s) == owner.server {
                crate::status_toast::failed_wire(s, opencode_i18n::t!("common.requestFailed"), &err);
            }
        }) as crate::jobs::Apply
    });
}

pub(crate) fn view(s: &App, p: &Pal, parent: &str, id: &str, width: f32, tip: El) -> El {
    let body = col().key(format!("thread-{id}")).w_full().h_full().fill(p.bg_base);
    let threads = s.kernel.slots.get(&THREADS);
    let Some(thread) = threads.0.get(id).filter(|t| t.owner.server == *active(s) && t.owner.parent.as_ref() == parent) else {
        let owner = Arc::new(Owner { server: active(s).clone(), parent: parent.into() });
        let id = id.to_owned();
        s.later(Box::new(move |s, _| open(s, owner, id)));
        return body;
    };
    let State::Open(draft) = &thread.state else {
        if let State::Failed(reason) = &thread.state {
            let id = id.to_owned();
            return body.padding(16.0).child(text(reason.clone()).color(p.muted).wrap())
                .child(crate::widgets::button(opencode_i18n::t!("common.retry"), rune_kit::ButtonVariant::Neutral)
                    .build(&crate::palette::kit(p)).on_press(move |s: &mut App, tx: &mut Tx| close(s, &id, tx)));
        }
        return body;
    };
    let Draft { selection, edit, phase } = draft.as_ref();
    let transcript = Tracked::untracked(&s.transcripts).get(id);
    let timeline = session_view::read_only(s, p, id, transcript);
    let mut dock = col().w_full().center().px(session_view::style::DOCK_SIDE).pb(session_view::style::DOCK_SIDE);
    let mut permissions = s.pending.iter().filter(|req| req.session() == id && matches!(req, Pending::Permission { .. }));
    if let Some(req) = permissions.next() {
        dock = dock.children(session_view::dock::permission::card(s, p, req.clone(), 1 + permissions.count(), None).unwrap_or_default());
    } else {
        let mut toolbar = vec![text("/btw").font(composer::PROMPT).color(p.faint).pl(8.0)];
        toolbar.extend(pickers::view::embedded(s, p, id, selection, width < 520.0));
        toolbar.push(spacer().min_w(0.0));
        let card = composer::embedded(s, p, id, composer::Embedded {
            edit, access: editor, submit, toolbar,
            submitting: matches!(phase, Phase::Submitting),
            busy: s.session_busy(id),
            placeholder: crate::plugin_host::sources::builtin_message("btw", opencode_i18n::locale().id(), "thread.followUp")
                .unwrap_or(opencode_i18n::t!("ui.promptInput.label")).to_owned(),
        });
        dock = dock.child(tip).child(card);
    }
    body.child(timeline).child(dock)
}
