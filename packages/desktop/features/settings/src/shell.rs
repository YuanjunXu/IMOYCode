//! 设置分类和正文独立滚动，窄窗口改用顶部菜单。

use std::cell::OnceCell;

use opencode_i18n::t;
use opencode_ui::focus::FocusExt;
use opencode_ui::palette::Pal;
use opencode_ui::popup::{self, Item, Menu, MenuButton as _, PopupHost};
use opencode_ui::widgets::{MIN_CONTENT_WIDTH, SHELL_GAP, SHELL_RADIUS, SIDEBAR_WIDTH, sidebar_item};
use rune::{Drag, El, Phase, PointerButton, Tx, col, el, icon, row, text};
use rune_theme_opencode::icons as ic;

use crate::host::{PluginPageMeta, PluginSearchItem, ServerEntry, SettingsHost};
use crate::pages::{self, Page};
use crate::search;

const TAB: rune::TextStyle = opencode_ui::style::UI;
/// A page row's hover lands immediately with no hover fade.
const NAV_FADE: rune::Anim = opencode_ui::style::INSTANT;

/// Lazy per-frame host snapshots shared across `view`, region input stamps, and search so a
/// single frame allocates each `SettingsHost` listing at most once.
#[derive(Default)]
struct FrameData {
    servers: OnceCell<Vec<ServerEntry>>,
    plugin_pages: OnceCell<Vec<PluginPageMeta>>,
    plugin_search: OnceCell<Vec<PluginSearchItem>>,
}

impl FrameData {
    fn servers(&self, s: &dyn SettingsHost) -> &[ServerEntry] {
        self.servers.get_or_init(|| s.servers_inventory())
    }

    fn plugin_pages(&self, s: &dyn SettingsHost) -> &[PluginPageMeta] {
        self.plugin_pages.get_or_init(|| s.plugin_pages())
    }

    fn plugin_search(&self, s: &dyn SettingsHost) -> &[PluginSearchItem] {
        self.plugin_search.get_or_init(|| s.plugin_search_entries())
    }

    fn multiple_servers(&self, s: &dyn SettingsHost) -> bool {
        // `pages::servers::inventory::list` only appends a single fallback when empty.
        self.servers(s).len() > 1
    }

    fn search_snapshot(&self) -> search::Snapshot<'_> {
        search::Snapshot {
            servers: self.servers.get().map(Vec::as_slice),
            plugin_pages: self.plugin_pages.get().map(Vec::as_slice),
            plugin_search: self.plugin_search.get().map(Vec::as_slice),
        }
    }
}

/// `RootSettings`'s groups: client preferences, server pages, plugin pages and about.
pub fn groups(s: &dyn SettingsHost) -> Vec<Vec<Page>> {
    let plugin_pages = s.plugin_pages();
    groups_with(s, &plugin_pages)
}

/// Like [`groups`], reusing a pre-fetched `plugin_pages` slice.
pub(crate) fn groups_with(s: &dyn SettingsHost, plugin_pages: &[PluginPageMeta]) -> Vec<Vec<Page>> {
    let client = vec![Page::General, Page::Appearance, Page::Notifications, Page::Shortcuts];
    let mut server = vec![Page::Providers, Page::Models];
    if is_builtin_page_visible(s, &Page::Roles) {
        server.push(Page::Roles);
    }
    server.extend([Page::Extensions, Page::Projects, Page::Worktrees, Page::Servers]);
    let mut plugins = Vec::new();
    let mut last = Vec::new();
    for p in plugin_pages {
        if p.in_about_group {
            last.push(Page::Plugin(p.id.clone()));
        } else if p.in_server_group {
            server.push(Page::Plugin(p.id.clone()));
        } else {
            plugins.push(Page::Plugin(p.id.clone()));
        }
    }
    last.extend([Page::Experimental, Page::About]);
    [client, server, plugins, last].into_iter().filter(|group| !group.is_empty()).collect()
}

/// Whether a built-in Settings page is included in [`groups_with`].
fn is_builtin_page_visible(s: &dyn SettingsHost, page: &Page) -> bool {
    match page {
        Page::General
        | Page::Appearance
        | Page::Notifications
        | Page::Shortcuts
        | Page::Providers
        | Page::Models
        | Page::Extensions
        | Page::Projects
        | Page::Worktrees
        | Page::Servers
        | Page::Experimental
        | Page::About => true,
        Page::Roles => s.settings().model_roles(),
        Page::Plugin(..) | Page::Project(..) => false,
    }
}

