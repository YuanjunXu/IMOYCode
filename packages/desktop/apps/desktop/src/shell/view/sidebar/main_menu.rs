use opencode_i18n::t;
use opencode_ui::focus::FocusExt;
use opencode_ui::widgets::{SIDEBAR_LABEL as LABEL, sidebar_item};
use rune::{El, Icon, TextStyle, Tx, col, el, icon, row, text};
use rune_theme_opencode::icons as ic;

use super::super::{home, text_left, titlebar, GLIDE};
use super::section_head;
use crate::keymap::Bind;
use crate::palette::Pal;
use crate::{App, Route};

const PROJECT: TextStyle = TextStyle::new(13.5, 460.0).lh(20.0);

fn action(p: &Pal, key: &'static str, glyph: &'static Icon, label: &'static str, selected: bool) -> El {
    sidebar_item(p, glyph.into(), text(label).align(text_left()), selected)
        .key(key)
        .role("button")
        .label_static(label)
}

pub(super) fn actions(p: &Pal, automations: bool) -> El {
    let label = t!("command.session.new");
    let new = row()
        .key("nav-new")
        .role("button")
        .label_static(label)
        .help(label)
        .help_keys(Bind::TabNew.keycaps())
        .w_full()
        .h(40.0)
        .px(12.0)
        .gap(9.0)
        .center_y()
        .radius(11.0)
        .fill(p.bg_accent)
        .hover(p.v2.contrast_hover)
        .press(p.v2.contrast_pressed)
        .focus_inset(p)
        .matched(titlebar::NAV_NEW).matched_crop().motion(GLIDE)
        .preserve_focus_on_press(true)
        .on_press(App::new_session)
        .on_secondary_press(|s: &mut App, press, tx| crate::recently_closed::open(s, press, tx))
        .child(icon(&ic::PLUS, 18.0).color(p.icon_contrast))
        .child(text(label).font(LABEL).color(p.on_fill).grow(1.0).min_w(0.0).truncate().align(text_left()));
    let auto = action(p, "nav-automations", &crate::automations::CLOCK, t!("automations.title"), automations)
        .matched(titlebar::NAV_AUTOMATIONS).matched_crop().motion(GLIDE)
        .on_press(|s: &mut App, tx: &mut Tx| crate::automations::toggle(s, tx));
    col().key("sidebar-actions").w_full().gap(5.0).child(new).child(auto)
}

pub(super) fn settings(s: &App, p: &Pal) -> El {
    let label = t!("sidebar.settings");
    col().key("sidebar-foot").w_full().pt(8.0).gap(8.0)
        .child(el().w_full().h(1.0).fill(p.border_muted).a11y_hidden())
        .child(action(p, "nav-settings", &ic::SETTINGS_GEAR, label, s.settings_open())
            .help(label).help_keys(Bind::Settings.keycaps())
            .matched(titlebar::NAV_SETTINGS).matched_crop().motion(GLIDE)
            .on_press(App::toggle_settings))
}

fn project_row(s: &App, p: &Pal, project: &opencode_kit::model::Project, active: bool) -> El {
    let name = &project.name;
    let ink = p.row_ink(active, p.text);
    let key = format!("nav-project-{}-{}", project.id, project.directory);
    let id = project.id.clone();
    let dir = project.directory.clone();
    let path = dir.clone();
    row().key(key.clone())
        .role("button").label(name.clone()).help(dir.clone())
        .w_full().h(33.0).px(10.0).gap(9.0).center_y().radius(9.0)
        .fill(p.row_fill(active))
        .hover(p.row_hover(active)).press(p.pressed).focus_inset(p)
        .on_press(move |s: &mut App, tx: &mut Tx| {
            if s.home_shown() {
                let server = crate::servers::runtime::active(s).clone();
                crate::projects::home::toggle(s, &server, &dir);
                s.project_state.home_menu_open = false;
                home::picked(s, tx);
                tx.instant();
            } else {
                s.new_session_in(&dir, tx);
            }
        })
        .on_secondary_press(move |s: &mut App, _, tx| {
            home::projects::open_project_menu_in(s, &id, Some(&path), key.clone(), tx);
        })
        .child(section_head::project_icon(s, p, Some(project), p.row_ink(active, p.icon_muted)))
        .child(text(name.clone()).font(PROJECT).color(ink).grow(1.0).min_w(0.0).truncate().align(text_left()))
}

pub(super) fn projects(s: &App, p: &Pal) -> El {
    let add = t!("home.project.add");
    let header = row().key("nav-projects-title").w_full().h(section_head::H)
        .pl(section_head::PAD_START).pr(2.0).center_y()
        .child(row().key("nav-projects-open").role("button").label_static(t!("home.projects.all"))
            .help(t!("home.projects.all")).help_keys(Bind::Home.keycaps())
            .h(section_head::H).grow(1.0).min_w(0.0).center_y().radius(8.0).focus_inset(p).hover_group_focus()
            .on_press(|s: &mut App, tx: &mut Tx| { s.toggle_home(tx); })
            .child(section_head::heading(t!("home.projects").to_owned(), section_head::heading_ink(p), Some(p.accent_hover), false)))
        .child(el().key("nav-project-add").role("button").label_static(add).help(add)
            .size(26.0, 26.0).center().radius(8.0)
            .hover(p.hover).press(p.pressed).focus_inset(p)
            .on_press(App::open_project_dialog)
            .child(icon(&ic::FOLDER_ADD_LEFT, 16.0).color(p.icon_muted)));
    let group = col().key("nav-projects").w_full().mt(section_head::NAV_GAP).gap(4.0).shrink().min_h(section_head::H).child(header);
    let nav = &s.settings.new_navigation;
    if nav.recent_list() && nav.group_by == opencode_feature_settings::new_navigation::GroupBy::Project {
        return group.mb(section_head::LIST_HEADER_GAP);
    }
    let projects = s.used_projects();
    if projects.is_empty() {
        return group;
    }
    let active = match &*s.route {
        Route::Session { id, .. } => s.session(id).and_then(|session| s.project_at(&session.directory)),
        Route::Draft(_) => s.draft_project(),
        Route::Home if s.home_shown() => s.home_selected(),
        _ => None,
    };
    let list = col().key("nav-project-rows").w_full().gap(2.0)
        .children(projects.into_iter().map(|pr| project_row(s, p, pr, active.is_some_and(|a| a.id == pr.id && a.directory == pr.directory))));
    let rows = rune::memo::layout_with("window", |r| ((r[3] - 380.0) / 65.0).floor().clamp(1.0, 5.0) as u8).unwrap_or(5);
    let viewport = col().w_full().max_h(f32::from(rows) * 35.0 - 2.0).shrink().min_h(0.0);
    group.child(session_view::scroller::scroller("nav-projects-scroll").build::<App>(p, viewport, list))
}

pub(super) fn search(s: &App, p: &Pal) -> El {
    let label = s.search_label();
    el().key("nav-search").role("button").label_static(label)
        .help(label).help_keys(Bind::SessionSearch.keycaps())
        .size(26.0, 26.0).radius(8.0).center().focus_inset(p)
        .hover(p.hover).press(p.pressed)
        .matched(titlebar::NAV_SEARCH).matched_crop().motion(GLIDE)
        .on_press(|s: &mut App, tx: &mut Tx| {
            s.close_settings();
            s.open_session_search(tx);
        })
        .child(icon(&ic::MAGNIFYING_GLASS, 15.0).color(p.icon_muted))
}
