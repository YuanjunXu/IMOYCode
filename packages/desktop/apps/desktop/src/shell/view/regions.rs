//! Top-level shell cached regions (`sidebar`, `home`, `draft`, `automations`, `settings`) and
//! main-column pinning helpers, extracted from `shell/view/mod.rs` to keep the root shell file
//! well under the file-size cap.

use super::*;

pub(super) fn with_preview(
    s: &App, p: &Pal, cx: &mut Cx<App>, root: El, win_w: f32, bottom: f32, main: [f32; 2],
) -> El {
    let controls = |button: El| button.paint_order(1).paint_contained(main);
    let mut root = root;
    if win_w > 0.0 && let Some(button) = crate::panels::view::fullscreen_button(s, p) {
        root = root.child(controls(button.on_press(crate::panels::preview::toggle)));
    }
    root
        .children(crate::panels::view::side_toggle(s, p).map(|toggle| {
            let toggle = match s.active_session_id() {
                Some(id) if !crate::panels::view::toggle_in_strip(s) => {
                    rune_kit::ScrollBar::scroll_bar_hover(toggle, &format!("scroll-{id}"))
                }
                _ => toggle,
            };
            controls(toggle)
        }))
        .children((win_w > 0.0 && draft_preview::visible(s)).then(|| draft_preview::view(s, p, win_w).paint_contained(main)))
        .child(crate::panels::view::side_region(s, p, win_w, bottom, main, cx))
}

/// Keep the empty space above the panels draggable and clear of the physical caption buttons.
pub(super) fn drag_inset(height: f32) -> El {
    let (left, right) = chrome().physical_chrome_insets();
    el().key("drag-inset").pin(Some(left), Some(0.0), Some(right), None).h(height).window_drag_thresholded().unmirrored()
}

pub(super) fn fullscreen_preview(s: &App, p: &Pal, cx: &mut Cx<App>) -> El {
    let full_screen = cx.is_full_screen();
    let top = if full_screen { cx.full_screen_top_inset() } else { cx.chrome_insets().height };
    let width = cx.window_width();
    s.kernel.slots.untracked(&crate::panels::SIDE).laid_w.set(width);
    // 保持预览的节点路径，切换全屏时沿用原来的标签和滚动位置。
    let root = row().key("window").w_full().h_full().pl(SHELL_GAP);
    let root = with_preview(s, p, cx, root, width, 0.0, [0.0, top]);
    let content = el().key("window-main").w_full().h_full().child(root);
    let body = row().key("window-body").w_full().grow(1.0).min_h(0.0).child(content);
    let window = col().key("window-column").w_full().h_full().pt(top).fill(p.bg_deep)
        .children((!full_screen && top > 0.0).then(|| drag_inset(top)))
        .child(body);
    crate::dropzone::screen(window, false)
}

/// The sidebar as a region: a keystroke elsewhere builds none of it. Everything it shows is
/// `Tracked` state it reads, but the palette, the chrome, the language (its direction) and the
/// plugins' sidebar items and measured scrollbar gutters, which are shared with its inner regions.
pub(super) fn sidebar_region(s: &App, p: &Pal) -> El {
    let perf_spans = crate::shell::perf::active_span_handle(s);
    crate::shell::perf::spans::record_opt(
        perf_spans.as_ref(),
        crate::shell::perf::spans::VIEW_SIDEBAR,
        Some("view.sidebar"),
        || {
            let inputs = sidebar::region_inputs(s, p);
            rune::region_with("sidebar", inputs, || sidebar(s, p))
        },
    )
}

pub(super) fn pin_to_main(
    s: &App,
    node: El,
    live_resize: bool,
    measured_w: f32,
    sidebar_w: f32,
    top: Option<f32>,
    bottom: f32,
) -> El {
    if sidebar::docked_flight(s) && measured_w > 0.0 {
        let lv = s.kernel.slots.untracked(&sidebar::SIDEBAR_LIVE);
        // The window can resize while the cached sidebar never rebuilds. Seed the
        // outgoing geometry until its layout callback starts all tracks together.
        if sidebar::dock_arming(s) {
            let from = if *s.sidebar_open { 0.0 } else { sidebar_w };
            lv.bottom_dock_w.snap((measured_w - from).max(0.0));
        } else {
            lv.bottom_dock_w.set((measured_w - s.sidebar_shown_w()).max(0.0));
        }
        node.pin(None, top, Some(0.0), Some(bottom)).live_width(lv.bottom_dock_w.smooth(sidebar::SIDEBAR_SPRING))
    } else if live_resize {
        let dock_w = (measured_w - sidebar_w).max(0.0);
        let lv = s.kernel.slots.untracked(&sidebar::SIDEBAR_LIVE);
        lv.bottom_dock_w.snap(dock_w);
        node.pin(None, top, Some(0.0), Some(bottom)).w(dock_w).live_width(&lv.bottom_dock_w)
    } else {
        node.pin(Some(s.sidebar_shown_w()), top, Some(0.0), Some(bottom))
    }
}