fn page_in_groups(s: &dyn SettingsHost, page: &Page, plugin_pages: &[PluginPageMeta]) -> bool {
    match page {
        Page::Plugin(id) => plugin_pages.iter().any(|p| p.id == *id),
        other => is_builtin_page_visible(s, other),
    }
}

/// A page's name in the rail.
pub fn label(s: &dyn SettingsHost, page: &Page) -> String {
    match page {
        Page::Plugin(id) => s.plugin_pages().into_iter().find(|p| p.id == *id).map_or_else(|| id.clone(), |p| p.title),
        Page::Servers if pages::servers::count(s) > 1 => t!("settings.tab.servers").to_owned(),
        other => other.tab_label().to_owned(),
    }
}

fn label_with(s: &dyn SettingsHost, page: &Page, frame: &FrameData) -> String {
    match page {
        Page::Plugin(id) => frame.plugin_pages(s).iter().find(|p| p.id == *id).map_or_else(|| id.clone(), |p| p.title.clone()),
        Page::Servers if frame.multiple_servers(s) => t!("settings.tab.servers").to_owned(),
        other => other.tab_label().to_owned(),
    }
}

fn glyph_with(s: &dyn SettingsHost, page: &Page, frame: &FrameData) -> rune::IconSource {
    match page {
        Page::Plugin(id) => frame.plugin_pages(s).iter().find(|p| p.id == *id).map_or_else(|| (&ic::EXTENSIONS).into(), |p| p.icon.clone()),
        other => other.icon().into(),
    }
}

trait ShellViewOps {
    fn content_region(&self, p: &Pal, page: &Page, frame: &FrameData) -> El;
    fn narrow_bar(&self, p: &Pal, inset: f32, frame: &FrameData) -> El;
    fn search_field(&self, p: &Pal, narrow: bool) -> El;
    fn search_results(&self, p: &Pal, snap: &search::Snapshot<'_>) -> El;
    fn nav(&self, p: &Pal, frame: &FrameData) -> El;
    fn wire_key_preview(&self, root: El) -> El;
}

impl<H: SettingsHost + PopupHost + 'static> ShellViewOps for H {
    fn content_region(&self, p: &Pal, page: &Page, frame: &FrameData) -> El {
        content_region(self, p, page, frame)
    }

    fn narrow_bar(&self, p: &Pal, inset: f32, frame: &FrameData) -> El {
        narrow_bar(self, p, inset, frame)
    }

    fn search_field(&self, p: &Pal, narrow: bool) -> El {
        search::field(self, p, narrow)
    }

    fn search_results(&self, p: &Pal, snap: &search::Snapshot<'_>) -> El {
        search::results_with(self, p, snap)
    }

    fn nav(&self, p: &Pal, frame: &FrameData) -> El {
        nav(self, p, frame)
    }

    fn wire_key_preview(&self, root: El) -> El {
        root.on_key_preview(|s: &mut H, ev, tx| pages::shortcuts::preview_key(s, ev, tx))
    }
}

/// The screen at `width` points: the rail and the page, or the narrow layout.
pub fn view<H: SettingsHost + PopupHost + 'static>(s: &H, p: &Pal, size: (f32, f32)) -> El {
    view_inner(s, s, p, size)
}

pub fn is_narrow(width: f32) -> bool {
    width > 0.0 && width < 800.0
}

