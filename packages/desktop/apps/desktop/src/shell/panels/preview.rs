use std::cell::Cell;

use opencode_kernel::{EscapeLayer, KernelBuilder, Slot};
use rune::{Tracked, Tx};

use crate::App;

static PREVIEW: Slot<PreviewState> = Slot::new();

#[derive(Default)]
struct PreviewState {
    mode: Cell<Preview>,
    reading: Cell<Option<(String, String, f32)>>,
}

#[derive(Clone, Copy, Default)]
enum Preview {
    #[default]
    Docked,
    DockedInFullscreen,
    Entering(u64),
    Owned(u64),
    Borrowed(u64),
    Restoring,
}

enum Event {
    Window(bool),
    Enter(u64),
    Exit,
}

impl Preview {
    fn route(self) -> Option<u64> {
        match self {
            Self::Entering(route) | Self::Owned(route) | Self::Borrowed(route) => Some(route),
            _ => None,
        }
    }

    // 只还原由预览主动切换的窗口全屏。
    fn step(&mut self, event: Event) -> Option<bool> {
        use Preview::*;
        let (next, window) = match (*self, event) {
            (Docked, Event::Window(true)) => (DockedInFullscreen, None),
            (Entering(route), Event::Window(true)) => (Owned(route), None),
            (DockedInFullscreen | Owned(_) | Borrowed(_) | Restoring, Event::Window(false)) => {
                (Docked, None)
            }
            (Docked | Restoring, Event::Enter(route)) => (Entering(route), Some(true)),
            (DockedInFullscreen, Event::Enter(route)) => (Borrowed(route), None),
            (Entering(_) | Owned(_), Event::Exit) => (Restoring, Some(false)),
            (Borrowed(_), Event::Exit) => (DockedInFullscreen, None),
            _ => return None,
        };
        *self = next;
        window
    }
}

pub(crate) fn observe(s: &App, fullscreen: bool) {
    let state = &s.kernel.slots.untracked(&PREVIEW).mode;
    let mut next = state.get();
    let _ = next.step(Event::Window(fullscreen));
    state.set(next);
}

#[cfg(not(target_arch = "wasm32"))]
pub(crate) fn owns_window(s: &App) -> bool {
    s.kernel.slots.try_untracked(&PREVIEW).is_some_and(|state| {
        matches!(
            state.mode.get(),
            Preview::Entering(_) | Preview::Owned(_) | Preview::Restoring
        )
    })
}

pub(crate) fn active(s: &App) -> bool {
    s.kernel
        .slots
        .get(&PREVIEW)
        .mode
        .get()
        .route()
        .is_some_and(|route| {
            route == Tracked::version(&s.route)
                && !s.settings_open()
                && !s.narrow()
                && (super::state::draft_preview_open(s) || s.side_open())
        })
}

fn dispatch(s: &mut App, event: Event, tx: &mut Tx) {
    // 全屏宽度不能作为分栏收起动画的起点。
    super::state::flight::cancel(s);
    if let Some(fullscreen) = s.kernel.slots.get_mut(&PREVIEW).mode.get_mut().step(event) {
        tx.set_full_screen(fullscreen);
    }
    tx.instant();
}

pub(crate) fn toggle(s: &mut App, tx: &mut Tx) {
    if active(s) {
        dispatch(s, Event::Exit, tx);
    } else {
        s.kernel
            .slots
            .untracked(&PREVIEW)
            .reading
            .set(session_view::jump::held(s));
        s.composer.focused = false;
        dispatch(s, Event::Enter(Tracked::version(&s.route)), tx);
    }
    tx.focus_when_shown("preview-fullscreen", tx.focus_visible());
}

/// 会话重新布局后恢复阅读位置，跟随最新消息时无需定位。
pub(crate) fn restore_reading(s: &App, tx: &mut Tx) -> bool {
    let Some((id, row, y)) = s.kernel.slots.untracked(&PREVIEW).reading.take() else {
        return false;
    };
    if s.active_session_id() != Some(&id) || s.timeline_fx.ends.due(&id) || s.narrow() {
        return false;
    }
    tx.scroll_key_to(row, y);
    true
}

pub(super) fn reconcile(s: &mut App, tx: &mut Tx) -> bool {
    let state = s.kernel.slots.untracked(&PREVIEW);
    let Some(route) = state.mode.get().route() else {
        return false;
    };
    if active(s) {
        return false;
    }
    if route != Tracked::version(&s.route) {
        state.reading.set(None);
    }
    dispatch(s, Event::Exit, tx);
    true
}

pub(super) fn register(builder: &mut KernelBuilder<App>) {
    builder.register_slot(&PREVIEW);
    builder.register_escape_layer(EscapeLayer::<App>::new(
        "escape.preview_fullscreen",
        crate::overlays::escape_band::CHROME,
        active,
        |s, _, tx| toggle(s, tx),
    ));
}
