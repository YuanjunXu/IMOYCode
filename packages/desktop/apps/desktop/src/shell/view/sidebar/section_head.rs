//! Shared sidebar section headings and row styles.

use super::*;

pub(crate) const LABEL: TextStyle = UI;
pub(crate) const H: f32 = 28.0;
pub(crate) const RADIUS: f32 = 9.0;
/// Whitespace separating global nav actions from `Sessions` (wider than `GROUP_GAP`).
pub(crate) const NAV_GAP: f32 = 14.0;
/// Space below `list_header` (`Sessions` / `Projects`), matching `ROW_GAP` and Recent's
/// `Projects` header gap so Manual and Recent lay out identically.
pub(crate) const LIST_HEADER_GAP: f32 = 3.0;
/// Space above every section after the first (matching `opencode_runtime::sections::model::SECTION_GAP`).
pub(crate) const GROUP_GAP: f32 = 18.0;
/// Gap between a project header and its first session (matches `ROW_GAP` so toggling grouping
/// keeps row spacing steady).
pub(crate) const GROUP_BODY_GAP: f32 = 3.0;
/// The label's start, on the rows' own.
pub(crate) const PAD_START: f32 = 8.0;
/// Indent for rows nested under a leading-icon group header (project/server): aligns row text
/// (`24 + 8 = 32 pt`) with the header's label (`8 + 16 + 4 + 4 = 32 pt`) clear of the guide rail.
pub(crate) const GROUP_INDENT: f32 = 24.0;
pub(crate) const GAP: f32 = 4.0;
/// How wide text in the sidebar fades out where it doesn't fit (side tabs' titles), instead of an ellipsis.
pub(crate) const FADE: f32 = 16.0;
const COUNT: TextStyle = TextStyle::new(10.0, 440.0).lh(10.0);
const COUNT_H: f32 = 14.0;

/// Session row font: uniform `UI` (`13 pt / 440`) across active and inactive rows so selecting
/// a session never changes glyph widths or shifts text.
pub(crate) fn row_font(_p: &Pal, _active: bool) -> TextStyle {
    UI
}

pub(crate) fn row_ink(p: &Pal, active: bool) -> Color {
    p.row_ink(active, p.muted)
}

/// Darken faint headings only when the sidebar background needs more contrast.
pub(crate) fn heading_ink(p: &Pal) -> Color {
    if p.dark || p.forced {
        return p.faint;
    }
    let target = (p.bg_base.luminance() + 0.05) / 4.55 - 0.05;
    let l_faint = p.faint.luminance();
    let l_muted = p.muted.luminance();
    if l_faint <= target || l_muted >= l_faint {
        return p.faint;
    }
    let t = ((l_faint - target) / (l_faint - l_muted)).clamp(0.0, 1.0);
    Color {
        r: p.faint.r + (p.muted.r - p.faint.r) * t,
        g: p.faint.g + (p.muted.g - p.faint.g) * t,
        b: p.faint.b + (p.muted.b - p.faint.b) * t,
        a: p.faint.a,
    }
}

/// 未指定图标或颜色时，保留菜单的文件夹图标。
pub(crate) fn project_icon(s: &App, p: &Pal, project: Option<&model::Project>, folder_ink: Color) -> El {
    match project {
        Some(pr) if !pr.icon.color.is_empty() || pr.icon.source(&pr.id).is_some() => {
            crate::icons::badge(s, p, Some(pr), &pr.name)
        }
        _ => icon(&ic::FOLDER, 16.0).color(folder_ink),
    }
}

/// 16 pt leading slot for a project group: keeps `glyph` on the shared 16 pt icon grid.
pub(crate) fn project_badge_slot(glyph: El) -> El {
    el().key("avatar").size(16.0, 16.0).center().child(glyph)
}

/// `t` on one line, fading out over `FADE` where it runs past its box.
pub(crate) fn fade(t: El, font: TextStyle) -> El {
    t.truncate_fade_width(FADE / font.size)
}

/// A header's name in `color`, optionally brightening to `hover` when its row's hover group lights;
/// `lead` adds 4 pt when a 16 pt leading slot precedes it (`8 + 16 + 4 + 4 = 32 pt`).
pub(crate) fn heading(name: String, color: Color, hover: Option<Color>, lead: bool) -> El {
    let t = text(name).key("name").font(LABEL).color(color);
    let t = if let Some(h) = hover { t.group_color(h) } else { t };
    let label = fade(t.shrink().min_w(0.0), LABEL).dir(rune::Direction::Auto);
    if lead { label.ml(4.0) } else { label }
}

/// Non-hover-changing header label in `color`.
pub(crate) fn label(name: String, color: Color, lead: bool) -> El {
    heading(name, color, None, lead)
}