#[inline(never)]
fn view_inner(s: &dyn SettingsHost, ops: &dyn ShellViewOps, p: &Pal, (width, height): (f32, f32)) -> El {
    let narrow = is_narrow(width);
    crate::note_panel_width(if narrow { width - 8.0 } else { 0.0 }, s.narrow_sm());
    let frame = FrameData::default();
    let resolved = pages::resolved_page(s);
    let content = ops.content_region(p, &resolved, &frame);
    let root = ops.wire_key_preview(row().key("settings-page").w_full().grow(1.0).shrink().min_h(0.0).gap(SHELL_GAP));
    let mut panel = panel_frame(p)
        .key("settings-panel")
        .grow(1.0)
        .shrink()
        .min_w(0.0)
        .clip_corners([SHELL_RADIUS; 4]);
    let mut page = col().key("settings-content").w_full().min_w(0.0);
    if resolved == Page::About {
        page = page.min_h_frac(0.9).justify_center();
    }
    if !narrow && tabpanel_visible(s) {
        let has_tab = matches!(resolved, Page::Project(..))
            || page_in_groups(s, &resolved, frame.plugin_pages(s));
        if has_tab {
            page = page
                .role("tabpanel")
                .labelled_by(format!("settings-nav-{}", resolved.id()));
        }
    }
    let inset = if !narrow { 20.0 } else if s.narrow() { 8.0 } else { 16.0 };
    let root = if narrow {
        let mut field = col().key("settings-search-list").w_full().child(ops.search_field(p, true));
        if search::active(s) && !s.settings_pages().find.collapsed_narrow {
            field = field.child(ops.search_results(p, &frame.search_snapshot()).max_h((height - 96.0).max(120.0)));
        }
        panel = panel
            .child(ops.narrow_bar(p, inset, &frame))
            .child(col().key("settings-sidebar").w_full().px(inset).py(8.0).child(field));
        root
    } else {
        let rail = sidebar_frame(p, width)
            .key("settings-sidebar")
            .role("navigation")
            .label_static(t!("command.category.settings"))
            .child(rune::region_with("settings-nav", nav_region_inputs(s, p, &frame), || ops.nav(p, &frame)));
        root.child(rail)
    };
    // 切换宽窄布局时保留正文节点路径和输入焦点。
    let viewport = col()
        .role("region")
        .label_static(t!("command.category.settings"))
        .focusable(true)
        .tab_index(-1)
        .no_focus_ring()
        .scroll_margin(16.0)
        .w_full()
        .grow(1.0)
        .shrink()
        .min_h(0.0);
    let screen = opencode_ui::scroller::scroller("settings").hidden(viewport, page.px(inset).child(content));
    root.child(panel.child(screen))
}

pub fn panel_frame(p: &Pal) -> El {
    col().h_full().min_h(0.0).fill(p.bg_base).border(1.0, p.border).border_layout().radius(SHELL_RADIUS)
}

pub fn sidebar_frame(p: &Pal, width: f32) -> El {
    let w = if width > 0.0 { SIDEBAR_WIDTH.min(width + 2.0 * SHELL_GAP - MIN_CONTENT_WIDTH) } else { SIDEBAR_WIDTH };
    panel_frame(p).w(w - SHELL_GAP).px(9.0).pt(11.0).pb(9.0)
}

/// Isolates non-plugin Settings pages inside `rune::region_with("settings-content-body", ...)`
/// so background plugin ticks (such as `plugin:updater` advancing `settings_surfaces_version`)
/// reuse the built page without rebuilding heavy native pages like Models or Shortcuts.
fn content_region<H: SettingsHost + PopupHost + 'static>(s: &H, p: &Pal, page: &Page, frame: &FrameData) -> El {
    if pages::page_uses_plugin_surfaces(page) {
        return col().key("settings-content-body").w_full().child(pages::view(s, p));
    }
    let inputs = content_region_inputs(s, p, page, frame);
    // Omit inner `.key(...)`: `rune::region_with` keys the returned wrapper with `"settings-content-body"`.
    rune::region_with("settings-content-body", inputs, || col().w_full().child(pages::view(s, p)))
}

