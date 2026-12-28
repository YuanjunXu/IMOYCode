//! 独立设置窗口保留原生标题栏，内容和主窗口共用设置布局。

use opencode_i18n::t;
use opencode_ui::widgets::SHELL_GAP;
use rune::{Cx, El, TextStyle, col, row, text};

use crate::App;
use crate::palette::Pal;
use super::chrome;

/// Title text: 13 px medium, compact line-height 16 px (`shell.tsx:120`).
const TITLE: TextStyle = TextStyle::new(13.0, 500.0).lh(16.0);

/// Localized OS window title for the popped-out Settings window (`shell.tsx:99`).
pub(crate) fn window_title() -> String {
    [t!("sidebar.settings"), " \u{00b7} IMOY"].concat()
}

/// Dedicated Settings window layout (`SettingsWindowShell`).
pub(super) fn shell(s: &App, p: &Pal, cx: &mut Cx<App>, zoom: f32) -> El {
    cx.time_scale(crate::knobs::time_scale(s));
    let mac = cfg!(target_os = "macos");
    let ch = chrome();
    let (bar_h, top_inset) = if mac {
        (chrome::SETTINGS_MAC_TITLEBAR_H / zoom, 0.0)
    } else if ch.caption_row {
        (ch.row_h, chrome::TOP_INSET_UNDER_ROW)
    } else {
        (0.0, SHELL_GAP)
    };
    let titlebar = (bar_h > 0.0).then(|| {
        let bar = row()
            .key("settings-window-titlebar")
            .role("banner")
            .w_full()
            .h(bar_h)
            .fill(p.bg_deep)
            .window_drag_thresholded();
        let bar = if mac { bar.px(96.0).center() } else { bar.pl(14.0).pr(ch.caption_w).center_y() };
        bar.child(text(t!("sidebar.settings")).font(TITLE).color(p.muted).truncate())
    });
    let (bottom, right) = super::resolve_window_slots(s, p, cx, false, top_inset, 0.0, bar_h);
    let settings_sz = cx.layout_size("panel").map_or((0.0, 0.0), |[w, h]| (w, h));
    let panel = col()
        .key("panel")
        .role("main")
        .w_full()
        .grow(1.0)
        .shrink()
        .min_h(0.0)
        .child(super::settings_region(s, p, settings_sz));
    // Same unconditional tree shape as `shell()`: toggling `window.right` or `window.bottom`
    // never moves `window-main` under a new element path or resets scroll positions.
    // `window-main` MUST omit `.w_full()` inside the flex row so `plugin-window-right` fits.
    let body = row()
        .key("window-body")
        .w_full()
        .grow(1.0)
        .shrink()
        .min_h(0.0)
        .child(
            col()
                .key("window-main")
                .grow(1.0)
                .shrink()
                .min_w(0.0)
                .h_full()
                .px(if s.narrow() { 1.0 } else { SHELL_GAP })
                .pt(top_inset)
                .pb(SHELL_GAP)
                .child(panel),
        )
        .children(right.elements);
    // Opaque ground comes from `zoom` (`view::app`); translucent plugin themes blend over black here.
    let window = col()
        .key("window-column")
        .w_full()
        .h_full()
        .children(titlebar)
        .child(body)
        .children(bottom.elements);
    if p.bg_deep.a < 1.0 { window.fill(p.bg_deep) } else { window }
}