/// Untracked inputs shared across top-level shell panel cached regions.
pub(super) fn shell_region_stamp(p: &Pal) -> impl std::hash::Hash {
    (
        (p.theme, p.generation, p.dark, p.readable, opencode_ui::readability::stamp()),
        opencode_i18n::locale().id(),
        chrome(),
        (
            session_view::scroller::device_scale().to_bits(),
            session_view::style::hover_none(),
            session_view::style::touch_controls(),
        ),
        crate::keymap::overrides::version(),
        (
            crate::servers::version(),
            crate::servers::runtime::version(),
            crate::servers::health::version(),
            crate::servers::runtime::sidecar_stamp(),
        ),
    )
}

pub(super) fn project_servers_stamp() -> impl std::hash::Hash {
    (crate::plugin_host::server_sources::version(), opencode_kit::model::project_sandboxes_version())
}

/// Top-level Home cached region (tracks all `Tracked` / `StateSlots` reads automatically).
pub(super) fn home_region(s: &App, p: &Pal, panel_sz: [f32; 2], win_sz: [f32; 2]) -> El {
    let inputs = (
        home::shared_stamp(s, p),
        [panel_sz[0].to_bits(), panel_sz[1].to_bits(), win_sz[0].to_bits(), win_sz[1].to_bits()],
        s.effective_zoom().to_bits(),
        session_view::scroller::gutter("home") > 0.0,
    );
    rune::region_with("home-region", inputs, || {
        col().key("home-region").grow(1.0).w_full().min_h(0.0).child(home(s, p, panel_sz, win_sz))
    })
}

/// Top-level `Route::Draft` cached region.
pub(super) fn draft_region(s: &App, p: &Pal, panel_sz: (f32, f32)) -> El {
    let inputs = (
        draft::composer_stamp(s, p),
        [panel_sz.0.to_bits(), panel_sz.1.to_bits()],
        crate::plugin_host::ui::slots::slot_surfaces_version(s, opencode_plugin_spec::SlotName::NewSessionComposerAfter),
        crate::plugin_host::ui::slots::slot_surfaces_version(s, opencode_plugin_spec::SlotName::ComposerBefore),
    );
    let page = rune::region_with("draft", inputs, || draft_page(s, p, panel_sz));
    if *s.diag.debug {
        col()
            .key("draft-debug-wrap")
            .paint_order(-1)
            .transition(rune::Transition::none())
            .grow(1.0)
            .w_full()
            .min_h(0.0)
            .child(page)
            .child(status_bar(s, p, None))
    } else {
        page
    }
}

/// Top-level `Route::Automations` cached region.
pub(super) fn automations_region(s: &App, p: &Pal, panel_sz: [f32; 2]) -> El {
    let inputs = (
        shell_region_stamp(p),
        [panel_sz[0].to_bits(), panel_sz[1].to_bits()],
        session_view::scroller::gutter("auto-failure-output") > 0.0,
    );
    rune::region_with("automations-panel", inputs, || crate::automations::view::page(s, p, panel_sz))
}

/// Inline `Route::Settings` and popped-out Settings window cached region.
pub(super) fn settings_region(s: &App, p: &Pal, settings_sz: (f32, f32)) -> El {
    // Sync thread-local `ROWS_WRAP` / `COMPACT` before checking the cache so multi-window hits
    // (main vs. popped-out Settings) always keep this window's own panel layout width.
    let narrow = crate::settings::shell::is_narrow(settings_sz.0);
    crate::settings::note_panel_width(if narrow { settings_sz.0 - 8.0 } else { 0.0 }, s.layout.narrow.sm());
    let pages = s.kernel.slots.untracked(&crate::settings::SETTINGS_PAGES);
    let active_page = &pages.page;
    // 仅在显示更新或版本信息时跟踪更新状态。
    let updater_rev = matches!(
        active_page,
        crate::settings::pages::Page::General | crate::settings::pages::Page::About
    )
        // Settings › Updates also says how far a check someone waits on is.
        .then(|| (crate::updater::revision_untracked(s), crate::updater::progress_revision_untracked(s)));
    let shortcuts_ver = matches!(active_page, crate::settings::pages::Page::Shortcuts)
        .then(crate::plugin_host::contrib::epoch);
    let active_renderer = matches!(active_page, crate::settings::pages::Page::Appearance)
        .then(|| s.active_renderer());
    let inputs = (
        shell_region_stamp(p),
        [settings_sz.0.to_bits(), settings_sz.1.to_bits()],
        crate::speech::listening(s),
        (updater_rev, shortcuts_ver, active_renderer, project_servers_stamp()),
        crate::plugin_host::ui::view::settings_surfaces_version(s),
        s.kernel.slots.version(&crate::settings::SETTINGS_SPLIT),
        [
            "settings",
            "settings-nav-groups",
            "settings-about-notices",
            "settings-theme-picker-scroll",
            "settings-results-scroll",
        ]
        .map(|k| opencode_ui::scroller::gutter(k) > 0.0),
    );
    rune::region_with("settings-page", inputs, || crate::settings::render_page_lazy(s, p, settings_sz))
}