/// Untracked inputs for `"settings-content-body"`: palette/readability, wrap/compact layout,
/// locale, scale, pointer mode, per-server inventory/availability, keymap overrides, plugin
/// command catalog epoch, font epoch, theme registry generation, worktree sandboxes, minute
/// timestamps, scroller gutters, and About metadata.
fn content_region_inputs(s: &dyn SettingsHost, p: &Pal, page: &Page, frame: &FrameData) -> u64 {
    use std::hash::{DefaultHasher, Hash, Hasher};

    use opencode_servers::settings::Availability;

    let mut h = DefaultHasher::new();
    (
        pages::pal_key(p),
        (crate::rows_wrap(), crate::compact()),
        opencode_i18n::locale().id(),
        opencode_ui::scroller::device_scale().to_bits(),
        (opencode_ui::style::touch_controls(), opencode_ui::style::hover_none(), opencode_ui::style::settled_software()),
        page,
    )
        .hash(&mut h);
    if page.per_server() {
        (s.local_server_disabled(), s.local_server_forced_disabled(), s.can_toggle_local_server()).hash(&mut h);
        let servers = frame.servers(s);
        servers.len().hash(&mut h);
        for srv in servers {
            let avail = match &srv.availability {
                Availability::Ready { health, .. } => (0u8, None, health.as_ref()),
                Availability::Starting => (1u8, None, None),
                Availability::Unauthorized { .. } => (2u8, None, None),
                Availability::Unreachable { reason, .. } => (3u8, Some(*reason), None),
            };
            (&srv.key, &srv.name, srv.connection.as_ref().map(|c| c.is_local_builtin()), avail).hash(&mut h);
        }
    }
    match page {
        Page::Providers => s.now_minute_ms().hash(&mut h),
        Page::Worktrees => (opencode_kit::model::project_sandboxes_version(), s.now_minute_ms()).hash(&mut h),
        Page::Project(_, tab) => {
            opencode_kit::model::project_sandboxes_version().hash(&mut h);
            match tab {
                pages::project::Tab::General => rune::text::font_epoch().hash(&mut h),
                pages::project::Tab::Worktrees => s.now_minute_ms().hash(&mut h),
                pages::project::Tab::Extensions => {}
            }
        }
        Page::Appearance => (
            opencode_ui::themes::generation(),
            opencode_ui::scroller::gutter("settings-theme-picker-scroll") > 0.0,
            s.active_renderer(),
            s.is_settled_software(),
        )
            .hash(&mut h),
        Page::Shortcuts => (
            opencode_ui::keymap::overrides::version(),
            s.commands_catalog_version(),
            rune::text::font_epoch(),
        )
            .hash(&mut h),
        Page::Experimental => opencode_ui::keymap::overrides::version().hash(&mut h),
        Page::About => (
            s.about_info().version,
            opencode_ui::scroller::gutter("settings-about-notices") > 0.0,
        )
            .hash(&mut h),
        _ => {}
    }
    h.finish()
}

/// Narrow untracked + structural inputs for `"settings-nav"` so plugin body ticks (such as
/// `plugin:updater` advancing `updater::revision_untracked` or its own surface version) reuse the
/// built navigation rail without rebuilding it.
fn nav_region_inputs(s: &dyn SettingsHost, p: &Pal, frame: &FrameData) -> u64 {
    use std::hash::{DefaultHasher, Hash, Hasher};

    let mut h = DefaultHasher::new();
    let pages = s.settings_pages();
    (
        (p.theme, p.generation, p.dark, p.forced, p.readable, opencode_ui::readability::stamp()),
        opencode_i18n::locale().id(),
        opencode_ui::scroller::device_scale().to_bits(),
        (opencode_ui::style::touch_controls(), opencode_ui::style::hover_none()),
        (
            opencode_ui::scroller::gutter("settings-nav-groups") > 0.0,
            opencode_ui::scroller::gutter("settings-results-scroll") > 0.0,
        ),
        s.is_settings_window(),
        &pages.page,
        s.settings().model_roles(),
        frame.multiple_servers(s),
    )
        .hash(&mut h);
    let plugin_tabs = frame.plugin_pages(s);
    plugin_tabs.len().hash(&mut h);
    for meta in plugin_tabs {
        (&meta.id, &meta.title, meta.in_about_group, meta.in_server_group).hash(&mut h);
        match &meta.icon {
            rune::IconSource::Static(ic) => (0u8, ic.name).hash(&mut h),
            rune::IconSource::Dynamic(ic) => (1u8, ic.view().to_bits(), ic.body()).hash(&mut h),
        }
    }
    let searching = search::active(s);
    searching.hash(&mut h);
    if searching {
        (
            &pages.find.query.text,
            pages.find.query.focused,
            pages.find.highlighted.as_deref(),
            pages.find.selected.as_deref(),
            opencode_ui::keymap::overrides::version(),
            s.commands_catalog_version(),
            s.settings().terminal_leader_key.as_deref(),
        )
            .hash(&mut h);
        for item in frame.plugin_search(s) {
            (&item.owner, &item.page, &item.id, &item.title, &item.description, &item.keywords).hash(&mut h);
        }
        for srv in frame.servers(s) {
            (&srv.key, &srv.name, srv.availability.can_index()).hash(&mut h);
        }
        for proj in s.projects() {
            (&proj.id, &proj.name, &proj.directory).hash(&mut h);
        }
    }
    h.finish()
}