/// How a section header's row moves and answers the pointer, in either sort: it glides on
/// `GLIDE`, fades in and out, and lights at once under the pointer.
pub(crate) fn motion(head: El) -> El {
    head.hover_group_focus()
        .motion(super::row_motion::GLIDE)
        .transition(rune::Transition::opacity().springs(rune::SpringPair::new(super::row_motion::GLIDE, Spring::new(0.16, 0.0))))
}

/// A header's end cluster: the end slot (`sections::head_end_slot`).
pub(crate) fn tail(slot: El) -> El {
    row().key("tail").gap(3.0).center_y().child(slot)
}

/// The end padding for `.pr` after a header's `tail`: its mark on the rows' status column.
pub(crate) const PAD_END: f32 = 4.0;

/// Puts `end` (`tail`) and, with `options` (the list's first header), the List options button at
/// `head`'s end, returning it and the end padding for `.pr`. The button goes before a `marked`
/// end so the mark stays on the rows' status column; with none, the button takes that column
/// (2 pt from the end) and the end, empty at rest, goes before it. Folded, the button shows only
/// while the header is hovered or its menu is open.
pub(crate) fn end(s: &App, p: &Pal, head: El, end: El, marked: bool, options: bool, collapsed: bool) -> (El, f32) {
    use crate::shell::navigation::customize;
    let on_hover = options && collapsed && !session_view::style::hover_none() && !s.popup.open_at(customize::ANCHOR);
    let btn = options.then(|| if on_hover { customize::revealed_button(s, p).group_opacity(0.0, 1.0) } else { customize::button(s, p) });
    let (lead_end, options, trail_end, pad_end) = match btn {
        Some(btn) if marked => (None, Some(btn), Some(end), PAD_END),
        Some(btn) => (Some(end), Some(btn), None, 2.0),
        None => (None, None, Some(end), PAD_END),
    };
    (head.children(lead_end).children(options).children(trail_end), pad_end)
}

/// 对话列表滚动时，搜索和列表设置保留在标题栏。
pub(crate) fn list_header(s: &App, p: &Pal, main: Option<El>) -> El {
    let title = main.unwrap_or_else(|| {
        row().w_full().h(H).pl(PAD_START).center_y()
            .child(label(opencode_i18n::t!("navigation.view.sessions").to_owned(), heading_ink(p), false))
    });
    row()
        .key("list-header")
        .w_full()
        .h(H)
        .mt(NAV_GAP)
        .mb(LIST_HEADER_GAP)
        .pr(2.0)
        .center_y()
        .child(el().grow(1.0).min_w(0.0).h(H).child(title))
        .child(super::main_menu::search(s, p))
        .child(crate::shell::navigation::customize::button(s, p))
}

/// Collapsible `Pinned` section header at the top of `pinned_area`, folded via `navigation::state`.
pub(crate) fn pinned_header(s: &App, p: &Pal, collapsed: bool, count: usize) -> El {
    motion(
        row()
            .key("pinned-header")
            .role("button")
            .label_static(opencode_i18n::t!("sidebar.recent.pinned"))
            .expanded(!collapsed)
            .w_full()
            .h(H)
            .pl(PAD_START)
            .pr(PAD_END)
            .gap(GAP)
            .center_y()
            .radius(RADIUS)
            .hover(p.hover)
            .focus_inset(p),
    )
    .on_press(|s: &mut App, _: &mut Tx| {
        let c = &mut crate::shell::navigation::state_mut(s).collapsed;
        if !c.remove("pinned") {
            c.insert("pinned".to_owned());
        }
    })
    .child(heading(opencode_i18n::t!("sidebar.recent.pinned").to_owned(), heading_ink(p), Some(p.muted), false))
    .children(folded_count(s, p, collapsed, count))
}

/// [`count_badge`] while `collapsed`, unless List options › Show › Session count is off.
pub(crate) fn folded_count(s: &App, p: &Pal, collapsed: bool, count: usize) -> Option<El> {
    (collapsed && s.settings.new_navigation.show_count).then(|| count_badge(p, count))
}

/// How many sessions a folded section holds, in a badge after its name.
/// Single-digit counts use a fixed `14 × 14 pt` circle (avoiding horizontal padding stretching
/// them into an oval); wider counts expand into a capsule with symmetric padding.
pub(crate) fn count_badge(p: &Pal, count: usize) -> El {
    let label = count.to_string();
    let (dx, dy) = opencode_ui::keycap::badge_optical_offset(&label, COUNT);
    let pill = if label.len() == 1 {
        row().size(COUNT_H, COUNT_H)
    } else {
        row().h(COUNT_H).min_w(COUNT_H).px(4.0)
    };
    pill.key("count-badge")
        .radius(COUNT_H * 0.5)
        .fill(p.layer2)
        .center()
        .ml(2.0)
        .child(text(label).font(COUNT).color(p.faint).offset(dx, dy))
}
