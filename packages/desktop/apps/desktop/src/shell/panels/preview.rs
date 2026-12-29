use std::cell::Cell;

use opencode_kernel::{EscapeLayer, KernelBuilder, Slot};
use rune::{Tracked, Tx};

use crate::App;

static PREVIEW: Slot<PreviewState> = Slot::new();

#[derive(Default)]
struct PreviewState {
    mode: Preview,
    reading: Cell<Option<(String, String, f32)>>,
}

#[derive(Default)]
enum Preview {
    #[default]
    Docked,
    Expanded(u64),
}

enum Event {
    Enter(u64, Option<(String, String, f32)>),
    Exit,
    RouteChanged,
}

impl PreviewState {
    // 预览只占满当前主窗口，窗口的全屏状态由系统菜单和快捷键独立控制。
    fn step(&mut self, event: Event) {
        match event {
            Event::Enter(route, reading) => {
                self.mode = Preview::Expanded(route);
                self.reading.set(reading);
            }
            Event::Exit => self.mode = Preview::Docked,
            Event::RouteChanged => *self = Self::default(),
        }
    }
}

pub(crate) fn active(s: &App) -> bool {
    let Preview::Expanded(route) = s.kernel.slots.get(&PREVIEW).mode else {
        return false;
    };
    route == Tracked::version(&s.route)
        && !s.settings_open()
        && !s.narrow()
        && (super::state::draft_preview_open(s) || s.side_open())
}

fn dispatch(s: &mut App, event: Event, tx: &mut Tx) {
    // 全屏宽度不能作为分栏收起动画的起点。
    super::state::flight::cancel(s);
    s.kernel.slots.get_mut(&PREVIEW).step(event);
    tx.instant();
}

pub(crate) fn toggle(s: &mut App, tx: &mut Tx) {
    if active(s) {
        dispatch(s, Event::Exit, tx);
    } else {
        let reading = session_view::jump::held(s);
        s.composer.focused = false;
        dispatch(s, Event::Enter(Tracked::version(&s.route), reading), tx);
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
    let Preview::Expanded(route) = s.kernel.slots.untracked(&PREVIEW).mode else {
        return false;
    };
    if active(s) {
        return false;
    }
    let event = if route != Tracked::version(&s.route) {
        Event::RouteChanged
    } else {
        Event::Exit
    };
    dispatch(s, event, tx);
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