/// 返回与搜索固定在顶部，分类列表占用剩余高度。
fn nav<H: SettingsHost + PopupHost + 'static>(s: &H, p: &Pal, frame: &FrameData) -> El {
    let is_project = matches!(s.settings_pages().page, Page::Project(..));
    let show_back = is_project || !s.is_settings_window();
    let mut nav = col().key("settings-nav").w_full().grow(1.0).shrink().min_h(0.0).gap(10.0)
        .children(show_back.then(|| back_button::<H>(p, is_project, false)));
    let groups = if let Page::Project(dir, _) = &s.settings_pages().page {
        vec![pages::project::Tab::ALL.map(|tab| Page::Project(dir.clone(), tab)).into()]
    } else {
        let field = col().key("settings-search-list").w_full().child(search::field(s, p, false));
        if search::active(s) {
            let results = search::results_with(s, p, &frame.search_snapshot()).shrink().min_h(0.0);
            return nav.child(field.grow(1.0).shrink().min_h(0.0).child(results));
        }
        nav = nav.child(field);
        groups_with(s, frame.plugin_pages(s))
    };
    let mut list = col()
        .key("settings-nav-list")
        .role("tablist")
        .label_static(t!("command.category.settings"))
        .focus_group()
        .w_full()
        .gap(8.0);
    for (g, group) in groups.into_iter().enumerate() {
        if g > 0 {
            list = list.child(el().w_full().h(1.0).fill(p.border_muted).a11y_hidden());
        }
        let items = col().key(format!("settings-nav-group-{g}")).w_full().gap(2.0)
            .children(group.iter().map(|page| nav_item(s, p, page, frame)));
        list = list.child(items);
    }
    let viewport = col().w_full().grow(1.0).shrink().min_h(0.0)
        .scroll_fade(rune::ScrollFade::feather(12.0))
        .scroll_margin(12.0);
    let groups = opencode_ui::scroller::scroller("settings-nav-groups")
        .build::<H>(p, viewport, list)
        .chain_on_layout_tx(|s: &mut H, _, tx| {
            tx.scroll_into_view(format!("settings-nav-{}", pages::resolved_page(s).id()));
            tx.live_only();
        });
    nav.child(groups)
}

fn press_nav_item(host: &mut dyn SettingsHost, to: &Page, tx: &mut Tx) {
    if &host.settings_pages().page != to || search::active(host) {
        pages::open_page(host, to.clone(), tx);
    } else {
        tx.live_only();
    }
}

fn drag_nav_item(host: &mut dyn SettingsHost, to: &Page, d: &Drag, tx: &mut Tx) {
    let mouse = tx.button() == PointerButton::Primary && !opencode_ui::style::touch_controls();
    if d.phase == Phase::Down && mouse && (&host.settings_pages().page != to || search::active(host)) {
        pages::open_page(host, to.clone(), tx);
    } else {
        tx.live_only();
    }
}

/// Whether the wide `settings-content` container is mounted with `role("tabpanel")`: suppressed
/// while search is active (including when widening a project page past 800 px with an active query).
fn tabpanel_visible(s: &dyn SettingsHost) -> bool {
    !search::active(s)
}

fn nav_item<H: SettingsHost + 'static>(s: &H, p: &Pal, page: &Page, frame: &FrameData) -> El {
    let on = &pages::resolved_page(s) == page;
    let controls_panel = on && tabpanel_visible(s);
    let label = label_with(s, page, frame);
    let to = page.clone();
    let pressed = page.clone();
    sidebar_item(p, glyph_with(s, page, frame), text(label.clone()), on)
        .key(format!("settings-nav-{}", page.id()))
        .role("tab")
        .label(label)
        .focusable(true)
        .focus_selected(on)
        .controls(if controls_panel {
            "settings-content"
        } else {
            ""
        })
        .hover_motion(NAV_FADE, NAV_FADE)
        .on_press(move |s: &mut H, tx: &mut Tx| press_nav_item(s, &to, tx))
        .on_drag(move |s: &mut H, d: &mut Drag, tx: &mut Tx| drag_nav_item(s, &pressed, d, tx))
}

fn press_back(host: &mut dyn SettingsHost, project: bool, tx: &mut Tx) {
    tx.instant();
    if project {
        pages::open_page(host, Page::Projects, tx);
    } else {
        crate::back_to_app(host, tx);
    }
}

/// `.settings-back`: the arrow and "Back to app" ("Back to projects" on a project's pages).
fn back_button<H: SettingsHost + 'static>(p: &Pal, project: bool, narrow: bool) -> El {
    let words = if project { t!("settings.backToProjects") } else { t!("settings.backToApp") };
    let button = if narrow {
        row().h(28.0).px(6.0).gap(8.0).radius(6.0).self_start().focus_default(p)
    } else {
        row().w_full().h(38.0).px(12.0).gap(10.0).radius(10.0).focus_inset(p)
    };
    button
        .key("settings-back")
        .role("button")
        .label(words)
        .help(words)
        .help_keys([t!("common.key.esc")])
        .center_y()
        .hover_group_focus()
        .hover(p.hover)
        .on_press(move |s: &mut H, tx: &mut Tx| press_back(s, project, tx))
        .child(icon(&ic::ARROW_LEFT, if narrow { 16.0 } else { 17.0 }).mirror_in_rtl().color(p.muted).group_color(p.text))
        .child(text(words).font(TAB).color(p.muted).group_color(p.text).shrink().min_w(0.0).truncate())
}

fn build_narrow_menu(s: &dyn SettingsHost) -> Menu {
    let frame = FrameData::default();
    let groups = groups_with(s, frame.plugin_pages(s));
    let selected = s.settings_pages().page.id().to_owned();
    let rows = groups.iter().map(|g| g.len() + 1).sum::<usize>() as f32;
    let mut menu = Menu::new(t!("command.category.settings")).align(rune::Align::End).gap(8.0).rows_before_scroll(rows);
    for (g, group) in groups.iter().enumerate() {
        if g > 0 {
            menu = menu.separator();
        }
        menu = menu.items(group.iter().map(|page| Item::new(page.id(), label_with(s, page, &frame)).icon(glyph_with(s, page, &frame)).checked(page.id() == selected)));
    }
    menu
}

fn pick_narrow_page(host: &mut dyn SettingsHost, picked: Option<&str>, tx: &mut Tx) {
    if let Some(id) = picked {
        pages::open_page(host, Page::parse(id), tx);
    }
}

/// `.settings-mobile-nav`: Back on the bar's start, the open page's menu at its end.
fn narrow_bar<H: SettingsHost + PopupHost + 'static>(s: &H, p: &Pal, inset: f32, frame: &FrameData) -> El {
    let is_project = matches!(s.settings_pages().page, Page::Project(..));
    let show_back = is_project || !s.is_settings_window();
    let current = label_with(s, &s.settings_pages().page, frame);
    let open = s.popup().open_at("settings-mobile-menu");
    let trigger = row()
        .key("settings-mobile-menu")
        .role("button")
        .label(current.clone())
        .h(28.0)
        .px(11.0)
        .gap(6.0)
        .center_y()
        .radius(6.0)
        .fill(p.row_fill(open))
        .box_shadow(Pal::ring_out(p.ring))
        .focus_default(p)
        .hover(p.row_hover(open))
        .press(p.pressed)
        .menu_button("settings-mobile-menu", |s: &mut H, tx: &mut Tx| {
            let menu = build_narrow_menu(s);
            popup::open(s, menu, "settings-mobile-menu", tx, |s: &mut H, picked, tx| pick_narrow_page(s, picked, tx));
        })
        .child(text(current).font(TAB).color(p.row_ink(open, p.text)))
        .child(icon(&ic::CHEVRON_DOWN, 16.0).color(p.row_ink(open, p.icon_muted)));
    let actions = row()
        .key("settings-mobile-actions")
        .center_y()
        .gap(8.0)
        .child(trigger);
    row()
        .key("settings-mobile-nav")
        .w_full()
        .px(inset)
        .py(8.0)
        .center_y()
        .justify_between()
        .fill(p.bg_base)
        .border_sides([0.0, 0.0, 0.5, 0.0], p.border_muted)
        .border_layout()
        .child(if show_back { back_button::<H>(p, is_project, true) } else { el() })
        .child(actions)
}
